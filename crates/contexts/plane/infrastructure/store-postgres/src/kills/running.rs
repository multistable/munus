// SPDX-License-Identifier: Apache-2.0
//! The parent's side of a child: each word as its line is read, through the harness's own parser,
//! and the end of the process. A child of the pair is ended only once it has said that it holds
//! inside its step; one that ends its output, or begins a step past it, before it says so is found
//! in words, as a stop, and never waited for.
//!
//! When a child says that it holds, the parent asks the server, on the connection the factory
//! keeps, for the lock on the space's head with `FOR UPDATE NOWAIT`: where the held step's
//! transaction moved the head and is open, the server answers that the lock is not available
//! (`55P03`), so the step had reached the server and the case cannot hold by having sent nothing.
//!
//! A child's end is its transaction's end too ([`Watched::settled`]): the server outlives the
//! child, and runs to its end a `COMMIT` the child had sent before the signal.

use std::io::{BufRead, BufReader};
use std::process::Child as Process;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use kernel::shape::ledger::{Name, Space};
use store::Error;
use store::kept::keys;
use store_suite::kills::{Child, Ended, Word};
use tokio_postgres::Client;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::Type;

use super::held::HOLDS_AT;

/// Asks for the lock on the head of the space the workload writes, and does not wait for it.
const PROBE: &str = "SELECT 1 FROM {s}.head WHERE space = $1 FOR UPDATE NOWAIT";

/// Waits for every transaction that moved the head, and lets its lock go at once.
const SETTLED: &str = "BEGIN; LOCK TABLE {s}.head IN SHARE MODE; COMMIT";

/// Names whether a child holds itself inside its fourth step, and is ended only once it says
/// so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Holds {
    /// It holds inside its fourth step, as each half of the pair's child does.
    InsideAStep,
    /// It never holds.
    Never,
}

/// Names what the server answered, when a child said that it holds inside a step, for the lock on
/// the space's head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Probed {
    /// The lock was not available: the held step's transaction holds the head it moved.
    Locked(u64),
    /// The lock was taken: no transaction holds the head.
    Free(u64),
    /// The server answered another failure.
    Failed(u64),
}

/// Holds what the parent asks the server when a child holds: the connection the factory keeps,
/// the place's schema, and where what each hold found is kept.
#[derive(Clone)]
pub(super) struct Watched {
    /// The connection the factory keeps.
    pub(super) client: Arc<Client>,
    /// The place's schema, as an identifier in a statement's text.
    pub(super) schema: String,
    /// What each hold found, in the order the children held.
    pub(super) probed: Arc<Mutex<Vec<Probed>>>,
}

impl Watched {
    /// Asks the server for the lock on the head of the workload's space, where a child holds
    /// inside step `k`, and keeps what it answered.
    async fn probe(&self, k: u64) {
        let space = keys::space(&Space(Name("a".to_owned())))
            .as_bytes()
            .to_vec();
        let text = PROBE.replace("{s}", &self.schema);
        let answered = self
            .client
            .query_typed(&text, &[(&space, Type::BYTEA)])
            .await;
        let probed = match answered {
            Ok(_) => Probed::Free(k),
            Err(failure) if failure.code() == Some(&SqlState::LOCK_NOT_AVAILABLE) => {
                Probed::Locked(k)
            }
            Err(_) => Probed::Failed(k),
        };
        self.probed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(probed);
    }

    /// Returns once the server has ended the transaction that a killed child left: committed,
    /// where its `COMMIT` was sent, and else rolled back, so that no commit lands after a read of
    /// the place. A commit sends `COMMIT` only once its first flight, which moves the head, is
    /// answered, so a transaction that may still land holds the lock this waits on.
    async fn settled(&self) -> Result<(), Error> {
        let text = SETTLED.replace("{s}", &self.schema);
        let settled = self.client.batch_execute(&text).await;
        settled.map_err(|_| Error::Unavailable)
    }
}

/// A child started on a place, with what it said that is not read yet.
pub(super) struct Running {
    /// The process.
    process: Process,
    /// Each word as its line is read, and none once its output has ended.
    words: Receiver<Word>,
    /// Whether it holds inside a step, and is ended only once it says so.
    holds: Holds,
    /// Whether it said so.
    held: bool,
    /// The step it opened at, once it said it.
    opened: Option<u64>,
    /// The last step it began.
    begun: u64,
    /// What the parent asks the server when it holds.
    watched: Watched,
}

impl Running {
    // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
    /// Returns the parent's side of `process`, reading its standard output on a thread of its
    /// own.
    pub(super) fn new(mut process: Process, holds: Holds, watched: Watched) -> Self {
        let (says, words) = channel();
        let out = process.stdout.take();
        thread::spawn(move || {
            let lines = out.into_iter().flat_map(|out| BufReader::new(out).lines());
            for word in lines
                .map_while(Result::ok)
                .filter_map(|line| Word::parse(&line))
            {
                if says.send(word).is_err() {
                    break;
                }
            }
        });
        Self {
            process,
            words,
            holds,
            held: false,
            opened: None,
            begun: 0,
            watched,
        }
    }
    // jscpd:ignore-end

    /// Returns the next word, keeping where the child stands, or none once its output has
    /// ended; when it says that it holds, the server is asked for the head's lock.
    async fn next(&mut self) -> Option<Word> {
        let word = self.words.recv().ok()?;
        match word {
            Word::Opened(k) => self.opened = Some(k),
            Word::Begun(k) => self.begun = k,
            Word::Held(k) => {
                self.held = true;
                self.watched.probe(k).await;
            }
            Word::Acknowledged(_) | Word::Stopped(_) => {}
        }
        Some(word)
    }

    /// Reads, into `said`, what a child that holds says until it says it holds; returns why it
    /// never will, where it ended its output or began a step past the one it holds inside.
    async fn holding(&mut self, said: &mut Vec<Word>) -> Option<String> {
        while !self.held {
            // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
            let inside = self.opened.map(|opened| opened + HOLDS_AT);
            if let Some(inside) = inside
                && self.begun > inside
            {
                return Some(format!(
                    "the child began step {} without saying that it holds inside step {inside}",
                    self.begun
                ));
            }
            let Some(word) = self.next().await else {
                return Some("the child's output ended before it said that it holds".to_owned());
            };
            said.push(word);
        }
        None
        // jscpd:ignore-end
    }
}

impl Child for Running {
    async fn said(&mut self) -> Result<Option<Word>, Error> {
        Ok(self.next().await)
    }

    async fn end(mut self, spins: u64) -> Result<Ended, Error> {
        let mut said = Vec::new();
        let never = match self.holds {
            Holds::InsideAStep => self.holding(&mut said).await,
            Holds::Never => None,
        };
        // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
        let mut spun = 0_u64;
        for _ in 0..spins {
            spun = std::hint::black_box(spun.wrapping_add(1));
        }
        let ended = self.process.kill().and_then(|()| {
            said.extend(self.words.iter());
            said.extend(never.map(Word::Stopped));
            // A process ended by a signal has no code of its own.
            self.process.wait().map(|status| Ended {
                said,
                killed: status.code().is_none(),
            })
        });
        let ended = ended.map_err(|_| Error::Unavailable)?;
        // jscpd:ignore-end
        self.watched.settled().await?;
        Ok(ended)
    }
}
