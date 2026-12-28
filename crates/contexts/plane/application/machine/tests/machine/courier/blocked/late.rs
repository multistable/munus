// SPDX-License-Identifier: Apache-2.0
//! A reply at the door of a registration that has since ended (§8.4, rule 2): it counts within its
//! time and ends its hand, and leaves its task to the door that serves the key now, on that door's
//! own schedule.

use kernel::seats::door::Opening;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Time;

use super::super::answered::{ending, reply};
use super::back::{bells, released, rung};
use super::*;

/// A late reply at the door of a registration that has ended ends no task: the task is rung again at
/// the door of the next registration, on that door's schedule, and the one behind it waits on.
///
/// Scenario: the runtime's door, whose wait is 300 seconds, is rung at 0 for the first of ana's two
/// tasks at one key; the runtime ends its registration, registers again and opens a door whose wait
/// is 30, which is rung the first task and does not answer; at 40 the former door says `taken`,
/// `refused` or `gone`. The courier passes at 0, 31, 40, 89 and 90.
///
/// Expected behavior:
/// - the new door is rung the first task at 0; the late reply is recorded, and does not end it;
/// - the new door is rung the first again at 90, a minute after its own bell's wait ran out, and
///   not before.
#[test]
fn a_task_a_late_reply_at_an_ended_registration_s_door_names_is_rung_again_at_the_next_one_s() {
    let came = [Reply::Taken, Reply::Refused, Reply::Gone].map(|said| {
        let (mut world, before) = registered_world(&format!("late-{said:?}"));
        let opening = Opening {
            wait: Some(Time(300)),
            ..opening("runtime", &before, 1)
        };
        answered(
            world
                .machine
                .signal::<Open>(&principal("runtime"), &opening),
        )
        .unwrap()
        .kept
        .unwrap();
        let first = sent(&mut world, keyed(0), "first");
        sent(&mut world, keyed(0), "second");
        let bell = bells(&world, 0).remove(0);
        released(&mut world, before.clone());
        let next = registered(world.act("runtime", None, register("run")));
        opened(&world, "runtime", &next);
        let early = [0, 31].map(|now| rung(&world, now));
        world.at(40);
        let entries = world.ledger().len();
        reply(&world, &before, &bell, said);

        assert_eq!(early, [vec![first.clone()], vec![]]);
        assert_eq!(world.ledger().len(), entries + 1);
        assert_eq!(ending(&world, &first), None);
        [40, 89, 90].map(|now| rung(&world, now) == [first.clone()])
    });

    assert_eq!(came, [[false, false, true]; 3]);
}
