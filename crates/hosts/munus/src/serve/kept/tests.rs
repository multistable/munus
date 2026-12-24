// SPDX-License-Identifier: Apache-2.0
//! Where a start keeps its store and its anchor, through a disk that the test answers: each step
//! in the data directory failed in turn as what it calls names it, a full volume, a file at another
//! version or another cause; and what a store that fails is, by where it is kept.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cli::serve::{FILE, Storage};
use cli::{Ahead, AheadOf, Error, Unstarted};
use store::MemoryAnchor;

use super::super::clock::Hands;
use super::disk::{anchored, stored};
use super::{Disk, Locked, Place, Unopened, directory, memory, stepped, unserved};

/// A step of a start in its data directory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Opening the anchor made before.
    AnchorOpened,
    /// Making the anchor.
    AnchorMade,
    /// Making the ledger's draft.
    LedgerMade,
    /// Moving the draft to the ledger's place.
    Moved,
    /// Flushing the directory.
    Flushed,
    /// Opening the ledger, which writes its log.
    LedgerOpened,
}

/// How a step fails: as a crate names it, or as the system answers a move or a flush.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fails {
    /// As the store's or the anchor's crate names it.
    Named(Unopened),
    /// As the system answers.
    Said(ErrorKind),
}

/// What the data directory holds before the start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holds {
    /// Nothing: the start makes the anchor and the ledger.
    Nothing,
    /// An anchor and a ledger that an earlier start made.
    Both,
}

/// A data directory whose disk fails one step as `fails` says; every other step goes as it would.
struct Failing {
    /// What the directory holds.
    holds: Holds,
    /// The step that fails.
    step: Step,
    /// How it fails.
    fails: Fails,
}

impl Failing {
    /// Returns how `step` fails, where it is the one that does: what its crate names.
    fn named(&self, step: Step) -> Result<(), Unopened> {
        match self.fails {
            Fails::Named(unopened) if step == self.step => Err(unopened),
            Fails::Named(_) | Fails::Said(_) => Ok(()),
        }
    }

    /// Returns how `step` fails, where it is the one that does: what the system answers.
    fn said(&self, step: Step) -> io::Result<()> {
        match self.fails {
            Fails::Said(kind) if step == self.step => Err(kind.into()),
            Fails::Said(_) | Fails::Named(_) => Ok(()),
        }
    }
}

impl Disk for Failing {
    type Anchor = MemoryAnchor;

    fn lock(&self, _: &Path) -> io::Result<Locked> {
        Ok(Locked(None))
    }

    fn try_lock(&self, _: &Path) -> io::Result<Option<Locked>> {
        Ok(Some(Locked(None)))
    }

    fn holds(&self, path: &Path) -> io::Result<bool> {
        let kept = path.ends_with("anchor") || path.ends_with("ledger");
        Ok(self.holds == Holds::Both && kept)
    }

    fn anchor_at(&self, _: &Path) -> Result<MemoryAnchor, Unopened> {
        self.named(Step::AnchorOpened)?;
        Ok(MemoryAnchor::new())
    }

    fn anchor_made(&self, _: &Path) -> Result<MemoryAnchor, Unopened> {
        self.named(Step::AnchorMade)?;
        Ok(MemoryAnchor::new())
    }

    fn remove(&self, _: &Path) -> io::Result<()> {
        Ok(())
    }

    fn ledger_made(&self, _: &Path, _: &Hands) -> Result<(), Unopened> {
        self.named(Step::LedgerMade)
    }

    fn moved(&self, _: &Path, _: &Path) -> io::Result<()> {
        self.said(Step::Moved)
    }

    fn flushed(&self, _: &Path) -> io::Result<()> {
        self.said(Step::Flushed)
    }

    fn ledger_at(&self, _: &Path, hands: Hands) -> Result<Place, Unopened> {
        self.named(Step::LedgerOpened)?;
        let name = format!("kept {:?} {:?} {:?}", self.holds, self.step, self.fails);
        memory(&name, hands)
            .map(|(place, _)| place)
            .map_err(|_| Unopened::Other)
    }

    fn ledger_standing(&self, path: &Path, hands: Hands) -> Result<Place, Unopened> {
        self.ledger_at(path, hands)
    }
}

/// Returns what a start on a data directory that holds `holds` comes to where `step` fails as
/// `fails` says.
fn kept(holds: Holds, step: Step, fails: Fails) -> Option<Error> {
    let disk = Failing { holds, step, fails };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime
        .block_on(directory(&disk, Path::new("kept"), FILE, Hands::System))
        .err()
}

/// A full volume, as a step that fails answers it.
const FULL: Option<Error> = Some(Error::Unstarted(Unstarted::Full));

/// A store or an anchor at another version, as a step that fails answers it.
const VERSION: Option<Error> = Some(Error::Unstarted(Unstarted::Version));

/// A store or an anchor not opened, as a step that fails answers it.
const UNOPENED: Option<Error> = Some(Error::Unstarted(Unstarted::Unopened));

/// Each case of a step that fails: what the directory holds, the step, how it fails, and what the
/// start comes to.
const CASES: [(Holds, Step, Fails, Option<Error>); 15] = [
    (
        Holds::Nothing,
        Step::AnchorMade,
        Fails::Named(Unopened::Full),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::AnchorMade,
        Fails::Named(Unopened::Other),
        UNOPENED,
    ),
    (
        Holds::Nothing,
        Step::LedgerMade,
        Fails::Named(Unopened::Full),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::LedgerMade,
        Fails::Named(Unopened::Other),
        UNOPENED,
    ),
    (
        Holds::Nothing,
        Step::LedgerOpened,
        Fails::Named(Unopened::Full),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::Moved,
        Fails::Said(ErrorKind::StorageFull),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::Moved,
        Fails::Said(ErrorKind::QuotaExceeded),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::Moved,
        Fails::Said(ErrorKind::PermissionDenied),
        UNOPENED,
    ),
    (
        Holds::Nothing,
        Step::Flushed,
        Fails::Said(ErrorKind::StorageFull),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::Flushed,
        Fails::Said(ErrorKind::QuotaExceeded),
        FULL,
    ),
    (
        Holds::Nothing,
        Step::Flushed,
        Fails::Said(ErrorKind::PermissionDenied),
        UNOPENED,
    ),
    (
        Holds::Both,
        Step::AnchorOpened,
        Fails::Named(Unopened::Version),
        VERSION,
    ),
    (
        Holds::Both,
        Step::AnchorOpened,
        Fails::Named(Unopened::Other),
        UNOPENED,
    ),
    (
        Holds::Both,
        Step::LedgerOpened,
        Fails::Named(Unopened::Version),
        VERSION,
    ),
    (
        Holds::Both,
        Step::LedgerOpened,
        Fails::Named(Unopened::Other),
        UNOPENED,
    ),
];

/// Each step in the data directory answers what failed as what it calls names it: a full volume
/// or quota, a store or an anchor at another version, or else a store or an anchor not opened.
///
/// Scenario: starts on a data directory whose disk fails one step in turn. On an empty directory:
/// making the anchor, making the ledger's draft and opening the ledger, each as its crate names a
/// full volume and as it names another cause; moving the draft and flushing the directory, each as
/// the system answers a full volume, a spent quota and no permission. On a directory that holds an
/// anchor and a ledger: opening the anchor and opening the ledger, each as its crate names another
/// version and another cause, as a ledger that is no database is.
///
/// Expected behavior:
/// - each full volume or spent quota is `Unstarted::Full`, refused `volume_full`;
/// - each other version is `Unstarted::Version`, refused `store_unopened`;
/// - each other cause is `Unstarted::Unopened`, refused `store_unopened`.
#[test]
fn each_step_answers_what_failed_as_what_it_calls_names_it() {
    let cases = CASES;

    let came: Vec<Option<Error>> = cases
        .iter()
        .map(|(holds, step, fails, _)| kept(*holds, *step, *fails))
        .collect();

    let expected: Vec<Option<Error>> = cases.iter().map(|case| case.3.clone()).collect();
    assert_eq!(came, expected);
}

/// A store that fails is a fault of the program in memory, and in a data directory the step's own
/// reason.
///
/// Scenario: a space not made, `Unstarted::Unmade`, where the start keeps what it serves in
/// memory, and in the directory `kept`.
///
/// Expected behavior:
/// - in memory, it is `Unstarted::Unrun`;
/// - in the directory, it is `Unstarted::Unmade`.
#[test]
fn a_store_that_fails_is_a_fault_in_memory_and_in_a_directory_its_own() {
    let directory = Storage::Directory(PathBuf::from("kept"));

    let in_memory = unserved(&Storage::Memory, Unstarted::Unmade);
    let in_a_directory = unserved(&directory, Unstarted::Unmade);

    assert_eq!(
        (in_memory, in_a_directory),
        (Unstarted::Unrun, Unstarted::Unmade)
    );
}

/// The system's disk keeps each cause that the store's and the anchor's crates name: a full
/// volume, another version, and the rest as another cause.
///
/// Scenario: each way the store's crate says a file was not made or opened, a full volume, a
/// schema at version 99 where it reads 12, one at 11, a setting not taken and a store it could not
/// reach; and each way the anchor's crate says it, a full volume, a format of 2 where it reads 1,
/// one of 1 where it reads 2, and a file that holds no anchor.
///
/// Expected behavior:
/// - the store's are, in order, `Full`, `Ahead` of its schema for a later version, `Version` for
///   an earlier one, `Other` and `Other`;
/// - the anchor's are, in order, `Full`, `Ahead` of the anchor for a later version, `Version` for
///   an earlier one, and `Other`.
#[test]
fn the_system_s_disk_keeps_each_cause_the_crates_name() {
    let setting = store_embedded::Unopened::Setting {
        setting: "journal_mode",
        answered: "delete".to_owned(),
        given: "wal".to_owned(),
    };
    let store_causes = [
        store_embedded::Unopened::Full,
        store_embedded::Unopened::Version {
            holds: 99,
            reads: 12,
        },
        store_embedded::Unopened::Version {
            holds: 11,
            reads: 12,
        },
        setting,
        store_embedded::Unopened::Store(store::Error::Unavailable),
    ];
    let anchor_causes = [
        anchor_file::Unopened::Full,
        anchor_file::Unopened::Version { holds: 2, reads: 1 },
        anchor_file::Unopened::Version { holds: 1, reads: 2 },
        anchor_file::Unopened::Anchor(store::Error::Unreadable),
    ];

    let stored: Vec<Unopened> = store_causes.iter().map(stored).collect();
    let anchored: Vec<Unopened> = anchor_causes.iter().map(anchored).collect();

    assert_eq!(
        stored,
        [
            Unopened::Full,
            Unopened::Ahead(Ahead {
                of: AheadOf::Schema,
                holds: Some(99),
                reads: 12
            }),
            Unopened::Version,
            Unopened::Other,
            Unopened::Other
        ]
    );
    assert_eq!(
        anchored,
        [
            Unopened::Full,
            Unopened::Ahead(Ahead {
                of: AheadOf::Anchor,
                holds: Some(2),
                reads: 1
            }),
            Unopened::Version,
            Unopened::Other
        ]
    );
}

/// A full volume at a later step of a start is `volume_full`, as the store or the anchor names it,
/// and any other failure there the step's own reason.
///
/// Scenario: a later step of a start, the handles' opening and the space's making, failed with a
/// full volume as SQLite names it, as the file system names it under the anchor, with each other
/// cause of a store that cannot be used, and with each other member of the store's error.
///
/// Expected behavior:
/// - each full volume is `Unstarted::Full`, refused `volume_full`;
/// - every other failure is the step's own reason, `Unopened` and `Unmade` alike.
#[test]
fn a_full_volume_at_a_later_step_is_volume_full_and_any_other_failure_the_step_s_own() {
    let full = [
        store::Cause::Full(store::Code::Sqlite("SQLITE_FULL")),
        store::Cause::Full(store::Code::Sqlite("SQLITE_IOERR_SHMSIZE")),
        store::Cause::Full(store::Code::System(ErrorKind::StorageFull)),
    ]
    .map(store::Error::Unusable);
    let others: Vec<store::Error> = (store::Cause::ALL.iter())
        .filter(|cause| !matches!(cause, store::Cause::Full(_)))
        .map(|cause| store::Error::Unusable(*cause))
        .chain(
            store::Error::ALL
                .iter()
                .copied()
                .filter(|error| !full.contains(error)),
        )
        .filter(|error| !matches!(error, store::Error::Unusable(store::Cause::Full(_))))
        .collect();

    let steps = [Unstarted::Unopened, Unstarted::Unmade];
    let at_full: Vec<Unstarted> = (steps.iter())
        .flat_map(|step| full.iter().map(|error| stepped(error, *step)))
        .collect();
    let at_others: Vec<(Unstarted, Unstarted)> = (steps.iter())
        .flat_map(|step| others.iter().map(|error| (*step, stepped(error, *step))))
        .collect();

    assert_eq!(at_full, [Unstarted::Full; 6]);
    assert!(
        at_others.iter().all(|(step, reason)| step == reason),
        "{at_others:?}"
    );
    assert_eq!(at_others.len(), 2 * (5 + 14));
}
