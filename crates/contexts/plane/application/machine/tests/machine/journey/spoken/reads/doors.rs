// SPDX-License-Identifier: Apache-2.0
//! A registration's door, read through the machine (§8.4; §13, the read `{door}`): what its
//! registrant sees of it, and of what waits behind it, after a hand ran out unanswered; and what
//! another seat and the owner are answered, a door there or not.

use kernel::doors::open::Open;
use kernel::seats::door::{Opening, Replying};
use kernel::shape::hand::{Carries, Reply};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use munus_machine::{Admission, Failed};

use super::viewed;
use crate::courier::doors::{at, declared, register, registered};
use crate::space::{World, answered, lines, name, principal, send};

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime
/// registered at `agent/run` with its door open, its wait 2 seconds and two hands at once; the
/// runtime's registration, and ana's.
fn opened(place: &str) -> (World, Id, Id) {
    let mut world = World::new(place, lines());
    world.act("owner", None, declared()).unwrap();
    let ana = registered(world.act("ana", None, register("ana")));
    let registration = registered(world.act("runtime", None, register("run")));
    let opening = Opening {
        credential: Credential("runtime".to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: Some(Time(2)),
        at_once: Some(2),
    };
    let heard = answered(
        world
            .machine
            .signal::<Open>(&principal("runtime"), &opening),
    );
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    (world, registration, ana)
}

/// The task ana's send to `key` at `now` opened.
fn sent_at(world: &mut World, now: u64, key: &str) -> Id {
    world.at(now);
    match world.act(
        "ana",
        Some(at("ana")),
        send(at(key), &format!("work for {key} at {now}")),
    ) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
            Some(Referred::One(task)) => task,
            other => panic!("the send referred to {other:?}"),
        },
        other => panic!("the send did not land: {other:?}"),
    }
}

/// The tasks the courier's pass at `now` rang, with their hands.
fn rung(world: &World, now: u64) -> Vec<(Id, Id)> {
    world.at(now);
    (world.react().unwrap().bells().into_iter())
        .map(|bell| (bell.task, bell.id))
        .collect()
}

/// A read of the door of `registration`, as the wire writes it, made as `seat`.
fn read(seat: &str, registration: &str) -> String {
    format!(r#"{{"as":{{"seat":"{seat}"}},"of":{{"door":"{registration}"}}}}"#)
}

/// The runtime's door, read by its registrant after a hand ran out unanswered, shows §13's fields
/// and what waits behind it: how many tasks, how long the oldest has been open, the attempt its
/// keys have come to and when the next falls due, a key where it said `gone` left out.
///
/// Scenario: the runtime's door open at `agent/run`, its wait 2 seconds, two hands at once. Ana
/// sends a task to `run/k0` and one to `run/k2` at 0; the courier rings both at 3540, the door
/// answers `gone` to the second, and ana sends another to `run/k2`; at 3542 the first's hand runs
/// out unanswered, so `run/k0`'s next attempt is at 3602; at 3550 ana sends one more to `run/k0`
/// and one to `run/k1`, which the courier rings. The runtime reads its door at 3600 (§8.4, rules
/// 2, 4, 8 and 9).
///
/// Expected behavior:
/// - the door reads `unreached`, its one hand outstanding the task at `run/k1` at attempt 1, its
///   wait 2 and no push;
/// - three tasks wait behind it, the task at the `gone` key not among them; the oldest has been
///   open 3600 seconds, since 0; the attempt is 1 and the next falls due at 3602.
#[test]
fn a_door_s_registrant_sees_what_waits_behind_it_after_a_hand_ran_out() {
    let (mut world, registration, _) = opened("door-read");
    sent_at(&mut world, 0, "run/k0");
    let doomed = sent_at(&mut world, 0, "run/k2");
    let hands = rung(&world, 3540);
    let (_, hand) = (hands.iter())
        .find(|(task, _)| *task == doomed)
        .unwrap()
        .clone();
    let replying = Replying {
        door: registration.clone(),
        hand,
        task: doomed,
        answer: Some(Reply::Gone),
    };
    answered(world.machine.reply(&replying)).unwrap();
    sent_at(&mut world, 3540, "run/k2");
    assert_eq!(rung(&world, 3542), []);
    sent_at(&mut world, 3550, "run/k0");
    let last = sent_at(&mut world, 3550, "run/k1");
    assert_eq!(rung(&world, 3550).len(), 1);
    world.at(3600);

    let seen = viewed(&world, "runtime", &read("agent/run", &registration.0));

    let due = format!(
        r#"{{"door":{{"state":"unreached","outstanding":[["{}","1"]],"wait":"2","push":false,"waiting":"3","oldest":"3600","attempt":"1","next":"3602"}}}}"#,
        last.0
    );
    assert_eq!(seen, Ok(Some(due)));
}

/// Only a door's registrant reads it: another seat is answered as the kernel answers it, with its
/// reason, whether or not a door is there, and the owner sees nothing.
///
/// Scenario: the runtime's door open at `agent/run`. Ana, at `agent/ana`, reads the runtime's door
/// and the door of `hold-404`, which names no registration; the runtime reads ana's registration,
/// which has no door; and the owner reads the runtime's door as `owner` (§8.3, §8.4).
///
/// Expected behavior:
/// - each of the three seats' reads stops as not built, alike, naming a reader of a door by
///   another registration than its own;
/// - the owner's read answers nothing.
#[test]
fn only_a_door_s_registrant_reads_it_whether_or_not_a_door_is_there() {
    let (world, registration, ana) = opened("door-unseen");

    let theirs = viewed(&world, "ana", &read("agent/ana", &registration.0));
    let none = viewed(&world, "ana", &read("agent/ana", "hold-404"));
    let doorless = viewed(&world, "runtime", &read("agent/run", &ana.0));
    let owner = viewed(
        &world,
        "owner",
        &format!(r#"{{"as":"owner","of":{{"door":"{}"}}}}"#, registration.0),
    );

    let Err(Failed::NotBuilt(stop)) = &theirs else {
        panic!("ana read the runtime's door: {theirs:?}");
    };
    assert!(
        stop.contains("a reader of a door by another registration than its own"),
        "{stop}"
    );
    assert_eq!(none, theirs);
    assert_eq!(doorless, theirs);
    assert_eq!(owner, Ok(None));
}
