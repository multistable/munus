// SPDX-License-Identifier: Apache-2.0
//! The leaf `backup`, over a composition of the test's own whose backup writes a few bytes
//! ([`COPIES`]), which the census's world holds too: what its result says of the copy, its draft
//! linked whole at `--to`; and each refusal, which leaves `--to` as it was and no draft beside it.
//! The program's tests copy a real store.

use std::fmt::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use munus_cli::serve::{Asked, Backed, Backing, Head, Migrated, Migrating, Postgres, Stored};
use munus_cli::{Error, Settings, SystemClock, Uncopied, tree_in};
use serde_json::{Value, json};

use crate::census::{census_of, runs_of};
use crate::planted::Failed;
use crate::sessions::{Place, census_tree};

/// What [`COPIES`] writes as its copy.
const COPY: &[u8] = b"a copy of the store\n";

/// A composition whose backup writes [`COPY`] and says one head, `dev` at generation 1 and
/// revision 3, or answers `refused` where it holds one; it counts its backups, and migrates
/// nothing.
pub struct Copies {
    /// How many backups it was asked for.
    asked: AtomicUsize,
    /// What it answers in place of a copy, where it answers one.
    refused: Option<Uncopied>,
}

/// The composition the census's world holds, which copies.
pub static COPIES: Copies = Copies::new(None);

impl Copies {
    /// Returns a composition that answers `refused`, or copies where it is none.
    const fn new(refused: Option<Uncopied>) -> Self {
        Self {
            asked: AtomicUsize::new(0),
            refused,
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
///   the second `copy_unwritten` with `why` `unwritable`; the third `store_unopened`; the fourth
///   `missing_option` naming `--data`;
/// - `seats.txt` holds what it held, and the place holds the names it held, no draft among them.
#[test]
fn a_backup_refused_leaves_to_as_it_was_and_no_draft() -> Result<(), Failed> {
    static COPYING: Copies = Copies::new(None);
    static UNOPENED: Copies = Copies::new(Some(Uncopied::Unopened));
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
    assert_eq!(refused(&unopened).0, json!("store_unopened"));
    assert_eq!(
        refused(&memory),
        (json!("missing_option"), json!({ "option": "--data" }))
    );
    assert_eq!(std::fs::read(place.root().join("seats.txt"))?, seats);
    assert_eq!(names(place.root())?, before);
    Ok(())
}
