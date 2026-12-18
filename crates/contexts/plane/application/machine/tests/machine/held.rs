// SPDX-License-Identifier: Apache-2.0
//! The tasks in hand under a hold through the machine (§3.3, rule 5; §4.4): a lapse returns them
//! in the order of their ids, as they are answered, the hold one of a seat or of a prefix, and
//! none but those held under it. Each journey's test names the invariants it holds, in the kit's
//! words.

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Releasing, Stated, Taking};
use kernel::project::{Seen, Thing};
use kernel::saying::send::Topic;
use kernel::saying::task::{self, Position};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Fact, Id, Name, Time};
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
    let returned: Vec<(String, bool)> = tasks(&reacted.facts)
        .map(|found| (task::id(found).0.clone(), matches!(found, Task::Waiting(_))))
        .collect();
    assert_eq!(
        returned,
        [("task-1".to_owned(), true), ("task-2".to_owned(), true)]
    );
    assert_eq!(whole, 0);
}

/// The tasks among `facts`, in their order.
fn tasks(facts: &[Fact]) -> impl Iterator<Item = &Task> {
    facts.iter().filter_map(task::of)
}

/// A take of `seat` in its taker's own name.
fn taken(seat: Seat) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat,
        incarnation: None,
    }))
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
/// principal eligible, each taken in its taker's own name where `keys` says its seats are keys, and
/// each hold ending `term` seconds after its take, where a term is given.
fn claim(keys: Option<bool>, term: Option<u64>) -> Stated {
    Stated::Rule(Rule::Role {
        name: Name("edit".to_owned()),
        declaration: Declaration {
            keys,
            eligible: Some(Eligible::Any),
            places: None,
            carries: Vec::new(),
            lease: None,
            term: term.map(Time),
            delay: None,
            matching: Some(Match::Prefix),
            keepalive: None,
        },
    })
}

/// The tasks a lapse of a hold of a prefix returns are those in hand under it, each to its own
/// seat, in the order of their ids, one its holder has taken on as well as one only taken: not one
/// that waits under it, nor one in hand under another hold, nor one that ended.
///
/// Holds `nothing-lost`.
///
/// Scenario: `edit` is matched by prefix with a term of 100; bo takes the prefix `a` of it at 0,
/// and cy the prefix `b` at 50; ana sends `one` to `edit/a/1`, `two` to `edit/a/2`, `three` to `edit/b/1`,
/// `four` to `edit/a/3` and `five` to `edit/a/1`, opening `task-1` to `task-5`; bo takes `task-5`,
/// `task-2` and `task-1`, and cy `task-3`; ana cancels `task-2`; bo, as `edit/a/1`, sends ana a
/// message about `task-1`, which takes it on; the courier passes at 100, when bo's hold has met its
/// term (§3.3, rule 5; §8.2, step 1).
///
/// Expected behavior:
/// - before the pass, `task-1` is being worked on;
/// - the pass holds nothing, and the tasks it moves are `task-1` at `edit/a/1`, then `task-5`
///   there, each with the plane again;
/// - `task-3` is still in cy's hand.
#[test]
fn the_tasks_a_lapse_of_a_prefix_returns_are_those_in_hand_under_it_each_to_its_seat() {
    let mut world = World::new("a prefix's lapse", lines());
    landed(world.act("owner", None, declare()));
    landed(world.act("owner", None, claim(Some(true), Some(100))));
    landed(world.act("ana", None, register("ana")));
    landed(world.act("bo", None, taken(edit("a"))));
    world.at(50);
    landed(world.act("cy", None, taken(edit("b"))));
    for (point, content) in [
        ("a/1", "one"),
        ("a/2", "two"),
        ("b/1", "three"),
        ("a/3", "four"),
        ("a/1", "five"),
    ] {
        landed(world.act("ana", Some(agent("ana")), send(edit(point), content)));
    }
    for (who, seat, task) in [
        ("bo", "a/1", "task-5"),
        ("bo", "a/2", "task-2"),
        ("bo", "a/1", "task-1"),
        ("cy", "b/1", "task-3"),
    ] {
        landed(world.act(who, Some(edit(seat)), take(task)));
    }
    let cancel = Stated::Cancel(Canceling::Task(Id("task-2".to_owned())));
    landed(world.act("ana", Some(agent("ana")), cancel));
    let Stated::Send(mut about) = send(agent("ana"), "on it") else {
        panic!("a send");
    };
    about.about = Some(Topic::Task(Id("task-1".to_owned())));
    landed(world.act("bo", Some(edit("a/1")), Stated::Send(about)));
    let first = world.read("bo", edit("a/1"), Thing::Task(Id("task-1".to_owned())));

    world.at(100);
    let came = world.react();

    let Ok(Pass::Landed { reacted, .. }) = came else {
        panic!("the pass did not land: {came:?}");
    };
    let moved: Vec<(&str, &str, Position)> = tasks(&reacted.facts)
        .map(|found| {
            let seat = &task::to(found).point.0;
            (
                task::id(found).0.as_str(),
                seat.as_str(),
                task::position(found),
            )
        })
        .collect();
    assert!(
        matches!(
            first,
            Ok(Seen::Task {
                position: Position::Working,
                ..
            })
        ),
        "{first:?}"
    );
    assert!(reacted.held.is_empty(), "{:?}", reacted.held);
    assert_eq!(
        moved,
        [
            ("task-1", "a/1", Position::Waiting),
            ("task-5", "a/1", Position::Waiting)
        ]
    );
    let third = world.read("cy", edit("b/1"), Thing::Task(Id("task-3".to_owned())));
    assert!(
        matches!(
            third,
            Ok(Seen::Task {
                position: Position::Taken,
                ..
            })
        ),
        "{third:?}"
    );
}

/// A release of another's hold of a prefix is refused as the kernel decides.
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
        ("owner", claim(None, None)),
    ] {
        landed(world.act(who, None, stated));
    }
    let hold = match landed(world.act("bo", Some(agent("bo")), taken(edit("a"))))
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
