// SPDX-License-Identifier: Apache-2.0
//! An act that writes a waiting task again between the opening of a door over it and the courier's
//! next pass (§8.2, step 10; §8.4, rule 2). The opening makes the task due beside the ledger, and
//! the act writes it with the due time it keeps itself: the task is rung at that pass all the same,
//! whichever act it was, taken before or not; and so where the server stops in between.

use kernel::acts::{Assigned, Canceling, Stated};
use kernel::saying::amend::Amend;
use kernel::saying::send::{Send, Topic};
use kernel::shape::ledger::{Id, Time};
use munus_machine::Admission;

use super::super::doors::{at, keyed};
use super::back::{release, rung};
use super::{opened, registered_world, sent};
use crate::space::{World, answered, send, take};

/// Whether the runtime took a task before its door opened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Before {
    /// Nobody took it.
    Untaken,
    /// The runtime took it, and gave it back.
    GivenBack,
}

/// The act `stated` by `who`, as `agent/<point>`, or as no seat for the space's owner, which lands.
fn acts(world: &mut World, (who, point): (&str, &str), stated: Stated) {
    let seat = (who != "owner").then(|| at(point));
    let came = world.act(who, seat, stated);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// A send of `content` to the key the tasks here wait at about `task`, with `by` its time to reply
/// by, where it asks for one.
fn about(task: &Id, to: &str, by: Option<u64>) -> Stated {
    let Stated::Send(sending) = send(at(to), &format!("about {}", task.0)) else {
        panic!("a send");
    };
    Stated::Send(Send {
        about: Some(Topic::Task(task.clone())),
        reply_by: by.map(Time),
        ..sending
    })
}

/// The space `name` in which ana's task waits at `run/k0`, `before` its door opens untaken or given
/// back; the runtime's registration, with no door; and the task.
fn waiting(name: &str, before: Before) -> (World, Id, Id) {
    let (mut world, registration) = registered_world(name);
    let task = sent(&mut world, keyed(0), "work");
    if before == Before::GivenBack {
        acts(&mut world, ("runtime", "run/k0"), take(&task.0));
        acts(&mut world, ("runtime", "run/k0"), release(&task));
    }
    (world, registration, task)
}

/// The tasks rung at 10, at 11 and at 39, where the runtime opens its door at 10 over the task of
/// [`waiting`] and `then` is done before the courier passes.
fn rung_after(
    name: &str,
    before: Before,
    then: impl FnOnce(&mut World, &Id),
) -> (Id, [Vec<Id>; 3]) {
    let (mut world, registration, task) = waiting(name, before);
    world.at(10);
    opened(&world, "runtime", &registration);
    then(&mut world, &task);
    let rung = [10, 11, 39].map(|now| rung(&world, now));
    (task, rung)
}

/// A task nobody has taken is rung at the first pass after its door opens, though a message about it
/// lands between.
///
/// Scenario: ana's task waits at a key of the runtime's with no door open; the runtime opens its
/// door at 10, and ana sends a message about the task to its seat before the courier passes.
///
/// Expected behavior:
/// - one bell at 10, for the task, and no other while its wait has not run out.
#[test]
fn a_task_a_message_joins_before_the_pass_after_its_door_opened_is_rung() {
    let (task, rung) = rung_after("moved-message", Before::Untaken, |world, task| {
        acts(world, ("ana", "ana"), about(task, "run/k0", None));
    });

    assert_eq!(rung, [vec![task], vec![], vec![]]);
}

/// A task nobody has taken is rung at the first pass after its door opens, though its deadline is
/// moved between.
///
/// Scenario: as above, but ana gives the task a later deadline before the courier passes.
///
/// Expected behavior:
/// - one bell at 10, for the task, and no other while its wait has not run out.
#[test]
fn a_task_whose_deadline_moves_before_the_pass_after_its_door_opened_is_rung() {
    let (task, rung) = rung_after("moved-deadline", Before::Untaken, |world, task| {
        let amend = Amend {
            task: task.clone(),
            deadline: Time(900_000),
        };
        acts(world, ("ana", "ana"), Stated::Amend(amend));
    });

    assert_eq!(rung, [vec![task], vec![], vec![]]);
}

/// A task given back is rung as one nobody has taken is.
///
/// Scenario: the runtime took ana's task and gave it back before it opens its door at 10; ana sends
/// a message about it, or gives it a later deadline, before the courier passes.
///
/// Expected behavior:
/// - each time, one bell at 10, for the task, and no other while its wait has not run out.
#[test]
fn a_task_given_back_is_rung_too_though_an_act_moves_it_after_its_door_opened() {
    let came = [false, true].map(|deadline| {
        rung_after(
            &format!("moved-back-{deadline}"),
            Before::GivenBack,
            |world, task| {
                let stated = if deadline {
                    Stated::Amend(Amend {
                        task: task.clone(),
                        deadline: Time(900_000),
                    })
                } else {
                    about(task, "run/k0", None)
                };
                acts(world, ("ana", "ana"), stated);
            },
        )
    });

    assert_eq!(
        came.clone().map(|(_, rung)| rung),
        came.map(|(task, _)| [vec![task], vec![], vec![]])
    );
}

/// A task that an act puts back to wait between the two is rung as well: one whose question its
/// sender answers, and one set aside that the space's owner sends again.
///
/// Scenario: the runtime took ana's task, asked her a question about it and gave it back; or it took
/// it and gave it back twelve times, which set it aside. The runtime opens its door at 10, and
/// before the courier passes ana replies, or the owner sends the task again.
///
/// Expected behavior:
/// - each time, one bell at 10, for the task, and no other while its wait has not run out.
#[test]
fn a_task_put_back_to_wait_before_the_pass_after_its_door_opened_is_rung() {
    let runtime = ("runtime", "run/k0");
    let came = [Before::Untaken, Before::GivenBack].map(|before| {
        let aside = before == Before::GivenBack;
        let (mut world, registration, task) = waiting(&format!("moved-again-{aside}"), before);
        for give in 0..if aside { 11 } else { 1 } {
            acts(&mut world, runtime, take(&task.0));
            if !aside {
                acts(&mut world, runtime, about(&task, "ana", Some(5_000)));
            }
            acts(&mut world, runtime, release(&task));
            assert_eq!(rung(&world, 0), [], "given back {give}");
        }
        world.at(10);
        opened(&world, "runtime", &registration);
        if aside {
            let again = Stated::Assign(Assigned::Task(task.clone()));
            acts(&mut world, ("owner", ""), again);
        } else {
            acts(&mut world, ("ana", "ana"), about(&task, "run/k0", None));
        }
        [10, 11, 39].map(|now| rung(&world, now) == [task.clone()])
    });

    assert_eq!(came, [[true, false, false]; 2]);
}

/// What an act does to one task of a key between the two leaves the key's others rung in their
/// order: the next is rung where the first leaves the key, and the first still where another comes.
///
/// Scenario: two tasks of ana's wait at one key; the runtime opens its door at 10, and before the
/// courier passes ana cancels the first, the runtime takes the first, or ana sends a third there.
///
/// Expected behavior:
/// - at 10 the second alone is rung, then the second alone, then the first alone.
#[test]
fn the_task_first_at_its_key_is_rung_whatever_an_act_does_to_another_there() {
    let came = ["cancel", "take", "send"].map(|act| {
        let (mut world, registration, first) =
            waiting(&format!("moved-beside-{act}"), Before::Untaken);
        let second = sent(&mut world, keyed(0), "second");
        world.at(10);
        opened(&world, "runtime", &registration);
        match act {
            "cancel" => {
                let cancel = Stated::Cancel(Canceling::Task(first.clone()));
                acts(&mut world, ("ana", "ana"), cancel);
            }
            "take" => acts(&mut world, ("runtime", "run/k0"), take(&first.0)),
            _ => drop(sent(&mut world, keyed(0), "third")),
        }
        let rung = rung(&world, 10);
        (rung == [first], rung == [second])
    });

    assert_eq!(came, [(false, true), (false, true), (true, false)]);
}

/// A server that stops after a door opened and before its courier passed leaves nothing lost: the
/// one started after it rings the task, moved in between or not.
///
/// Scenario: ana's task waits; the runtime opens its door at 10; ana sends a message about the task,
/// or nobody does anything; then the server is started again, and its courier passes at 10.
///
/// Expected behavior:
/// - each time, one bell for the task.
#[test]
fn a_task_is_rung_after_a_server_that_stopped_before_the_pass_after_its_door_opened() {
    let came = [false, true].map(|joined| {
        let (mut world, registration, task) =
            waiting(&format!("moved-stop-{joined}"), Before::Untaken);
        world.at(10);
        opened(&world, "runtime", &registration);
        if joined {
            acts(&mut world, ("ana", "ana"), about(&task, "run/k0", None));
        }
        let bells = answered(world.restarted().react()).unwrap().bells();
        (bells.into_iter().map(|bell| bell.task)).eq([task])
    });

    assert_eq!(came, [true, true]);
}
