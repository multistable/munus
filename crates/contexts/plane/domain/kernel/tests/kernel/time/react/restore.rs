// SPDX-License-Identifier: Apache-2.0
//! The reaction to a restore (§1.1; §9, clause 4): the plane's own entry, one generation on and
//! past every revision issued before it, then the end of each hold the copy holds live, in the
//! order of the takes that began them, each returning what was in hand to its seat; a registration
//! with a door among them, whose door it leaves as a lapse does; and its rounds.

use std::collections::BTreeMap;

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::ledger::reacted;
use munus_kernel::react::restore::{Restore, Restored};
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, Asked, NotBuilt, Question, Reacted, decide};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{
    Bookmark, Effect, Entry, Fact, Generation, Id, Outcome, Revision, Time,
};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::seats::{Ending, Hold, Holder, Lapse, Live};

use super::registration;
use crate::saying::acts::{one, send};
use crate::saying::world::World;
use crate::saying::world::facts::{as_hold, as_task};
use crate::talk::{kinds, name, principal, seat, space};

/// The most rounds a restore is given.
const ROUNDS: usize = 16;

/// A space in which ana and bo registered their agents' seats, at revisions 3 and 4, and bo bound
/// `review/space` as `agent/bo`, at revision 5.
fn three_holds() -> World {
    World::new(&["ana", "bo"], &["bo"])
}

/// The place of the last entry `world` holds, moved on by `lost` revisions: the last issued before
/// a restore, where `lost` entries made after the backup are not in the copy.
fn issued(world: &World, lost: u64) -> Bookmark {
    let head = world.state.entries.last().expect("an entry");
    Bookmark {
        generation: head.generation,
        revision: Revision(head.revision.0 + lost),
    }
}

/// Decides the reaction to a restore over `world`, the copy put back, where `lost` entries were
/// issued after its last ([`issued`]), and folds what it records; returns its output and each
/// round's questions. A restore not built folds nothing.
fn restore(world: &mut World, lost: u64) -> (Result<Reacted, NotBuilt>, Vec<Vec<Question>>) {
    let restored = Restored {
        space: space(),
        issued: issued(world, lost),
    };
    let mut known = Answers::default();
    let mut handed = BTreeMap::new();
    let mut rounds = Vec::new();
    for _ in 0..ROUNDS {
        match decide::<Restore>(&restored, world.now, &known).expect("answers that fit") {
            Asked::Output(done) => {
                world.state = reacted(std::mem::take(&mut world.state), &done);
                return (Ok(done), rounds);
            }
            Asked::NotBuilt(what) => return (Err(what), rounds),
            Asked::Missed(missed) => return (Err(missed.stop), rounds),
            Asked::Questions(questions) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                }
                rounds.push(questions);
            }
        }
    }
    panic!("no restore in {ROUNDS} rounds")
}

/// Each live hold among `facts`.
fn lives(facts: &[Fact]) -> Vec<&Live> {
    (facts.iter().filter_map(as_hold))
        .filter_map(|hold| match hold {
            Hold::Live(live) => Some(live),
            Hold::Ended(_) => None,
        })
        .collect()
}

/// Each hold among `facts` that has ended, with how and when.
fn endings(facts: &[Fact]) -> Vec<(Id, Ending, Time)> {
    (facts.iter().filter_map(as_hold))
        .filter_map(|hold| match hold {
            Hold::Ended(gone) => Some((gone.id.clone(), gone.ending.clone(), gone.ended)),
            Hold::Live(_) => None,
        })
        .collect()
}

/// The id of the live hold of `review/space` that bo's agent's seat holds.
fn binding(world: &World) -> Id {
    let facts: Vec<Fact> = world.state.facts.values().cloned().collect();
    (lives(&facts).into_iter())
        .find(|live| live.holder == Holder::Seat(seat("agent", "bo")))
        .map(|live| live.id.clone())
        .expect("bo's binding")
}

/// An entry as its place, its act, what it states, its id and what it names.
type Spelled = (Bookmark, Act, Vec<Said>, Id, Vec<Effect>);

/// Each entry as [`Spelled`] reads it.
fn entries(due: &[Entry]) -> Vec<Spelled> {
    due.iter()
        .map(|entry| {
            (
                Bookmark {
                    generation: entry.generation,
                    revision: entry.revision,
                },
                entry.act,
                entry.declared.said.clone(),
                entry.id.clone(),
                entry.effects.clone(),
            )
        })
        .collect()
}

/// The place of generation 2 and `revision`.
fn second(revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(2),
        revision: Revision(revision),
    }
}

/// The plane's end of `hold` at a restore, at revision `revision` of generation 2.
fn ended(revision: u64, hold: &Id) -> Spelled {
    (
        second(revision),
        Act::Reaction(Reaction::End),
        vec![Said::Name(name("generation"))],
        Id(format!("end:{}:2", hold.0)),
        vec![Effect::from(hold.clone())],
    )
}

/// A restore records its own entry one generation on and past every revision issued before it,
/// then the end of each live hold, one revision after another, in the order of the takes that
/// began them.
///
/// Scenario: ana and bo registered their agents' seats and bo bound `review/space`; the space's
/// last entry is at revision 5, and three entries were made after the backup and lost, so the last
/// issued is at revision 8 of generation 1; the copy is put back at time 7 (§1.1; §9, clause 4).
///
/// Expected behavior:
/// - the restore's own entry comes first, at revision 9 of generation 2, by the plane, applied and
///   due at 7, stating the generation it begins, under the id `restore::2:1`, naming nothing;
/// - then the end of ana's registration, of bo's and of bo's binding, at 10, 11 and 12, each
///   stating `generation`, due at 7, under the id of an end in generation 2;
/// - each hold is put as ended at 7 by a lapse at a restore.
#[test]
fn a_restore_is_its_own_entry_then_the_end_of_each_live_hold_in_take_order() {
    let mut world = three_holds();
    world.now = Time(7);
    let held = [
        registration(&world, "ana"),
        registration(&world, "bo"),
        binding(&world),
    ];

    let done = restore(&mut world, 3).0.unwrap();

    assert_eq!(
        entries(&done.due),
        [
            (
                second(9),
                Act::Reaction(Reaction::Restore),
                vec![Said::Number(2)],
                Id("restore::2:1".to_owned()),
                Vec::new()
            ),
            ended(10, &held[0]),
            ended(11, &held[1]),
            ended(12, &held[2]),
        ]
    );
    assert!(
        done.due
            .iter()
            .all(|entry| entry.author == Author::Plane(Plane)
                && entry.time == Time(7)
                && entry.outcome == Outcome::Applied { due: Time(7) })
    );
    let restored = Ending::Lapse(Lapse::Restore);
    assert_eq!(
        endings(&done.facts),
        held.map(|id| (id, restored.clone(), Time(7))).to_vec()
    );
}

/// After a restore a take begins its hold in the generation the restore began, after the restore's
/// last entry, and no hold of the copy stays live.
///
/// Scenario: ana and bo registered their agents' seats and bo bound `review/space`; the copy is put
/// back with nothing lost after it; then cy takes `agent/cy` (§1.1; §9, clause 4).
///
/// Expected behavior:
/// - no hold of the copy is live after the restore;
/// - cy's take is recorded at revision 10 of generation 2, after the restore's four entries at 6 to
///   9, and its token is of generation 2.
#[test]
fn a_take_after_a_restore_is_of_the_generation_it_began() {
    let mut world = three_holds();
    restore(&mut world, 0).0.unwrap();
    let facts: Vec<Fact> = world.state.facts.values().cloned().collect();
    let live = lives(&facts).len();

    let verdict = world.must(
        "cy",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "cy"),
            incarnation: None,
        })),
    );

    assert_eq!(live, 0);
    let entry = verdict.act.expect("an entry");
    assert_eq!(
        (entry.generation, entry.revision),
        (Generation(2), Revision(10))
    );
    let taken = (lives(&verdict.facts).into_iter())
        .find(|live| live.holder == Holder::Principal(principal("cy")))
        .map(|live| live.token.generation)
        .expect("cy's registration");
    assert_eq!(taken, Generation(2));
}

/// What was in hand under a hold a restore ends goes back to its seat, at the restore.
///
/// Scenario: ana sent `x` to `review/space`, and bo took `task-1` as `agent/bo`, under his
/// binding; the copy is put back at time 3 (§3.3, rule 5; §9, clause 4).
///
/// Expected behavior:
/// - `task-1` is among what the restore moves, held by no one;
/// - it is put so in the state.
#[test]
fn a_restore_returns_what_was_in_hand_to_its_seat() {
    let mut world = three_holds();
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.now = Time(3);

    let done = restore(&mut world, 0).0.unwrap();

    let back = (done.facts.iter().filter_map(as_task))
        .find(|found| task::id(found) == &one())
        .expect("task-1 moved");
    assert_eq!(task::custody(back), None);
    assert_eq!(world.task(&one()).and_then(task::custody), None);
}

/// A restore of a space with no live hold records its own entry alone.
///
/// Scenario: a space whose owner declared its roles and in which nobody holds a seat; the last
/// issued is at revision 2 of generation 1 (§9, clause 4).
///
/// Expected behavior:
/// - the restore's entry alone, at revision 3 of generation 2, and no fact moved.
#[test]
fn a_restore_with_no_live_hold_records_its_own_entry_alone() {
    let mut world = World::new(&[], &[]);

    let done = restore(&mut world, 0).0.unwrap();

    assert_eq!(
        entries(&done.due),
        [(
            second(3),
            Act::Reaction(Reaction::Restore),
            vec![Said::Number(2)],
            Id("restore::2:1".to_owned()),
            Vec::new()
        )]
    );
    assert_eq!(done.facts, []);
}

/// A restore asks the roles, then every hold of each, then the tasks held under each live one, in
/// three rounds that do not grow with the holds.
///
/// Scenario: ana and bo registered their agents' seats and bo bound `review/space` (§9, clause 4).
///
/// Expected behavior:
/// - round 1 asks the roles; round 2 the holds of `agent` and of `review`; round 3 the tasks held
///   under each of the three holds.
#[test]
fn a_restore_asks_the_roles_then_their_holds_then_what_each_rests_on() {
    let mut world = three_holds();

    let rounds = restore(&mut world, 0).1;

    assert_eq!(
        kinds(&rounds),
        [
            "Roles",
            "Overlapping Overlapping",
            "Sourced Sourced Sourced"
        ]
    );
}

/// The acts and what they state of each entry of `due`: what a pass records, whatever its place.
fn said(due: &[Entry]) -> Vec<(Act, Vec<Said>)> {
    (due.iter())
        .map(|entry| (entry.act, entry.declared.said.clone()))
        .collect()
}

/// A registration whose door was opened is live at the restore and ends there, as every live
/// hold does; its door hands no more.
///
/// Scenario: ana and bo registered their agents' seats, and bo's registration has a door; the copy
/// is put back; then ana takes her seat again and sends bo `task-1`, and the courier passes (§8.4,
/// rule 2; §9, clause 4).
///
/// Expected behavior:
/// - the restore ends both registrations, bo's among them, by a lapse at the restore, and moves no
///   door's hands;
/// - the pass after the send records no `hand`: `task-1` waits at bo's seat, handed by no door.
#[test]
fn a_registration_with_a_door_ends_at_a_restore_and_its_door_hands_no_more() {
    let mut world = World::new(&["ana", "bo"], &[]);
    let bo = registration(&world, "bo");
    world.doors.push(bo.clone());

    let done = restore(&mut world, 0).0.unwrap();
    world.must(
        "ana",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "ana"),
            incarnation: None,
        })),
    );
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    let passed = world.react().unwrap();

    let restored = Ending::Lapse(Lapse::Restore);
    assert!(endings(&done.facts).contains(&(bo, restored, world.now)));
    assert_eq!(endings(&done.facts).len(), 2);
    assert_eq!(done.doors, []);
    assert!(
        !said(&passed.due)
            .iter()
            .any(|(act, _)| *act == Act::Reaction(Reaction::Hand)),
        "{passed:?}"
    );
    assert_eq!(world.task(&one()).and_then(task::custody), None);
}

/// A hand outstanding at a door whose registration a restore ends is left as a lapse of that
/// registration leaves it: outstanding until its wait runs out, when the courier records it
/// `unknown` and the door `unreached`, and the door hands no more.
///
/// Scenario: under a lease of 20, ana and bo registered their agents' seats at 0, and bo's
/// registration has a door that waits 30; ana sent bo `task-1`, and the courier handed it at bo's
/// door at 0. One copy of the world is restored; in the other the lease runs out, and the courier
/// passes at 25. Each then passes at 30, when the hand's wait ran out, and at 200 (§8.2, step 1;
/// §8.4, rules 2 and 8; §9, clause 4).
///
/// Expected behavior:
/// - the restore moves no door's hands, and bo's door's hands after it are those after the lapse,
///   the hand outstanding;
/// - at 30 each records the plane's `hand` stating `unknown`, then the door's `change status` to
///   `unreached`, and bo's door's hands are the same in both, none outstanding;
/// - at 200 neither records anything, and `task-1` waits at bo's seat in both, held by no one.
#[test]
fn a_hand_outstanding_at_a_restore_is_left_as_a_lapse_leaves_it() {
    let mut world = super::leased(20, None, &["ana", "bo"]);
    let bo = registration(&world, "bo");
    world.doors.push(bo.clone());
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    world.react().unwrap();
    let mut lapsed = world.clone();

    let done = restore(&mut world, 0).0.unwrap();
    lapsed.now = Time(25);
    lapsed.react().unwrap();
    let after = [&world, &lapsed].map(|side| side.state.hands.get(&bo).cloned());
    let mut at = Vec::new();
    for side in [&mut world, &mut lapsed] {
        side.now = Time(30);
        let thirty = said(&side.react().unwrap().due);
        let hands = side.state.hands.get(&bo).cloned();
        side.now = Time(200);
        let later = side.react().unwrap().due;
        at.push((thirty, hands, later));
    }

    assert_eq!(done.doors, []);
    assert_eq!(after[0], after[1]);
    assert_eq!(
        after[0].as_ref().map(|hands| hands.outstanding.len()),
        Some(1)
    );
    assert_eq!(at[0], at[1]);
    assert_eq!(
        at[0].0,
        [
            (
                Act::Reaction(Reaction::Hand),
                vec![Said::Name(name("unknown"))]
            ),
            (
                Act::Reaction(Reaction::ChangeStatus),
                vec![Said::Name(name("unreached"))]
            ),
        ]
    );
    assert_eq!(
        at[0].1.as_ref().map(|hands| hands.outstanding.len()),
        Some(0)
    );
    assert_eq!(at[0].2, []);
    for side in [&world, &lapsed] {
        assert_eq!(side.task(&one()).and_then(task::custody), None);
    }
}
