// SPDX-License-Identifier: Apache-2.0
//! The plane of a session's world in a test: one with no server, which answers each call as its
//! words say, and keeps what it was given.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use client::Retry;
use munus_cli::{Call, Plane, Unanswered};
use serde_json::Value;
use wire::{
    Act, CardKept, CursorKept, FactKind, HeadSeen, MessageSeen, Natural, Position, PullKept, Read,
    Receipt, SeatSeen, Seen, Shown, Signal, Signalled, TaskSeen, Text, Thing, Until, Waited,
};

/// What a test world's plane answers a read of a hold: a live registration of `review/cases` and
/// every seat under it, at its first incarnation.
pub const HOLD: &str =
    r#"{"hold":{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}}"#;

/// What a test world's plane answers a read of a message: an answer that says `4`.
const SAID: &str = r#"{"message":{"author":"agent/bo","kind":"answer","text":"4"}}"#;

/// What a test world's plane answers a read of an address's card.
pub const CARD: &str = r#"{"card":{"name":"Sums","summary":"Answers sums."}}"#;

/// A place's directory, removed once nothing holds it: neither its place nor a world made of it.
#[derive(Debug)]
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A plane with no server, at `http://127.0.0.1:7117` alone, unreached at any other address. It
/// loses the answer of every act on `agent/lost` or `task-lost`, and of an act naming `once` the
/// first time it hears its id; refuses a pull of `task-late` into a session's first turn as ended; is unreached for every act on `agent/gone` or `task-gone`; and
/// answers every other with a receipt of the next hold, `hold-1` first, a take of a seat's at the
/// incarnation of the same number; save a send to a list, answered as a server answers it, with
/// its one task alone, `task-1`, where it lists one address, and else with the root of its copies
/// alone, `message-1` (§4.7); and a send that may only join the task it is about, with the message
/// that joins alone, `message-1`. An act sent again is answered as it would be first. It holds its place's directory, so that a tree made in the place keeps it.
#[derive(Debug)]
pub struct Answering {
    /// How many acts it answered.
    answered: AtomicUsize,
    /// Each act it was given as never sent, as the wire writes it.
    given: Mutex<Vec<String>>,
    /// Each act it was given again, as its retry's bytes.
    again: Mutex<Vec<String>>,
    /// The ids of the acts whose answer it lost, and the signals it lost once.
    lost: Mutex<Vec<String>>,
    /// Each call it was given, in order: `act <word>`, `again <word>`, `pull`, `cursor`, or a card
    /// as the wire writes it.
    order: Mutex<Vec<String>>,
    /// The place's directory.
    root: Root,
}

impl Answering {
    /// Returns a plane that has answered nothing, holding the place's directory `root`.
    pub fn at(root: PathBuf) -> Self {
        Self {
            answered: AtomicUsize::new(0),
            given: Mutex::new(Vec::new()),
            again: Mutex::new(Vec::new()),
            lost: Mutex::new(Vec::new()),
            order: Mutex::new(Vec::new()),
            root: Root(root),
        }
    }

    /// Returns the place's directory.
    pub fn root(&self) -> &Path {
        &self.root.0
    }

    /// Returns each act it was given as never sent, as the wire writes it.
    pub fn given(&self) -> Vec<String> {
        self.given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns each act it was given again, as its retry's bytes.
    pub fn again(&self) -> Vec<String> {
        self.again
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Returns each call it was given, in order: `act <word>`, `again <word>`, `pull`, `cursor`,
    /// or a card as the wire writes it.
    pub fn order(&self) -> Vec<String> {
        self.order
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Keeps that it was given the call `call`.
    fn heard(&self, call: String) {
        (self.order.lock().unwrap_or_else(PoisonError::into_inner)).push(call);
    }

    /// Answers a call that is no act, at `server`, which names `on`: unreached where it names
    /// `gone` or the address is another, its answer lost where it names `lost` or `dropped`, or
    /// names `once` or `flaky` and was not heard before, else `answer`. An act naming `flaky` or
    /// `dropped` lands, so a session can take what its pulls then lose.
    fn called<T>(
        &self,
        server: &str,
        on: &str,
        answer: impl FnOnce() -> T,
    ) -> Result<T, Unanswered> {
        if server != "http://127.0.0.1:7117" || on.contains("gone") {
            return Err(Unanswered::Unreached);
        }
        let mut lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        let first = !lost.contains(&on.to_owned());
        let once = on.contains("once") || on.contains("flaky");
        if on.contains("lost") || on.contains("dropped") || (once && first) {
            lost.push(on.to_owned());
            return Err(Unanswered::Unsure);
        }
        Ok(answer())
    }

    /// Answers `act`, at `server`, as the plane says it does.
    fn answered(&self, server: &str, act: &Act) -> Result<Receipt, Unanswered> {
        let on = serde_json::to_string(&act.declared).unwrap_or_default();
        if server != "http://127.0.0.1:7117" || on.contains("gone") {
            return Err(Unanswered::Unreached);
        }
        let first = !self
            .lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&act.id.as_str().to_owned());
        if on.contains("lost") || (on.contains("once") && first) {
            self.lost
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(act.id.as_str().to_owned());
            return Err(Unanswered::Unsure);
        }
        let number = self.answered.fetch_add(1, Ordering::SeqCst) + 1;
        let mut receipt = Receipt::new(act).map_err(|said| Unanswered::Fault(said.to_string()))?;
        let hold = Text::new(&format!("hold-{number}"))
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        receipt.opened.push(wire::Fact::new(FactKind::Hold, hold));
        if word(act) == "take" && act.declared.iter().any(Value::is_string) {
            receipt.incarnation = Some(Natural::from(number as u64));
        }
        if on.contains("opens") {
            let task = Text::new("task-1").map_err(|said| Unanswered::Fault(said.to_string()))?;
            receipt.opened.push(wire::Fact::new(FactKind::Task, task));
        }
        let joins = act.declared.contains(&serde_json::json!(["joins", true]));
        let listed = act.declared.first().and_then(Value::as_array).map(Vec::len);
        if listed == Some(1) {
            let task = Text::new("task-1").map_err(|said| Unanswered::Fault(said.to_string()))?;
            receipt.opened = vec![wire::Fact::new(FactKind::Task, task)];
        } else if listed.is_some() || joins {
            let message =
                Text::new("message-1").map_err(|said| Unanswered::Fault(said.to_string()))?;
            receipt.opened = vec![wire::Fact::new(FactKind::Message, message)];
        }
        Ok(receipt)
    }
}

/// Returns the word of `act`, as the wire writes it.
fn word(act: &Act) -> String {
    (serde_json::to_value(&act.act).ok())
        .and_then(|word| word.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A place's plane, as its world holds it.
pub struct Shared(pub Arc<Answering>);

impl Plane for Shared {
    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        self.0.heard(format!("act {}", word(act)));
        self.0
            .given
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(serde_json::to_string(act).unwrap_or_default());
        self.0.answered(&call.server.to_string(), act)
    }

    fn again(&self, call: &Call<'_>, retry: &Retry) -> Result<Receipt, Unanswered> {
        self.0
            .again
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(retry.body().to_owned());
        let act: Act = serde_json::from_str(retry.body())
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        self.0.heard(format!("again {}", word(&act)));
        self.0.answered(&call.server.to_string(), &act)
    }

    fn signal(&self, call: &Call<'_>, signal: &Signal) -> Result<Signalled, Unanswered> {
        let line = serde_json::to_string(signal).unwrap_or_default();
        if let Signal::Pull(pull) = signal {
            let late = pull.tasks.iter().any(|task| task.as_str() == "task-late");
            if late && pull.turn.as_str().ends_with("-1") {
                self.0.heard("pull".to_owned());
                return Err(Unanswered::Refused {
                    refusal: Box::new(wire::Refusal::turn_ended()),
                    kept: false,
                });
            }
        }
        self.0.heard(match signal {
            Signal::Pull(_) => "pull".to_owned(),
            Signal::Card(_) => line.clone(),
            Signal::Cursor(_) | Signal::Unknown(..) | _ => "cursor".to_owned(),
        });
        self.0
            .called(&call.server.to_string(), &line, || match signal {
                Signal::Pull(pull) => Signalled::Pull(PullKept::new(
                    pull.turn.clone(),
                    (pull.tasks.iter())
                        .map(|task| {
                            Shown::new(task.clone(), MessageSeen::new(pull.made_as.seat.clone()))
                        })
                        .collect(),
                )),
                Signal::Card(card) => Signalled::Card(CardKept::from(card.clone())),
                Signal::Cursor(_) | Signal::Unknown(..) | _ => {
                    Signalled::Cursor(CursorKept::new(Some(Natural::from(1))))
                }
            })
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        let line = serde_json::to_string(read).unwrap_or_default();
        self.0
            .called(&call.server.to_string(), &line, || match &read.of {
                Thing::Seat(_) => Seen::Seat(SeatSeen::new(Natural::from(0), Natural::from(0))),
                Thing::Head(_) => Seen::Head(HeadSeen::new(Vec::new())),
                Thing::Hold(_) => serde_json::from_str(HOLD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Card(_) => serde_json::from_str(CARD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Message(_) => serde_json::from_str(SAID)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Task(_) | Thing::Set(_) | Thing::Unknown(..) | _ => {
                    Seen::Task(TaskSeen::new(Position::Waiting))
                }
            })
    }

    fn wait(
        &self,
        call: &Call<'_>,
        read: &Read,
        (_, until): (u16, Until),
    ) -> Result<Waited, Unanswered> {
        let line = serde_json::to_string(read).unwrap_or_default();
        let line = if until == Until::Asked {
            format!("{line} until asked")
        } else {
            line
        };
        self.0.called(&call.server.to_string(), &line, || {
            Waited::NotEnded(Vec::new())
        })
    }
}
