// SPDX-License-Identifier: Apache-2.0
//! A restore through the port of a store that holds two spaces beside one anchor (§9, clause 4):
//! the first start moves the anchor's era and each space's generation in one write, and each
//! space's own start records its own restore, past every revision issued in it, whichever starts
//! first, wherever one of them ends, and where two run at once; a space made after the restore
//! records none.

use std::collections::BTreeMap;
use std::sync::mpsc;

use kernel::shape::ledger::{Entry, Generation, Name, Revision, Space};
use munus_machine::{Admission, Failed, Found, Machine};
use store::{Anchor, Era, Error};
use store_suite::Point as Lost;

use super::{restores, seated};
use crate::moving::{Point, Shared};
use crate::space::{Store, World, agent, answered, declare, register, send, space};

/// The second space beside `work`.
const OTHER: &str = "other";

/// A store holding `work` and `other`, in each of which the owner declared `agent` and bo then ana
/// took a seat; backed up; ana then sends bo two messages in each, which the copy does not hold;
/// and the copy restored through the port under the era 1, with no start after it.
fn two(name: &str) -> World {
    let mut world = seated(name);
    let other = world.serving(OTHER);
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        let landed = world.act_in(&other, OTHER, who, None, stated);
        assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    }
    let backup = world.backed_up();
    for content in ["status?", "and now?"] {
        let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), content));
        assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
        let sent = world.act_in(
            &other,
            OTHER,
            "ana",
            Some(agent("ana")),
            send(agent("bo"), content),
        );
        assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    }
    world.put_back(backup, 1);
    world
}

/// The space named `name`.
fn named(name: &str) -> Space {
    Space(Name(name.to_owned()))
}

/// Holds that `ledger`, a space's after its start, keeps the copy's three entries at generation
/// 1, then one restore at generation 2 past `issued`, the highest revision the anchor issued in it
/// before any start, and every later entry at generation 2 after it: no revision of the ended
/// generation is issued twice.
fn recorded_once(ledger: &[Entry], issued: Revision, said: &str) {
    let copy: Vec<(u64, u64)> = (ledger.iter().take(3))
        .map(|entry| (entry.generation.0, entry.revision.0))
        .collect();
    assert_eq!(copy, [(1, 1), (1, 2), (1, 3)], "{said}");
    let restores = restores(ledger);
    assert_eq!(restores.len(), 1, "{said}: {ledger:#?}");
    let restore = restores[0];
    assert_eq!(restore.generation, Generation(2), "{said}");
    assert!(restore.revision > issued, "{said}: {restore:?}, {issued:?}");
    for entry in ledger.iter().skip(3) {
        assert_eq!(entry.generation, Generation(2), "{said}: {entry:?}");
        assert!(entry.revision >= restore.revision, "{said}: {entry:?}");
    }
}

/// Ana takes her seat again and sends bo `back?` through `machine`, in the space `name`.
fn back(world: &mut World, machine: &Machine<Store, Shared>, name: &str) {
    let taken = world.act_in(machine, name, "ana", None, register("ana"));
    assert!(matches!(taken, Ok(Admission::Landed { .. })), "{taken:?}");
    let sent = world.act_in(
        machine,
        name,
        "ana",
        Some(agent("ana")),
        send(agent("bo"), "back?"),
    );
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
}

/// Each space of a restored store records its own restore at its own start, at its next
/// generation and past every revision issued in it, whichever starts first and where the first
/// ends between its two writes.
///
/// Scenario: a store holding `work` and `other`, each seated, backed up, written past the backup
/// by two sends, then restored through the port under the era 1; three times: `work`'s start,
/// then `other`'s; `other`'s, then `work`'s; and `work`'s ended before its commit, then `other`'s,
/// then `work`'s again. After the starts, ana takes her seat again in each and sends bo `back?`.
///
/// Expected behavior:
/// - each space's start finds a restore owed and records it; the start ended before its commit
///   fails, unsure;
/// - each space's ledger holds the copy's three entries, one restore at generation 2 past the
///   highest revision the anchor issued in it before the starts, and every later entry, the take
///   and the send among them, at generation 2 after it;
/// - the anchor holds the era 1 and the generation 2 of each space.
#[test]
fn each_space_of_a_restored_store_records_its_own_restore_at_its_own_start() {
    for order in ["work first", "other first", "work ended between"] {
        let mut world = two(&format!("two spaces, {order}"));
        let before = answered(world.anchor().read()).unwrap();
        let work = world.restarted();
        let other = world.serving(OTHER);

        let mut found = BTreeMap::new();
        match order {
            "work first" => {
                found.insert("work", answered(work.restored()));
                found.insert(OTHER, answered(other.restored()));
            }
            "other first" => {
                found.insert(OTHER, answered(other.restored()));
                found.insert("work", answered(work.restored()));
            }
            _ => {
                work.store().inner().arm(Lost::BeforeTheCommit);
                let ended = answered(work.restored());
                assert_eq!(ended, Err(Failed::Unsure(Error::Unavailable)), "{order}");
                found.insert(OTHER, answered(other.restored()));
            }
        }
        let work = if order == "work ended between" {
            let again = world.restarted();
            found.insert("work", answered(again.restored()));
            again
        } else {
            work
        };
        back(&mut world, &work, "work");
        back(&mut world, &other, OTHER);
        let anchored = answered(world.anchor().read()).unwrap();

        for (name, found) in &found {
            assert!(
                matches!(found, Ok(Found::Reacted { .. })),
                "{order}, {name}: {found:?}"
            );
            let issued = before.issued.get(&named(name)).copied().unwrap();
            recorded_once(&world.ledger_in(name), issued, &format!("{order}, {name}"));
            assert_eq!(
                anchored.generations.get(&named(name)),
                Some(&Generation(2)),
                "{order}, {name}"
            );
        }
        assert_eq!(found.len(), 2, "{order}");
        assert_eq!(anchored.era, Era(1), "{order}");
    }
}

/// Two starts at once each judge what the other left, and each restore is recorded once: of one
/// space, and of two spaces, the second start run whole inside the first's anchor write or before
/// its commit.
///
/// Scenario: a store holding `work` and `other`, restored as in the test before; four times, a
/// start of `work` and a second start, of `work` or of `other`, which runs whole at one point of
/// the first: before the first's anchor write, which the anchor then refuses as behind, or before
/// its commit, which then finds the head moved.
///
/// Expected behavior:
/// - the second start records its space's restore;
/// - the first, of the same space, finds the store standing; of the other space, records its own;
/// - each space started holds one restore, at generation 2 past every revision issued in it;
/// - the anchor holds the generation 2 of `work`.
#[test]
fn two_starts_at_once_record_each_restore_once() {
    let cases = [
        ("work", "the anchor"),
        ("work", "the commit"),
        (OTHER, "the anchor"),
        (OTHER, "the commit"),
    ];
    for (second_of, at) in cases {
        let said = format!("{second_of}, before {at}");
        let world = two(&format!("at once: {said}"));
        let before = answered(world.anchor().read()).unwrap();
        let first = world.restarted();
        let second = if second_of == "work" {
            world.restarted()
        } else {
            world.serving(OTHER)
        };
        let (tell, told) = mpsc::channel();
        let run = move || tell.send(answered(second.restored())).unwrap();
        if at == "the anchor" {
            world.anchor().arm(run);
        } else {
            first.store().arm(Point::Commit, run);
        }

        let found = answered(first.restored());
        let second_found = told.try_recv().unwrap();

        assert!(
            matches!(second_found, Ok(Found::Reacted { .. })),
            "{said}: {second_found:?}"
        );
        if second_of == "work" {
            assert_eq!(found, Ok(Found::Standing), "{said}");
        } else {
            assert!(
                matches!(found, Ok(Found::Reacted { .. })),
                "{said}: {found:?}"
            );
        }
        let started = if second_of == "work" {
            vec!["work"]
        } else {
            vec!["work", OTHER]
        };
        for name in started {
            let issued = before.issued.get(&named(name)).copied().unwrap();
            recorded_once(&world.ledger_in(name), issued, &format!("{said}, {name}"));
        }
        let anchored = answered(world.anchor().read()).unwrap();
        assert_eq!(
            anchored.generations.get(&space()),
            Some(&Generation(2)),
            "{said}"
        );
    }
}

/// A space made after a restore that no start has recorded yet records none at its own start:
/// it issued no revision, so no copy can hold anything of it, and the era's move leaves its
/// generation where it is; the space the restore ended records its own.
///
/// Scenario: a store holding `work`, seated, backed up and restored through the port under the era
/// 1, with no start after it; then `fresh` is made and started, and the owner declares `agent` in
/// it; then `work` is started.
///
/// Expected behavior:
/// - `fresh`'s start finds the store standing, and its ledger holds no restore: its declaration
///   alone, at generation 1;
/// - the anchor holds the era 1, the generation 1 of `fresh` and the generation 2 of `work`;
/// - `work`'s start records its restore.
#[test]
fn a_space_made_after_an_unrecorded_restore_records_none() {
    let mut world = seated("made after");
    let backup = world.backed_up();
    world.put_back(backup, 1);

    let fresh = world.serving("fresh");
    let found = answered(fresh.restored());
    let declared = world.act_in(&fresh, "fresh", "owner", None, declare());
    let anchored = answered(world.anchor().read()).unwrap();
    let worked = answered(world.restarted().restored());

    assert_eq!(found, Ok(Found::Standing));
    assert!(
        matches!(declared, Ok(Admission::Landed { .. })),
        "{declared:?}"
    );
    let ledger = world.ledger_in("fresh");
    assert!(restores(&ledger).is_empty(), "{ledger:?}");
    assert_eq!(
        (ledger
            .iter()
            .map(|entry| entry.generation)
            .collect::<Vec<_>>()),
        [Generation(1)]
    );
    assert_eq!(anchored.era, Era(1));
    assert_eq!(
        anchored.generations.get(&named("fresh")),
        Some(&Generation(1))
    );
    assert_eq!(anchored.generations.get(&space()), Some(&Generation(2)));
    assert!(matches!(worked, Ok(Found::Reacted { .. })), "{worked:?}");
}
