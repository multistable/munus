// SPDX-License-Identifier: Apache-2.0
//! An agent's sessions through the wire: what its turns show and what their `attend` ends, where a
//! session dies and another takes over, where a task is pulled after another was reported, where an
//! answer is lost for good, where a turn runs out, and where the ledger moves while a pull reads;
//! and a task that three sessions in a row died showing, in `lived/aside.rs`; and what is said on a task after it was sent, a
//! question and its reply among it, in `lived/asked.rs`.

mod aside;
mod asked;

use std::collections::BTreeMap;

use store_suite::Point as Lost;

use super::moved::{acting, field, lands, position};
use super::signals::{kept, pulling, reporting, showing, signalled, taken};
use super::{spoken, who};
use crate::moving::Point;
use crate::space::{World, answered};

/// A new session at bo's seat: the take that registers it again, with no incarnation, as a runtime
/// that knows nothing of the one before it makes it.
const SESSION: &str =
    r#"{"id":"s2","act":"take","as":{"seat":"agent/bo"},"declared":["agent/bo"]}"#;

/// Bo's `attend` of the turn `turn`, as the wire writes it.
pub fn attending(id: &str, turn: &str) -> String {
    format!(r#"{{"id":"{id}","act":"attend","as":{{"seat":"agent/bo"}},"declared":["{turn}"]}}"#)
}

/// A pull's answer in the turn `turn`, showing `tasks`, each with what it says.
fn showing_in(turn: &str, tasks: &[&str]) -> String {
    showing(tasks).replace(r#""turn":"u""#, &format!(r#""turn":"{turn}""#))
}

/// How `task-1` and `task-2` each ended, as ana reads them: their detail, none while open.
fn ended(world: &World) -> [Option<String>; 2] {
    ["task-1", "task-2"].map(|task| field(world, task, "detail"))
}

/// Both tasks ended by attention.
fn by_attention() -> [Option<String>; 2] {
    ["attention", "attention"].map(|detail| Some(detail.to_owned()))
}

/// A session that takes over from one that died is shown each task it holds, though the dead one
/// reported one of them, whose report still counts, and its own cursor and `attend` go through.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: through the wire, a session of bo's, which took `task-1` and `task-2`, pulls both into
/// the turn `first`, reports a cursor of `task-2`, and dies with no `attend`. A new session
/// registers at the seat with no incarnation, pulls both into `second`, reports a cursor of
/// `task-1`, and attends `second`.
///
/// Expected behavior:
/// - both tasks are still held at the seat when the new session starts;
/// - its pull shows both, each with what it says;
/// - its cursor is answered its task, with no news shown at the seat;
/// - its attend ends both by attention: each is still in the custody it was reported under.
#[test]
fn a_session_that_takes_over_is_shown_what_the_dead_one_reported() {
    let world = taken("lived-takeover");
    let first = kept(signalled(
        &world,
        "bo",
        &pulling("first", &["task-1", "task-2"]),
    ));
    kept(signalled(&world, "bo", &reporting("agent/bo", "task-2")));

    lands(&world, "bo", SESSION);
    let held = ["task-1", "task-2"].map(|task| position(&world, task));
    let second = kept(signalled(
        &world,
        "bo",
        &pulling("second", &["task-1", "task-2"]),
    ));
    let cursor = kept(signalled(&world, "bo", &reporting("agent/bo", "task-1")));
    lands(&world, "bo", &attending("s3", "second"));

    assert_eq!(first, showing_in("first", &["task-1", "task-2"]));
    assert_eq!(held, ["taken", "taken"]);
    assert_eq!(second, showing_in("second", &["task-1", "task-2"]));
    assert_eq!(cursor, r#"{"cursor":{"kept":"0","task":"task-1"}}"#);
    assert_eq!(ended(&world), by_attention());
}

/// A task pulled after a later one of the head was reported is shown, and then ended.
///
/// Holds `shown-before-done`.
///
/// Scenario: ana sent `task-1`, then `task-2`. Bo pulls `task-2` into `u`, the later on his head,
/// and reports a cursor of it; then pulls `task-1` into `u`, reports that one too, and attends `u`.
///
/// Expected behavior:
/// - the first pull shows `task-2`, and the second both, `task-1` first, as the head served them;
/// - the attend ends both by attention.
#[test]
fn a_task_pulled_after_a_later_one_was_reported_is_shown_before_it_is_ended() {
    let world = taken("lived-out-of-order");

    let later = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));
    kept(signalled(&world, "bo", &reporting("agent/bo", "task-2")));
    let earlier = kept(signalled(&world, "bo", &pulling("u", &["task-1"])));
    kept(signalled(&world, "bo", &reporting("agent/bo", "task-1")));
    lands(&world, "bo", &attending("m1", "u"));

    assert_eq!(later, showing(&["task-2"]));
    assert_eq!(earlier, showing(&["task-1", "task-2"]));
    assert_eq!(ended(&world), by_attention());
}

/// A task whose pull's answer was lost for good is shown by the next pull of the turn, though that
/// one names another task.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: for each way an answer is lost, on its way to the client and on its way from the store
/// (the suite's `BeforeTheAnswer`): bo pulls `task-1` into `u`, the answer never reaching him, and
/// never makes that pull again; he pulls `task-2` into `u`, reports a cursor of each task it shows,
/// and attends `u`.
///
/// Expected behavior:
/// - the pull of `task-2` shows both tasks, each with what it says;
/// - the attend ends both by attention.
#[test]
fn a_task_whose_answer_was_lost_for_good_is_shown_by_the_next_pull_of_another() {
    for (place, lost) in [
        ("lived-lost-to-the-client", None),
        ("lived-lost-by-the-store", Some(Lost::BeforeTheAnswer)),
    ] {
        let world = taken(place);
        if let Some(point) = lost {
            world.machine.store().inner().arm(point);
        }

        let never_received = signalled(&world, "bo", &pulling("u", &["task-1"]));
        let next = kept(signalled(&world, "bo", &pulling("u", &["task-2"])));
        for shown in ["task-1", "task-2"] {
            kept(signalled(&world, "bo", &reporting("agent/bo", shown)));
        }
        lands(&world, "bo", &attending("m1", "u"));

        assert_eq!(never_received.is_err(), lost.is_some(), "{place}");
        assert_eq!(next, showing(&["task-1", "task-2"]), "{place}");
        assert_eq!(ended(&world), by_attention(), "{place}");
    }
}

/// A pull given up that lands after a later one was answered leaves the attend nothing unseen, where
/// the later one named every task its runtime held.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: bo pulls `task-1` into `u`, the pull not arriving, and gives it up. As the wire says a
/// runtime does, he pulls every task he holds, `task-1` and `task-2`, into `u` and is answered. Then
/// the pull given up lands, and its answer reaches nobody; bo reports a cursor of each task he was
/// shown, and attends `u`.
///
/// Expected behavior:
/// - the pull answered shows both tasks, each with what it says;
/// - the pull that lands late is kept, and one turn has fetched `task-1`, once;
/// - the attend ends both by attention, each shown to bo before.
#[test]
fn a_pull_given_up_that_lands_late_leaves_the_attend_nothing_unseen() {
    let world = taken("lived-given-up");
    let given_up = pulling("u", &["task-1"]);

    let answered = kept(signalled(
        &world,
        "bo",
        &pulling("u", &["task-1", "task-2"]),
    ));
    let late = signalled(&world, "bo", &given_up);
    for shown in ["task-1", "task-2"] {
        kept(signalled(&world, "bo", &reporting("agent/bo", shown)));
    }
    let turns = world.shown("task-1").len();
    lands(&world, "bo", &attending("m1", "u"));

    assert_eq!(answered, showing(&["task-1", "task-2"]));
    assert!(late.is_ok(), "{late:?}");
    assert_eq!(turns, 1);
    assert_eq!(ended(&world), by_attention());
}

/// A turn that ran out unattended ends nothing, and the next turn shows its tasks again.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: bo pulls both tasks into `first` and reports a cursor of each; the turn's hour passes
/// with no `attend`, and the courier passes. Bo attends `first`, pulls both into `second`, and
/// attends `second`.
///
/// Expected behavior:
/// - the attend of `first` is refused `turn_ended`, and both tasks are still held;
/// - the pull into `second` shows both, each with what it says;
/// - the attend of `second` ends both by attention.
#[test]
fn a_turn_that_ran_out_ends_nothing_and_the_next_shows_its_tasks_again() {
    let world = taken("lived-ran-out");
    kept(signalled(
        &world,
        "bo",
        &pulling("first", &["task-1", "task-2"]),
    ));
    for shown in ["task-1", "task-2"] {
        kept(signalled(&world, "bo", &reporting("agent/bo", shown)));
    }
    world.at(3_600);
    world.react().unwrap();

    let too_late = spoken(&world, "bo", &attending("m1", "first"));
    let open = ended(&world);
    let next = kept(signalled(
        &world,
        "bo",
        &pulling("second", &["task-1", "task-2"]),
    ));
    lands(&world, "bo", &attending("m2", "second"));

    let Ok(munus_machine::Acted::Refused { refusal, .. }) = too_late else {
        panic!("the attend of a turn that ran out came to {too_late:?}");
    };
    assert_eq!(refusal, wire::Refusal::turn_ended());
    assert_eq!(open, [None, None]);
    assert_eq!(next, showing_in("second", &["task-1", "task-2"]));
    assert_eq!(ended(&world), by_attention());
}

/// A pull shows nothing that moved while it read: it is decided again once its messages are read.
///
/// Scenario: bo pulled `task-1` into `u`, and pulls `task-2` into `u`; before one of that pull's
/// reads, another machine on the same store lands ana's `cancel` of `task-1`. What varies is the
/// read, every other one of those the pull makes of the store where nothing moves, in its decisions
/// and for the messages between them.
///
/// Expected behavior:
/// - whichever read it lands before, `task-1` reads closed and the pull shows `task-2` alone;
/// - where nothing moves, the pull shows both.
#[test]
fn a_task_canceled_while_a_pull_reads_is_not_shown_whichever_read_it_lands_before() {
    let pull = pulling("u", &["task-2"]);
    let quiet = taken("lived-quiet");
    kept(signalled(&quiet, "bo", &pulling("u", &["task-1"])));
    let before = quiet.machine.store().reads();
    let undisturbed = kept(signalled(&quiet, "bo", &pull));
    let reads = quiet.machine.store().reads() - before;

    assert_eq!(undisturbed, showing(&["task-1", "task-2"]));
    for read in (0..reads).step_by(2) {
        let world = taken(&format!("lived-canceled-before-{read}"));
        kept(signalled(&world, "bo", &pulling("u", &["task-1"])));
        let another = world.another();
        world.machine.store().arm(Point::Read(read), move || {
            let cancel =
                serde_json::from_str(&acting("ana", "m1", "cancel", "task-1", "")).unwrap();
            let canceled = answered(another.act(&who("ana"), &BTreeMap::new(), &cancel));
            assert!(
                matches!(canceled, Ok(munus_machine::Acted::Receipt(_))),
                "{canceled:?}"
            );
        });

        let shown = kept(signalled(&world, "bo", &pull));

        assert_eq!(
            position(&world, "task-1"),
            "closed",
            "read {read} of {reads}"
        );
        assert_eq!(shown, showing(&["task-2"]), "read {read} of {reads}");
    }
}
