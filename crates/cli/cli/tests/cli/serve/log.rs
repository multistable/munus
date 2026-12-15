// SPDX-License-Identifier: Apache-2.0
//! A server's log on a stream that a test holds shut: whoever tells it never waits on the
//! stream; a failure it has no room for is dropped and counted; `server.ready` comes first and
//! `server.stopped` last, neither ever dropped; and a stop leaves a stream nobody reads.

use std::io::Write;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use munus_cli::serve::{Event, Failed as Failing, Failure, Logs as _, Ready, Serve, Token, Why};
use munus_cli::{Colour, Error, Form, Log};
use serde_json::Map;

use crate::planted::Failed;

/// The longest a test waits for a teller to return, or for the log's writer to hold a write.
const WITHIN: Duration = Duration::from_secs(3);

/// A stream that keeps what is written to it, and holds every write while it is shut, telling
/// the test of each write it begins to hold.
#[derive(Clone)]
struct Gate {
    /// Every byte written so far.
    kept: Arc<Mutex<Vec<u8>>>,
    /// Whether it is shut, and the word that it opened.
    shut: Arc<(Mutex<bool>, Condvar)>,
    /// A word for each write it begins to hold.
    holding: Sender<()>,
}

impl Gate {
    /// Returns an open stream, and the words of each write it will hold.
    fn new() -> (Self, Receiver<()>) {
        let (holding, held) = channel();
        let gate = Self {
            kept: Arc::default(),
            shut: Arc::new((Mutex::new(false), Condvar::new())),
            holding,
        };
        (gate, held)
    }

    /// Shuts it, so that every write after is held.
    fn shut(&self) {
        *self.shut.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
    }

    /// Opens it, and lets every write it holds go on.
    fn open(&self) {
        let (lock, opened) = &*self.shut;
        *lock.lock().unwrap_or_else(PoisonError::into_inner) = false;
        opened.notify_all();
    }

    /// Returns each line written so far.
    fn lines(&self) -> Vec<String> {
        let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        String::from_utf8_lossy(&kept)
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

impl Write for Gate {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let (lock, opened) = &*self.shut;
        let mut shut = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if *shut {
            let _told = self.holding.send(());
        }
        while *shut {
            shut = opened.wait(shut).unwrap_or_else(PoisonError::into_inner);
        }
        drop(shut);
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Returns `server.ready` for a start of `munus serve` with no option.
fn ready() -> Result<Event, Failed> {
    let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
    let serve = Serve::read(&Map::new(), |_| Ok(token.clone()))?;
    Ok(Event::Ready(Ready::new(&serve, 7_117, Some(7_118))))
}

/// Returns a courier's failure in `dev` whose note is `line <number>`.
fn failure(number: usize) -> Event {
    Event::CourierFailed(Failing {
        space: "dev".to_owned(),
        kind: Failure::Store,
        note: format!("line {number}"),
        repeated: 0,
    })
}

/// Returns the line `event` is written as.
fn line(event: &Event) -> Result<String, Failed> {
    Ok(event.line()?)
}

/// A teller never waits on the log's stream, and a failure the log has no room for is dropped,
/// then counted in `log.dropped` where its lines would have stood.
///
/// Scenario: a log in JSON on a stream that is open while `server.ready` is told, then shut.
/// On a thread of its own, a teller tells the failure `line 0`, waits until the log's writer
/// holds its write, then tells `Log::HELD` failures and five more. The stream is opened once
/// the teller returns, or once three seconds pass, and the stop is told.
///
/// Expected behavior:
/// - the teller returned while the stream was shut;
/// - the log is, asserted whole, `server.ready`, `line 0` to `line HELD`, `log.dropped` with
///   `lines` `5`, then `server.stopped`.
#[test]
fn a_teller_never_waits_on_the_stream_and_a_failure_past_the_bound_is_counted() -> Result<(), Failed>
{
    let (gate, held) = Gate::new();
    let log = Arc::new(Log::new(Form::Json, (Box::new(gate.clone()), Colour::Off)));
    log.event(&ready()?)?;
    gate.shut();
    let (tell, told) = channel();
    let telling = Arc::clone(&log);
    let _teller = thread::spawn(move || {
        let _first = telling.event(&failure(0));
        let holding = held.recv_timeout(WITHIN).is_ok();
        for number in 1..=Log::HELD + 5 {
            let _told = telling.event(&failure(number));
        }
        tell.send(holding)
    });

    let returned = told.recv_timeout(WITHIN);
    gate.open();
    let stop = Event::Stopped(Why::Terminated);
    log.event(&stop)?;

    assert_eq!(returned, Ok(true), "the teller waited on the stream");
    let mut expected = vec![line(&ready()?)?];
    for number in 0..=Log::HELD {
        expected.push(line(&failure(number))?);
    }
    expected.push(line(&Event::Dropped(5))?);
    expected.push(line(&stop)?);
    assert_eq!(gate.lines(), expected);
    Ok(())
}

/// `server.ready` is the log's first line and `server.stopped` its last, neither dropped when
/// the log has no room, and the failures told before the log opened follow `server.ready`.
///
/// Scenario: a log in JSON on an open stream. On a thread of its own, a teller tells
/// `Log::HELD` failures and three more before `server.ready`, reads what the stream holds, then
/// tells `server.ready`, then the stop. The test waits for the teller for three seconds at most.
///
/// Expected behavior:
/// - the teller returned, and nothing was written before `server.ready`;
/// - the log is, asserted whole, `server.ready`, `line 1` to `line HELD`, `log.dropped` with
///   `lines` `3`, then `server.stopped`.
#[test]
fn ready_is_first_and_stopped_last_and_neither_is_dropped_when_the_log_is_full()
-> Result<(), Failed> {
    let (gate, _held) = Gate::new();
    let log = Log::new(Form::Json, (Box::new(gate.clone()), Colour::Off));
    let (ready, stop) = (ready()?, Event::Stopped(Why::Interrupted));
    let (tell, told) = channel();
    let (watching, telling) = (gate.clone(), (ready.clone(), stop.clone()));
    let _teller = thread::spawn(move || {
        for number in 1..=Log::HELD + 3 {
            let _told = log.event(&failure(number));
        }
        let before = watching.lines();
        let _ready = log.event(&telling.0);
        let _stopped = log.event(&telling.1);
        tell.send(before)
    });

    let before = told.recv_timeout(WITHIN);

    assert_eq!(before, Ok(Vec::new()));
    let mut expected = vec![line(&ready)?];
    for number in 1..=Log::HELD {
        expected.push(line(&failure(number))?);
    }
    expected.push(line(&Event::Dropped(3))?);
    expected.push(line(&stop)?);
    assert_eq!(gate.lines(), expected);
    Ok(())
}

/// A stop leaves a log nobody reads: its teller waits for `server.stopped` to be written for
/// at most its bound, then is told the log was not read.
///
/// Scenario: a log in JSON on a stream that is open while `server.ready` is told, then shut.
/// On a thread of its own, a teller tells a failure, waits until the log's writer holds its
/// write, then tells the stop. The stream is opened once the teller returns, or once three
/// seconds pass.
///
/// Expected behavior:
/// - the teller returned while the stream was shut, the stop told `Error::Unread`;
/// - the log holds `server.ready` alone, since nothing after it could be written.
#[test]
fn a_stop_leaves_a_log_nobody_reads_after_its_bound() -> Result<(), Failed> {
    let (gate, held) = Gate::new();
    let log = Arc::new(Log::new(Form::Json, (Box::new(gate.clone()), Colour::Off)));
    log.event(&ready()?)?;
    gate.shut();
    let (tell, told) = channel();
    let stopping = Arc::clone(&log);
    let _stopper = thread::spawn(move || {
        let _told = stopping.event(&failure(1));
        let holding = held.recv_timeout(WITHIN).is_ok();
        tell.send((holding, stopping.event(&Event::Stopped(Why::Terminated))))
    });

    let stopped = told.recv_timeout(WITHIN);
    let lines = gate.lines();
    gate.open();

    assert_eq!(stopped, Ok((true, Err(Error::Unread))));
    assert_eq!(lines, [line(&ready()?)?]);
    Ok(())
}

/// A teller of `server.ready` waits at most its bound, a second, for a stream that takes
/// nothing, then returns as though the line were written, so that the server serves; the line is
/// written once the stream takes it.
///
/// Scenario: a log in JSON on a stream that the test holds shut from the start. On a thread of
/// its own, a teller tells `server.ready`. The test waits for the teller three seconds at most,
/// three times the bound, then opens the stream, and the stop is told.
///
/// Expected behavior:
/// - the teller returned within three seconds, its answer no failure, though nothing was written;
/// - the log then holds, asserted whole, `server.ready`, then `server.stopped`.
#[test]
fn a_teller_of_ready_waits_at_most_its_bound_for_a_stream_that_takes_nothing() -> Result<(), Failed>
{
    let (gate, _held) = Gate::new();
    gate.shut();
    let log = Arc::new(Log::new(Form::Json, (Box::new(gate.clone()), Colour::Off)));
    let (tell, told) = channel();
    let telling = Arc::clone(&log);
    let ready = ready()?;
    let said = ready.clone();
    let _teller = thread::spawn(move || tell.send(telling.event(&said)));

    let returned = told.recv_timeout(WITHIN);
    let written = gate.lines();
    gate.open();
    let stop = Event::Stopped(Why::Terminated);
    log.event(&stop)?;

    assert_eq!(returned, Ok(Ok(())), "the teller waited past its bound");
    assert_eq!(written, Vec::<String>::new());
    assert_eq!(gate.lines(), [line(&ready)?, line(&stop)?]);
    Ok(())
}
