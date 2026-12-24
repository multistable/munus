// SPDX-License-Identifier: Apache-2.0
//! The apply where no ledger stands: the copy goes back into a draft beside the ledger's place,
//! which is moved there only once the port's restore has landed, so a kill before the move leaves
//! no ledger, and a start does what it did before the apply.

use kernel::shape::ledger::{Generation, Name, Revision, Space};
use machine::Acted;
use store::{Advance, Anchor, Count};

use super::super::super::kept::{ANCHOR, Disk as _, LEDGER};
use super::super::Read;
use super::volume::Volume;
use super::{Kill, Next, Served, backup, data, killed, next, runtime, served, started};

/// The anchors a kill where no ledger stands is run over, each by its name.
const ANCHORS: [&str; 4] = [
    "at the era 0 and the generation 1",
    "at a later generation",
    "at an era above 0",
    "absent",
];

/// Returns a directory served as [`served`] serves one, on a volume of its own named for `word`,
/// its ledger taken away and beside the anchor `name` of [`ANCHORS`], given what the copy needs:
/// its head's revision and its counts.
fn unledgered(word: &str, name: &str, revision: u64, counts: &[Count]) -> Served {
    let served = served("unledgered", word);
    served.volume.removed(&served.data.join(LEDGER));
    let at = served.data.join(ANCHOR);
    let dev = Space(Name("dev".to_owned()));
    let counted: Vec<Count> = (counts.iter())
        .map(|count| Count {
            next: count.next + 10,
            ..count.clone()
        })
        .collect();
    let advance = |generation| Advance {
        era: None,
        generations: vec![(dev.clone(), Generation(generation))],
        counts: counted.clone(),
        issued: vec![(dev.clone(), Revision(revision + 64))],
    };
    let made = match name {
        "at the era 0 and the generation 1" => Some(advance(1)),
        "at a later generation" => Some(advance(5)),
        _ => None,
    };
    if name != "at an era above 0" {
        served.volume.removed(&at);
    }
    if let Some(made) = made {
        let anchor = served.volume.anchor_made(&at).unwrap();
        runtime().block_on(anchor.advance(made)).unwrap();
    }
    served
}

/// An apply where no ledger stands, killed after any of its steps, over any of four anchors,
/// leaves a directory that no start serves wrongly: before the draft is moved into place each
/// start does what it did before the apply, and after the move each start refuses, or serves past
/// every id and revision the copy holds.
///
/// Scenario: for each anchor of [`ANCHORS`], a directory served to its third generation, a copy
/// of it then, and the directory served on (`served`), on a volume of its own; its ledger taken
/// away, beside the anchor: one at the era 0 and the generation 1, one at a later generation,
/// both made from what the copy needs, the start's own at the era 2, and none. The apply is run
/// to the end of each step in turn: the draft made; the port's restore landed in it, before the
/// move; the move; and the whole apply. Then the directory is started. Each item says what the
/// start does after those four steps, in order.
///
/// Expected behavior:
/// - at the era 0 and the generation 1, below the copy's third: `store_unopened`,
///   `store_unopened`, `anchor_behind`, serves;
/// - at a later generation, the fifth: `store_unopened`, `store_unopened`, serves, serves;
/// - at an era above 0: `store_unopened`, `store_unopened`, serves, serves;
/// - absent: a new directory, a new directory, `store_unopened`, serves;
/// - wherever a start serves past the move, ana's take and send land, the send opening a task
///   past the copy's three.
#[test]
fn each_kill_of_an_apply_where_no_ledger_stands_leaves_a_place_no_start_serves_wrongly() {
    use Next::{Behind, Fresh, Serves, Unopened};

    let served = served("unledgered needs", "unledgered needs");
    let read = Read::of(&served.volume, &served.data, &served.copy);
    let plan = runtime().block_on(read).unwrap();
    let revision = plan.needs.heads[0].revision;
    let counts = plan.needs.counts.clone();
    drop((plan, served));
    let mut found = Vec::new();
    for name in ANCHORS {
        let mut row = Vec::new();
        for last in [Kill::Drafted, Kill::Restored, Kill::Placed, Kill::Whole] {
            let word = format!("unledgered {name} {last:?}");
            let served = unledgered(&word, name, revision, &counts);
            killed(&served, last);
            row.push(next(&served));
        }
        found.push((name, row));
    }

    assert_eq!(
        found,
        [
            (ANCHORS[0], vec![Unopened, Unopened, Behind, Serves]),
            (ANCHORS[1], vec![Unopened, Unopened, Serves, Serves]),
            (ANCHORS[2], vec![Unopened, Unopened, Serves, Serves]),
            (ANCHORS[3], vec![Fresh, Fresh, Unopened, Serves]),
        ]
    );
}

/// A ledger lost beside the anchor of its first generation, and an apply killed after its draft
/// and its raise: the next start is refused as before the apply, and the whole apply gives no
/// revision again.
///
/// Scenario: a directory served at the era 0: the owner declares `agent`, ana and bo register, and
/// ana sends bo `1`; the copy is taken; ana sends `2` and `3`, and the store's head is read. The
/// ledger is lost, the anchor kept, and a start made. The apply of the copy is run to the end of
/// its raise, then started; then run whole, started, and ana takes her seat again and sends.
///
/// Expected behavior:
/// - the start with the ledger lost, and the one after the apply killed past its raise, are each
///   refused `store_unopened`;
/// - after the whole apply, ana's take and send land, and the space's head stands at a revision
///   past the lost store's.
#[test]
fn a_kill_after_the_draft_beside_a_first_generation_anchor_gives_no_revision_again() {
    let volume = Volume::new("first generation", None);
    let data = data("first-generation");
    let start = started(&volume, &data).unwrap();
    let rule = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
    assert!(matches!(start.acted("owner", rule), Acted::Receipt(_)));
    for who in ["ana", "bo"] {
        assert!(start.taken(who, 0));
    }
    assert_eq!(start.sent(1), Some(1));
    let copy = backup(&volume, &data);
    assert_eq!((start.sent(2), start.sent(3)), (Some(2), Some(3)));
    let lost = start.head();
    drop(start);
    volume.removed(&data.join(LEDGER));
    let served = Served {
        volume,
        data,
        copy,
        tasks: 1,
    };
    let before = next(&served);
    killed(&served, Kill::Raised);
    let after_raise = next(&served);
    killed(&served, Kill::Whole);
    let start = started(&served.volume, &served.data).unwrap();
    let landed = start.taken("ana", 9) && start.sent(9).is_some();
    let head = start.head();

    assert_eq!((before, after_raise), (Next::Unopened, Next::Unopened));
    assert!(landed);
    assert!(
        head.1 > lost.1,
        "the head stands at {head:?}, the lost store's at {lost:?}"
    );
}
