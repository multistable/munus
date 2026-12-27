// SPDX-License-Identifier: Apache-2.0
//! What waits under a door through the machine (§8.2, step 10; §8.4), counted in the courier's
//! passes, never timed: a task sent while no door served its seat is rung at the first pass after
//! one opens, a second registration's door among them; a task the door cannot hand yet puts its
//! space on the courier's list only at what can unblock it; and a released door leaves nothing due
//! at a time already past.

mod back;
mod expired;
mod late;
mod moved;
mod reopened;

use kernel::acts::{Releasing, Stated};
use kernel::doors::open::Open;
use kernel::project::{Seen, Thing};
use kernel::seats::door::{Opening, Replying};
use kernel::seats::end::Release;
use kernel::shape::hand::{Carries, Reply};
use kernel::shape::ledger::Id;
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use munus_machine::{Admission, Pass};

use self::back::{bells, released};
use super::doors::{at, declared, keyed, register, registered};
use crate::space::{
    World, agent, answered, declare as exact, lines, name, principal, register as taken, send,
};

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime
/// registered at `agent/run`, with no door yet; and the registration's id.
pub(super) fn registered_world(name_of: &str) -> (World, Id) {
    let mut world = World::new(name_of, lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, register("run")));
    (world, registration)
}

/// Opens `who`'s door on `registration`, with one hand at once and a wait of 30 seconds.
pub(super) fn opened(world: &World, who: &str, registration: &Id) {
    opened_at(world, who, registration, 1);
}

/// Opens `who`'s door on `registration`, with `at_once` hands at once and a wait of 30 seconds.
pub(super) fn opened_at(world: &World, who: &str, registration: &Id, at_once: u32) {
    let opening = opening(who, registration, at_once);
    let heard = answered(world.machine.signal::<Open>(&principal(who), &opening));
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// `who`'s opening of the door on `registration`, with `at_once` hands at once and a wait of 30
/// seconds.
fn opening(who: &str, registration: &Id, at_once: u32) -> Opening {
    Opening {
        credential: Credential(who.to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: Some(at_once),
    }
}

/// The hand of `task` outstanding at the runtime's door on `registration`, as the runtime reads
/// the door: the hand a bell named, which the door's reply answers.
pub(super) fn hand_of(world: &World, registration: &Id, task: &Id) -> Id {
    match world.read("runtime", at("run"), Thing::Door(registration.clone())) {
        Ok(Seen::Door { hands, .. }) => (hands.outstanding.into_iter())
            .find(|hand| hand.task == *task)
            .map(|hand| hand.id)
            .expect("a hand of the task outstanding"),
        other => panic!("the door did not read: {other:?}"),
    }
}

/// ana's send of `content` to `to`, and the task it opened.
pub(super) fn sent(world: &mut World, to: Seat, content: &str) -> Id {
    match world.act("ana", Some(at("ana")), send(to, content)) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt.map(|got| got.refers) {
            Some(Referred::One(task)) => task,
            other => panic!("the send referred to {other:?}"),
        },
        other => panic!("the send did not land: {other:?}"),
    }
}

/// How many spaces one call of the courier's loop passes at `now`.
fn passes_at(world: &World, now: u64) -> usize {
    world.at(now);
    world
        .courier(&[&world.machine], None, 16)
        .unwrap()
        .spaces
        .len()
}

/// The tasks a pass at `now` rings bells for.
fn rung_at(world: &World, now: u64) -> Vec<Id> {
    world.at(now);
    let pass = world.react().unwrap();
    pass.bells().into_iter().map(|hand| hand.task).collect()
}

/// A task sent while no door served its seat is rung at the first pass after a door opens over
/// it, at the first registration and at a second taken later, each found by its door's one read
/// of what waits under its region.
///
/// Scenario: under a prefix registration of the runtime at `agent/run` with no door, ana sends to
/// `agent/run/k0` at 0; the courier is called at 10 and at 100; the runtime opens a door at 200,
/// the courier passes, and the door takes the task; then `relief` registers at `agent/relief` at 300, ana sends to
/// `agent/relief/k1`, the courier is called at 350, and `relief` opens a door at 400 before the
/// courier passes (§8.4, rule 2).
///
/// Expected behavior:
/// - before each door, no call of the courier passes the space;
/// - the pass at 200 rings the first task at the runtime's door, and the pass at 400 the second
///   at `relief`'s.
#[test]
fn a_task_sent_before_its_door_opens_is_rung_at_the_first_pass_after() {
    let (mut world, registration) = registered_world("before-the-door");
    let first = sent(&mut world, keyed(0), "early");
    let before = [passes_at(&world, 10), passes_at(&world, 100)];
    world.at(200);
    opened(&world, "runtime", &registration);
    let rung = rung_at(&world, 200);
    let replying = Replying {
        hand: hand_of(&world, &registration, &first),
        door: registration,
        task: first.clone(),
        answer: Some(Reply::Taken),
    };
    answered(world.machine.reply(&replying)).unwrap();
    world.at(300);
    let relief = registered(world.act("relief", None, register("relief")));
    let second = sent(&mut world, at("relief/k1"), "later");
    let between = passes_at(&world, 350);
    world.at(400);
    opened(&world, "relief", &relief);
    let rung_later = rung_at(&world, 400);

    assert_eq!(before, [0, 0]);
    assert_eq!(between, 0);
    assert_eq!(rung, [first]);
    assert_eq!(rung_later, [second]);
}

/// A task the door cannot hand yet puts its space on the courier's list only at what can unblock
/// it: behind its key's hand outstanding, that hand's run-out; at a key where the door said
/// `gone`, its own deadline.
///
/// Scenario: the runtime's door, one hand at once and a wait of 30 seconds; ana sends two tasks to
/// `agent/run/k0` at 0, and the courier passes at 0, ringing the first; the courier is called at 1,
/// 10 and 29, then at 30; in a second world the door says `gone` to the first at 5, and the
/// courier is called at 31, 1000 and a day on, then at the second task's deadline (§8.2; §8.4,
/// rules 2 and 4).
///
/// Expected behavior:
/// - behind the hand outstanding, no call passes the space before 30, and the call at 30 does;
/// - at the gone key, no call passes it before the deadline, and the call at the deadline does.
#[test]
fn a_blocked_task_puts_its_space_on_the_list_only_at_what_unblocks_it() {
    let (mut world, registration) = registered_world("blocked-behind");
    opened(&world, "runtime", &registration);
    sent(&mut world, keyed(0), "first");
    sent(&mut world, keyed(0), "second");
    let rung = rung_at(&world, 0);
    let behind = [1, 10, 29, 30].map(|now| passes_at(&world, now));
    let (mut gone, registration) = registered_world("blocked-gone");
    opened(&gone, "runtime", &registration);
    let first = sent(&mut gone, keyed(0), "first");
    sent(&mut gone, keyed(0), "second");
    rung_at(&gone, 0);
    gone.at(5);
    let replying = Replying {
        hand: hand_of(&gone, &registration, &first),
        door: registration,
        task: first,
        answer: Some(Reply::Gone),
    };
    answered(gone.machine.reply(&replying)).unwrap();
    let deadline = 1_209_600;
    let at_gone = [31, 1_000, 86_400, deadline - 1, deadline].map(|now| passes_at(&gone, now));

    assert_eq!(rung.len(), 1);
    assert_eq!(behind, [0, 0, 0, 1]);
    assert_eq!(at_gone, [0, 0, 0, 0, 1]);
    assert!(matches!(gone.react(), Ok(Pass::Quiet)));
}

/// A door whose registration is released hands nothing more, and what waited behind it falls due
/// at its own deadline, never at a time already past: the space is passed for the run-out of the
/// hand still outstanding there, and then not again until a deadline.
///
/// Scenario: the runtime registered at the single seat `agent/run`, its door with one hand at once
/// and a wait of 30 seconds; ana sends two tasks there at 0, and the courier passes at 0, ringing
/// the first; the runtime releases its registration at 5; the courier is called at 10, 29, 30, 31,
/// 1000 and a day on (§3.3, rule 5; §8.4, rule 2).
///
/// Expected behavior:
/// - the release lands;
/// - the courier passes the space at 30 alone, for the hand's run-out.
#[test]
fn a_released_door_leaves_nothing_due_at_a_time_already_past() {
    let mut world = World::new("released", lines());
    world.act("owner", None, exact()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let registration = registered(world.act("runtime", None, taken("run")));
    opened(&world, "runtime", &registration);
    sent(&mut world, agent("run"), "first");
    sent(&mut world, agent("run"), "second");
    rung_at(&world, 0);
    world.at(5);
    let release = Stated::Release(Releasing::Hold(Release { hold: registration }));
    let released = world.act("runtime", Some(agent("run")), release);
    let calls = [10, 29, 30, 31, 1_000, 86_400].map(|now| passes_at(&world, now));

    assert!(
        matches!(released, Ok(Admission::Landed { .. })),
        "{released:?}"
    );
    assert_eq!(calls, [0, 0, 1, 0, 0, 0]);
}

/// A task is rung at once at the door of a new registration, though a bell for it at the door of the
/// registration before is still to be recorded unanswered: that door's unanswered bell says nothing
/// of when this one's next is made.
///
/// Scenario: the runtime's door is rung at 0 for ana's task and does not answer; the runtime ends
/// its registration at 5 and registers again at the same seat; the first bell's wait runs out at 30.
/// Its new door opens at 31, before the courier has passed, or at 61. The courier passes then, once
/// the new door's bell has run out too, and at a minute after that.
///
/// Expected behavior:
/// - the task is rung at the new door as it opens, as attempt 1, and a minute after its wait ran
///   out, as attempt 2, and not between.
#[test]
fn an_unanswered_bell_of_an_ended_registration_holds_nothing_back_at_the_next_one_s_door() {
    let came = [31, 61].map(|open| {
        let (mut world, before) = registered_world(&format!("next-one-{open}"));
        opened(&world, "runtime", &before);
        let task = sent(&mut world, keyed(0), "work");
        assert_eq!(rung_at(&world, 0), [task]);
        world.at(5);
        released(&mut world, before);
        let next = registered(world.act("runtime", None, register("run")));
        world.at(open);
        opened(&world, "runtime", &next);
        [open, open + 31, open + 89, open + 90].map(|now| {
            (bells(&world, now).into_iter())
                .map(|bell| (bell.door.registration == next, bell.attempt))
                .collect::<Vec<_>>()
        })
    });

    let rung = [vec![(true, 1)], vec![], vec![], vec![(true, 2)]];
    assert_eq!(came, [rung.clone(), rung]);
}
