// SPDX-License-Identifier: Apache-2.0
//! The leaf `backup`, over a composition of the test's own whose backup writes a few bytes
//! ([`COPIES`]), which the census's world holds too: what its result says of the copy, its draft
//! linked whole at `--to`; and each refusal, which leaves `--to` as it was and no draft beside it:
//! a file that comes at `--to` while the copy is written among them, and a store that cannot be
//! read for its copy, answered as the backup's own refusal.
//! The program's tests copy a real store.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use munus_cli::serve::{
    Asked, Backed, Backing, Head, Lost, Migrated, Migrating, Planned, Postgres, PutBack, Restore,
    Restored, Restoring, Standing, Stored,
};
use munus_cli::{Error, Settings, SystemClock, Uncopied, tree_in};
use serde_json::{Value, json};

use crate::census::{census_of, runs_of};
use crate::planted::Failed;
use crate::sessions::{Place, census_tree};

/// What [`COPIES`] writes as its copy.
const COPY: &[u8] = b"a copy of the store\n";

/// What another writer puts at a copy's path while the copy is written.
const ARRIVED: &[u8] = b"another's file\n";

/// A composition whose backup writes [`COPY`] and says one head, `dev` at generation 1 and
/// revision 3, or answers `refused` where it holds one; it counts its backups, and migrates
/// nothing. Where it is given a path in `arriving`, its backup first makes a file there holding
/// [`ARRIVED`], as another writer would while the copy is written.
pub struct Copies {
    /// How many backups it was asked for.
    asked: AtomicUsize,
    /// What it answers in place of a copy, where it answers one.
    refused: Option<Uncopied>,
    /// Where another writer makes a file as the copy is written, where it is given one.
    arriving: OnceLock<PathBuf>,
}

/// The composition the census's world holds, which copies.
pub static COPIES: Copies = Copies::new(None);

impl Copies {
    /// Returns a composition that answers `refused`, or copies where it is none.
    const fn new(refused: Option<Uncopied>) -> Self {
        Self {
            asked: AtomicUsize::new(0),
            refused,
            arriving: OnceLock::new(),
        }
    }
}

impl Backing for Copies {
    fn backup(
        &self,
        _: Stored<'_>,
        into: &mut (dyn std::io::Write + Send),
    ) -> Result<Backed, Error> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if let Some(arriving) = self.arriving.get() {
            std::fs::write(arriving, ARRIVED)?;
        }
        if let Some(refused) = self.refused {
            return Err(Error::Uncopied(Some(refused)));
        }
        into.write_all(COPY)?;
        Ok(Backed {
            heads: vec![Head {
                space: "dev".to_owned(),
                generation: 1,
                revision: 3,
            }],
        })
    }
}

/// Puts nothing back: answers a plan of the store at the era 0, its head `dev` at generation 1 and
/// revision 6, and the copy's at revision 4, and applies whatever digest it is named, so that the
/// census runs each example of `restore` to its result. `restore`'s own tests check the digest.
impl Restoring for Copies {
    fn restore(
        &self,
        _: &std::path::Path,
        _: &std::path::Path,
        _: &[u8],
        asked: Restore<'_>,
    ) -> Result<Restored, Error> {
        let head = |revision| Head {
            space: "dev".to_owned(),
            generation: 1,
            revision,
        };
        Ok(match asked {
            Restore::Plan => Restored::Planned(Planned {
                store: Some(Standing {
                    era: 0,
                    heads: vec![head(6)],
                }),
                copy: vec![head(4)],
                lost: vec![Lost {
                    space: "dev".to_owned(),
                    entries: 2,
                }],
                anchored: true,
                raises: Vec::new(),
                begins: 1,
            }),
            Restore::Apply(_) => Restored::Applied(PutBack {
                store: Standing {
                    era: 1,
                    heads: vec![head(4)],
                },
                made: false,
                raised: Vec::new(),
            }),
        })
    }
}

impl Migrating for Copies {
    fn migrate(&self, _: &Postgres, _: Asked) -> Result<Migrated, Error> {
        Err(Error::Unmigrated)
    }
}

/// Returns the output of `munus <line>` in `place`'s world over `composition`, as JSON.
fn answered(place: &Place, composition: &'static Copies, line: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = line.iter().map(|word| (*word).to_owned()).collect();
    let tree = tree_in(place.world(&[]).serving(composition))?;
    let answered = munus_cli::answer(&tree, &words, &Settings::default(), &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// Returns the names in `directory`, sorted.
fn names(directory: &Path) -> Result<Vec<String>, Failed> {
    let mut names = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(names)
}

/// The census runs every line of `backup` and finds nothing.
///
/// Scenario: the census of the leaf `backup` of the program's tree alone, in the census's world,
/// whose composition copies: its example within its limit and past it, under a value of
/// `MUNUS_OUTPUT` that is not understood, its help, the six lines it states will refuse and the
/// reader's own refusals made from its declaration.
///
/// Expected behavior:
/// - the census ran at least ten lines of `backup`;
/// - it finds nothing of `backup`.
#[test]
fn the_census_runs_every_line_of_backup_and_finds_nothing() -> Result<(), Failed> {
    // Each in a place of its own: a census's example writes its copy, which a second run of the
    // same example in that place would find there.
    let backup = |path: &str| path == "backup";
    let ran = runs_of(&census_tree()?, backup).len();
    let found = census_of(&census_tree()?, backup);
    assert!(ran >= 10, "{ran}");
    assert_eq!(found, Vec::new());
    Ok(())
}

/// A backup writes its copy whole at `--to`, owner only, and says its length, its SHA-256 digest
/// and each space's head.
///
/// Scenario: a place whose data directory holds a token; `munus backup --data data --to
/// ledger.copy` over a composition that copies.
///
/// Expected behavior:
/// - the result, asserted whole, names the directory's storage, `ledger.copy`, 20 bytes, the
///   digest of the bytes written and the head `dev` at generation 1 and revision 3;
/// - `ledger.copy` holds the bytes written, with the mode `0600`;
/// - the place holds no draft beside it.
#[test]
fn a_backup_writes_its_copy_whole_at_to_and_says_its_length_digest_and_heads() -> Result<(), Failed>
{
    static ONE: Copies = Copies::new(None);
    let place = Place::new("backup-copied")?;
    let before = names(place.root())?;

    let said = answered(
        &place,
        &ONE,
        &["backup", "--data", "data", "--to", "ledger.copy"],
    )?;

    let copy = place.root().join("ledger.copy");
    let digest = (hmac_sha256::Hash::hash(COPY).iter()).fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    });
    assert_eq!(
        said["result"],
        json!({ "backup": {
            "storage": "directory",
            "to": "ledger.copy",
            "bytes": COPY.len(),
            "sha256": digest,
            "heads": [{ "space": "dev", "generation": 1, "revision": 3 }]
        } }),
        "{said}"
    );
    assert_eq!(std::fs::read(&copy)?, COPY);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            std::fs::metadata(&copy)?.permissions().mode() & 0o777,
            0o600
        );
    }
    let mut after = before;
    after.push("ledger.copy".to_owned());
    after.sort();
    assert_eq!(names(place.root())?, after);
    Ok(())
}

/// A backup is refused where something is at `--to`, where its directory is missing, and where
/// the store cannot be opened, each leaving the place as it was; and without `--data`, where a
/// store in memory is no other process's to copy.
///
/// Scenario: a place; `munus backup --data data` with `--to seats.txt`, a file there; with `--to
/// missing/ledger.copy`, in no directory; with `--to ledger.copy` over a composition that answers
/// that the store cannot be opened; and `munus backup --to ledger.copy` with no `--data`.
///
/// Expected behavior:
/// - the first is `copy_unwritten` with `why` `exists`, and the composition was asked for nothing;
///   the second `copy_unwritten` with `why` `unwritable`; the third `store_uncopied` with `why`
///   `none`; the fourth
///   `missing_option` naming `--data`;
/// - `seats.txt` holds what it held, and the place holds the names it held, no draft among them.
#[test]
fn a_backup_refused_leaves_to_as_it_was_and_no_draft() -> Result<(), Failed> {
    static COPYING: Copies = Copies::new(None);
    static UNOPENED: Copies = Copies::new(Some(Uncopied::Absent));
    let place = Place::new("backup-refused")?;
    let (before, seats) = (
        names(place.root())?,
        std::fs::read(place.root().join("seats.txt"))?,
    );
    let line = |to: &'static str| ["backup", "--data", "data", "--to", to];

    let exists = answered(&place, &COPYING, &line("seats.txt"))?;
    let asked = COPYING.asked.load(Ordering::SeqCst);
    let unwritable = answered(&place, &COPYING, &line("missing/ledger.copy"))?;
    let unopened = answered(&place, &UNOPENED, &line("ledger.copy"))?;
    let memory = answered(&place, &COPYING, &["backup", "--to", "ledger.copy"])?;

    let refused = |said: &Value| {
        let details = &said["error"]["details"];
        (said["error"]["reason"].clone(), details.clone())
    };
    assert_eq!(
        refused(&exists),
        (json!("copy_unwritten"), json!({ "why": "exists" }))
    );
    assert_eq!(asked, 0);
    assert_eq!(
        refused(&unwritable),
        (json!("copy_unwritten"), json!({ "why": "unwritable" }))
    );
    assert_eq!(
        refused(&unopened),
        (json!("store_uncopied"), json!({ "why": "none" }))
    );
    assert_eq!(
        refused(&memory),
        (json!("missing_option"), json!({ "option": "--data" }))
    );
    assert_eq!(std::fs::read(place.root().join("seats.txt"))?, seats);
    assert_eq!(names(place.root())?, before);
    Ok(())
}

/// A file that comes at `--to` while the copy is written is never written over: the copy is
/// refused, and the file holds what it held.
///
/// Scenario: a place; `munus backup --data data --to ledger.copy` over a composition that, as it
/// writes the copy, makes a file at `ledger.copy`, as another writer would after the backup found
/// nothing there.
///
/// Expected behavior:
/// - the backup is refused `copy_unwritten`, with `why` `exists`;
/// - `ledger.copy` holds the other writer's bytes, and the place holds no draft.
#[test]
fn a_file_that_comes_at_to_while_the_copy_is_written_is_never_written_over() -> Result<(), Failed> {
    static RACED: Copies = Copies::new(None);
    let place = Place::new("backup-raced")?;
    let copy = place.root().join("ledger.copy");
    RACED
        .arriving
        .set(copy.clone())
        .map_err(|_| Failed::from("set twice"))?;
    let mut before = names(place.root())?;

    let said = answered(
        &place,
        &RACED,
        &["backup", "--data", "data", "--to", "ledger.copy"],
    )?;

    assert_eq!(said["error"]["reason"], json!("copy_unwritten"), "{said}");
    assert_eq!(said["error"]["details"], json!({ "why": "exists" }));
    assert_eq!(std::fs::read(&copy)?, ARRIVED);
    before.push("ledger.copy".to_owned());
    before.sort();
    assert_eq!(names(place.root())?, before);
    Ok(())
}

/// A store that cannot be read for its copy is refused as the backup's own, by why, whose fix
/// moves no store: it never asks for a migration or a start, which would make a store, or move it
/// forward, before it is copied.
///
/// Scenario: a place; `munus backup --data data --to ledger.copy` over four compositions, which
/// answer in turn that there is no store, that it is at an earlier version, that a later release
/// wrote it, and that it cannot be read.
///
/// Expected behavior:
/// - each is refused `store_uncopied`, with `why` `none`, `behind`, `ahead` and `unreadable`;
/// - each fix names `--data` and the release that serves the store, and asks for no `munus
///   migrate` and no start;
/// - the place holds no copy and no draft.
#[test]
fn a_store_that_cannot_be_read_is_the_backup_s_own_refusal_whose_fix_moves_no_store()
-> Result<(), Failed> {
    static ABSENT: Copies = Copies::new(Some(Uncopied::Absent));
    static BEHIND: Copies = Copies::new(Some(Uncopied::Behind));
    static AHEAD: Copies = Copies::new(Some(Uncopied::Ahead));
    static UNREADABLE: Copies = Copies::new(Some(Uncopied::Unreadable));
    let place = Place::new("backup-uncopied")?;
    let before = names(place.root())?;
    let line = ["backup", "--data", "data", "--to", "ledger.copy"];

    let mut said = Vec::new();
    for composition in [&ABSENT, &BEHIND, &AHEAD, &UNREADABLE] {
        said.push(answered(&place, composition, &line)?);
    }

    let whys: Vec<(Value, Value)> = (said.iter())
        .map(|said| {
            (
                said["error"]["reason"].clone(),
                said["error"]["details"]["why"].clone(),
            )
        })
        .collect();
    let uncopied = |why: &str| (json!("store_uncopied"), json!(why));
    assert_eq!(
        whys,
        [
            uncopied("none"),
            uncopied("behind"),
            uncopied("ahead"),
            uncopied("unreadable")
        ]
    );
    for said in &said {
        let fix = said["fix"].as_str().unwrap_or_default().to_lowercase();
        assert!(fix.contains("`--data`"), "{fix}");
        assert!(fix.contains("the release that serves it"), "{fix}");
        for move_ in ["munus migrate", "start again", "start the", "then start"] {
            assert!(!fix.contains(move_), "{move_}: {fix}");
        }
    }
    assert_eq!(names(place.root())?, before);
    Ok(())
}

/// A copy's path in the data directory is refused before anything is read, as a value outside
/// what `--to` takes, whose `expected` names a path outside it.
///
/// Scenario: a place; `munus backup --data data --to data/ledger-wal`, the name of the store's
/// log, over a composition that copies.
///
/// Expected behavior:
/// - the backup is refused `invalid_value` of `--to`, the value as given, `expected` naming a
///   path outside the data directory `data`;
/// - the composition was asked for nothing, and the place holds the names it held.
#[test]
fn a_copy_s_path_in_the_data_directory_is_refused_before_anything_is_read() -> Result<(), Failed> {
    static INSIDE: Copies = Copies::new(None);
    let place = Place::new("backup-inside")?;
    let before = (names(place.root())?, names(&place.root().join("data"))?);

    let said = answered(
        &place,
        &INSIDE,
        &["backup", "--data", "data", "--to", "data/ledger-wal"],
    )?;

    assert_eq!(said["error"]["reason"], json!("invalid_value"), "{said}");
    assert_eq!(
        said["error"]["details"],
        json!({
            "option": "--to",
            "value": "data/ledger-wal",
            "expected": "a path outside the data directory `data`"
        })
    );
    assert_eq!(INSIDE.asked.load(Ordering::SeqCst), 0);
    let after = (names(place.root())?, names(&place.root().join("data"))?);
    assert_eq!(after, before);
    Ok(())
}
