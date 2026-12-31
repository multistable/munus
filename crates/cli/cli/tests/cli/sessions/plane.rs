// SPDX-License-Identifier: Apache-2.0
//! The plane of a session's world in a test: one with no server, which answers each call as its
//! words say, and keeps what it was given.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use client::Retry;
use munus_cli::{Call, Plane, Unanswered};

mod health;
pub mod unheld;

use health::{health_of, renamed, unavailable};
use serde_json::Value;
use wire::{
    Act, CardKept, CursorKept, FactKind, HeadSeen, Health, MessageSeen, Natural, NewsKept,
    Position, PullKept, Read, Receipt, SeatSeen, Seen, Shown, Signal, Signalled, TaskSeen, Text,
    Thing, Until, Waited,
};

/// What a test world's plane answers a read of a hold: a live registration of `review/cases` and
/// every seat under it, at its first incarnation.
pub const HOLD: &str =
    r#"{"hold":{"seat":"review/cases","prefix":true,"live":true,"incarnation":"1"}}"#;

/// What a test world's plane answers a read of a message: an answer that says `4`.
const SAID: &str = r#"{"message":{"author":"agent/bo","kind":"answer","text":"4"}}"#;

/// What a test world's plane answers a read of an address's card.
pub const CARD: &str = r#"{"card":{"name":"Sums","summary":"Answers sums."}}"#;

/// What a test world's plane answers a read of a registration's door: one whose last hand ran out
/// unanswered, with three tasks waiting behind it, the oldest open an hour.
pub const DOOR: &str = r#"{"door":{"state":"unreached","outstanding":[],"wait":"30","push":false,"waiting":"3","oldest":"3600","attempt":"2","next":"1800000180"}}"#;

/// What a test world's plane answers a read of a seat's news: the message `message-2`, which joined
/// `task-1`, its mark the one that `munus cursor` shows as its example.
const NEWS: &str = r#"{"news":{"items":[{"word":"joined","fact":"message-2","about":"task-1","mark":"n3b058bfb73901770.1-2"}]}}"#;

/// The gated act a test world's plane says each plan waits as, and each pass that failed ended.
pub const GATED: &str = "gated-act-1";

/// The digest of a plan whose apply's answer a test world's plane loses.
pub const LOST_PLAN: &str =
    "sha256:1111111111111111111111111111111111111111111111111111111111111111";

/// The digest of a plan whose apply a test world's plane is unreached for.
pub const GONE_PLAN: &str =
    "sha256:2222222222222222222222222222222222222222222222222222222222222222";

/// The digest of a plan whose pass a test world's plane fails, `undeclared`, the nearest declared
/// role `agent`.
pub const ENDED_PLAN: &str =
    "sha256:3333333333333333333333333333333333333333333333333333333333333333";

/// The digest of a plan whose pass a test world's plane fails `burst`, at the line `2/1m`.
pub const BURST_PLAN: &str =
    "sha256:5555555555555555555555555555555555555555555555555555555555555555";

/// The digest of a plan whose apply's answer a test world's plane loses the first time it hears
/// its id, and whose pass it then fails as it fails [`BURST_PLAN`]'s.
pub const BURST_ONCE: &str =
    "sha256:9999999999999999999999999999999999999999999999999999999999999999";

/// The digests of plans that no longer wait, each with the state a test world's plane refuses
/// their apply `plan_ended` with: one that expired, one whose pass a lookup failed, and one that
/// passed.
pub const SPENT_PLANS: [(&str, &str); 3] = [
    (
        "expired",
        "sha256:6666666666666666666666666666666666666666666666666666666666666666",
    ),
    (
        "undeclared",
        "sha256:7777777777777777777777777777777777777777777777777777777777777777",
    ),
    (
        "passed",
        "sha256:8888888888888888888888888888888888888888888888888888888888888888",
    ),
];

/// The digest of a plan whose apply's answer a test world's plane loses the first time it hears
/// its id, and whose pass it then fails as it fails [`ENDED_PLAN`]'s.
pub const ENDED_ONCE: &str =
    "sha256:4444444444444444444444444444444444444444444444444444444444444444";

/// What a test world's plane shows at a read of a gated act: the form of the wire's example
/// (`crates/wire/fixtures/seen/valid.ndjson`), whose digest is [`FORM_DIGEST`], and beside it a
/// stated digest that is another.
const GATED_SEEN: &str = r#"{"gated":{"state":"STATE","waits":"apply","expires":"3600","plan":{"digest":"sha256:0000000000000000000000000000000000000000000000000000000000000000","count":"2","selection":"sha256:0000000000000000000000000000000000000000000000000000000000000000","epoch":"1","form":{"as":{"seat":"person/ana"},"to":["agent/bo","agent/cy"],"content":"sha256:c9747f4933931b56de4bf58895601db9f2cae3146803477a78f9f8da62949e7b","epoch":"1","stated":[["context","pause"]]}},"text":"Pause new work until Monday."}}"#;

/// The digest of the form a test world's plane shows, that of the wire's own example of a gated
/// act's read, which `munus apply` shows as its example.
pub const FORM_DIGEST: &str =
    "sha256:cf828983a068fe8689526106cac36a8d43635bdd697ddd35d6a6bbac590e75d4";

/// The release a test world states, which its plane's server states too.
pub const RELEASE: &str = "0.1.0";

/// A place's directory, removed once nothing holds it: neither its place nor a world made of it.
#[derive(Debug)]
struct Root(PathBuf);

impl Drop for Root {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A plane with no server, at `http://127.0.0.1:7117` alone, unreached at any other address. It
/// loses the answer of every act on `agent/lost` or `task-lost` or of [`LOST_PLAN`], and of an act
/// naming `once`, [`ENDED_ONCE`], [`BURST_ONCE`] or [`unheld::NOBODY_ONCE`] the first time it hears
/// its id; refuses a pull of `task-late`
/// into a session's first turn as ended; is unreached for every act on `agent/gone` or `task-gone`
/// or of [`GONE_PLAN`]; answers a plan with its gated act alone, [`GATED`], and its plan; an apply
/// of [`ENDED_PLAN`] or [`ENDED_ONCE`] with how its plan ended, [`GATED`] `undeclared`, the
/// nearest role `agent`, refuses an apply of each of [`SPENT_PLANS`] `plan_ended` with its state,
/// an apply of [`BURST_PLAN`] or [`BURST_ONCE`] with its plan ended `burst` at `2/1m`, and any
/// other apply with the root of its copies alone, `message-1`;
/// answers a read of a gated act as [`GATED_SEEN`] says, `ended`, `expired` or `passed` where its
/// id names one, else `waiting`; and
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
    /// Each call it was given, in order: `act <word>`, `again <word>`, `pull`, `cursor`, `news`,
    /// or a card as the wire writes it.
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
    /// `news`, or a card as the wire writes it.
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
        if server != "http://127.0.0.1:7117" || on.contains("gone") || on.contains(GONE_PLAN) {
            return Err(Unanswered::Unreached);
        }
        let first = !self
            .lost
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&act.id.as_str().to_owned());
        let once = ["once", ENDED_ONCE, BURST_ONCE, unheld::NOBODY_ONCE]
            .iter()
            .any(|once| on.contains(once));
        if on.contains("lost") || on.contains(LOST_PLAN) || (once && first) {
            self.lost
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(act.id.as_str().to_owned());
            return Err(Unanswered::Unsure);
        }
        if let Some((state, _)) = SPENT_PLANS.iter().find(|(_, digest)| on.contains(digest)) {
            let state = Text::new(state).map_err(|said| Unanswered::Fault(said.to_string()))?;
            return Err(Unanswered::Refused {
                refusal: Box::new(wire::Refusal::plan_ended(&state)),
                kept: false,
            });
        }
        let number = self.answered.fetch_add(1, Ordering::SeqCst) + 1;
        let mut receipt = Receipt::new(act).map_err(|said| Unanswered::Fault(said.to_string()))?;
        receipt.unheld = unheld::unheld(act);
        let hold = Text::new(&format!("hold-{number}"))
            .map_err(|said| Unanswered::Fault(said.to_string()))?;
        receipt.opened.push(wire::Fact::new(FactKind::Hold, hold));
        if word(act) == "take" && act.declared.iter().any(Value::is_string) {
            receipt.incarnation = Some(Natural::from(number as u64));
        }
        if let Some(planned) = planned(act, &on) {
            receipt.opened = planned.0;
            receipt.plan = planned.1;
            receipt.ended = planned.2;
            return Ok(receipt);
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

/// What a test world's plane answers a plan, `act`, stating `on`, or its apply: what it opens, the
/// plan, and how the plan ended; none for any other act.
type Planned = (
    Vec<wire::Fact>,
    Option<Box<wire::PlanSeen>>,
    Option<Box<wire::Ended>>,
);

/// Returns what a test world's plane answers `act`, stating `on`, where it is a plan or an apply:
/// a plan's gated act and its plan, which expires where it says; an apply's message, or, of a plan
/// whose pass fails, how it ended.
fn planned(act: &Act, on: &str) -> Option<Planned> {
    let text = |word: &str| Text::new(word).ok();
    if word(act) == "apply" {
        if on.contains(ENDED_PLAN) || on.contains(ENDED_ONCE) {
            let mut ended = wire::Ended::new(text(GATED)?, text("undeclared")?);
            ended
                .details
                .insert("nearest".to_owned(), serde_json::json!(["agent"]));
            return Some((Vec::new(), None, Some(Box::new(ended))));
        }
        if on.contains(BURST_PLAN) || on.contains(BURST_ONCE) {
            let mut ended = wire::Ended::new(text(GATED)?, text("burst")?);
            ended
                .details
                .insert("line".to_owned(), serde_json::json!("2/1m"));
            return Some((Vec::new(), None, Some(Box::new(ended))));
        }
        let message = wire::Fact::new(FactKind::Message, text("message-1")?);
        return Some((vec![message], None, None));
    }
    if !act.declared.contains(&serde_json::json!(["plan", true])) {
        return None;
    }
    let expires = (act.declared.iter())
        .find_map(|pair| {
            (pair.get(0)? == "expires")
                .then(|| pair.get(1)?.as_str())
                .flatten()
        })
        .unwrap_or("0");
    let zero = "sha256:0000000000000000000000000000000000000000000000000000000000000000";
    let plan = serde_json::json!({ "digest": zero, "count": "2", "selection": zero, "epoch": "1", "expires": expires });
    let plan: wire::PlanSeen = serde_json::from_value(plan).ok()?;
    let gated = wire::Fact::new(FactKind::GatedAct, text(GATED)?);
    Some((vec![gated], Some(Box::new(plan)), None))
}

/// Returns what a test world's plane shows of the gated act `id`: `ended`, `expired` or `passed`
/// where its id names one, else `waiting`, as [`GATED_SEEN`] says.
fn gated_seen(id: &str) -> Seen {
    let state = ["ended", "expired", "passed"]
        .into_iter()
        .find(|state| id.contains(state))
        .unwrap_or("waiting");
    let mut seen = GATED_SEEN.replace("STATE", state);
    if state == "ended" {
        seen = seen.replace(
            r#""state":"ended","#,
            r#""state":"ended","ending":"undeclared","#,
        );
    }
    serde_json::from_str(&seen).unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new())))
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
    /// Answers that the server is ready, but of the spaces `unready`, whose store does not
    /// answer, and `unanchored`, whose anchor does not; refuses the space `renamed`
    /// `foreign_host` ([`renamed`]); and gives the space `silent` no whole answer, as a server
    /// that holds the port and does not answer gives.
    fn ready(&self, call: &Call<'_>) -> Result<(), Unanswered> {
        let space = call.space.as_str();
        self.0.called(&call.server.to_string(), "ready", || ())?;
        if space == "unready" || space == "unanchored" {
            return Err(unavailable());
        }
        if space == "silent" {
            return Err(Unanswered::Unsure);
        }
        renamed(call)
    }

    /// Answers a space's health as [`health_of`] shows it; but refuses the space `unready`
    /// `unavailable`, `foreign` `not_holder`, and does not take the credential for `untaken`.
    fn health(&self, call: &Call<'_>) -> Result<Health, Unanswered> {
        let space = call.space.as_str();
        let health = self.0.called(&call.server.to_string(), "health", || {
            serde_json::from_value(health_of(space))
        })?;
        match space {
            "unready" => Err(unavailable()),
            "foreign" => Err(Unanswered::Refused {
                refusal: Box::new(wire::Refusal::not_holder()),
                kept: false,
            }),
            "untaken" => Err(Unanswered::Unauthenticated { kept: false }),
            _ => health.map_err(|said| Unanswered::Fault(said.to_string())),
        }
    }

    fn act(&self, call: &Call<'_>, act: &Act) -> Result<Receipt, Unanswered> {
        renamed(call)?;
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
            Signal::News(_) => "news".to_owned(),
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
                Signal::News(_) => Signalled::News(NewsKept::new(Some(Natural::from(2)))),
                Signal::Cursor(_) | Signal::Unknown(..) | _ => {
                    Signalled::Cursor(CursorKept::new(Some(Natural::from(1))))
                }
            })
    }

    fn read(&self, call: &Call<'_>, read: &Read) -> Result<Seen, Unanswered> {
        renamed(call)?;
        let line = serde_json::to_string(read).unwrap_or_default();
        self.0
            .called(&call.server.to_string(), &line, || match &read.of {
                Thing::Seat(_) => Seen::Seat(SeatSeen::new(Natural::from(0), Natural::from(0))),
                Thing::Head(_) => Seen::Head(HeadSeen::new(Vec::new())),
                Thing::News(_) => serde_json::from_str(NEWS)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Hold(_) => serde_json::from_str(HOLD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Card(_) => serde_json::from_str(CARD)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Message(_) => serde_json::from_str(SAID)
                    .unwrap_or_else(|_| Seen::Head(HeadSeen::new(Vec::new()))),
                Thing::Gated(id) => gated_seen(id.as_str()),
                Thing::Door(_) => serde_json::from_str(DOOR)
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
        renamed(call)?;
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
