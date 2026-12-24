// SPDX-License-Identifier: Apache-2.0
//! A start's reaction to a restore through the store's port (§1.1; §9, clause 4): the restore's
//! entry and the end of each live hold, one generation on and past every revision issued, then
//! served; a start ended at each of its writes, after which the next records the reaction once; a
//! start with nothing owed, which writes nothing, a space first made in a later era among them;
//! and an anchor older than its store, or a store older than its anchor's era, each refused with
//! nothing written. A store holding two spaces is in `spaces`.

mod spaces;

use kernel::shape::act::Act;
use kernel::shape::ledger::{Bookmark, Entry, Generation, Revision};
use kernel::shape::machine::Reaction;
use munus_machine::{Admission, Case, Failed, Found, Refuses};
use store::{Advance, Anchor, Era, Error};
use store_suite::Point as Lost;

use crate::moving::Shared;
use crate::space::{
    World, agent, answered, declare, lines, made, principal, register, send, space,
};

/// A space where the owner declared `agent`, and `bo` then `ana` each took a seat of it: two live
/// holds, bo's first.
fn seated(name: &str) -> World {
    let mut world = World::new(name, lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// The place at the generation `generation` and the revision `revision`.
const fn at(generation: u64, revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// The place of `entry`.
const fn place(entry: &Entry) -> Bookmark {
    at(entry.generation.0, entry.revision.0)
}

/// The entries of `ledger` that record a restore.
fn restores(ledger: &[Entry]) -> Vec<&Entry> {
    (ledger.iter())
        .filter(|entry| entry.act == Act::Reaction(Reaction::Restore))
        .collect()
}

/// The highest revision of `ledger`.
fn highest(ledger: &[Entry]) -> u64 {
    ledger
        .iter()
        .map(|entry| entry.revision.0)
        .max()
        .unwrap_or(0)
}

/// A seated space backed up, then written past the backup by two sends of ana's, then restored
/// through the port under the era 1 with no start between: what the start after it finds. Returns
/// the world and the ledger as it stood before the restore.
fn restored(name: &str) -> (World, Vec<Entry>) {
    let mut world = seated(name);
    let backup = world.backed_up();
    for content in ["status?", "and now?"] {
        let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), content));
        assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    }
    let before = world.ledger();
    world.put_back(backup, 1);
    (world, before)
}

/// A start after a restore through the port records the restore one generation on and past every
/// revision issued, then the end of each hold the copy holds live, in the order of their takes,
/// and then serves: no revision is issued twice.
///
/// Scenario: a space where bo then ana took a seat of `agent`, backed up; ana sends bo two
/// messages, which the copy does not hold; the copy is restored through the port under the era 1;
/// a machine starts on the store and the anchor; then ana takes her seat again and sends bo
/// `back?`.
///
/// Expected behavior:
/// - the start finds a restore owed, and its reaction lands;
/// - the ledger holds the copy's three entries, then the restore's entry at generation 2, past
///   every revision issued before the restore, then the end of bo's hold and of ana's at the next
///   two revisions, then ana's take and her send at the two after;
/// - the anchor holds the era 1 and the generation 2;
/// - no revision is issued twice: the copy's below the two sends lost, and every later one past
///   them.
#[test]
fn a_start_after_a_restore_records_it_past_every_revision_issued_then_serves() {
    let (world, before) = restored("restored and served");
    let lost = highest(&before);
    let started = world.restarted();

    let found = answered(started.restored());
    let take = made("ana", None, "act-back-1", register("ana"));
    let taken = answered(started.admit(&principal("ana"), &take, b"content"));
    let sent = made(
        "ana",
        Some(agent("ana")),
        "act-back-2",
        send(agent("bo"), "back?"),
    );
    let landed = answered(started.admit(&principal("ana"), &sent, b"content"));
    let ledger = world.ledger();
    let anchored = answered(world.anchor().read()).unwrap();

    let restore = restores(&ledger)[0];
    let first = place(restore);
    let Ok(Found::Reacted { at: head, recorded }) = &found else {
        panic!("{found:?}");
    };
    assert_eq!(*head, at(2, first.revision.0 + 2));
    let recorded: Vec<Bookmark> = recorded.due.iter().map(place).collect();
    assert_eq!(recorded, [first, at(2, first.revision.0 + 1), *head]);
    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    assert_eq!(ledger.len(), 3 + 1 + 2 + 2, "{ledger:#?}");
    assert_eq!(first.generation, Generation(2));
    assert!(first.revision.0 > lost, "{first:?} is not past {lost}");
    let after: Vec<Bookmark> = ledger[3..].iter().map(place).collect();
    let next = |n: u64| at(2, first.revision.0 + n);
    assert_eq!(after, [first, next(1), next(2), next(3), next(4)]);
    let ended: Vec<String> = (ledger[4..6].iter())
        .map(|entry| format!("{:?} {:?}", entry.act, entry.author))
        .collect();
    assert!(ended.iter().all(|end| end.contains("End")), "{ended:?}");
    assert_eq!(anchored.era, Era(1));
    assert_eq!(anchored.generations.get(&space()), Some(&Generation(2)));
    let copy: Vec<u64> = ledger[..3].iter().map(|entry| entry.revision.0).collect();
    assert_eq!(copy, [1, 2, 3]);
}

/// A start ended at any of its writes leaves a state the next start reacts to, and the restore is
/// recorded once.
///
/// Scenario: a restore through the port, as in the test before, four times; each time the first
/// start ends at one point: its first write, the anchor's move to the era and the generation,
/// refused; its second, the anchor's highest revision issued moved a block ahead, refused; its
/// commit, never made; and its commit, made with its answer lost. Then a second start on the same
/// store and anchor.
///
/// Expected behavior:
/// - each first start fails: the anchor's refusal, or unsure for the lost commit;
/// - the second start reacts where the commit did not land, and finds the store standing where it
///   did;
/// - each time the ledger holds one restore's entry, at generation 2, and the copy's three
///   entries and the two ends besides it;
/// - the anchor holds the generation 2, never 3.
#[test]
fn a_start_ended_at_any_of_its_writes_leaves_the_restore_recorded_once() {
    let refused = Error::Unavailable;
    let points = [
        "the move",
        "the block",
        "before the commit",
        "before the answer",
    ];
    for point in points {
        let (world, _) = restored(&format!("ended at {point}"));
        let first = world.restarted();
        let anchor = world.anchor().clone();
        match point {
            "the move" => world.anchor().refuse(refused),
            "the block" => world.anchor().arm(move || {
                let second = anchor.clone();
                anchor.arm(move || second.refuse(Error::Unavailable));
            }),
            "before the commit" => first.store().inner().arm(Lost::BeforeTheCommit),
            _ => first.store().inner().arm(Lost::BeforeTheAnswer),
        }

        let ended = answered(first.restored());
        let again = answered(world.restarted().restored());
        let ledger = world.ledger();
        let anchored = answered(world.anchor().read()).unwrap();

        let landed = point == "before the answer";
        let failed = if landed || point == "before the commit" {
            Failed::Unsure(Error::Unavailable)
        } else {
            Failed::Store(refused)
        };
        assert_eq!(ended, Err(failed), "{point}");
        if landed {
            assert_eq!(again, Ok(Found::Standing), "{point}");
        } else {
            assert!(
                matches!(again, Ok(Found::Reacted { .. })),
                "{point}: {again:?}"
            );
        }
        let restores = restores(&ledger);
        assert_eq!(restores.len(), 1, "{point}: {ledger:#?}");
        assert_eq!(restores[0].generation, Generation(2), "{point}");
        assert_eq!(ledger.len(), 3 + 1 + 2, "{point}");
        assert_eq!(
            anchored.generations.get(&space()),
            Some(&Generation(2)),
            "{point}"
        );
    }
}

/// A machine that ran through a restore with no reservation serves no act once a start moved the
/// anchor, though that start's commit was lost; the next start records the restore once.
///
/// Scenario: a seated space; a machine starts on it, finds it standing, and makes no act, so it
/// holds nothing of the anchor; the space is backed up, ana sends bo two messages, and the copy is
/// restored through the port under the era 1; a new start moves the anchor and its commit is never
/// made; then the first machine admits ana's send to bo; then a third start.
///
/// Expected behavior:
/// - the new start fails, unsure;
/// - the first machine's act stops as a refusal not built, in the case of a store moved, naming
///   the store's era 1 and generation 1, and the anchor's era 1 and generation 2;
/// - the third start records the restore;
/// - the ledger holds the copy's three entries, the restore's at generation 2, and the end of each
///   hold: no entry at generation 1 past the copy.
#[test]
fn a_machine_running_through_a_restore_serves_no_act_once_a_start_moved_the_anchor() {
    let mut world = seated("running through");
    let running = world.restarted();
    let standing = answered(running.restored());
    let backup = world.backed_up();
    for content in ["status?", "and now?"] {
        let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), content));
        assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    }
    world.put_back(backup, 1);
    let start = world.restarted();
    start.store().inner().arm(Lost::BeforeTheCommit);

    let ended = answered(start.restored());
    let act = made(
        "ana",
        Some(agent("ana")),
        "act-running-1",
        send(agent("bo"), "from the running machine"),
    );
    let sent = answered(running.admit(&principal("ana"), &act, b"content"));
    let again = answered(world.restarted().restored());
    let ledger = world.ledger();

    assert_eq!(standing, Ok(Found::Standing));
    assert_eq!(ended, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(
        sent,
        Err(Failed::Refuses(Refuses {
            case: Case::Moved,
            words: "the store reads at the era 1, the space at the generation 1, and the anchor \
                    holds the era 1 and the generation 2: the store was restored or put back \
                    under this machine, which serves it no more: restart it, and its start \
                    records a restore owed, or refuses a store at an era before the anchor's"
                .to_owned()
        }))
    );
    assert!(matches!(again, Ok(Found::Reacted { .. })), "{again:?}");
    let places: Vec<(u64, u64)> = (ledger.iter())
        .map(|entry| (entry.generation.0, entry.revision.0))
        .collect();
    assert_eq!(places.len(), 3 + 1 + 2, "{places:?}");
    assert_eq!(places[..3], [(1, 1), (1, 2), (1, 3)]);
    assert!(
        places[3..].iter().all(|(generation, _)| *generation == 2),
        "{places:?}"
    );
    assert_eq!(restores(&ledger).len(), 1);
}

/// A start with nothing owed writes nothing: after a clean stop, inside a block the anchor
/// reserved, and beside an anchor that issued exactly the head's revision.
///
/// Scenario: a seated space, its anchor's highest revision issued a block ahead of its head; a
/// machine starts on it; then a machine starts over an anchor at the same era and generation that
/// issued exactly the head's revision, 3.
///
/// Expected behavior:
/// - each finds the store standing;
/// - the ledger and each anchor are as they were.
#[test]
fn a_start_with_nothing_owed_finds_the_store_standing_and_writes_nothing() {
    let world = seated("standing");
    let ledger = world.ledger();
    let anchored = answered(world.anchor().read()).unwrap();
    let exact = Shared::default();
    let at_the_head = Advance {
        generations: vec![(space(), Generation(1))],
        issued: vec![(space(), Revision(3))],
        ..Advance::default()
    };
    answered(exact.advance(at_the_head)).unwrap();
    let exactly = answered(exact.read()).unwrap();

    let started = answered(world.restarted().restored());
    let beside = answered(world.over(exact.clone()).restored());

    assert_eq!(started, Ok(Found::Standing));
    assert_eq!(beside, Ok(Found::Standing));
    assert!(
        anchored.issued.get(&space()) > Some(&Revision(3)),
        "{anchored:?}"
    );
    assert_eq!(world.ledger(), ledger);
    assert_eq!(answered(world.anchor().read()), Ok(anchored));
    assert_eq!(answered(exact.read()), Ok(exactly));
}

/// A space first made after an era began, whose first step reserved a block and did not land, owes
/// nothing: it holds no entry at its first generation.
///
/// Scenario: a store with no entry, restored through the port under the era 1 from its own empty
/// backup; the anchor moved to the era 1; the machine makes the space and starts; the owner's
/// declaration reserves a block of revisions, and its commit is never made; then a machine starts
/// again.
///
/// Expected behavior:
/// - each start finds the store standing;
/// - the ledger holds no entry;
/// - the anchor holds the era 1, the first generation, and a highest revision issued past 0.
#[test]
fn a_space_made_in_a_later_era_whose_first_step_did_not_land_owes_nothing() {
    let mut world = World::unanchored("made in a later era", lines());
    let empty = world.backed_up();
    world.put_back(empty, 1);
    let era = Advance {
        era: Some(Era(1)),
        ..Advance::default()
    };
    answered(world.anchor().advance(era)).unwrap();
    answered(world.machine.make()).unwrap();

    let first = answered(world.machine.restored());
    world.machine.store().inner().arm(Lost::BeforeTheCommit);
    let declared = world.act("owner", None, declare());
    let again = answered(world.restarted().restored());
    let anchored = answered(world.anchor().read()).unwrap();

    assert_eq!(first, Ok(Found::Standing));
    assert_eq!(declared, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(again, Ok(Found::Standing));
    assert_eq!(world.ledger(), Vec::<Entry>::new());
    assert_eq!(anchored.era, Era(1));
    assert_eq!(anchored.generations.get(&space()), Some(&Generation(1)));
    assert!(
        anchored.issued.get(&space()) > Some(&Revision(0)),
        "{anchored:?}"
    );
}

/// An anchor older than its store, and a store older than its anchor's era, are each found and
/// refused at the start, and nothing is written.
///
/// Scenario: a seated space, whose head is at revision 3 of generation 1; a machine starts over an
/// anchor that names the generation 1 and no revision issued, as an anchor put back from before
/// the space's first step would; then the space's own anchor moves to the era 9, as after a restore
/// whose copy was then replaced by hand with one older, and a machine starts on it.
///
/// Expected behavior:
/// - the first finds the anchor behind, naming the store's head and the anchor's generation and
///   revision issued;
/// - the second finds the era behind, naming the store's era, 0, and the anchor's, 9;
/// - the ledger and each anchor are as they were.
#[test]
fn an_anchor_or_an_era_behind_is_found_and_nothing_is_written() {
    let world = seated("behind");
    let ledger = world.ledger();
    let fresh = world.over_a_fresh_anchor();

    let anchor_behind = answered(fresh.restored());
    let era = Advance {
        era: Some(Era(9)),
        ..Advance::default()
    };
    answered(world.anchor().advance(era)).unwrap();
    let anchored = answered(world.anchor().read()).unwrap();
    let era_behind = answered(world.restarted().restored());

    assert_eq!(
        anchor_behind,
        Ok(Found::AnchorBehind {
            head: at(1, 3),
            anchored: at(1, 0)
        })
    );
    assert_eq!(
        era_behind,
        Ok(Found::EraBehind {
            store: Era(0),
            anchor: Era(9)
        })
    );
    assert_eq!(world.ledger(), ledger);
    assert_eq!(answered(world.anchor().read()), Ok(anchored));
}
