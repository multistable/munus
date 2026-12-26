// SPDX-License-Identifier: Apache-2.0
//! The two faults that no line of a leaf provokes, held once, here: a fault
//! of the program, which prints `internal_error`, and a write that fails;
//! the note of a refusal that a leaf met, which names that leaf; and the
//! census's own reading of a line.

use std::io::Write;
use std::os::unix::fs::PermissionsExt as _;

use munus_cli::serve::{
    Asked, Backed, Backing, Migrated, Migrating, Postgres, Restore, Restored, Restoring, Stored,
};
use munus_cli::{
    Ahead, AheadOf, Colour, Ran, Settings, Streams, SystemClock, SystemPlane, SystemRandom, Tree,
    World,
};
use serde_json::{Map, Value, json};

use crate::census::words_of;
use crate::config::fresh;
use crate::planted::{Failed, planted, with};

/// Meets a fault of the program.
fn faulty(_: &Tree, _: Map<String, Value>) -> Ran {
    Err(munus_cli::Error::Json)
}

/// Returns what the outermost writer gives for `words` on `tree`: its status, standard output and standard error.
fn written(tree: Result<&Tree, munus_cli::Error>, words: &[&str]) -> (u8, String, String) {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut streams = Streams::new((&mut out, Colour::Off), (&mut err, Colour::Off));
    let status = munus_cli::run(
        tree,
        &words,
        &Settings::default(),
        &SystemClock,
        &mut streams,
    );
    (
        status,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

/// `--version` is a fault of the program where its host states no version.
///
/// Scenario: the outermost writer, `cli::run`, given `--version` on the tree of a world whose host
/// states no version.
///
/// Expected behavior:
/// - it exits 1 and prints one line, whose command is `describe`, its reason `internal_error` and
///   its `args` the option;
/// - its first next action is the literal retry, `munus --version`;
/// - standard error is asserted whole, one line, which says that the program's host states no
///   version of it.
#[test]
fn a_host_that_states_no_version_is_a_fault_of_the_program() -> Result<(), Failed> {
    let (status, out, err) = written(Ok(&munus_cli::tree()?), &[munus_cli::VERSION]);

    let line: Value = serde_json::from_str(out.trim_end())?;
    assert_eq!((status, out.matches('\n').count()), (1, 1));
    assert_eq!(
        (&line["command"], &line["error"]["reason"], &line["args"]),
        (
            &json!("describe"),
            &json!("internal_error"),
            &json!({ "version": true })
        )
    );
    assert_eq!(line["next_actions"][0]["command"], "munus --version");
    assert_eq!(
        err,
        "note: `munus` stopped on a fault of its own: the program's host states no version of it.\n"
    );
    Ok(())
}

/// A fault of the program prints `internal_error` and exits 1.
///
/// Scenario: the outermost writer, `cli::run`, given two lines: `faulty qqq`, on the program's
/// tree with one more leaf, `faulty`, whose run meets a fault, a value that did not become
/// JSON; and `describe`, where the tree itself could not be made.
///
/// Expected behavior:
/// - `faulty qqq` exits 1 and prints one line on standard output;
/// - that line's command is `faulty`, its reason `internal_error` and its `args` the name
///   `qqq`;
/// - its first next action is the literal retry, `munus faulty qqq`;
/// - standard error is asserted whole, one line: ``note: `munus` stopped on a fault of its own:
///   a value did not become JSON, or the JSON did not become a value.``;
/// - `describe` with no tree exits 1, with the command `munus` and no `args`.
#[test]
fn a_fault_of_the_program_prints_internal_error_and_exits_one() -> Result<(), Failed> {
    let tree = with(planted("faulty", faulty)?)?;
    let (status, out, err) = written(Ok(&tree), &["faulty", "qqq"]);
    let line: Value = serde_json::from_str(out.trim_end())?;
    assert_eq!((status, out.matches('\n').count()), (1, 1));
    assert_eq!(
        (&line["command"], &line["error"]["reason"], &line["args"]),
        (
            &json!("faulty"),
            &json!("internal_error"),
            &json!({ "name": "qqq" })
        )
    );
    assert_eq!(line["next_actions"][0]["command"], "munus faulty qqq");
    assert_eq!(
        err,
        "note: `munus` stopped on a fault of its own: a value did not become JSON, or the JSON did not become a value.\n"
    );
    let (status, out, _) = written(Err(munus_cli::Error::Thread), &["describe"]);
    let line: Value = serde_json::from_str(out.trim_end())?;
    assert_eq!(
        (status, &line["command"], line.get("args")),
        (1, &json!("munus"), None)
    );
    Ok(())
}

/// A composition that refuses every migration as of a store a later release wrote, its spelling 7
/// where this release reads 6, and copies no store and puts back no copy.
struct Ahead7;

impl Backing for Ahead7 {
    fn backup(
        &self,
        _: Stored<'_>,
        _: &mut (dyn std::io::Write + Send),
    ) -> Result<Backed, munus_cli::Error> {
        Err(munus_cli::Error::Uncopied(None))
    }
}

impl Restoring for Ahead7 {
    fn restore(
        &self,
        _: Stored<'_>,
        _: &std::path::Path,
        _: &[u8],
        _: Restore<'_>,
    ) -> Result<Restored, munus_cli::Error> {
        Err(munus_cli::Error::Unrestored(None))
    }
}

impl Migrating for Ahead7 {
    fn migrate(&self, _: &Postgres, _: Asked) -> Result<Migrated, munus_cli::Error> {
        Err(munus_cli::Error::Ahead(Ahead {
            of: AheadOf::Spelling,
            holds: Some(7),
            reads: 6,
        }))
    }
}

/// The composition the refused migration's world holds.
static AHEAD: Ahead7 = Ahead7;

/// The note of a refusal that a leaf met names that leaf: a migration's says `munus migrate` was
/// refused, and a start's still says `munus serve` did not start.
///
/// Scenario: the outermost writer, `cli::run`, on the program's tree in a world that holds a
/// composition of the test's own, which refuses every migration as of a store a later release
/// wrote, its spelling 7 where this release reads 6; in a folder whose `munus.toml` keeps a store
/// on Postgres. Two lines: `munus --config munus.toml migrate`, its option before the leaf; and
/// `munus serve --data <data>`, a directory of the mode `0700` whose file `token`, of the mode
/// `0600`, holds no token.
///
/// Expected behavior:
/// - the migration exits 1 with one line, its command `migrate` and its reason `store_ahead`;
/// - its standard error is asserted whole, one note: `` `munus migrate` was refused``, then the
///   store's spelling, this release's, and what to do;
/// - the start exits 1, and its standard error is asserted whole, one note: `` `munus serve` did
///   not start``, then what the start met in the token's file.
#[test]
fn a_refusal_s_note_names_the_command_that_was_refused() -> Result<(), Failed> {
    let folder = fresh("faults-ahead")?;
    let data = folder.join("kept");
    std::fs::write(
        folder.join("munus.toml"),
        format!(
            "[store]\nkind = \"postgres\"\ndata = \"{}\"\nurl = \"postgresql://munus@db.example:5432/munus\"\n",
            data.display()
        ),
    )?;
    std::fs::create_dir_all(&data)?;
    std::fs::set_permissions(&data, std::fs::Permissions::from_mode(0o700))?;
    std::fs::write(data.join("token"), "secret\n")?;
    std::fs::set_permissions(data.join("token"), std::fs::Permissions::from_mode(0o600))?;
    let world = World::new(
        |_| None,
        Some(folder.clone()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    )
    .serving(&AHEAD);
    let tree = munus_cli::tree_in(world)?;

    let (status, out, err) = written(Ok(&tree), &["--config", "munus.toml", "migrate"]);
    let line: Value = serde_json::from_str(out.trim_end())?;
    let data = data
        .to_str()
        .ok_or("a path of the build's folder in UTF-8")?;
    let (started, _, unstarted) = written(Ok(&tree), &["serve", "--data", data]);

    assert_eq!(
        (
            status,
            out.matches('\n').count(),
            &line["command"],
            &line["error"]["reason"]
        ),
        (1, 1, &json!("migrate"), &json!("store_ahead"))
    );
    assert_eq!(
        err,
        "note: `munus migrate` was refused: a later release of munus wrote this store, its spelling 7, where this release reads 6 and before: leave the store as it is, and start that release again or restore a copy taken before the upgrade.\n"
    );
    assert_eq!(
        (started, unstarted.as_str()),
        (
            1,
            "note: `munus serve` did not start: the data directory's file `token` holds no development token: remove it, so that a new one is made there.\n"
        )
    );
    Ok(())
}

/// A stream whose reader is gone, as a closed pipe is.
struct Closed;

impl Write for Closed {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::ErrorKind::BrokenPipe.into())
    }
}

/// A write that fails exits 1, with a note.
///
/// Scenario: the program's tree and the line `describe`, run by the outermost writer,
/// `cli::run`, whose standard output is a stream whose reader is gone, as a closed pipe's
/// is.
///
/// Expected behavior:
/// - it exits 1, and standard error is asserted whole, one line:
///   ``note: `munus` stopped on a fault of its own: a stream could not be written.``.
#[test]
fn a_write_that_fails_exits_one_with_a_note() -> Result<(), Failed> {
    let tree = munus_cli::tree()?;
    let (mut closed, mut err) = (Closed, Vec::new());
    let mut streams = Streams::new((&mut closed, Colour::Off), (&mut err, Colour::Off));
    let status = munus_cli::run(
        Ok(&tree),
        &["describe".to_owned()],
        &Settings::default(),
        &SystemClock,
        &mut streams,
    );
    assert_eq!(
        (status, String::from_utf8(err)?),
        (
            1,
            "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
                .to_owned()
        )
    );
    Ok(())
}

/// The census splits a line into words as a shell splits it.
///
/// Scenario: five literal commands: `munus describe 'legal hold'`, a quoted word with a
/// space; `munus describe 'it'\''s'`, a quote escaped between two quoted parts; `munus`
/// alone; `other describe`, of another program; and `munus 'open`, a quote left open.
///
/// Expected behavior:
/// - the first is the words `describe` and `legal hold`;
/// - the second is the words `describe` and `it's`;
/// - `munus` alone is no words;
/// - `other describe` is not read;
/// - `munus 'open` is not read.
#[test]
fn a_line_is_split_as_a_shell_splits_it() {
    let words = |words: &[&str]| Some(words.iter().map(|word| (*word).to_owned()).collect());
    assert_eq!(
        words_of("munus describe 'legal hold'"),
        words(&["describe", "legal hold"])
    );
    assert_eq!(
        words_of(r"munus describe 'it'\''s'"),
        words(&["describe", "it's"])
    );
    assert_eq!(words_of("munus"), Some(Vec::new()));
    assert_eq!(words_of("other describe"), None);
    assert_eq!(words_of("munus 'open"), None);
}
