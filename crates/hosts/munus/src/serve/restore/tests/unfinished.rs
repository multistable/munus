// SPDX-License-Identifier: Apache-2.0
//! A restore stopped after a write by a refusal: the refusal says `store_unrestored` with its
//! `why`, and planning and applying again finishes the restore.

use cli::serve::{FILE, Planned, Restore, Restored};
use cli::{Error, Unrestored};

use super::super::super::kept::{ANCHOR, LEDGER};
use super::super::restored;
use super::volume::Fails;
use super::{Next, Served, next, served};

/// A check that every plan made again passes.
fn passes(_: &Planned) -> bool {
    true
}

/// Returns what the restore of `served`'s copy answers, as `asked`.
fn asked(served: &Served, asked: Restore<'_>) -> Result<Restored, Error> {
    let lock = served.data.join(FILE);
    restored(&served.volume, &served.data, &lock, &served.copy, asked)
}

/// Returns the plan of the restore of `served`'s copy, as it stands.
fn planned(served: &Served) -> Planned {
    match asked(served, Restore::Plan) {
        Ok(Restored::Planned(planned)) => planned,
        other => panic!("{other:?}"),
    }
}

/// An apply refused after the port's restore landed is `store_unrestored` by its `why`; a plan
/// made after it shows the store at the era the apply began, and an apply of that plan finishes.
///
/// Scenario: a directory served to its third generation, its copy, and the directory served on
/// (`served`), its anchor taken away; the volume has no room for a new anchor. The copy is
/// applied; then the volume has room again, the copy is planned, applied, and the directory
/// started.
///
/// Expected behavior:
/// - the first apply is refused `store_unrestored` with `why` `full`, the store at the era it
///   began, 3;
/// - the plan made after it shows the store standing at the era 3 and no anchor, and begins the
///   era 4;
/// - the apply of that plan makes the anchor, and the next start serves past the copy's tasks.
#[test]
fn an_apply_refused_after_the_port_s_restore_is_finished_by_planning_and_applying_again() {
    let served = served("unanchored", "unanchored");
    served.volume.removed(&served.data.join(ANCHOR));
    served.volume.failing(Some(Fails::Unanchored));

    let refused = asked(&served, Restore::Apply(&passes));
    served.volume.failing(None);
    let plan = planned(&served);
    let applied = asked(&served, Restore::Apply(&passes));
    let next = next(&served);

    assert_eq!(refused, Err(Error::Unrestored(Some(Unrestored::Full))));
    assert_eq!(
        (
            plan.store.as_ref().map(|store| store.era),
            plan.anchored,
            plan.begins
        ),
        (Some(3), false, 4)
    );
    let Ok(Restored::Applied(put)) = applied else {
        panic!("{applied:?}");
    };
    assert_eq!((put.store.era, put.made), (4, true));
    assert_eq!(next, Next::Serves);
}

/// An apply where no ledger stands, refused after the port's restore landed in its draft, is
/// `store_unrestored` by its `why`, leaves no ledger, and planning and applying again finishes it.
///
/// Scenario: a directory served as `served` serves one, its ledger taken away beside its anchor
/// at the era 2; the volume cannot move a draft into place. The copy is applied; then the volume
/// moves again, the copy is planned, applied, and the directory started.
///
/// Expected behavior:
/// - the first apply is refused `store_unrestored` with `why` `unwritten`, and no ledger stands;
/// - the plan made after it shows no store, and begins the era 3;
/// - the apply of that plan puts the copy back at the era 3, and the next start serves past the
///   copy's tasks.
#[test]
fn an_apply_refused_before_its_draft_is_moved_is_finished_by_planning_and_applying_again() {
    let served = served("unmoved", "unmoved");
    served.volume.removed(&served.data.join(LEDGER));
    served.volume.failing(Some(Fails::Unmoved));

    let refused = asked(&served, Restore::Apply(&passes));
    let ledger = super::super::super::kept::Disk::holds(&served.volume, &served.data.join(LEDGER));
    served.volume.failing(None);
    let plan = planned(&served);
    let applied = asked(&served, Restore::Apply(&passes));
    let next = next(&served);

    assert_eq!(refused, Err(Error::Unrestored(Some(Unrestored::Unwritten))));
    assert!(!ledger.unwrap());
    assert_eq!((plan.store.is_none(), plan.begins), (true, 3));
    let Ok(Restored::Applied(put)) = applied else {
        panic!("{applied:?}");
    };
    assert_eq!(put.store.era, 3);
    assert_eq!(next, Next::Serves);
}
