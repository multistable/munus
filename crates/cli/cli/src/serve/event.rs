// SPDX-License-Identifier: Apache-2.0
//! The events of a development server's log: each a fixed name, under the
//! key `event`, its level, under `level` (`event/level.rs`), and fields of
//! ids, counts and states, never a message's content. A failure's note is the program's own words of what failed, which
//! no answer carries, so that the log is where a fault is read. A failure that
//! comes again is said once, then by how many times it came again
//! (`repeated`), and lines the log had no room for by their count
//! (`log.dropped`). What the ledger takes is said a line an entry
//! (`act.landed`), and one for each task an entry ends (`task.ended`); an
//! act its plane refused, a line each (`act.refused`); a
//! bell that got no reply, a line each, never folded (`bell.unanswered`). Each
//! count is a whole number of 64 bits, so it is written as a string, as the
//! wire writes one.
//!
//! [`Event::NAMES`] is the one list of the names a reader of the log can
//! meet. A line of the log is the wire's written form of the event's value,
//! the form of every line the program writes, and its rendering is made from
//! that value alone, by the one renderer.

mod bell;
mod charter;
mod failed;
mod front;
mod landed;
mod level;
mod line;
mod ready;
mod refused;
mod restored;
mod why;

pub use bell::{BellUnanswered, NoReply};
pub use charter::{Applied, Change, Limit, LimitApplied};
pub use failed::{Failed, Failure};
pub use front::{FrontReady, FrontThrough};
pub use landed::{ActLanded, TaskEnded};
pub use level::Level;
pub use ready::Ready;
pub use refused::ActRefused;
pub use restored::Recorded;
pub use why::Why;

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
    /// A restore of the space's store that the start recorded before it listened, with the
    /// charter's lines after it: `restore.recorded`. A later start of the same store records none.
    RestoreRecorded(Recorded),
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
    /// An issuer the start trusts that is named with no `org`, by its prefix: its tokens are taken
    /// as a workload's, unheld to [`Issuer::UNCHECKED`](super::settings::Issuer::UNCHECKED), which
    /// the event names: `issuer.unchecked`, once at the start.
    IssuerUnchecked(String),
    /// The courier's loop, or its pass of a space, failed, and the loop goes on or starts again:
    /// `courier.failed`.
    CourierFailed(Failed),
    /// The courier's pass of a space held what it met at a reaction not built, which stays due,
    /// and went on without it: `courier.held`.
    CourierHeld(Failed),
    /// A space's follower failed, and starts again: `follower.failed`.
    FollowerFailed(Failed),
    /// What tells a space's log what lands failed, and goes on where it was: `teller.failed`.
    TellerFailed(Failed),
    /// A bell the server never sent, refused before it left: the door's address refused by the
    /// policy, or the workload token's file unreadable: `bell.refused`.
    BellRefused(Failed),
    /// A bell that got no reply: an answer that is none, none in time, or a bell not rung before
    /// its time passed; its hand runs out, and its key is tried again: `bell.unanswered`.
    BellUnanswered(BellUnanswered),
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
    /// The plane refused an act, its caller answered: `act.refused`. It is no entry of the
    /// ledger.
    ActRefused(ActRefused),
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
    pub const NAMES: [&'static str; 24] = [
        "server.ready",
        "restore.recorded",
        "charter.applied",
        "charter.extra",
        "charter.unread",
        "issuer.unchecked",
        "courier.failed",
        "courier.held",
        "follower.failed",
        "teller.failed",
        "bell.refused",
        "bell.unanswered",
        "wake.refused",
        "call.failed",
        "caller.unseated",
        "act.landed",
        "act.refused",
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
            Self::RestoreRecorded(_) => "restore.recorded",
            Self::CharterApplied(_) | Self::LimitApplied(_) => "charter.applied",
            Self::CharterExtra(_) | Self::LimitExtra(_) => "charter.extra",
            Self::LimitsUnread(_) => "charter.unread",
            Self::IssuerUnchecked(_) => "issuer.unchecked",
            Self::CourierFailed(_) => "courier.failed",
            Self::CourierHeld(_) => "courier.held",
            Self::FollowerFailed(_) => "follower.failed",
            Self::TellerFailed(_) => "teller.failed",
            Self::BellRefused(_) => "bell.refused",
            Self::BellUnanswered(_) => "bell.unanswered",
            Self::WakeRefused(_) => "wake.refused",
            Self::CallFailed(_) => "call.failed",
            Self::CallerUnseated(_) => "caller.unseated",
            Self::ActLanded(_) => "act.landed",
            Self::ActRefused(_) => "act.refused",
            Self::TaskEnded(_) => "task.ended",
            Self::Dropped(_) => "log.dropped",
            Self::Stopped(_) => "server.stopped",
            Self::FrontReady(_) => "front.ready",
            Self::FrontFailed(_) => "front.failed",
            Self::FrontThrough(_) => "front.through",
            Self::FrontStopped(_) => "front.stopped",
        }
    }
}

#[cfg(test)]
mod tests {
    mod registry;

    use serde_json::{Map, json};

    use super::{
        Applied, Change, Event, Failed, Failure, FrontThrough, Limit, LimitApplied, Ready,
        Recorded, Why,
        bell::tests::unanswered,
        front::tests::fronted,
        landed::tests::{ended, landed},
        refused::tests::refused,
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

    /// How many members the sum has: the places [`place`] gives run from 0 to one below it.
    const MEMBERS: usize = 26;

    /// Returns the place of `event`'s member in the order of the sum, by a match with no wildcard:
    /// a member added to the sum does not compile until it has a place here, the next one, which
    /// [`MEMBERS`] then counts and [`each`] must hold.
    const fn place(event: &Event) -> usize {
        match event {
            Event::Ready(_) => 0,
            Event::RestoreRecorded(_) => 1,
            Event::CharterApplied(_) => 2,
            Event::CharterExtra(_) => 3,
            Event::LimitApplied(_) => 4,
            Event::LimitExtra(_) => 5,
            Event::LimitsUnread(_) => 6,
            Event::IssuerUnchecked(_) => 7,
            Event::CourierFailed(_) => 8,
            Event::CourierHeld(_) => 9,
            Event::FollowerFailed(_) => 10,
            Event::TellerFailed(_) => 11,
            Event::BellRefused(_) => 12,
            Event::BellUnanswered(_) => 13,
            Event::WakeRefused(_) => 14,
            Event::CallFailed(_) => 15,
            Event::CallerUnseated(_) => 16,
            Event::ActLanded(_) => 17,
            Event::ActRefused(_) => 18,
            Event::TaskEnded(_) => 19,
            Event::Dropped(_) => 20,
            Event::Stopped(_) => 21,
            Event::FrontReady(_) => 22,
            Event::FrontFailed(_) => 23,
            Event::FrontThrough(_) => 24,
            Event::FrontStopped(_) => 25,
        }
    }

    /// Returns one event of each member of the sum, in its order, as the scenario of
    /// `each_event_s_name_is_its_own_and_in_the_one_list` says them.
    pub(super) fn each() -> [Event; MEMBERS] {
        let token = Token::read("dev_0123456789abcdef0123456789abcdef").unwrap();
        let serve = Serve::read(&Map::new(), |_| Ok(token)).unwrap();
        let translator = failed("agent/translator", Failure::Refused, "task-1: failed");
        [
            Event::Ready(Ready::new(&serve, 7117, Some(7118))),
            Event::RestoreRecorded(Recorded {
                space: "dev".to_owned(),
                generation: 2,
                revision: 5,
                ended: 1,
            }),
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
            Event::IssuerUnchecked("eks".to_owned()),
            Event::CourierFailed(failed("dev", Failure::Store, "unavailable")),
            Event::CourierHeld(failed("dev", Failure::NotBuilt, "a step not built")),
            Event::FollowerFailed(failed("dev", Failure::Fault, "a fault")),
            Event::TellerFailed(failed("dev", Failure::Store, "unavailable")),
            Event::BellRefused(failed("dev", Failure::Refused, "the door of `r1`: refused")),
            Event::BellUnanswered(unanswered()),
            Event::WakeRefused(failed("dev", Failure::Refused, "the door of `r1`: refused")),
            Event::CallFailed(failed("dev", Failure::Unsure, "unavailable")),
            Event::CallerUnseated(failed("dev", Failure::Refused, "`app:agent:7` has no seat")),
            Event::ActLanded(landed()),
            Event::ActRefused(refused()),
            Event::TaskEnded(ended()),
            Event::Dropped(3),
            Event::Stopped(Why::Interrupted),
            Event::FrontReady(fronted()),
            Event::FrontFailed(translator),
            Event::FrontThrough(FrontThrough {
                seat: "agent/translator".to_owned(),
                note: "task-1: munus took its question, which a limit had held back".to_owned(),
            }),
            Event::FrontStopped(Why::Terminated),
        ]
    }

    /// The one list of events holds each member of the sum once, in the order of the sum.
    ///
    /// Scenario: the place of each event of the one list, as the match over every member gives it.
    ///
    /// Expected behavior:
    /// - the places are, in order, every place from 0 to one below the count of members, none
    ///   twice: no member is missing, none is there twice, none out of order.
    #[test]
    fn the_one_list_holds_each_member_of_the_sum_once_in_its_order() {
        let places: Vec<usize> = each().iter().map(place).collect();

        assert_eq!(places, (0..MEMBERS).collect::<Vec<_>>());
    }

    /// Each event's name is its own and in the one list, in the order of the sum.
    ///
    /// Scenario: one event of each member of the sum, in its order: `server.ready` for the
    /// start of a line with no option and a token that the test gives, a restore the start
    /// recorded, a role of the charter
    /// declared, a role the charter leaves out, a line of the charter set and one it leaves out,
    /// which share the two names of a role's, lines of the charter the store's could not be read
    /// for, an issuer named with no `org`, a courier's failure, what
    /// a courier's pass held, a follower's failure, a teller's, a bell refused before it left, a bell with no reply, a wake's call
    /// refused before it left, a call's failure, a caller with no address to act as, an act landed,
    /// an act refused, a task ended, lines the log dropped, a stop, a front ready, a front's failure, a front's act
    /// let through and a front's stop.
    ///
    /// Expected behavior:
    /// - their names, each at its first place, are `Event::NAMES`, in order;
    /// - `Event::NAMES` is, asserted whole, `server.ready`, `restore.recorded`, `charter.applied`,
    ///   `charter.extra`, `charter.unread`, `issuer.unchecked`, `courier.failed`, `courier.held`, `follower.failed`, `teller.failed`,
    ///   `bell.refused`, `bell.unanswered`, `wake.refused`, `call.failed`, `caller.unseated`, `act.landed`,
    ///   `act.refused`, `task.ended`, `log.dropped`, `server.stopped`, `front.ready`, `front.failed`,
    ///   `front.through` and `front.stopped`, none twice.
    #[test]
    fn each_event_s_name_is_its_own_and_in_the_one_list() {
        let each = each();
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
                "restore.recorded",
                "charter.applied",
                "charter.extra",
                "charter.unread",
                "issuer.unchecked",
                "courier.failed",
                "courier.held",
                "follower.failed",
                "teller.failed",
                "bell.refused",
                "bell.unanswered",
                "wake.refused",
                "call.failed",
                "caller.unseated",
                "act.landed",
                "act.refused",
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
            r#"{"event":"courier.failed","level":"info","space":"a\u2028b\u009b","kind":"not_built","note":"a \"step\" not built"}"#
        );
        assert_eq!(
            stopped.line().unwrap(),
            r#"{"event":"server.stopped","level":"info","why":"interrupted"}"#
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
                r#"{"event":"follower.failed","level":"info","space":"dev","kind":"store","note":"unavailable"}"#,
                r#"{"event":"follower.failed","level":"info","space":"dev","kind":"store","note":"unavailable","repeated":"18446744073709551615"}"#,
                r#"{"event":"log.dropped","level":"info","lines":"7"}"#,
            ]
        );
    }
}
