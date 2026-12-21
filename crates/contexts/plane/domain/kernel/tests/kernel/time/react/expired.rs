// SPDX-License-Identifier: Apache-2.0
//! Step 2 of the courier's pass (§8.2): the expiry of each gated act that still waits, a plan's
//! among them, after the ends of holds and before the deadlines of tasks, in the order they were
//! admitted, each the same end an approval records on its way (§5): the plane's `end`, `expired`,
//! due at the expiry; the act ended; an `ending` served to its author's seat.

use munus_kernel::acts::{Made, Stated};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::shape::act::{Ending, Gated, Waits};
use munus_kernel::shape::ledger::{Digest, Fact, Id, Outcome, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::turn::{Item, Served};
use munus_kernel::shape::verdict::Verdict;

use super::{end, ends, leased, registration};
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::send::selection::seats;
use crate::talk::{seat, space};
use crate::time::waits::gating;

/// Returns the verdict of ana's plan of `content` to the selection of the agents' seats of
/// `points`, expiring at `expires` where it states it.
fn planned(world: &mut World, points: &[&str], content: &str, expires: Option<u64>) -> Verdict {
    let stated = Send {
        to: Addressed::Selection(seats(points)),
        content: Digest(content.to_owned()),
        expires: expires.map(Time),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated))
}

/// Returns the verdict of `who`'s plan of `content` to the selection of `agent/di`, made as its
/// agent's seat under the client's id `id`, expiring at `expires`.
fn planned_under(world: &mut World, who: &str, id: &str, content: &str, expires: u64) -> Verdict {
    let made = Made {
        credential: Credential(who.to_owned()),
        space: space(),
        seat: Some(seat("agent", who)),
        capacity: None,
        under: None,
        id: Id(id.to_owned()),
        digest: Digest(format!("{who}'s {id}")),
        stated: Stated::Send(Send {
            to: Addressed::Selection(seats(&["di"])),
            content: Digest(content.to_owned()),
            expires: Some(Time(expires)),
            plan: true,
            ..send(&seat("agent", "di"), Vec::new())
        }),
    };
    world
        .decided(&made)
        .expect("a plan built")
        .expect("a plan made")
}

/// The id `gated-act-n`.
fn gated(n: u32) -> Id {
    Id(format!("gated-act-{n}"))
}

/// How the gated act `id` ended, and when, where it has.
fn ended(world: &World, id: &Id) -> Option<(Ending, Time)> {
    match world.state.facts.get(id) {
        Some(Fact::Gated(Gated::Ended(found))) => Some((found.ending.clone(), found.ended)),
        _ => None,
    }
}

/// A plan that waits ends `expired` at the courier's first pass at or after its expiry, due at the
/// expiry, its author told; a pass before it records nothing of it.
///
/// Scenario: at 0, ana plans `x` to the selection of `agent/bo` and `agent/cy`, which expires a
/// day after its admission; the courier passes at 86,399, and then at 90,000 (§5; §8.2, step 2).
///
/// Expected behavior:
/// - the pass at 86,399 records nothing, and the plan still waits as it was made;
/// - the pass at 90,000 records one `end`, `expired`, due at 86,400, naming `gated-act-1`; the act
///   ends `expired` at 86,400; `agent/ana` is served an `ending` of it, and no address is served;
/// - ana may then plan it again: the plan that ended counts no more for the repeats guard.
#[test]
fn a_waiting_plan_ends_expired_at_the_first_pass_at_its_expiry() {
    let mut world = World::new(&AGENTS, &[]);
    let made = planned(&mut world, &["bo", "cy"], "x", None);
    let before = world.state.entries.len();
    world.now = Time(86_399);

    let early = world.react().expect("a pass built");
    let waiting = world.state.facts.get(&gated(1)).cloned();
    world.now = Time(90_000);
    let due = world.react().expect("a pass built");

    assert!(early.due.is_empty(), "{:?}", early.due);
    assert_eq!(waiting.as_ref(), made.facts.first());
    assert_eq!(made.act.map(|entry| entry.outcome), Ok(Outcome::Gated));
    assert_eq!(
        ends(&world, before),
        [end("expired", 86_400, 90_000, &gated(1))]
    );
    assert_eq!(
        ended(&world, &gated(1)),
        Some((Ending::Expired, Time(86_400)))
    );
    assert_eq!(
        due.heads,
        [Served {
            seat: seat("agent", "ana"),
            word: Item::Ending,
            fact: gated(1),
        }]
    );
    let again = planned(&mut world, &["bo", "cy"], "x", None);
    assert_eq!(again.act.map(|entry| entry.outcome), Ok(Outcome::Gated));
}

/// Several gated acts that expire in one pass end in the order they were admitted, whatever the
/// order of their expiries, after the ends of holds and before the deadlines of tasks.
///
/// Scenario: at 0, ana sends bo `x` with a deadline of 100, opening `task-1`; plans `a` to
/// `agent/cy`, expiring at 300; and plans `b` to `agent/di`, expiring at 200; the courier passes at
/// 1,000 (§8.2, steps 2 and 4).
///
/// Expected behavior:
/// - it records, in order: the end of `gated-act-1`, due at 300; of `gated-act-2`, due at 200; and
///   then of `task-1`, due at 100, each `expired`.
#[test]
fn gated_acts_expire_in_the_order_they_were_admitted_before_tasks() {
    let mut world = World::new(&AGENTS, &[]);
    let mut sent = send(&seat("agent", "bo"), Vec::new());
    sent.deadline = Some(Time(100));
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(sent));
    planned(&mut world, &["cy"], "a", Some(300));
    planned(&mut world, &["di"], "b", Some(200));
    let before = world.state.entries.len();
    world.now = Time(1_000);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [
            end("expired", 300, 1_000, &gated(1)),
            end("expired", 200, 1_000, &gated(2)),
            end("expired", 100, 1_000, &one()),
        ]
    );
}

/// A send that waits on an approval ends `expired` at the courier's pass past its expiry, as a
/// plan does.
///
/// Scenario: a charter's clause gates a send on an approval that names no witness; at 0, ana sends
/// bo `x`, which waits; the courier passes at 86,400 (§5; §8.2, step 2).
///
/// Expected behavior:
/// - it records one `end`, `expired`, due at 86,400, naming `gated-act-1`, which waited for an
///   approval and ends `expired` at 86,400; `agent/ana` is served its `ending`.
#[test]
fn a_send_that_waits_on_an_approval_expires_at_the_couriers_pass() {
    let mut world = World::new(&AGENTS, &[]);
    world.charter = vec![gating(&[])];
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    let before = world.state.entries.len();
    world.now = Time(86_400);

    let due = world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [end("expired", 86_400, 86_400, &gated(1))]
    );
    let Some(Fact::Gated(Gated::Ended(found))) = world.state.facts.get(&gated(1)) else {
        panic!("the act has not ended");
    };
    assert!(
        matches!(found.waits, Waits::Approval(_)),
        "{:?}",
        found.waits
    );
    assert_eq!(
        ended(&world, &gated(1)),
        Some((Ending::Expired, Time(86_400)))
    );
    assert_eq!(
        due.heads,
        [Served {
            seat: seat("agent", "ana"),
            word: Item::Ending,
            fact: gated(1),
        }]
    );
}

/// Gated acts of authors who used one client's id each expire in the order they were admitted: the
/// entry that admitted each is the one its own author recorded under that id.
///
/// Scenario: at 0, bo plans `a` to `agent/di` under the id `shared`, expiring at 300; ana plans `b`
/// under `mid`, expiring at 250; and cy plans `c` under `shared`, expiring at 200; the courier
/// passes at 1,000 (§8.2, step 2; §9, clause 3).
///
/// Expected behavior:
/// - it records, in order: the end of `gated-act-1`, due at 300; of `gated-act-2`, due at 250; and
///   of `gated-act-3`, due at 200, each `expired`.
#[test]
fn gated_acts_whose_authors_shared_an_id_expire_in_the_order_they_were_admitted() {
    let mut world = World::new(&AGENTS, &[]);
    planned_under(&mut world, "bo", "shared", "a", 300);
    planned_under(&mut world, "ana", "mid", "b", 250);
    planned_under(&mut world, "cy", "shared", "c", 200);
    let before = world.state.entries.len();
    world.now = Time(1_000);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [
            end("expired", 300, 1_000, &gated(1)),
            end("expired", 250, 1_000, &gated(2)),
            end("expired", 200, 1_000, &gated(3)),
        ]
    );
}

/// A plan that states a time to expire and a deadline expires at the time it states, before its
/// deadline.
///
/// Scenario: at 0, ana plans `x` to the selection of `agent/bo` and `agent/cy`, stating that it
/// expires at 200 and a deadline of 500; the courier passes at 1,000 (§5; §8.2, step 2).
///
/// Expected behavior:
/// - it records one `end`, `expired`, due at 200, naming `gated-act-1`.
#[test]
fn a_plan_that_states_its_expiry_and_a_deadline_expires_at_what_it_states() {
    let mut world = World::new(&AGENTS, &[]);
    let stated = Send {
        to: Addressed::Selection(seats(&["bo", "cy"])),
        expires: Some(Time(200)),
        deadline: Some(Time(500)),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let before = world.state.entries.len();
    world.now = Time(1_000);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [end("expired", 200, 1_000, &gated(1))]
    );
}

/// A plan that states a deadline and no time to expire expires at its deadline, not a day after
/// its admission.
///
/// Scenario: at 0, ana plans `x` to the selection of `agent/bo` and `agent/cy` with a deadline of
/// 500; the courier passes at 1,000 (§5; §8.2, step 2).
///
/// Expected behavior:
/// - it records one `end`, `expired`, due at 500, naming `gated-act-1`.
#[test]
fn a_plan_that_states_a_deadline_alone_expires_at_its_deadline() {
    let mut world = World::new(&AGENTS, &[]);
    let stated = Send {
        to: Addressed::Selection(seats(&["bo", "cy"])),
        deadline: Some(Time(500)),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let before = world.state.entries.len();
    world.now = Time(1_000);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [end("expired", 500, 1_000, &gated(1))]
    );
}

/// The expiry of a gated act comes after the ends of holds in one pass, whatever their times.
///
/// Scenario: under a lease of 10 that work breaks, ana and bo registered their agents' seats at 0;
/// at 0, ana plans `x` to the selection of `agent/bo`, expiring at 5; the courier passes at 100
/// (§8.2, steps 1 and 2).
///
/// Expected behavior:
/// - it records, in order: ana's registration's `end`, `lapsed`, due at 10; bo's, the same; and
///   then the end of `gated-act-1`, `expired`, due at 5.
#[test]
fn a_gated_acts_expiry_comes_after_the_ends_of_holds() {
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    let stated = Send {
        to: Addressed::Selection(seats(&["bo"])),
        expires: Some(Time(5)),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let before = world.state.entries.len();
    world.now = Time(100);

    world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [
            end("lapsed", 10, 100, &ana),
            end("lapsed", 10, 100, &bo),
            end("expired", 5, 100, &gated(1)),
        ]
    );
}
