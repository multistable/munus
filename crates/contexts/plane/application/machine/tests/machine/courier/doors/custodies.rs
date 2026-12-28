// SPDX-License-Identifier: Apache-2.0
//! Each custody a task has had, as a read of it through the wire gives them (§4.5, §13): what a
//! door's `taken` and a pull made of each, which one a pull is under where two began in one second,
//! and after a restore; and the line on a task taken at a door and never fetched, which is that of
//! the custody it is in and of whichever registration of its runtime pulls it (§4.4, §8.2).

use kernel::acts::rule::Rule;
use kernel::acts::{Releasing, Stated, Taking};
use kernel::admit::pull::Fetch;
use kernel::saying::amend::Amend;
use kernel::saying::turn::Pull;
use kernel::seats::declare::Declaration;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Places, Seat};
use serde_json::{Value, json};
use store::{Beside, Keep, Ledger, Turn, TurnBy};

use super::super::answered::{door_world, reply};
use super::super::blocked::{opened, sent};
use super::{at, declared, register, registered};
use crate::space::{World, answered, lines, name, principal, space, take};

/// The line on a task taken at a door and never fetched.
const DAY: u64 = 86_400;

/// The seat the runtime is sent every task here at.
fn key() -> Seat {
    at("run/k0")
}

/// The door's `taken` at `now` to the bell that a pass of the courier then rings for `task`.
fn taken_at_the_door(world: &World, registration: &Id, task: &Id, now: u64) {
    world.at(now);
    let rung = world.react().unwrap().bells();
    let hand = (rung.iter().find(|hand| hand.task == *task)).expect("a bell rung for the task");
    reply(world, registration, hand, Reply::Taken);
}

/// The runtime's pull of `task` in `turn` at `now`, made as `seat`.
fn pulled_as(world: &World, seat: Seat, task: &Id, turn: &str, now: u64) {
    world.at(now);
    let pull = Pull {
        credential: Credential("runtime".to_owned()),
        seat,
        at: key(),
        turn: name(turn),
        fetch: vec![task.clone()],
    };
    let heard = answered((world.machine).signal::<Fetch>(&principal("runtime"), &pull));
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// The runtime's pull of `task` in `turn` at `now`, made as the seat the task is at.
fn pulled(world: &World, task: &Id, turn: &str, now: u64) {
    pulled_as(world, key(), task, turn, now);
}

/// The runtime's act `stated` at `now`, as the seat its tasks are at, which lands.
fn acted(world: &mut World, stated: Stated, now: u64) {
    world.at(now);
    let came = world.act("runtime", Some(key()), stated);
    assert!(
        matches!(came, Ok(munus_machine::Admission::Landed { .. })),
        "{came:?}"
    );
}

/// The runtime's release of `task`.
fn release(task: &Id) -> Stated {
    Stated::Release(Releasing::Task(task.clone()))
}

/// Each custody of `task`, as ana, who sent it, reads it through the wire.
fn custodies(world: &World, task: &Id) -> Value {
    let read = json!({"as": {"seat": "agent/ana"}, "of": {"task": task.0}});
    let read: wire::Read = serde_json::from_value(read).unwrap();
    let ana = wire::Text::new("ana").unwrap();
    let seen = answered(world.machine.viewed(&ana, &read)).unwrap();
    serde_json::to_value(seen).unwrap()["task"]["custodies"].clone()
}

/// A task given back and taken again is taken back a day after its second take where nothing pulled
/// it since, though a turn pulled it before; its read names both custodies, with what each has.
///
/// Scenario: the runtime's door open at `agent/run`; ana sends a task to `agent/run/k0`; the courier
/// rings it at 1 and the door answers `taken` at once; the runtime pulls it at 2, in the turn
/// `main`, and releases it at 3; the courier rings it at 4 and the door takes it again; nobody pulls
/// it, and the courier passes a second before a day later, and at it (§4.4, §8.2).
///
/// Expected behavior:
/// - a second before the day, the second custody lasts;
/// - at the day it is taken back: the first reads handed, taken, shown and `released`, and the
///   second handed, taken and `taken_back`, never shown.
#[test]
fn a_task_pulled_under_an_earlier_custody_alone_is_taken_back_a_day_after_its_last_take() {
    let (mut world, registration) = door_world("custodies-earlier", 1);
    let task = sent(&mut world, key(), "work");
    taken_at_the_door(&world, &registration, &task, 1);
    pulled(&world, &task, "main", 2);
    acted(&mut world, release(&task), 3);
    taken_at_the_door(&world, &registration, &task, 4);

    world.at(4 + DAY - 1);
    world.react().unwrap();
    let before = custodies(&world, &task);
    world.at(4 + DAY);
    world.react().unwrap();
    let after = custodies(&world, &task);

    let first = json!({"seat": "agent/run/k0", "handed_at": "1", "taken_at": "1", "shown_at": "2",
        "ended": "released", "ended_at": "3"});
    let lasts = json!({"seat": "agent/run/k0", "handed_at": "4", "taken_at": "4"});
    let back = json!({"seat": "agent/run/k0", "handed_at": "4", "taken_at": "4",
        "ended": "taken_back", "ended_at": "86404"});
    assert_eq!(before, json!([first, lasts]));
    assert_eq!(after, json!([first, back]));
}

/// Each custody of `task` a day after its pull at 2, once the courier has passed.
fn a_day_on(world: &World, task: &Id) -> Value {
    world.at(2 + DAY);
    world.react().unwrap();
    custodies(world, task)
}

/// The one custody of a task taken at the door at 1 and shown at 2, which lasts.
fn shown_at_two() -> Value {
    json!([{"seat": "agent/run/k0", "handed_at": "1", "taken_at": "1", "shown_at": "2"}])
}

/// A task taken at a door is not taken back once its runtime pulled it after a new start.
///
/// Scenario: ana's task at `agent/run/k0`, taken at the runtime's door at 1; the runtime registers
/// again at `agent/run`, a new start, and pulls the task at 2; a day passes, and the courier with it
/// (§3.1, §8.2).
///
/// Expected behavior:
/// - the one custody lasts, shown at 2.
#[test]
fn a_task_pulled_after_a_new_start_of_its_runtime_is_not_taken_back() {
    let (mut world, registration) = door_world("custodies-new-start", 1);
    let task = sent(&mut world, key(), "work");
    taken_at_the_door(&world, &registration, &task, 1);
    world.act("runtime", None, register("run")).unwrap();
    pulled(&world, &task, "main", 2);

    assert_eq!(a_day_on(&world, &task), shown_at_two());
}

/// A task taken at a door is not taken back once a wider registration of its runtime pulled it.
///
/// Scenario: a role of two places; ana's task at `agent/run/k0`, taken at 1 at the door of the
/// runtime's registration there; the runtime, which registered `agent/run` too, pulls the task at 2
/// as that seat, which covers its own; a day passes, and the courier with it (§4.6, §8.2).
///
/// Expected behavior:
/// - the one custody lasts, shown at 2.
#[test]
fn a_task_pulled_by_a_wider_registration_of_its_runtime_is_not_taken_back() {
    let mut world = World::new("custodies-wider", lines());
    let Stated::Rule(Rule::Role { name, declaration }) = declared() else {
        panic!("the declaration of a role is a rule");
    };
    let declaration = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(2),
        }),
        ..declaration
    };
    let role = Stated::Rule(Rule::Role { name, declaration });
    world.act("owner", None, role).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let narrow = registered(world.act("runtime", None, register("run/k0")));
    opened(&world, "runtime", &narrow);
    registered(world.act("runtime", None, register("run")));
    let task = sent(&mut world, key(), "work");
    taken_at_the_door(&world, &narrow, &task, 1);
    pulled_as(&world, at("run"), &task, "main", 2);

    assert_eq!(a_day_on(&world, &task), shown_at_two());
}

/// Where two custodies of a task began in one second, each pull is still under the one that held the
/// task at the revision it saw, and one turn may show it under both.
///
/// Scenario: ana's task at `agent/run/k0`, which the runtime takes, gives back and takes again, all
/// at 5, for each set of pulls it makes in the turn `main`: under the first custody, under the
/// second, under both, and under neither; and other tasks ana sends at 5 after the last take, 120 of
/// them, more than one page of the feed. The turn opens at 5. What varies is the pulls.
///
/// Expected behavior:
/// - each time exactly the custodies pulled under read shown, at 5.
#[test]
fn a_pull_is_under_the_custody_that_held_the_task_where_two_began_in_one_second() {
    for (first, second) in [(true, false), (false, true), (true, true), (false, false)] {
        let (mut world, _) = door_world(&format!("custodies-{first}-{second}"), 1);
        let task = sent(&mut world, key(), "work");
        acted(&mut world, take(&task.0), 5);
        if first {
            pulled(&world, &task, "main", 5);
        }
        acted(&mut world, release(&task), 5);
        acted(&mut world, take(&task.0), 5);
        if second {
            pulled(&world, &task, "main", 5);
        }
        for n in 0..120 {
            sent(&mut world, at("ana"), &format!("after {n}"));
        }

        let seen = custodies(&world, &task);

        let shown: Vec<Option<&str>> = (seen.as_array().unwrap().iter())
            .map(|custody| custody["shown_at"].as_str())
            .collect();
        let at_five = |pulled: bool| pulled.then_some("5");
        assert_eq!(shown, [at_five(first), at_five(second)], "{seen}");
    }
}

/// A pull made in the second of a task's next take, but before that take, is under the custody it
/// was made in, and the next is never shown.
///
/// Scenario: the runtime's door open at `agent/run`; ana's task at `agent/run/k0`, which the runtime
/// takes at 5; at 10 ana sends herself a task, the entry the runtime's pull at 10 sees, and the
/// runtime gives its task back and takes it again, the one take of that second; nobody pulls it
/// after, and a day passes, and the courier with it (§4.5, §8.2). What varies is whether each take
/// is the runtime's own act or its door's `taken`.
///
/// Expected behavior:
/// - each time the first custody reads shown at 10, and the second never, before the day and after;
/// - after it the door's second custody reads `taken_back`, and the act's lasts.
#[test]
fn a_pull_before_the_one_take_of_its_second_is_under_the_custody_before_it() {
    for at_the_door in [true, false] {
        let (mut world, registration) = door_world(&format!("custodies-one-{at_the_door}"), 1);
        let task = sent(&mut world, key(), "work");
        let taken = |world: &mut World, now| {
            if at_the_door {
                taken_at_the_door(world, &registration, &task, now);
            } else {
                acted(world, take(&task.0), now);
            }
        };
        taken(&mut world, 5);
        world.at(10);
        sent(&mut world, at("ana"), "a note");
        pulled(&world, &task, "main", 10);
        acted(&mut world, release(&task), 10);
        taken(&mut world, 10);

        let before = custodies(&world, &task);
        world.at(10 + DAY);
        world.react().unwrap();
        let after = custodies(&world, &task);

        let shown = |seen: &Value| [0, 1].map(|nth| seen[nth].get("shown_at").cloned());
        assert_eq!(shown(&before), [Some(json!("10")), None], "{before}");
        assert_eq!(shown(&after), [Some(json!("10")), None], "{after}");
        let back = at_the_door.then(|| json!("taken_back"));
        assert_eq!(after[1].get("ended"), back.as_ref(), "{after}");
    }
}

/// A take of the amendment offered of a task begins no custody, so the pull made before it stays
/// under the custody it was made in.
///
/// Scenario: at 5 the runtime takes ana's task at `agent/run/k0`, gives it back, takes it again and
/// pulls it; ana offers an earlier deadline, and the runtime takes that amendment (§4.4, §7).
///
/// Expected behavior:
/// - of the two custodies the task has had, the second alone reads shown, at 5.
#[test]
fn a_take_of_an_amendment_moves_no_pull_to_an_earlier_custody() {
    let (mut world, _) = door_world("custodies-amendment", 1);
    let task = sent(&mut world, key(), "work");
    acted(&mut world, take(&task.0), 5);
    acted(&mut world, release(&task), 5);
    acted(&mut world, take(&task.0), 5);
    pulled(&world, &task, "main", 5);
    let amend = Stated::Amend(Amend {
        task: task.clone(),
        deadline: Time(DAY),
    });
    world.act("ana", Some(at("ana")), amend).unwrap();
    acted(&mut world, Stated::Take(Taking::Amendment(task.clone())), 5);

    let seen = custodies(&world, &task);

    let due = json!([
        {"seat": "agent/run/k0", "taken_at": "5", "ended": "released", "ended_at": "5"},
        {"seat": "agent/run/k0", "taken_at": "5", "shown_at": "5"},
    ]);
    assert_eq!(seen, due);
}

/// After a restore a task still reads when each custody was first shown, whichever generation its
/// pull was made in.
///
/// Scenario: ana's task at `agent/run/k0`, which the runtime takes at 1 and pulls at 2; the store is
/// backed up and restored, and a machine starts on it at 3, which ends every registration; the
/// runtime and ana register again, and at 4 the runtime takes the task and pulls it (§9, clause 4).
///
/// Expected behavior:
/// - the first custody reads shown at 2 and `returned` at 3, and the second shown at 4.
#[test]
fn a_restore_leaves_each_custody_shown_when_it_was() {
    let (mut world, _) = door_world("custodies-restored", 1);
    let task = sent(&mut world, key(), "work");
    acted(&mut world, take(&task.0), 1);
    pulled(&world, &task, "main", 2);

    world.at(3);
    world.restored(1);
    let started = world.restarted();
    answered(started.restored()).unwrap();
    world.machine = started;
    for who in [("ana", "ana"), ("runtime", "run")] {
        registered(world.act(who.0, None, register(who.1)));
    }
    acted(&mut world, take(&task.0), 4);
    pulled(&world, &task, "main", 4);

    let seen = custodies(&world, &task);
    let due = json!([
        {"seat": "agent/run/k0", "taken_at": "1", "shown_at": "2", "ended": "returned",
            "ended_at": "3"},
        {"seat": "agent/run/k0", "taken_at": "4", "shown_at": "4"},
    ]);
    assert_eq!(seen, due);
}

/// A task and another at `agent/run/k0` that the runtime took at 5, and the world they are in, where
/// the turn `older` opened at 10 and the turn `newer` at 600, each by a pull of the other task, and
/// `newer` pulled the task at 700, with no entry made since the takes.
fn pulled_by_the_newer_of_two_turns(name: &str) -> (World, Id) {
    let (mut world, _) = door_world(name, 1);
    let task = sent(&mut world, key(), "work");
    let other = sent(&mut world, key(), "other");
    acted(&mut world, take(&task.0), 5);
    acted(&mut world, take(&other.0), 5);
    pulled(&world, &other, "older", 10);
    pulled(&world, &other, "newer", 600);
    pulled(&world, &task, "newer", 700);
    (world, task)
}

/// Writes each turn that fetched `task` as an earlier release wrote it: in spelling 7, whose turn
/// keeps no time of a pull.
fn kept_by_an_earlier_release(world: &World, task: &Id) {
    let by = TurnBy::Fetched(task.clone());
    let store = world.store();
    for turn in answered(store.turns(&space(), by)).unwrap().turns {
        let mut written: Value = serde_json::from_slice(&turn.written).unwrap();
        written["spelling"] = json!(7);
        for fetched in written["turn"]["Open"]["fetched"].as_array_mut().unwrap() {
            fetched.as_object_mut().unwrap().remove("time");
        }
        let read = turn.written.clone();
        let earlier = Turn {
            written: serde_json::to_vec(&written).unwrap(),
            ..turn
        };
        let kept = answered(store.pull(&space(), earlier, Some(&read)));
        assert_eq!(kept, Ok(Keep::Kept));
    }
}

/// When a task was shown is recorded: a later pull of it does not move it, though that pull's turn
/// opened before the first pull's.
///
/// Scenario: the runtime takes two tasks at 5, opens the turn `older` at 10 and `newer` at 600, each
/// on the second task, and pulls the first in `newer` at 700; at 900 it pulls the first in `older`
/// too, with no entry made since the takes (§4.5).
///
/// Expected behavior:
/// - the one custody reads shown at 700, before that last pull and after it.
#[test]
fn a_later_pull_in_a_turn_that_opened_earlier_does_not_move_when_a_task_was_shown() {
    let (world, task) = pulled_by_the_newer_of_two_turns("custodies-recorded");

    let before = custodies(&world, &task);
    pulled(&world, &task, "older", 900);
    let after = custodies(&world, &task);

    let due = json!([{"seat": "agent/run/k0", "taken_at": "5", "shown_at": "700"}]);
    assert_eq!((before, after), (due.clone(), due));
}

/// A pull that an earlier release kept, with no time of its own, reads by when its turn opened, and
/// no later pull moves that.
///
/// Scenario: the turns of the test before, the one that pulled the task at 700 written again as
/// spelling 7 has it; then the pull of the task in `older` at 900 (§4.5).
///
/// Expected behavior:
/// - the one custody reads shown at 600, when `newer` opened, before that last pull and after it.
#[test]
fn a_pull_an_earlier_release_kept_reads_by_its_turn_s_opening_and_no_later_pull_moves_it() {
    let (world, task) = pulled_by_the_newer_of_two_turns("custodies-earlier-release");
    kept_by_an_earlier_release(&world, &task);

    let before = custodies(&world, &task);
    pulled(&world, &task, "older", 900);
    let after = custodies(&world, &task);

    let due = json!([{"seat": "agent/run/k0", "taken_at": "5", "shown_at": "600"}]);
    assert_eq!((before, after), (due.clone(), due));
}
