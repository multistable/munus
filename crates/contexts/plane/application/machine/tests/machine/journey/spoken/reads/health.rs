// SPDX-License-Identifier: Apache-2.0
//! The operator's read of a space's health, through the machine (§8.2, §8.3, §8.4, §12): what its
//! owner is shown after a door's hand ran out unanswered, each task as the owner's read of it
//! shows it, and no door whose registration has ended since; nothing for any other principal; and
//! nothing a message says or a door's address.

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::Open;
use kernel::seats::door::Opening;
use kernel::seats::end::Release;
use kernel::shape::hand::Carries;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Credential;
use munus_machine::Admission;
use wire::{Health, HealthDoor, Natural, Seen, Text};

use super::{spoken, viewed};
use crate::courier::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines, name, principal};

/// The text planted where the operator must never see it: what a message says and where a door is
/// reached.
const MARK: &str = "planted-7f3a";

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime registered
/// at `agent/run` with its door open at an address that holds [`MARK`], its wait 2 seconds; and
/// the runtime's registration and ana's.
fn opened(place: &str) -> (World, Id, Id) {
    let mut world = World::new(place, lines());
    world.act("owner", None, declared()).unwrap();
    let ana = registered(world.act("ana", None, register("ana")));
    let registration = registered(world.act("runtime", None, register("run")));
    open(&world, "runtime", &registration);
    (world, registration, ana)
}

/// `who` opens the door of its registration `registration`, at an address that holds [`MARK`],
/// its wait 2 seconds.
pub(super) fn open(world: &World, who: &str, registration: &Id) {
    let opening = Opening {
        credential: Credential(who.to_owned()),
        registration: registration.clone(),
        address: name(&format!("http://{MARK}.example/door")),
        carries: Carries::Bell,
        wait: Some(Time(2)),
        at_once: Some(2),
    };
    let heard = answered(world.machine.signal::<Open>(&principal(who), &opening));
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// The space's health as `who` reads it at the world's time; none where it is shown nothing.
fn health(world: &World, who: &str) -> Option<munus_machine::Health> {
    answered(world.machine.health(&Text::new(who).unwrap())).unwrap()
}

/// The owner is shown the task that has waited longest as its own read of the task shows it, the
/// door that has stopped answering by its registration and seat, and when what waits for the
/// courier fell due; what the message said and where the door is reached it is never shown.
///
/// Scenario: the runtime's door open at `agent/run`, its wait 2 seconds, at an address that holds
/// [`MARK`]. Ana sends `agent/run/k0` a message that says [`MARK`] at 0; the courier rings it at
/// 10, and its hand runs out unanswered at 12, so the door reads `unreached` and the key's next
/// attempt falls due at 72. The owner reads the space's health at 80, before the courier passes
/// again, and reads the task as the owner (§8.2; §8.4, rules 2 and 8; §12).
///
/// Expected behavior:
/// - it is read at 80; the task waiting is the one ana sent, its id given, and otherwise the
///   owner's read of the task, field for field;
/// - the door of the runtime's registration reads `unreached`, at `agent/run`, with none more;
/// - what waits for the courier fell due at 72, and no task is set aside;
/// - written out whole, as the server would with its release and its log's count, nothing holds
///   [`MARK`], and it says which of its values callers chose.
#[test]
fn the_owner_is_shown_the_longest_wait_and_the_unreached_door_and_never_their_content() {
    let (world, registration, _) = opened("health-owner");
    let line = format!(
        r#"{{"id":"a1","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/run/k0"],"content":"{MARK}"}}"#
    );
    spoken(&world, "ana", &line).unwrap();
    world.at(10);
    assert_eq!(world.react().unwrap().bells().len(), 1);
    world.at(13);
    assert_eq!(world.react().unwrap().bells().len(), 0);
    world.at(80);

    let shown = health(&world, "owner").unwrap();

    let waiting = shown.waiting.clone().unwrap();
    let id = waiting.id.clone().unwrap();
    let read = format!(r#"{{"as":"owner","of":{{"task":"{id}"}}}}"#);
    let owners = viewed(&world, "owner", &read).unwrap().unwrap();
    let Ok(Seen::Task(mut as_read)) = serde_json::from_str::<Seen>(&owners) else {
        panic!("the owner's read of the task: {owners}");
    };
    as_read.id = Some(id);
    assert_eq!(shown.at, Natural::from(80));
    assert_eq!(waiting, as_read);
    let door = HealthDoor::new(
        Text::new(&registration.0).unwrap(),
        Text::new("agent/run").ok(),
    );
    assert_eq!(
        (shown.doors.unreached, shown.doors.more.get()),
        (vec![door], 0)
    );
    assert_eq!(shown.courier.oldest_due, Some(Natural::from(72)));
    assert_eq!(shown.set_aside.tasks, []);
    let shown = health(&world, "owner").unwrap();
    let written = serde_json::to_string(&Health::new(
        shown.at,
        Text::new("0.0.0").unwrap(),
        shown.waiting,
        shown.doors,
        shown.courier,
        shown.set_aside,
        Natural::from(0),
    ))
    .unwrap();
    assert!(!written.contains(MARK), "{written}");
    assert!(written.contains(r#""untrusted":"#), "{written}");
}

/// A principal that is not the space's owner is shown nothing of its health, as an agent at work
/// or as the runtime whose door has stopped answering.
///
/// Scenario: the world of the test above at 80; ana and the runtime each read the space's health
/// (§8.3, §12).
///
/// Expected behavior:
/// - each is shown nothing.
#[test]
fn a_principal_that_is_not_the_owner_is_shown_nothing_of_the_space_s_health() {
    let (world, _, _) = opened("health-not-owner");
    world.at(80);

    let shown = [health(&world, "ana"), health(&world, "runtime")];

    assert_eq!(shown, [None, None]);
}

/// A door whose registration was released after its hand ran out is attended by no one, and the
/// owner is shown it no longer, nor counts it; the live registration's door beside it is shown.
///
/// Scenario: the runtime's door open at `agent/run` and ana's at `agent/ana`, each its wait 2
/// seconds. Ana sends `agent/run/k0` and `agent/ana/k1` a message at 0; the courier rings both at
/// 10, and both hands run out unanswered at 13, so both doors read `unreached`. The runtime
/// releases its registration at 20, and the courier passes at 30 and at 100,000; the owner reads
/// the space's health (§3.2: a hold ends by its holder's `release`; §8.4, rule 8).
///
/// Expected behavior:
/// - the release lands;
/// - the one door shown is ana's registration's, at `agent/ana`, with none more.
#[test]
fn a_door_whose_registration_was_released_is_neither_shown_nor_counted() {
    let (mut world, registration, ana) = opened("health-released");
    open(&world, "ana", &ana);
    for (id, to) in [("a1", "agent/run/k0"), ("a2", "agent/ana/k1")] {
        let line = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["{to}"],"content":"work"}}"#
        );
        spoken(&world, "ana", &line).unwrap();
    }
    world.at(10);
    assert_eq!(world.react().unwrap().bells().len(), 2);
    world.at(13);
    world.react().unwrap();
    world.at(20);
    let release = Stated::Release(Releasing::Hold(Release { hold: registration }));
    let came = world.act("runtime", Some(at("run")), release);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    for time in [30, 100_000] {
        world.at(time);
        world.react().unwrap();
    }

    let shown = health(&world, "owner").unwrap();

    let door = HealthDoor::new(Text::new(&ana.0).unwrap(), Text::new("agent/ana").ok());
    assert_eq!(
        (shown.doors.unreached, shown.doors.more.get()),
        (vec![door], 0)
    );
}
