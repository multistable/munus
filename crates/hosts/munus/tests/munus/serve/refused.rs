// SPDX-License-Identifier: Apache-2.0
//! Starts of the built program that a data directory refuses, each printing its one refusal and
//! serving nothing: a directory whose kept time is ahead of the system's clock, started on that
//! clock, `data_unusable`; and a directory whose anchor holds the space and whose ledger is gone,
//! `store_unopened`.

use std::path::Path;

use kernel::shape::ledger::{Name, Space};

use super::held::moved;
use super::missing;
use super::running::{RULE, Running, act, dev};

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
/// refused, its note saying why and the change, since its time would stand still there.
///
/// Scenario: the built program on a directory of the test's own with `--clock held`; the owner
/// declares `agent`, and the clock is moved a hundred thousand seconds on. The program is
/// killed, and started again on the directory with no `--clock`, the system's.
///
/// Expected behavior:
/// - the move is answered 200;
/// - the second start prints one line, the refusal `data_unusable` of `serve`, and exits `1`;
/// - its standard error is, asserted whole, the one note that it did not start, since the
///   directory keeps a time ahead of the system's clock, with the change: `--clock held`, or
///   another directory.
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

    let (code, refusal, err) = refused(&data);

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
        "note: `munus serve` did not start: the data directory keeps a time ahead of this system's clock, and on that clock its time would stand still until the clock caught up: serve it with `--clock held`, or name another directory with `--data`.\n"
    );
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
/// - its fix, asserted whole, names another directory and leaves this one as it is;
/// - its standard error is, asserted whole, the one note that it did not start, since the
///   directory holds a store or an anchor the start cannot open, or one without the other, with
///   the change;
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
        "Start again with `--data` naming another directory or an empty path, keeping this one, which may hold what was served. Where its anchor is lost or lacks the space, `munus backup` the store, then `munus restore` the copy."
    );
    assert_eq!(
        err,
        "note: `munus serve` did not start: the data directory holds a store or an anchor that this start cannot open, or one without the other: name another directory with `--data`.\n"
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
        "note: `munus serve` did not start: the store or the anchor would not make the space served, or read whether it is made: start again, or name another directory with `--data`.\n"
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
            "the data directory lets group or others write to it, so another user could put a token there: make it 0700, or name another with `--data`",
        ),
        (
            "file",
            None,
            "`--data` names a path that is not a directory: name a directory, or a path where nothing is, which the start makes",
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
