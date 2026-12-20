// SPDX-License-Identifier: Apache-2.0
//! A wake a message that joins a task owes, through the machine (§4.3; §8.4, rule 7): decided as
//! the message is admitted, kept by its task, called at the door of the seat it was sent to,
//! naming the message, and ended by that door's `ok`; across a restart of the machine on the same
//! store.

use std::time::Duration;

use kernel::acts::Stated;
use kernel::project::{Seen, Thing};
use kernel::saying::send::Topic;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::{Decision, Referred};
use munus_machine::{Admission, Called};

use super::{carded, opened, read};
use crate::courier::doors::registered;
use crate::courier::rung::Scripted;
use crate::space::{World, agent, answered, register, send, take};

/// The wakes ana's party reads at ana's seat.
fn ana_s(world: &World) -> Seen {
    world
        .read("ana", agent("ana"), Thing::Wakes(agent("ana")))
        .unwrap()
}

/// What bo's message on `task` to ana, asking for a wake, came to: the message, and the decision
/// its receipt says.
fn says(world: &mut World, task: &Id) -> (Id, Option<Decision>) {
    let Stated::Send(mut stated) = send(agent("ana"), "in which base?") else {
        panic!("a send");
    };
    stated.about = Some(Topic::Task(task.clone()));
    stated.wake = true;
    match world.act("bo", Some(agent("bo")), Stated::Send(stated)) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt {
            Some(receipt) => match receipt.refers {
                Referred::Message(message) => (message, receipt.wake),
                other @ (Referred::One(_) | Referred::Several(_) | Referred::Plan(_)) => {
                    panic!("the message referred to {other:?}")
                }
            },
            None => panic!("the message has no receipt"),
        },
        other => panic!("the message did not land: {other:?}"),
    }
}

/// A message from a task's holder to its sender, asking for a wake, is granted one at the sender's
/// seat, called at the sender's door naming the message, and the door's `ok` ends it; a restart
/// between the grant and the call loses nothing.
///
/// Scenario: ana's card and bo's say what runs at their doors is woken when asked, and each opened
/// a door, a wait of 30 seconds. ana sends bo a task asking no wake; bo takes it and says on it to
/// ana, asking for a wake. The machine starts again on the same store; the courier passes at 0,
/// and the call it records is made through a door that answers `{"reply":"ok"}` (§4.3; §8.4, rule
/// 7).
///
/// Expected behavior:
/// - the message's receipt says the wake was granted, and ana reads it owed, named by the message;
/// - the pass records one call, naming the message, at ana's seat, attempt 1;
/// - ana's door is called once, with the message as the wake and ana's seat as the address;
/// - the `ok` is taken: ana reads no wake owed, and bo none.
#[test]
fn a_holder_s_message_wakes_its_sender_at_the_sender_s_door_naming_the_message() {
    let mut world = World::new("wakes-joined", super::waking());
    world.act("owner", None, crate::space::declare()).unwrap();
    let ana = registered(world.act("ana", None, register("ana")));
    let bo = registered(world.act("bo", None, register("bo")));
    for (who, registration) in [("ana", &ana), ("bo", &bo)] {
        carded(&world, who, registration);
        opened(&world, who, registration);
    }
    let task = match world.act(
        "ana",
        Some(agent("ana")),
        send(agent("bo"), "what is 10+1?"),
    ) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
            Some(Referred::One(task)) => task,
            other => panic!("the send opened {other:?}"),
        },
        other => panic!("the send did not land: {other:?}"),
    };
    world.act("bo", Some(agent("bo")), take(&task.0)).unwrap();

    let (message, decided) = says(&mut world, &task);
    let owed = ana_s(&world);
    let restarted = world.restarted();
    world.at(0);
    let pass = answered(restarted.react()).unwrap();
    let calls: Vec<_> = pass.calls().to_vec();
    let door = Scripted::answering(r#"{"reply":"ok"}"#);
    let came = (calls.first()).map(|call| answered(restarted.call(&door, call)).unwrap());

    assert_eq!(decided, Some(Decision::Granted));
    assert_eq!(owed, Seen::Wakes(vec![message.clone()]));
    let named: Vec<_> = (calls.iter())
        .map(|call| (call.of.clone(), call.key.clone(), call.attempt))
        .collect();
    assert_eq!(named, [(message.clone(), agent("ana"), 1)]);
    let body = format!(
        r#"{{"wake":"{}","address":"agent/ana","attempt":"1","counts_until":"30"}}"#,
        message.0
    );
    assert_eq!(
        door.rung(),
        [(
            "http://127.0.0.1/door".to_owned(),
            body,
            Duration::from_secs(30)
        )]
    );
    assert!(matches!(came, Some(Called::Woke(_))), "{came:?}");
    assert_eq!(ana_s(&world), Seen::Wakes(Vec::new()));
    assert_eq!(read(&world), Seen::Wakes(Vec::new()));
    assert_eq!(calls[0].counts_until, Time(30));
}
