// SPDX-License-Identifier: Apache-2.0
//! The events of a development server's log: each a fixed name, under the
//! key `event`, and fields of ids, counts and states, never a message's
//! content. A failure's note is the program's own words of what failed, which
//! no answer carries, so that the log is where a fault is read. A failure that
//! comes again is said once, then by how many times it came again
//! (`repeated`), and lines the log had no room for by their count
//! (`log.dropped`). What the ledger takes is said a line an entry
//! (`act.landed`), and a line for each task one ends (`task.ended`), with a
//! digest in place of an id that a caller chose and no id the plane derived.
//! Each count is a whole number of 64 bits, so it is written as a string, as
//! the wire writes one.
//!
//! [`Event::NAMES`] is the one list of the names a reader of the log can
//! meet. A line of the log is the wire's written form of the event's value,
//! the form of every line the program writes, and its rendering is made from
//! that value alone, by the one renderer.

use serde_json::{Map, Value, json};
use wire::{Outcome, Output, Text};

use super::settings::Mode;
use super::start::api;
use super::store::stored;
use super::{Identity, PATH, Serve};
use crate::Error;

mod charter;
mod failed;
mod front;
mod landed;

pub use charter::{Applied, Change, Limit, LimitApplied};
pub use failed::{Failed, Failure};
pub use front::{FrontReady, FrontThrough};
pub use landed::{ActLanded, TaskEnded};

/// What `server.ready` warns of, in every start in development: a development server is for this
/// machine alone.
const WARNING: &str = "DEVELOPMENT MODE: never expose this server";

/// What `server.ready` warns of in production where A2A's clients call an address of plain HTTP.
const PLAIN: &str = "A2A's clients call `a2a.public_url` over plain HTTP: the token each call carries can be read on the way";

/// Who a server with development's identity takes a caller to be: the principal its call states,
/// believed in development alone.
const IDENTITY: &str = "stated by the caller: development";

/// Who a server with `oidc` takes a caller to be: the principal an issuer's token names.
const ISSUED: &str = "named by an issuer's token: oidc";

/// An event of a development server's log.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Why};
///
/// let stopped = Event::Stopped(Why::Terminated);
/// assert_eq!(stopped.name(), "server.stopped");
/// assert!(Event::NAMES.contains(&stopped.name()));
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The server listens, and says where and how: `server.ready`.
    Ready(Ready),
    /// A role of the start's charter that its store lacked or held otherwise, which the start's
    /// `rule`, as the space's owner, made stand before it listened: `charter.applied`.
    CharterApplied(Applied),
    /// A role the store holds that the start's charter leaves out, kept as it stands, by its name:
    /// `charter.extra`.
    CharterExtra(String),
    /// A line of §6.7 of the start's charter that its store held at no owner's value or at
    /// another, which the start's `rule`, as the space's owner, made stand before it listened:
    /// `charter.applied`, with the key `limit` in place of `role`.
    LimitApplied(LimitApplied),
    /// A line the store holds an owner's value for that the start's charter leaves out, kept as
    /// it stands, by its name and value: `charter.extra`, with the key `limit` in place of
    /// `role`.
    LimitExtra(Limit),
    /// The lines of §6.7 the store holds that the start's charter leaves out could not be read,
    /// for the words given, so none is named; the start went on, since they only tell the log:
    /// `charter.unread`.
    LimitsUnread(String),
    /// The courier's loop, or its pass of a space, failed, and the loop goes on or starts again:
    /// `courier.failed`.
    CourierFailed(Failed),
    /// The courier's pass of a space held what it met at a reaction not built, which stays due,
    /// and went on without it: `courier.held`.
    CourierHeld(Failed),
    /// A space's follower failed, and starts again: `follower.failed`.
    FollowerFailed(Failed),
    /// What tells the log what lands in a space failed, and starts again from the last line it
    /// told: `teller.failed`.
    TellerFailed(Failed),
    /// A bell the server never sent, refused before it left: the door's address refused by the
    /// policy, or the workload token's file unreadable: `bell.refused`.
    BellRefused(Failed),
    /// A wake's call the server never sent, refused before it left as a bell is: `wake.refused`.
    /// Its name is not `call`'s, which names a call on a space.
    WakeRefused(Failed),
    /// A call on a space that the server answered with no word of what failed, `internal_error`
    /// or `unavailable`: `call.failed`.
    CallFailed(Failed),
    /// A call over A2A refused, since its principal has no address to act as: `caller.unseated`.
    /// Its answer names no setting, and its note here does.
    CallerUnseated(Failed),
    /// The ledger took an act, or a reaction of the plane, which is kept: `act.landed`.
    ActLanded(ActLanded),
    /// An entry of the ledger ended a task: `task.ended`, after the entry's `act.landed`.
    TaskEnded(TaskEnded),
    /// The log had no room for this many lines, told while its reader took none, and wrote
    /// them nowhere: `log.dropped`.
    Dropped(u64),
    /// The server stopped, its held calls dropped: `server.stopped`.
    Stopped(Why),
    /// A front read its agent's card and attends its seat: `front.ready`.
    FrontReady(FrontReady),
    /// A front could not carry a task, or a call of its loop failed, and it goes on:
    /// `front.failed`, its `space` the seat's.
    FrontFailed(Failed),
    /// munus took an act of a front's that one of its limits had held back, the act going through
    /// at last: `front.through`.
    FrontThrough(FrontThrough),
    /// A front stopped, after a signal: `front.stopped`.
    FrontStopped(Why),
}

/// What `charter.unread` tells a person: what was not said, and how to read it later.
pub const UNREAD: &str = "the lines of `charter.limits` the store holds and these settings leave out could not be read as the server started, so none is named; the server serves as it is, and a later start names each, as `charter.extra`";

impl Event {
    /// Every event's name, in the order of the sum: the one list of what a reader of the log meets.
    pub const NAMES: [&'static str; 20] = [
        "server.ready",
        "charter.applied",
        "charter.extra",
        "charter.unread",
        "courier.failed",
        "courier.held",
        "follower.failed",
        "teller.failed",
        "bell.refused",
        "wake.refused",
        "call.failed",
        "caller.unseated",
        "act.landed",
        "task.ended",
        "log.dropped",
        "server.stopped",
        "front.ready",
        "front.failed",
        "front.through",
        "front.stopped",
    ];

    /// Returns the event's name, fixed, lower case and dotted.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Ready(_) => "server.ready",
            Self::CharterApplied(_) | Self::LimitApplied(_) => "charter.applied",
            Self::CharterExtra(_) | Self::LimitExtra(_) => "charter.extra",
            Self::LimitsUnread(_) => "charter.unread",
            Self::CourierFailed(_) => "courier.failed",
            Self::CourierHeld(_) => "courier.held",
            Self::FollowerFailed(_) => "follower.failed",
            Self::TellerFailed(_) => "teller.failed",
            Self::BellRefused(_) => "bell.refused",
            Self::WakeRefused(_) => "wake.refused",
            Self::CallFailed(_) => "call.failed",
            Self::CallerUnseated(_) => "caller.unseated",
            Self::ActLanded(_) => "act.landed",
            Self::TaskEnded(_) => "task.ended",
            Self::Dropped(_) => "log.dropped",
            Self::Stopped(_) => "server.stopped",
            Self::FrontReady(_) => "front.ready",
            Self::FrontFailed(_) => "front.failed",
            Self::FrontThrough(_) => "front.through",
            Self::FrontStopped(_) => "front.stopped",
        }
    }

    /// Returns the event as a value: its name under `event`, then its fields, in their order.
    #[must_use]
    pub fn value(&self) -> Map<String, Value> {
        let mut value = Map::new();
        value.insert("event".to_owned(), json!(self.name()));
        match self {
            Self::Ready(ready) => ready.fields(&mut value),
            Self::CharterApplied(applied) => {
                value.insert("role".to_owned(), json!(applied.role));
                value.insert("change".to_owned(), json!(applied.change.name()));
                value.insert("id".to_owned(), json!(applied.id));
            }
            Self::CharterExtra(role) => {
                value.insert("role".to_owned(), json!(role));
            }
            Self::LimitApplied(applied) => {
                value.insert("limit".to_owned(), json!(applied.limit.line));
                value.insert("value".to_owned(), json!(applied.limit.value));
                value.insert("change".to_owned(), json!(applied.change.name()));
                value.insert("id".to_owned(), json!(applied.id));
            }
            Self::LimitExtra(limit) => {
                value.insert("limit".to_owned(), json!(limit.line));
                value.insert("value".to_owned(), json!(limit.value));
            }
            Self::LimitsUnread(cause) => {
                value.insert("cause".to_owned(), json!(cause));
                value.insert("note".to_owned(), json!(UNREAD));
            }
            Self::CourierFailed(failed)
            | Self::CourierHeld(failed)
            | Self::FollowerFailed(failed)
            | Self::TellerFailed(failed)
            | Self::BellRefused(failed)
            | Self::WakeRefused(failed)
            | Self::CallFailed(failed)
            | Self::CallerUnseated(failed) => failed.fields("space", &mut value),
            Self::ActLanded(landed) => landed.fields(&mut value),
            Self::TaskEnded(ended) => ended.fields(&mut value),
            Self::Dropped(lines) => {
                value.insert("lines".to_owned(), json!(lines.to_string()));
            }
            Self::Stopped(why) | Self::FrontStopped(why) => {
                value.insert("why".to_owned(), json!(why.name()));
            }
            Self::FrontReady(ready) => ready.fields(&mut value),
            Self::FrontFailed(failed) => failed.fields("seat", &mut value),
            Self::FrontThrough(through) => through.fields(&mut value),
        }
        value
    }

    /// Returns the event's line, without its end: its value in the wire's written form, as the
    /// wire writes an output's result.
    ///
    /// # Errors
    ///
    /// [`Error::Json`] when the wire does not write the value, a fault of the program.
    pub fn line(&self) -> Result<String, Error> {
        let value = Value::Object(self.value());
        let carrier = Output::new(
            Text::new(PATH)?,
            Outcome::Result {
                args: Map::new(),
                result: value,
            },
            Vec::new(),
        )?;
        let line = carrier.line()?;
        let before = format!(r#"{{"ok":true,"command":"{PATH}","args":{{}},"result":"#);
        line.strip_prefix(&before)
            .and_then(|rest| rest.strip_suffix(r#","next_actions":[]}"#))
            .map(str::to_owned)
            .ok_or(Error::Json)
    }
}

/// What `server.ready` says: the mode and its warning, the address a client
/// calls, the one A2A's clients call where it serves A2A, the space and its owner, where what is served is kept, the clock,
/// who a caller is taken to be, and the token.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Event, Ready, Serve, Token};
///
/// let token = Token::read("dev_0123456789abcdef0123456789abcdef").ok_or("a token")?;
/// let serve = Serve::read(&serde_json::Map::new(), |_| Ok(token.clone()))?;
/// let ready = Event::Ready(Ready::new(&serve, 7117, Some(7118)));
/// assert_eq!(ready.value()["api"], "http://127.0.0.1:7117");
/// assert_eq!(ready.value()["a2a"], "http://127.0.0.1:7118");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ready {
    /// The start, at the ports it listens on.
    start: Box<Serve>,
}

impl Ready {
    /// Returns what `server.ready` says of `serve`, listening at `port`, and serving A2A at `a2a`
    /// where it does: the start's own, or the one the system chose for `0`.
    #[must_use]
    pub fn new(serve: &Serve, port: u16, a2a: Option<u16>) -> Self {
        Self {
            start: Box::new(serve.at(port, a2a)),
        }
    }

    /// Writes the event's fields into `value`, in their order: its warning in development, and in
    /// production where A2A's clients call over plain HTTP; the address they call where it serves
    /// A2A; and its token or its issuers as its identity has.
    fn fields(&self, value: &mut Map<String, Value>) {
        let start = &self.start;
        value.insert("mode".to_owned(), json!(start.mode().word()));
        let warning = match (start.mode(), start.a2a()) {
            (Mode::Development, _) => Some(WARNING),
            (Mode::Production, Some(a2a)) if a2a.plain() => Some(PLAIN),
            (Mode::Production, Some(_) | None) => None,
        };
        if let Some(warning) = warning {
            value.insert("warning".to_owned(), json!(warning));
        }
        value.insert("api".to_owned(), json!(api(start.address())));
        if let Some(a2a) = start.a2a() {
            value.insert("a2a".to_owned(), json!(a2a.base(a2a.port)));
        }
        value.insert("space".to_owned(), json!(start.space()));
        value.insert("owner".to_owned(), json!(start.owner()));
        stored(value, start.storage());
        value.insert("clock".to_owned(), json!(start.clock().name()));
        let identity = match start.identity() {
            Identity::Development(_) => IDENTITY,
            Identity::Issuers(_) => ISSUED,
        };
        value.insert("identity".to_owned(), json!(identity));
        start.identity().written(value);
        if !start.charter().is_empty() {
            value.insert("charter".to_owned(), json!(start.charter().digest()));
        }
    }
}

/// Why a server stopped.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Why::Interrupted.name(), "interrupted");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It was interrupted, as by `SIGINT`.
    Interrupted,
    /// It was asked to end, as by `SIGTERM`.
    Terminated,
}

impl Why {
    /// Returns the reason's name, as `server.stopped` says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Interrupted => "interrupted",
            Self::Terminated => "terminated",
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::{
        Applied, Change, Event, Failed, Failure, FrontThrough, Limit, LimitApplied, Ready, Why,
        front::tests::fronted,
        landed::tests::{ended, landed},
    };
    use crate::serve::{Serve, Token};

    /// Returns a failure of `kind` in `space`, with the note `note`, said for the first time.
    fn failed(space: &str, kind: Failure, note: &str) -> Failed {
        Failed {
            space: space.to_owned(),
            kind,
            note: note.to_owned(),
            repeated: 0,
        }
    }

    /// Each event's name is its own and in the one list, in the order of the sum.
    ///
    /// Scenario: one event of each member of the sum, in its order: `server.ready` for the
    /// start of a line with no option and a token that the test gives, a role of the charter
    /// declared, a role the charter leaves out, a line of the charter set and one it leaves out,
    /// which share the two names of a role's, lines of the charter the store's could not be read
    /// for, a courier's failure, what
    /// a courier's pass held, a follower's failure, a teller's, a bell refused before it left, a wake's call
    /// refused before it left, a call's failure, a caller with no address to act as, an act landed,
    /// a task ended, lines the log dropped, a stop, a front ready, a front's failure, a front's act
    /// let through and a front's stop.
    ///
    /// Expected behavior:
    /// - their names, each at its first place, are `Event::NAMES`, in order;
    /// - `Event::NAMES` is, asserted whole, `server.ready`, `charter.applied`, `charter.extra`,
    ///   `charter.unread`, `courier.failed`, `courier.held`, `follower.failed`, `teller.failed`,
    ///   `bell.refused`, `wake.refused`, `call.failed`, `caller.unseated`, `act.landed`,
    ///   `task.ended`, `log.dropped`, `server.stopped`, `front.ready`, `front.failed`,
    ///   `front.through` and `front.stopped`, none twice.
    #[test]
    fn each_event_s_name_is_its_own_and_in_the_one_list() {
        let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
        let serve = Serve::read(&Map::new(), |_| Ok(token)).unwrap();
        let each = [
            Event::Ready(Ready::new(&serve, 7117, Some(7118))),
            Event::CharterApplied(Applied {
                role: "agent".to_owned(),
                change: Change::Declared,
                id: format!("charter:{}:agent:1", "0".repeat(64)),
            }),
            Event::CharterExtra("runner".to_owned()),
            Event::LimitApplied(LimitApplied {
                limit: Limit {
                    line: "rate".to_owned(),
                    value: "120/1h".to_owned(),
                },
                change: Change::Declared,
                id: format!("charter:{}:limit:rate:1", "0".repeat(64)),
            }),
            Event::LimitExtra(Limit {
                line: "hops".to_owned(),
                value: "6".to_owned(),
            }),
            Event::LimitsUnread("the store failed: unavailable".to_owned()),
            Event::CourierFailed(failed("dev", Failure::Store, "unavailable")),
            Event::CourierHeld(failed("dev", Failure::NotBuilt, "a step not built")),
            Event::FollowerFailed(failed("dev", Failure::Fault, "a fault")),
            Event::TellerFailed(failed("dev", Failure::Store, "unavailable")),
            Event::BellRefused(failed("dev", Failure::Refused, "the door of `r1`: refused")),
            Event::WakeRefused(failed("dev", Failure::Refused, "the door of `r1`: refused")),
            Event::CallFailed(failed("dev", Failure::Unsure, "unavailable")),
            Event::CallerUnseated(failed("dev", Failure::Refused, "`app:agent:7` has no seat")),
            Event::ActLanded(landed()),
            Event::TaskEnded(ended()),
            Event::Dropped(3),
            Event::Stopped(Why::Interrupted),
            Event::FrontReady(fronted()),
            Event::FrontFailed(failed(
                "agent/translator",
                Failure::Refused,
                "task-1: failed",
            )),
            Event::FrontThrough(FrontThrough {
                seat: "agent/translator".to_owned(),
                note: "task-1: munus took its question, which a limit had held back".to_owned(),
            }),
            Event::FrontStopped(Why::Terminated),
        ];
        let mut names: Vec<&str> = Vec::new();
        for name in each.iter().map(Event::name) {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        assert_eq!(names, Event::NAMES);
        assert_eq!(
            Event::NAMES,
            [
                "server.ready",
                "charter.applied",
                "charter.extra",
                "charter.unread",
                "courier.failed",
                "courier.held",
                "follower.failed",
                "teller.failed",
                "bell.refused",
                "wake.refused",
                "call.failed",
                "caller.unseated",
                "act.landed",
                "task.ended",
                "log.dropped",
                "server.stopped",
                "front.ready",
                "front.failed",
                "front.through",
                "front.stopped"
            ]
        );
    }

    /// An event's line is its value in the wire's written form: its name first, then its
    /// fields, every character the wire escapes escaped.
    ///
    /// Scenario: a courier's failure for a space whose name holds a line separator and a
    /// control of C1, with a note that holds a quote, and a stop after an interrupt.
    ///
    /// Expected behavior:
    /// - the failure's line is asserted whole, its controls written `\u2028` and `\u009b`, its
    ///   note last;
    /// - the stop's line is asserted whole;
    /// - each line reads back as the event's value.
    #[test]
    fn an_event_s_line_is_its_value_in_the_wire_s_written_form() {
        let courier = Event::CourierFailed(failed(
            "a\u{2028}b\u{9b}",
            Failure::NotBuilt,
            "a \"step\" not built",
        ));
        let stopped = Event::Stopped(Why::Interrupted);
        assert_eq!(
            courier.line().unwrap(),
            r#"{"event":"courier.failed","space":"a\u2028b\u009b","kind":"not_built","note":"a \"step\" not built"}"#
        );
        assert_eq!(
            stopped.line().unwrap(),
            r#"{"event":"server.stopped","why":"interrupted"}"#
        );
        for event in [courier, stopped] {
            let read: serde_json::Value = serde_json::from_str(&event.line().unwrap()).unwrap();
            assert_eq!(read, json!(event.value()));
        }
    }

    /// A count is written as a string, as the wire writes every whole number of 64 bits: a
    /// failure's `repeated` last, and only where it came again; and the lines the log dropped.
    ///
    /// Scenario: a follower's failure in `dev` said for the first time, the same failure said
    /// with the count of 18446744073709551615 times it came again, and the log's word that it
    /// dropped 7 lines.
    ///
    /// Expected behavior:
    /// - the first line carries no `repeated`, asserted whole;
    /// - the count's line carries `repeated` after `note`, as a string, asserted whole;
    /// - the dropped lines' line is `log.dropped` with `lines` as a string, asserted whole.
    #[test]
    fn a_count_is_written_as_a_string_and_a_first_line_carries_none() {
        let first = failed("dev", Failure::Store, "unavailable");
        let again = Failed {
            repeated: u64::MAX,
            ..first.clone()
        };

        let lines = [
            Event::FollowerFailed(first).line().unwrap(),
            Event::FollowerFailed(again).line().unwrap(),
            Event::Dropped(7).line().unwrap(),
        ];

        assert_eq!(
            lines,
            [
                r#"{"event":"follower.failed","space":"dev","kind":"store","note":"unavailable"}"#,
                r#"{"event":"follower.failed","space":"dev","kind":"store","note":"unavailable","repeated":"18446744073709551615"}"#,
                r#"{"event":"log.dropped","lines":"7"}"#,
            ]
        );
    }
}
