// SPDX-License-Identifier: Apache-2.0
//! What the restore refuses, each provoked on a volume in memory: a copy it cannot put back, by
//! each `why` of `copy_unfit`, and a store or an anchor it cannot read or write, by each `why` of
//! `store_unrestored`, each as the system would answer the step.

use std::path::Path;
use std::sync::Arc;

use api_http::HeldClock;
use cli::serve::{FILE, Planned, Restore};
use cli::{Error, Unrestored};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use machine::{Machine, Setting};
use store::Ledger as _;

use super::super::super::clock::{self, Hands};
use super::super::super::kept::{ANCHOR, Disk as _, LEDGER, directory};
use super::super::restored;
use super::volume::{Fails, Volume};
use super::{backup, data, runtime, started};

/// Where the header of a SQLite file keeps its `user_version`, four bytes, the highest first.
const VERSION: std::ops::Range<usize> = 60..64;

/// A check that every plan made again passes.
fn passes(_: &Planned) -> bool {
    true
}

/// Returns a volume that fails as `fails` says, places named for `word`, and the directory `name`
/// on it where a start served, the owner's rule the one act, and a copy of its store taken then.
fn served(word: &str, name: &str, fails: Option<Fails>) -> (Volume, std::path::PathBuf, Vec<u8>) {
    let volume = Volume::new(word, fails);
    let data = data(name);
    let start = started(&volume, &data).unwrap();
    let rule = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
    start.acted("owner", rule);
    drop(start);
    let copy = match fails {
        Some(Fails::Behind | Fails::Unreadable) => Vec::new(),
        _ => backup(&volume, &data),
    };
    (volume, data, copy)
}

/// Returns what the restore of `copy` in `data` of `volume` refuses, as `asked`, as the reason
/// and the `why` the command answers it with.
fn refused(volume: &Volume, data: &Path, copy: &[u8], asked: Restore<'_>) -> (String, String) {
    let error = match restored(volume, data, &data.join(FILE), copy, asked) {
        Ok(restored) => panic!("{restored:?}"),
        Err(error) => error,
    };
    let refusal = error
        .clone()
        .refusal()
        .unwrap_or_else(|| panic!("{error:?}"));
    let reason = serde_json::to_value(refusal.reason()).unwrap();
    let why = refusal.details()["why"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    (reason.as_str().unwrap().to_owned(), why)
}

/// A copy that is no backup of this store, a backup at another version of its schema, or one
/// whose time is past this machine's clock, is refused `copy_unfit` by its `why`, before anything
/// is written.
///
/// Scenario: a directory where a start served; three copies planned there: bytes of text; a
/// backup of the directory whose header's `user_version` is set to 12; and a backup of a store
/// whose held clock stood an hour past the system's when its space was made and its time read.
///
/// Expected behavior:
/// - `other_kind`, `other_release` and `time_ahead`, in order;
/// - `other_release` says the copy holds 12 and this release reads the store's version.
#[test]
fn a_copy_it_cannot_put_back_is_refused_copy_unfit_by_why() {
    let (volume, data, mut older) = served("unfit", "unfit", None);
    older[VERSION].copy_from_slice(&12_u32.to_be_bytes());
    let later = Volume::new("unfit ahead", None);
    let ahead = super::data("ahead");
    let held = Arc::new(HeldClock::new(clock::seconds() + 3_600, || {}));
    let runtime = runtime();
    let kept = directory(&later, &ahead, FILE, Hands::Held(held));
    let (place, anchor, lock) = runtime.block_on(kept).unwrap();
    let setting = Setting::new(
        Space(Name("dev".to_owned())),
        Principal(Name("owner".to_owned())),
    );
    let machine = Machine::new(place.open().unwrap(), anchor, setting);
    runtime.block_on(machine.make()).unwrap();
    runtime.block_on(machine.store().time()).unwrap();
    drop((machine, lock, place));
    let later = backup(&later, &ahead);

    let found: Vec<(String, String)> = [b"no backup".to_vec(), older.clone(), later]
        .iter()
        .map(|copy| refused(&volume, &data, copy, Restore::Plan))
        .collect();
    let release = restored(&volume, &data, &data.join(FILE), &older, Restore::Plan);

    let unfit = |why: &str| ("copy_unfit".to_owned(), why.to_owned());
    assert_eq!(
        found,
        [
            unfit("other_kind"),
            unfit("other_release"),
            unfit("time_ahead")
        ]
    );
    assert_eq!(
        release,
        Err(Error::Unrestored(Some(Unrestored::OtherRelease {
            holds: 12,
            reads: store_embedded::schema()
        })))
    );
}

/// A store at a version before this release's, a lock a start holds, a store this user cannot
/// read, and a directory this user cannot write in are each refused `store_unrestored`, by its
/// `why`.
///
/// Scenario: four directories where a start served, each on a volume of its own, with a copy of
/// the first's store: one whose ledger answers that it is at a version before this release's,
/// planned; one whose token's lock another holds, planned; one whose ledger cannot be read,
/// planned; and one that holds nothing, where no ledger can be made, applied.
///
/// Expected behavior:
/// - `behind`, `locked`, `unreadable` and `unwritten`, in order.
#[test]
fn a_store_it_cannot_read_or_write_is_refused_store_unrestored_by_why() {
    let (_, _, copy) = served("unrestored copy", "copied", None);
    let unwritten = Volume::new("unwritten", Some(Fails::Unwritten));
    let found = [
        (Fails::Behind, Restore::Plan),
        (Fails::Locked, Restore::Plan),
        (Fails::Unreadable, Restore::Plan),
    ]
    .into_iter()
    .map(|(fails, asked)| {
        let word = format!("unrestored {fails:?}");
        let (volume, data, _) = served(&word, &word, Some(fails));
        refused(&volume, &data, &copy, asked)
    })
    .chain([refused(
        &unwritten,
        &data("unwritten"),
        &copy,
        Restore::Apply(&passes),
    )])
    .collect::<Vec<_>>();

    let unrestored = |why: &str| ("store_unrestored".to_owned(), why.to_owned());
    assert_eq!(
        found,
        [
            unrestored("behind"),
            unrestored("locked"),
            unrestored("unreadable"),
            unrestored("unwritten"),
        ]
    );
}

/// An apply where no store stands, on a volume with no room for the ledger it drafts, is refused
/// `store_unrestored` `full`, and leaves no ledger and no anchor.
///
/// Scenario: a copy of a store where a start served, applied in a directory that holds nothing,
/// on a volume that answers that it has no room for a new ledger.
///
/// Expected behavior:
/// - `full`;
/// - the directory holds no `ledger` and no `anchor`.
#[test]
fn an_apply_on_a_full_volume_is_refused_store_unrestored_full() {
    let (_, _, copy) = served("full copy", "full copy", None);
    let volume = Volume::new("full", Some(Fails::Full));
    let data = data("full");

    let found = refused(&volume, &data, &copy, Restore::Apply(&passes));
    let left = [LEDGER, ANCHOR].map(|file| volume.holds(&data.join(file)).unwrap());

    assert_eq!(found, ("store_unrestored".to_owned(), "full".to_owned()));
    assert_eq!(left, [false, false]);
}
