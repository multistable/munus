// SPDX-License-Identifier: Apache-2.0
//! Starts of the built program that a data directory refuses, each printing its one refusal and
//! serving nothing: a directory whose kept time is ahead of the system's clock, started on that
//! clock, `data_unusable`; a directory whose anchor holds the space and whose ledger is gone,
//! `store_unopened`; and a served directory left in each state that a start refuses, then mended as
//! its note says and served again (`mended`); and a path that holds something that is not a
//! directory, left as it is (`named`).

mod mended;
mod named;

use std::path::Path;

use kernel::shape::ledger::{Name, Space};

use super::held::moved;
use super::missing;
use super::running::{RULE, Running, act, dev};

/// The fix of `data_unusable`, whole: the directory is kept, since it may hold what was served.
pub(super) const KEEPS: &str = "Keep this directory, which may hold what was served: `munus describe data_unusable` lists the causes to mend. Or, where the store is a directory, run the command again with `--data` naming another, or a path where nothing is.";

/// The `cause` of a start on the system's clock of a store whose time is ahead of it.
pub(super) const AHEAD: &str = "The start runs on the system's clock, and the store keeps a time ahead of it, as one in a directory served with `--clock held` may.";

/// Returns the number of the file at `path` on its volume, which a start that serves the ledger there
/// leaves as it is.
fn inode(path: &Path) -> u64 {
    std::os::unix::fs::MetadataExt::ino(&std::fs::metadata(path).unwrap())
}

/// Returns how a start of the program on `data` ended: its exit code, its one line on standard
/// output read as JSON, and its standard error; or panics where it serves.
fn refused(data: &Path) -> (Option<i32>, serde_json::Value, String) {
    let mut start = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let status = start.ended();
    let printed = start.out_once(|_| false);
    assert_eq!(printed.lines().count(), 1, "{printed}");
    let refusal = serde_json::from_str(&printed).unwrap();
    (
        status.and_then(|status| status.code()),
        refusal,
        start.err(),
    )
}

/// Returns whether the anchor that `data` keeps holds a generation of the space `dev`, which a
/// start gives it before its ready line.
fn anchors_dev(data: &Path) -> bool {
    let bytes = std::fs::read(data.join("anchor")).unwrap();
    store::kept::anchor::read(&bytes).is_ok_and(|held| {
        held.generations
            .contains_key(&Space(Name("dev".to_owned())))
    })
}

/// A start on the system's clock of a directory whose kept time is ahead of that clock is
/// refused, since its time would stand still there: its fix says that the directory is kept, and
/// its note why, and the change, which serves it again.
///
/// Scenario: the built program on a directory of the test's own with `--clock held`; the owner
/// declares `agent`, and the clock is moved a hundred thousand seconds on. The program is
/// killed, and started again on the directory with no `--clock`, the system's; then with
/// `--clock held`, as the note says.
///
/// Expected behavior:
/// - the move is answered 200;
/// - the second start prints one line, the refusal `data_unusable` of `serve`, and exits `1`;
/// - its details, asserted whole, give that cause, one of those that the reason's entry lists;
/// - its fix, asserted whole, says that this directory is kept and may hold what was served,
///   before it names another;
/// - its standard error is, asserted whole, the one note that it did not start, since the store
///   keeps a time ahead of the system's clock, with the change: to start again once the clock
///   caught up or is set right, or `--clock held` in development with a store in a directory;
/// - the third start serves, on the same ledger.
#[test]
fn a_start_on_the_system_s_clock_of_a_directory_ahead_of_it_is_refused() {
    let data = missing("munus-ahead");
    let words = [
        "--port",
        "0",
        "--clock",
        "held",
        "--data",
        data.to_str().unwrap(),
    ];
    let mut held = Running::start(&words);
    held.client("owner").act(&dev(), &act(RULE)).unwrap();
    let now = moved(&held, 0).1.unwrap();
    let on = moved(&held, now + 100_000).0;
    held.killed();

    let ledger = inode(&data.join("ledger"));

    let (code, refusal, err) = refused(&data);
    let again = Running::start(&words);

    assert_eq!(on, 200);
    assert_eq!(
        (
            &refusal["ok"],
            &refusal["command"],
            &refusal["error"]["reason"]
        ),
        (&false.into(), &"serve".into(), &"data_unusable".into())
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        err,
        "note: `munus serve` did not start: the store keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: start again once the clock has caught up or is set right, or, in development with a store in a directory, serve it with `--clock held`.\n"
    );
    assert_eq!(
        refusal["error"]["details"],
        serde_json::json!({ "cause": AHEAD })
    );
    assert!(wire::Reason::DataUnusable.causes().contains(AHEAD));
    assert_eq!(refusal["fix"], KEEPS);
    assert!(again.ready().is_some(), "{}", again.err());
    assert_eq!(inode(&data.join("ledger")), ledger);
}

/// A start beside an anchor that holds the space, where the ledger is gone, is refused and
/// makes no ledger, so that an empty ledger is never served in place of the one that was lost.
///
/// Scenario: the built program on a directory of the test's own, where the owner declares
/// `agent`; the program is killed, the ledger and the files SQLite keeps beside it are removed,
/// and the program is started again on the directory.
///
/// Expected behavior:
/// - before the kill, the anchor holds the space `dev`;
/// - the start prints one line, the refusal `store_unopened` of `serve`, and exits `1`;
/// - its fix, asserted whole, says that this directory is kept, and names another where the store
///   is a directory;
/// - its standard error is, asserted whole, the one note that it did not start, since the
///   store or the anchor could not be opened or made, or one is there without the other; it says to
///   keep the directory, and offers another `--data` where the store is a directory;
/// - no ledger is there after it.
#[test]
fn a_start_beside_an_anchor_that_holds_the_space_with_no_ledger_is_refused() {
    let data = missing("munus-ledger-lost");
    let mut first = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    let anchored = anchors_dev(&data);
    first.killed();
    for file in ["ledger", "ledger-wal", "ledger-shm"] {
        let path = data.join(file);
        if path.exists() {
            std::fs::remove_file(path).unwrap();
        }
    }

    let (code, refusal, err) = refused(&data);

    assert!(anchored);
    assert_eq!(
        (
            &refusal["ok"],
            &refusal["command"],
            &refusal["error"]["reason"]
        ),
        (&false.into(), &"serve".into(), &"store_unopened".into())
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        refusal["fix"],
        "Keep this directory, which may hold what was served. Where the store is a directory, start again with `--data` naming another. Where this one's anchor is lost or lacks the space, `munus backup` the store, then `munus restore` the copy."
    );
    assert_eq!(
        err,
        "note: `munus serve` did not start: the store or the anchor of the data directory could not be opened or made, or one is there without the other: keep this directory, which may hold what was served, and, where the store is a directory, name another with `--data`.\n"
    );
    assert!(!data.join("ledger").exists());
}

/// A start on a directory whose anchor holds no generation of the space that its ledger holds
/// entries of is refused `store_unopened`, since its space cannot be made, and leaves the anchor
/// as it was.
///
/// Scenario: the built program on a directory of the test's own, where the owner declares
/// `agent`; it is killed. The program is started on another directory of the test's own,
/// serving the space `other`, and killed once it is ready; that directory's anchor, which holds
/// the space `other` alone, is copied over the first's. The program is started again on the
/// first directory, serving `dev`.
///
/// Expected behavior:
/// - the start prints one line, the refusal `store_unopened` of `serve`, and exits `1`;
/// - its standard error is, asserted whole, the one note that it did not start, since the store
///   or the anchor would not make the space served, with the change;
/// - the anchor holds the bytes copied there, and the ledger is still there.
#[test]
fn a_start_whose_space_cannot_be_made_is_refused_store_unopened() {
    let (data, other) = (missing("munus-unmade"), missing("munus-unmade-other"));
    let mut first = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    first.client("owner").act(&dev(), &act(RULE)).unwrap();
    first.killed();
    let words = [
        "--port",
        "0",
        "--data",
        other.to_str().unwrap(),
        "--space",
        "other",
    ];
    let mut second = Running::start(&words);
    assert!(second.ready().is_some(), "{}", second.err());
    second.killed();
    std::fs::copy(other.join("anchor"), data.join("anchor")).unwrap();
    let copied = std::fs::read(data.join("anchor")).unwrap();

    let (code, refusal, err) = refused(&data);

    assert_eq!(
        (&refusal["command"], &refusal["error"]["reason"]),
        (&"serve".into(), &"store_unopened".into())
    );
    assert_eq!(code, Some(1));
    assert_eq!(
        err,
        "note: `munus serve` did not start: the store or the anchor would not make the space served, or read whether it is made: start again, or, where the store is a directory, name another with `--data`, keeping this one.\n"
    );
    assert_eq!(std::fs::read(data.join("anchor")).unwrap(), copied);
    assert!(data.join("ledger").exists());
}

/// Returns the mode of what is at `path`, and the text of a file there, none for a directory.
fn kept_state(path: &Path) -> (u32, Option<String>) {
    use std::os::unix::fs::PermissionsExt as _;

    let mode = std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    (mode, std::fs::read_to_string(path).ok())
}

/// Starts of the built program on a data directory in a state it refuses are each refused
/// `data_unusable`, with the note of that state, and leave the directory as it was.
///
/// Scenario: three directories of the test's own, each given as `--data` to the built program:
/// one of `0700` whose token grants group and others reading (`0644`); one of `0777`, which
/// others may write to; and a path that holds a file, no directory. What varies is the state.
///
/// Expected behavior:
/// - each start prints one line, the refusal `data_unusable` of `serve`, and exits `1`;
/// - its standard error is, asserted whole, the one note that it did not start, with what the
///   start met and the change;
/// - what was refused keeps its mode and its text.
#[test]
fn starts_on_a_directory_in_a_state_it_refuses_are_each_refused_data_unusable() {
    use std::os::unix::fs::PermissionsExt as _;

    let mode = |path: &Path, bits: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
    };
    let cases: [(&str, Option<&str>, &str); 3] = [
        (
            "exposed",
            Some("token"),
            "the data directory's file `token` grants group or others access: make it 0600, or remove it",
        ),
        (
            "shared",
            None,
            "the data directory lets group or others write to it, so another user could put a `token` there: this user must own it, and no other user be able to write to it, as with the mode 0700",
        ),
        (
            "file",
            None,
            "the data directory's path holds something that is not a directory: leave it as it is, and name a directory, or a path where nothing is",
        ),
    ];
    for (name, inside, note) in cases {
        let data = missing(&format!("munus-unusable-{name}"));
        if name == "file" {
            std::fs::write(&data, "notes\n").unwrap();
        } else {
            std::fs::create_dir_all(&data).unwrap();
            mode(&data, if name == "shared" { 0o777 } else { 0o700 });
        }
        if name == "exposed" {
            std::fs::write(data.join("token"), "dev_0123456789abcdef0123456789abcdef\n").unwrap();
            mode(&data.join("token"), 0o644);
        }
        let refused_path = inside.map_or_else(|| data.clone(), |inside| data.join(inside));
        let before = kept_state(&refused_path);

        let (code, refusal, err) = refused(&data);

        assert_eq!(
            (&refusal["command"], &refusal["error"]["reason"], code),
            (&"serve".into(), &"data_unusable".into(), Some(1)),
            "{name}"
        );
        assert_eq!(
            err,
            format!("note: `munus serve` did not start: {note}.\n"),
            "{name}"
        );
        assert_eq!(kept_state(&refused_path), before, "{name}");
    }
}
