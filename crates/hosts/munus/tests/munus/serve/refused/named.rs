// SPDX-License-Identifier: Apache-2.0
//! A data directory's path that holds something that is not a directory: the note says to leave it
//! as it is and to name a directory, since what is there may be what a server served, or stand
//! where it was; and the directory that holds what was served, named, serves it again.

use std::fs;
use std::path::Path;

use super::super::missing;
use super::super::running::{RULE, Running, act, dev};
use super::mended::{Known, ran};
use super::{KEEPS, refused};

/// The `cause` of a path that holds something that is not a directory.
const HELD: &str =
    "The path that `--data` or `store.data` names holds something that is not a directory.";

/// What the note says of a path that holds something that is not a directory.
const NAMED: &str = "the data directory's path holds something that is not a directory: leave it as it is, and name a directory, or a path where nothing is";

/// Asserts that a start of the built program on `path` is refused as one that holds something that
/// is not a directory.
fn not_a_directory(path: &Path) {
    let (code, refusal, err) = refused(path);
    assert_eq!(
        (code, &refusal["error"]["reason"], &refusal["fix"]),
        (Some(1), &"data_unusable".into(), &KEEPS.into())
    );
    assert_eq!(
        refusal["error"]["details"],
        serde_json::json!({ "cause": HELD })
    );
    assert_eq!(
        err,
        format!("note: `munus serve` did not start: {NAMED}.\n")
    );
}

/// Serves the directory `data`, where the owner makes the rule [`RULE`], stops the server, and
/// returns the receipt.
fn ruled(data: &Path) -> serde_json::Value {
    let mut running = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    let receipt = running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.killed();
    serde_json::to_value(&receipt).unwrap()
}

/// The path of a served directory's own ledger, named as the data directory, is refused and left
/// as it is, and the directory that holds it serves the same ledger.
///
/// Scenario: a directory of the test's own that the built program served, where the owner declared
/// `agent`; started again with the path of its file `ledger` as `--data`; then with the directory's,
/// where the owner makes the same act again under its id.
///
/// Expected behavior:
/// - the start on the ledger's path is refused `data_unusable`, its note, asserted whole, to leave
///   what is there and name a directory;
/// - the ledger holds the bytes it held;
/// - the act made again is answered with its first receipt, so the ledger served is the same.
#[test]
fn a_ledger_named_as_the_data_directory_is_left_and_its_directory_serves_it() {
    let data = missing("munus-named-ledger");
    let first = ruled(&data);
    let ledger = fs::read(data.join("ledger")).unwrap();

    not_a_directory(&data.join("ledger"));

    assert_eq!(fs::read(data.join("ledger")).unwrap(), ledger);
    assert_eq!(ruled(&data), first);
}

/// A file where a served directory was before it was renamed is refused and left as it is, and the
/// directory, named where it is now, serves the same ledger.
///
/// Scenario: a directory of the test's own that the built program served, where the owner declared
/// `agent`; renamed, and a file of the text `notes` made at its first path; started again on the
/// first path, then on the directory's new one, where the owner makes the same act again.
///
/// Expected behavior:
/// - the start on the first path is refused `data_unusable`, its note, asserted whole, to leave
///   what is there and name a directory;
/// - the file still holds its text;
/// - the act made again is answered with its first receipt.
#[test]
fn a_file_where_a_served_directory_was_is_left_and_the_renamed_directory_serves() {
    let (data, renamed) = (
        missing("munus-named-before"),
        missing("munus-named-renamed"),
    );
    let first = ruled(&data);
    fs::rename(&data, &renamed).unwrap();
    fs::write(&data, "notes\n").unwrap();

    not_a_directory(&data);

    assert_eq!(fs::read_to_string(&data).unwrap(), "notes\n");
    assert_eq!(ruled(&renamed), first);
}

/// A device named as the data directory is refused as a file there is, by a start and by a restore,
/// each note under its own command's name.
///
/// Scenario: `munus serve --data /dev/null`, the line that `serve` states is refused so; and `munus
/// restore --plan` with `--data` naming `/dev/null`, then a file of the test's own.
///
/// Expected behavior:
/// - the start's note, asserted whole, says to leave what is there and to name a directory;
/// - each restore exits `1` with the refusal `data_unusable` of `restore`, its standard error,
///   asserted whole, the same note, saying that `munus restore` was refused.
#[test]
fn a_device_or_a_file_named_as_the_data_directory_is_refused_by_a_start_and_a_restore() {
    let file = missing("munus-named-file");
    fs::write(&file, "notes\n").unwrap();

    not_a_directory(Path::new("/dev/null"));

    for path in ["/dev/null", file.to_str().unwrap()] {
        let words = ["restore", "--plan", "--from", "copy", "--data", path];
        let (code, refusal, err) = ran(Known::Token, &words);
        assert_eq!(
            (code, &refusal["command"], &refusal["error"]["reason"]),
            (Some(1), &"restore".into(), &"data_unusable".into()),
            "{path}"
        );
        assert_eq!(
            refusal["error"]["details"],
            serde_json::json!({ "cause": HELD }),
            "{path}"
        );
        assert_eq!(
            err,
            format!("note: `munus restore` was refused: {NAMED}.\n"),
            "{path}"
        );
    }
}
