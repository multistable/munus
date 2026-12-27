// SPDX-License-Identifier: Apache-2.0
//! A task that comes back to wait at a key where its door may not be rung now (§8.4, rules 2, 4
//! and 9): another task's bell is out there, or the door said `gone`. Nothing is then due that no
//! pass can do, so the courier does not pass the space, and its owner does not read it as behind.

use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;

use super::super::super::answered::reply;
use super::super::reopened::behind_since;
use super::super::{opened, passes_at, registered_world, sent};
use super::asked::about;
use super::{KEY, bells, given_back, key, rung};
use crate::space::World;

/// How the task its door had handed comes back to wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Back {
    /// The runtime gives it back.
    Given,
    /// The runtime asked its sender a question and gave it back, and the sender replies.
    Replied,
}

/// The space `name`, in which the runtime's door was rung ana's first task and said `taken`, then
/// was rung her second at the same key and said `second`, or nothing; and then the first came
/// `back` to wait; with the runtime's registration, the two tasks and the second one's bell.
fn came_back(
    name: &str,
    back: Back,
    second: Option<Reply>,
) -> (World, Id, [Id; 2], kernel::shape::hand::Outstanding) {
    let (mut world, registration) = registered_world(name);
    opened(&world, "runtime", &registration);
    let first = sent(&mut world, key(), "first");
    let bell = bells(&world, 0).remove(0);
    reply(&world, &registration, &bell, Reply::Taken);
    let next = sent(&mut world, key(), "second");
    let bell = bells(&world, 0).remove(0);
    if let Some(said) = second {
        reply(&world, &registration, &bell, said);
    }
    match back {
        Back::Given => given_back(&mut world, &first),
        Back::Replied => {
            about(&mut world, ("runtime", "ana"), &first, Some(5_000));
            given_back(&mut world, &first);
            about(&mut world, ("ana", KEY), &first, None);
        }
    }
    (world, registration, [first, next], bell)
}

/// A task that comes back while another's bell is out at its key is due nothing until that bell
/// ends, and is then rung.
///
/// Scenario: the door is rung ana's first task and takes it, then her second at the same key, and
/// does not answer, within a wait of 30 seconds; the runtime gives the first back, or gives it back
/// with a question open that ana then answers. The courier is called at 1 and at 20; at 21 the door
/// says `taken` for the second.
///
/// Expected behavior:
/// - no call of the courier passes the space at 1 or at 20, and it reads as behind at neither;
/// - the first is rung at 21.
#[test]
fn a_task_back_at_a_key_whose_bell_is_out_is_due_nothing_until_the_bell_ends() {
    let came = [Back::Given, Back::Replied].map(|back| {
        let (world, registration, [first, _], bell) =
            came_back(&format!("busy-{back:?}"), back, None);
        let quiet = [1, 20].map(|now| (passes_at(&world, now), behind_since(&world)));
        world.at(21);
        reply(&world, &registration, &bell, Reply::Taken);
        (quiet, rung(&world, 21) == [first])
    });

    assert_eq!(came, [([(0, None); 2], true); 2]);
}

/// A task that comes back to a key at which its door said `gone` is due nothing there, however long
/// it waits.
///
/// Scenario: as above, but the door says `gone` for the second task before the first comes back. The
/// courier is called at 1, a minute on, an hour on and a day on.
///
/// Expected behavior:
/// - no call of the courier passes the space, and at none of those times does it read as behind.
#[test]
fn a_task_back_at_a_key_its_door_said_is_gone_is_due_nothing() {
    let came = [Back::Given, Back::Replied].map(|back| {
        let (world, ..) = came_back(&format!("gone-{back:?}"), back, Some(Reply::Gone));
        [1, 60, 3_600, 86_400].map(|now| (passes_at(&world, now), behind_since(&world)))
    });

    assert_eq!(came, [[(0, None); 4]; 2]);
}
