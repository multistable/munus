// SPDX-License-Identifier: Apache-2.0
//! A message about a task whose deadline has passed, before the courier has recorded its end
//! (§4.3; §8.1, step 4; §8.4, rule 4): one step ends the task and opens another for the message, and
//! keys what waits at their key, the task it opens among it, by the place of its own entry.

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::task::{Ending, Task};

use super::waiting::{numbered, registered};
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::seat;

/// The task first at a key once a message about one past its deadline has ended that one is the next
/// that waited there, or, where none did, the one the message opens.
///
/// Scenario: ana sends bo a task with the deadline 50 where his door is open, and in another space
/// a second task after it, and the courier does not pass. At 50 she sends bo a message about the
/// first.
///
/// Expected behavior:
/// - the message lands, and the first task ends `expired`;
/// - the door's queue then holds the task the message opened, or the second task alone, since 50, and
///   none of them holds a time of its own.
#[test]
fn a_message_that_finds_its_task_expired_keys_the_next_task_at_its_door() {
    let came = [1, 2].map(|before| {
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        let bo = seat("agent", "bo");
        let door = registered(&world, "bo", &bo);
        world.doors.push(door.clone());
        let sends = |world: &mut World, n: u32, about, deadline| {
            let stated = Send {
                content: Digest(format!("x {n}")),
                about,
                deadline,
                ..send(&bo, Vec::new())
            };
            world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
        };
        sends(&mut world, 1, None, Some(Time(50)));
        if before == 2 {
            sends(&mut world, 2, None, None);
        }
        world.now = Time(50);
        sends(&mut world, 3, Some(Topic::Task(one())), None);

        let ended = match world.task(&one()) {
            Some(Task::Closed(closed)) => Some(closed.ending),
            _ => None,
        };
        assert_eq!(ended, Some(Ending::Expired));
        assert_eq!(world.tasks().len(), before + 1);
        let queue: Vec<(Id, Time)> = (world.state.hands[&door].queue.iter())
            .map(|queued| (queued.task.clone(), queued.since))
            .collect();
        let nexts = world
            .tasks()
            .into_iter()
            .map(|found| task::history(found).hands.next);
        (queue, nexts.flatten().count())
    });

    assert_eq!(came, [1, 2].map(|_| (vec![(numbered(2), Time(50))], 0)));
}
