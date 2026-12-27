// SPDX-License-Identifier: Apache-2.0
//! A task that comes back to wait at its seat (§3.3, rule 5; §8.2, step 10; §8.4, rule 2): given
//! back, or sent again once set aside, it is rung at the door that serves its seat whether or not a
//! door had handed it before, in the order of the seat's head, one bell out at a time there; where
//! no door serves the seat, or two do, nothing is due. A task whose question is open is another
//! file's (`back/asked.rs`).

mod asked;
mod busy;

use kernel::acts::rule::Rule;
use kernel::acts::{Assigned, Releasing, Stated};
use kernel::saying::on::Report;
use kernel::saying::send::Send;
use kernel::seats::end::Release;
use kernel::shape::hand::{Outstanding, Reply};
use kernel::shape::ledger::Id;
use kernel::shape::seats::{Places, Seat};
use munus_machine::{Admission, Pass};

use super::super::answered::reply;
use super::super::doors::{at, declared, register, registered};
use super::{opened, registered_world, sent};
use crate::space::{World, answered, lines, send, take};

/// The point of the key ana sends to, but where a test names others.
const KEY: &str = "run/k";

/// The key ana sends to, but where a test names others.
fn key() -> Seat {
    at(KEY)
}

/// The act `stated` by the runtime as `agent/<point>`, which lands.
fn acts(world: &mut World, point: &str, stated: Stated) {
    let came = world.act("runtime", Some(at(point)), stated);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// The runtime takes `task` at [`KEY`], as it may with no bell (§3.3, rule 1).
fn taken(world: &mut World, task: &Id) {
    acts(world, KEY, take(&task.0));
}

/// The act that gives `task` back.
pub(super) fn release(task: &Id) -> Stated {
    Stated::Release(Releasing::Task(task.clone()))
}

/// The runtime gives `task` back at [`KEY`].
fn given_back(world: &mut World, task: &Id) {
    acts(world, KEY, release(task));
}

/// The runtime ends its `registration`, which gives back what it holds.
pub(super) fn released(world: &mut World, registration: Id) {
    let release = Release { hold: registration };
    acts(world, "run", Stated::Release(Releasing::Hold(release)));
}

/// The space `name`, each seat of whose role `agent` takes two places, in which ana and the runtime
/// each registered, and the runtime's registration, with no door.
fn pooled_world(name: &str) -> (World, Id) {
    let mut two = declared();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut two {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    let mut world = World::new(name, lines());
    world.act("owner", None, two).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    (world, registration)
}

/// The bells the courier's passes at `now` leave, until one records nothing.
pub(super) fn bells(world: &World, now: u64) -> Vec<Outstanding> {
    world.at(now);
    let mut bells = Vec::new();
    while let pass @ Pass::Landed { .. } = world.react().unwrap() {
        bells.extend(pass.bells());
    }
    bells
}

/// The tasks rung at `now`, and then at each time up to a day later, a bell unanswered each time.
pub(super) fn rung(world: &World, now: u64) -> Vec<Id> {
    (bells(world, now).into_iter())
        .map(|bell| bell.task)
        .collect()
}

/// A task given back is rung though no door had handed it, taken as it was before the door opened,
/// and again on the key's schedule.
///
/// Scenario: ana sends one task to a key of the runtime's; the runtime takes it with no door open,
/// opens its door and gives it back at 10, and in another space reports on it before it opens the
/// door. The courier passes before the release, at 10, at 41, once the bell's wait ran out, and at
/// 100, a minute after it did.
///
/// Expected behavior:
/// - in both, no bell while the task is in hand, one at 10, none at 41 and one at 100.
#[test]
fn a_task_taken_before_its_door_opened_is_rung_once_given_back() {
    let came = [false, true].map(|works| {
        let (mut world, registration) = registered_world(&format!("back-first-{works}"));
        let task = sent(&mut world, key(), "work");
        taken(&mut world, &task);
        if works {
            let report = Report {
                task: task.clone(),
                completion: false,
            };
            acts(&mut world, KEY, Stated::Report(report));
        }
        opened(&world, "runtime", &registration);
        let held = rung(&world, 5);
        world.at(10);
        given_back(&mut world, &task);
        assert_eq!(held, []);
        [10, 41, 100].map(|now| rung(&world, now) == [task.clone()])
    });

    assert_eq!(came, [[true, false, true]; 2]);
}

/// Two tasks given back to one key are rung one at a time, in the order of the key's head.
///
/// Scenario: ana sends two tasks to one key; the runtime takes both with no door open, opens its
/// door and gives back the second, then the first, before the courier passes; the door says `taken`
/// to the bell.
///
/// Expected behavior:
/// - one bell, for the task sent first; after the door's `taken`, one for the other.
#[test]
fn two_tasks_given_back_are_rung_in_their_order_one_at_a_time() {
    let (mut world, registration) = registered_world("back-two");
    let tasks = ["one", "two"].map(|work| sent(&mut world, key(), work));
    for task in &tasks {
        taken(&mut world, task);
    }
    opened(&world, "runtime", &registration);
    given_back(&mut world, &tasks[1]);
    given_back(&mut world, &tasks[0]);

    let first = bells(&world, 10);
    reply(&world, &registration, &first[0], Reply::Taken);
    let second = rung(&world, 11);

    let first: Vec<Id> = first.into_iter().map(|bell| bell.task).collect();
    assert_eq!(
        (first, second),
        (vec![tasks[0].clone()], vec![tasks[1].clone()])
    );
}

/// A new start of the runtime over its registration changes nothing of it: a task it took before the
/// door opened, given back after the start, is rung.
///
/// Scenario: the runtime takes a task with no door open, opens its door, registers again at its seat,
/// as a start of it does, and gives the task back.
///
/// Expected behavior:
/// - the registration is the one it had, and the task is rung at the door.
#[test]
fn a_task_given_back_after_a_new_start_over_the_registration_is_rung() {
    let (mut world, registration) = registered_world("back-start");
    let task = sent(&mut world, key(), "work");
    taken(&mut world, &task);
    opened(&world, "runtime", &registration);
    let again = registered(world.act("runtime", None, register("run")));
    given_back(&mut world, &task);

    assert_eq!(again, registration);
    assert_eq!(rung(&world, 10), [task]);
}

/// A server started again rings a task given back as the one before it would have: one given back
/// after the start, and one given back before it.
///
/// Scenario: the runtime takes a task with no door open and opens its door; in one space the server
/// is started again and the runtime gives the task back to it, in another the runtime gives the task
/// back and the server is then started again. The new server's courier passes.
///
/// Expected behavior:
/// - in both, the task is rung.
#[test]
fn a_task_given_back_about_a_restart_is_rung() {
    let came = [false, true].map(|before| {
        let (mut world, registration) = registered_world(&format!("back-restart-{before}"));
        let task = sent(&mut world, key(), "work");
        taken(&mut world, &task);
        opened(&world, "runtime", &registration);
        if before {
            given_back(&mut world, &task);
        }
        let machine = world.restarted();
        if !before {
            let came = world.act_in(&machine, "work", "runtime", Some(key()), release(&task));
            assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
        }

        let bells = answered(machine.react()).unwrap().bells();
        bells.into_iter().map(|bell| bell.task).collect::<Vec<Id>>()
    });

    assert_eq!(
        came,
        [vec![Id("task-1".to_owned())], vec![Id("task-1".to_owned())]]
    );
}

/// A task taken with no bell while a bell is out for another at its key, and given back while it
/// still is, is rung once that bell is answered, never beside it.
///
/// Scenario: the runtime's door is open, and ana sends two tasks to one key; the first is rung; the
/// runtime takes the second by itself and gives it back; the courier passes; the door says `taken` to
/// the first bell, and the courier passes. In another space the door says `taken` before the runtime
/// gives the second back.
///
/// Expected behavior:
/// - no second bell while the first is out, and one for the second task after.
#[test]
fn a_task_given_back_beside_a_bell_out_at_its_key_is_rung_after_it() {
    let came = [false, true].map(|answered_first| {
        let (mut world, registration) = registered_world(&format!("back-beside-{answered_first}"));
        opened(&world, "runtime", &registration);
        let [first, second] = ["one", "two"].map(|work| sent(&mut world, key(), work));
        let out = bells(&world, 0);
        taken(&mut world, &second);
        if answered_first {
            reply(&world, &registration, &out[0], Reply::Taken);
            given_back(&mut world, &second);
        } else {
            given_back(&mut world, &second);
            assert_eq!(rung(&world, 1), []);
            reply(&world, &registration, &out[0], Reply::Taken);
        }

        assert_eq!(out[0].task, first);
        (out.len(), rung(&world, 2) == [second])
    });

    assert_eq!(came, [(1, true), (1, true)]);
}

/// A task given back at a key whose last bell went unanswered is rung at the key's next attempt.
///
/// Scenario: the runtime takes ana's first task with no door open and opens its door; her second, to
/// the same key, is rung at 10 and the bell is not answered, so that its wait ran out by 41 and the
/// key's next attempt is at 100; the runtime gives the first back at 41, which puts it before the
/// second in the key's order.
///
/// Expected behavior:
/// - no bell at 41, and one at 100, for the first.
#[test]
fn a_task_given_back_after_an_unanswered_bell_is_rung_at_its_key_s_next_attempt() {
    let (mut world, registration) = registered_world("back-again");
    let first = sent(&mut world, key(), "first");
    taken(&mut world, &first);
    opened(&world, "runtime", &registration);
    let second = sent(&mut world, key(), "second");
    let before = [10, 41].map(|now| rung(&world, now));
    given_back(&mut world, &first);

    assert_eq!(before, [vec![second], vec![]]);
    assert_eq!(
        [41, 100].map(|now| rung(&world, now)),
        [vec![], vec![first]]
    );
}

/// A task given back at one key of a door that has no room waits in the door's queue, and is rung
/// once the door has.
///
/// Scenario: a door over many keys with one hand at once; ana sends a task to each of two; the first
/// is rung; the runtime takes the second's by itself and gives it back; the courier passes, the door
/// says `taken`, and the courier passes.
///
/// Expected behavior:
/// - no bell while the first is out, and one for the second key's task after.
#[test]
fn a_task_given_back_at_another_key_of_a_busy_door_is_rung_in_its_turn() {
    let (mut world, registration) = registered_world("back-keys");
    opened(&world, "runtime", &registration);
    let first = sent(&mut world, at("run/k1"), "one");
    let second = sent(&mut world, at("run/k2"), "two");
    let out = bells(&world, 0);
    acts(&mut world, "run/k2", take(&second.0));
    acts(&mut world, "run/k2", release(&second));
    let busy = rung(&world, 1);
    reply(&world, &registration, &out[0], Reply::Taken);

    assert_eq!((out[0].task.clone(), busy), (first, vec![]));
    assert_eq!(rung(&world, 2), [second]);
}

/// A task set aside is rung once it is sent again, though no door had handed it.
///
/// Scenario: with no door open the runtime takes a task and gives it back twelve times, which sets
/// it aside; it opens its door, the courier passes, and the space's owner sends the task again.
///
/// Expected behavior:
/// - no bell while it is set aside, and one after.
#[test]
fn a_task_set_aside_is_rung_once_it_is_sent_again() {
    let (mut world, registration) = registered_world("back-aside");
    let task = sent(&mut world, key(), "work");
    for _ in 0..12 {
        taken(&mut world, &task);
        given_back(&mut world, &task);
    }
    opened(&world, "runtime", &registration);
    let aside = rung(&world, 5);
    let again = world.act("owner", None, Stated::Assign(Assigned::Task(task.clone())));
    assert!(matches!(again, Ok(Admission::Landed { .. })), "{again:?}");

    assert_eq!((aside, rung(&world, 10)), (vec![], vec![task]));
}

/// A task a door had handed before is rung at once when it is given back, as it always was.
///
/// Scenario: the runtime's door is open; ana's task is rung, the runtime takes it and gives it back
/// at 10.
///
/// Expected behavior:
/// - one bell at 0 and one at 10, and no other at 11.
#[test]
fn a_task_a_door_had_rung_is_rung_again_once_given_back() {
    let (mut world, registration) = registered_world("back-rung");
    opened(&world, "runtime", &registration);
    let task = sent(&mut world, key(), "work");
    let first = rung(&world, 0);
    taken(&mut world, &task);
    world.at(10);
    given_back(&mut world, &task);

    assert_eq!(first, std::slice::from_ref(&task));
    assert_eq!([10, 11].map(|now| rung(&world, now)), [vec![task], vec![]]);
}

/// Where no door serves its seat, a task given back is due nothing before its deadline, whether or
/// not a door had handed it.
///
/// Scenario: the runtime, with no door, takes a task and gives it back; in a second space it opens
/// its door in between, and ends its registration, which gives the task back; in a third its door is
/// open from the start and rings the task before the runtime takes it and ends its registration. The
/// courier's loop is called then, an hour on, and a day on.
///
/// Expected behavior:
/// - no call passes the space.
#[test]
fn a_task_given_back_where_no_door_serves_is_due_nothing() {
    let passes = ["no door", "a door after", "a door before"].map(|door| {
        let (mut world, registration) = registered_world(&format!("back-none-{door}"));
        if door == "a door before" {
            opened(&world, "runtime", &registration);
        }
        let task = sent(&mut world, key(), "work");
        let bells = rung(&world, 0).len();
        taken(&mut world, &task);
        if door == "a door after" {
            opened(&world, "runtime", &registration);
        }
        if door == "no door" {
            given_back(&mut world, &task);
        } else {
            released(&mut world, registration);
        }
        (
            bells,
            [10, 3_600, 86_400].map(|now| super::passes_at(&world, now)),
        )
    });

    assert_eq!(passes, [(0, [0; 3]), (0, [0; 3]), (1, [0; 3])]);
}

/// A task given back where no door serves is rung once at the door that opens there next.
///
/// Scenario: the runtime takes ana's task and ends its registration, which gives the task back; its
/// door opened while it held the task, and in a second space rang it before. An hour on, the runtime
/// registers again and opens a door; the courier passes at once, and once the bell's wait ran out.
///
/// Expected behavior:
/// - no call passes the space before the second door opens;
/// - then one bell, the task's, and no other at 3,631.
#[test]
fn a_task_given_back_where_no_door_served_is_rung_at_the_next_door() {
    let came = [false, true].map(|rang| {
        let (mut world, first) = registered_world(&format!("back-next-{rang}"));
        if rang {
            opened(&world, "runtime", &first);
        }
        let task = sent(&mut world, key(), "work");
        assert_eq!(rung(&world, 0).len(), usize::from(rang));
        taken(&mut world, &task);
        if !rang {
            opened(&world, "runtime", &first);
        }
        released(&mut world, first);
        let before = super::passes_at(&world, 3_600);
        let registration = registered(world.act("runtime", None, register("run")));
        opened(&world, "runtime", &registration);
        (
            before,
            [3_600, 3_631].map(|now| rung(&world, now) == [task.clone()]),
        )
    });

    assert_eq!(came, [(0, [true, false]); 2]);
}

/// A registration's end that gives back tasks at many doors is decided whatever their number, and
/// each task is rung at its door.
///
/// Scenario: each seat of `agent` takes two places; the runtime takes ana's task at each of twenty
/// keys under its prefix, and then `relief` registers each key and opens a door there; the runtime
/// ends its registration, and the courier passes.
///
/// Expected behavior:
/// - the release lands, and each of the twenty tasks is rung once, in the order sent.
#[test]
fn tasks_given_back_at_many_doors_at_once_are_each_rung() {
    let (mut world, registration) = pooled_world("back-many");
    let keys: Vec<String> = (0..20).map(|n| format!("run/k{n}")).collect();
    let tasks: Vec<Id> = (keys.iter())
        .map(|point| {
            let task = sent(&mut world, at(point), point);
            acts(&mut world, point, take(&task.0));
            task
        })
        .collect();
    for point in &keys {
        let relief = registered(world.act("relief", None, register(point)));
        opened(&world, "relief", &relief);
    }
    released(&mut world, registration);

    assert_eq!(rung(&world, 10), tasks);
}

/// A task given back at a seat two doors serve, a pool, is rung at neither, since a pool's bells are
/// not built, and leaves nothing due.
///
/// Scenario: each seat of `agent` takes two places; the runtime and `relief` both serve one key, both
/// with a door; the runtime takes ana's task before either opens, and gives it back after.
///
/// Expected behavior:
/// - no call of the courier's loop passes the space.
#[test]
fn a_task_given_back_at_a_pool_is_left_as_it_was() {
    let (mut world, registration) = pooled_world("back-pool");
    let relief = registered(world.act("relief", None, register("run/k")));
    let task = sent(&mut world, key(), "work");
    taken(&mut world, &task);
    opened(&world, "runtime", &registration);
    opened(&world, "relief", &relief);
    given_back(&mut world, &task);

    assert_eq!(
        [10, 86_400].map(|now| super::passes_at(&world, now)),
        [0, 0]
    );
}
