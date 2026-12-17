// SPDX-License-Identifier: Apache-2.0
//! The tasks in hand under a hold through the machine (§3.3, rule 5; §4.4): a lapse returns them
//! in the order of their ids, as they are answered; and a hold of more seats than one leaves the
//! question of them unanswered, so that an act that does not need it is decided as the kernel
//! decides it. Each journey's test names the invariants it holds, in the kit's words.

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated, Taking};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Fact, Name};
use kernel::shape::machine::Referred;
use kernel::shape::seats::{Eligible, Match, Seat};
use kernel::shape::task::Task;
use munus_machine::{Admission, Pass};

use crate::heartbeat::{beat, kept, registered};
use crate::showing::landed;
use crate::space::{World, agent, declare, lines, register, send, space, take};

/// The tasks a lapse returns to their seat come in the order of their ids, whatever order they were
/// taken in.
///
/// Holds `nothing-lost`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, and `ana`
/// sends `first` and then `second` to `agent/bo`, opening `task-1` and `task-2`; at 10 `bo` takes
/// `task-2` and then `task-1`, and `ana` heartbeats at 60; the courier passes at 120, when `bo`'s
/// registration has lapsed, 90 after his last work (§3.3, rule 5; §8.2, step 1).
///
/// Expected behavior:
/// - the pass lands, and the tasks among what it moves are `task-1` and then `task-2`;
/// - each is with the plane again, waiting at `agent/bo`;
/// - the pass reads no seat's whole party: the tasks in hand are read by the start of a task's id.
#[test]
fn the_tasks_a_lapse_returns_come_in_the_order_of_their_ids() {
    let (mut world, registrations) = registered("two in hand", &["bo", "ana"]);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "first")));
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "second")));
    world.at(10);
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    world.at(60);
    kept(beat(&world, "ana", &registrations[1]));

    world.at(120);
    let before = world.machine.store().whole_parties_read();
    let came = world.react();
    let whole = world.machine.store().whole_parties_read() - before;

    let Ok(Pass::Landed { reacted, .. }) = came else {
        panic!("the pass did not land: {came:?}");
    };
    let returned: Vec<(String, bool)> = (reacted.facts.iter())
        .filter_map(|fact| match fact {
            Fact::Task(task) => Some((
                kernel::saying::task::id(task).0.clone(),
                matches!(task, Task::Waiting(_)),
            )),
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_) => None,
        })
        .collect();
    assert_eq!(
        returned,
        [("task-1".to_owned(), true), ("task-2".to_owned(), true)]
    );
    assert_eq!(whole, 0);
}

/// The seat `edit/<point>` of the space.
fn edit(point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name("edit".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The owner's declaration of `edit`, whose seats are paths each hold covers by a prefix, any
/// principal eligible.
fn claim() -> Stated {
    Stated::Rule(Rule::Role {
        name: Name("edit".to_owned()),
        declaration: Declaration {
            keys: None,
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: Some(Match::Prefix),
            keepalive: None,
        },
    })
}

/// A release of another's hold of a prefix is refused as the kernel decides, though the machine
/// reads no tasks in hand under such a hold: the question is left unanswered, and the refusal does
/// not need it.
///
/// Holds `addresses-stay-with-their-holder`.
///
/// Scenario: `bo` and `ana` register; the owner declares `edit` by prefix, and `bo` takes the prefix
/// `a` of it as `agent/bo`; then `ana`, as `agent/ana`, releases `bo`'s hold (§3.3, rule 4; §8.1).
///
/// Expected behavior:
/// - the release is refused `not_holder`, counted once, and nothing fell due on its way;
/// - the ledger reads as it did before it.
#[test]
fn a_release_of_another_s_hold_of_a_prefix_is_refused_as_the_kernel_decides() {
    let mut world = World::new("another's prefix", lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
        ("owner", claim()),
    ] {
        landed(world.act(who, None, stated));
    }
    let taking = Stated::Take(Taking::Seat(Take {
        seat: edit("a"),
        incarnation: None,
    }));
    let hold = match landed(world.act("bo", Some(agent("bo")), taking))
        .receipt
        .map(|receipt| receipt.refers)
    {
        Some(Referred::One(hold)) => hold,
        other => panic!("the take made no hold: {other:?}"),
    };
    let before = world.ledger();

    let release = Stated::Release(Releasing::Hold(Release { hold }));
    let came = world.act("ana", Some(agent("ana")), release);

    let code = match came {
        Ok(Admission::Refused {
            verdict,
            at: None,
            counted: 1,
        }) => verdict.act.err().map(|refused| refused.code.0),
        other => panic!("the release was not refused alone: {other:?}"),
    };
    assert_eq!(code, Some("not_holder".to_owned()));
    assert_eq!(world.ledger(), before);
}
