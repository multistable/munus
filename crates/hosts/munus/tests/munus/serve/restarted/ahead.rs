// SPDX-License-Identifier: Apache-2.0
//! A directory that a later release served, put back under this build: its start is refused
//! `store_ahead` before it says it is ready, and writes nothing to the store or the anchor; the
//! same directory, as this build left it, starts as before.
//!
//! Each case starts from the directory that 0.1.0-alpha.4's program left (`older/`), served once
//! by this build, which moves its schema forward at the opening and keeps bo's turn `u1` again in
//! its own spelling as he pulls it, and stopped by `SIGINT`, which leaves the store whole in its
//! file. A later release is then stood in for by the bytes of one kind of what the plane wrote
//! given the next spelling, 7, in place, or the file's schema the next version, 14: what a later
//! release would have left there, as this build cannot write it.

use std::path::{Path, PathBuf};

use wire::{AgentSeat, Pull, Signal, Text};

use crate::serve::kept_folder_named;
use crate::serve::running::{Running, dev};

/// What the program of 0.1.0-alpha.4 left: its store and its anchor.
const ALPHA_4: [(&str, &[u8]); 2] = [
    ("ledger", include_bytes!("older/0.1.0-alpha.4/ledger")),
    ("anchor", include_bytes!("older/0.1.0-alpha.4/anchor")),
];

/// The words that start the program on the directory `kept` of a case's folder.
const WORDS: [&str; 6] = ["--port", "0", "--clock", "held", "--data", "kept"];

/// Where the header of a SQLite file keeps its `user_version`, four bytes, the highest first.
const USER_VERSION: usize = 60;

/// Returns a folder named `name` whose directory `kept` holds what 0.1.0-alpha.4's program left,
/// served once by this build, bo's turn `u1` pulled again in it, and stopped.
fn served_once(name: &str) -> PathBuf {
    let folder = kept_folder_named(name);
    for (file, bytes) in ALPHA_4 {
        std::fs::write(folder.join("kept").join(file), bytes).unwrap();
    }
    let mut running = Running::start_in(&folder, &WORDS);
    let pull = Signal::Pull(Pull::new(
        AgentSeat::new(text("agent/bo")),
        text("u1"),
        vec![text("task-1")],
    ));
    running.client("bo").signal(&dev(), &pull).unwrap();
    assert!(running.signalled("INT").is_some(), "{}", running.err());
    assert!(!folder.join("kept/ledger-wal").exists());
    folder
}

/// The text `text`.
fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// Gives every run of `from` in the ledger of `folder` the bytes `to`, of the same length, and
/// says how many it gave.
fn written_over(folder: &Path, from: &str, to: &str) -> usize {
    let path = folder.join("kept/ledger");
    let mut bytes = std::fs::read(&path).unwrap();
    let mut given = 0;
    let mut at = 0;
    while let Some(found) = bytes[at..]
        .windows(from.len())
        .position(|window| window == from.as_bytes())
    {
        let start = at + found;
        bytes[start..start + to.len()].copy_from_slice(to.as_bytes());
        given += 1;
        at = start + to.len();
    }
    std::fs::write(&path, bytes).unwrap();
    given
}

/// Returns the bytes of the store and of the anchor in `folder`, and of the log SQLite keeps
/// beside the store, none where it keeps none: a write the store has not yet moved into its file
/// is there.
fn kept(folder: &Path) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let read = |file: &str| std::fs::read(folder.join("kept").join(file)).unwrap_or_default();
    (read("ledger"), read("anchor"), read("ledger-wal"))
}

/// Starts the program on `folder` and returns its one line read as JSON, the refusal, where it
/// ends without saying it is ready, and its standard error.
fn refused(folder: &Path) -> (serde_json::Value, String) {
    let mut start = Running::start_in(folder, &WORDS);
    let status = start.ended();
    let printed = start.out_once(|_| false);
    assert_eq!(printed.lines().count(), 1, "{printed}");
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    (serde_json::from_str(&printed).unwrap(), start.err())
}

/// Holds that `refusal` is `store_ahead` of `serve`, of `of`, at `holds` where `reads` is read.
fn is_ahead(refusal: &serde_json::Value, (of, holds, reads): (&str, &str, &str)) {
    assert_eq!(
        (&refusal["command"], &refusal["error"]["reason"]),
        (&"serve".into(), &"store_ahead".into()),
        "{refusal}"
    );
    let details = &refusal["error"]["details"];
    assert_eq!(
        (&details["of"], &details["holds"], &details["reads"]),
        (&of.into(), &holds.into(), &reads.into()),
        "{refusal}"
    );
}

/// A store whose entries a later release wrote is refused `store_ahead`, and left as it was.
///
/// Scenario: the directory served once by this build; every entry the plane wrote is given the
/// spelling 7, as a later release that committed would leave its newest one.
///
/// Expected behavior:
/// - the start prints one line, the refusal `store_ahead` of `serve`, of `spelling`, at 7 where 6
///   is read, and exits `1` without saying it is ready;
/// - its note says that a later release wrote the store;
/// - the store, its log and the anchor hold, byte for byte, what they held before the start.
#[test]
fn a_store_whose_newest_entry_a_later_release_wrote_is_refused_and_left_as_it_was() {
    let folder = served_once("munus-ahead-entry");
    assert!(
        written_over(
            &folder,
            r#"{"spelling":4,"entry""#,
            r#"{"spelling":7,"entry""#
        ) > 0
    );
    let before = kept(&folder);

    let (refusal, err) = refused(&folder);

    is_ahead(&refusal, ("spelling", "7", "6"));
    assert!(
        err.contains("a later release of munus wrote this store"),
        "{err}"
    );
    assert_eq!(kept(&folder), before);
}

/// A store a later release only pulled from, which left an open turn in its spelling and no
/// entry, is refused `store_ahead` as well, and left as it was.
///
/// Scenario: the directory served once by this build, whose entries are all in earlier spellings;
/// the turn bo pulled again, kept in this build's spelling, is given the spelling 7.
///
/// Expected behavior:
/// - no entry of the store is in the spelling 7;
/// - the start is refused `store_ahead`, of `spelling`, at 7 where 6 is read;
/// - the store, its log and the anchor hold what they held before the start.
#[test]
fn a_store_whose_open_turn_alone_a_later_release_wrote_is_refused() {
    let folder = served_once("munus-ahead-turn");
    assert!(
        written_over(
            &folder,
            r#"{"spelling":6,"turn""#,
            r#"{"spelling":7,"turn""#
        ) > 0
    );
    let before = kept(&folder);

    let (refusal, _) = refused(&folder);

    assert_eq!(
        written_over(
            &folder,
            r#"{"spelling":7,"entry""#,
            r#"{"spelling":7,"entry""#
        ),
        0
    );
    is_ahead(&refusal, ("spelling", "7", "6"));
    assert_eq!(kept(&folder), before);
}

/// A store at a later schema version is refused `store_ahead`, and left as it was.
///
/// Scenario: the directory served once by this build, its store's `user_version` set to 14.
///
/// Expected behavior:
/// - the start is refused `store_ahead`, of `schema`, at 14 where 13 is read;
/// - the store, its log and the anchor hold what they held before the start.
#[test]
fn a_store_at_a_later_schema_version_is_refused_and_left_as_it_was() {
    let folder = served_once("munus-ahead-schema");
    let path = folder.join("kept/ledger");
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[USER_VERSION..USER_VERSION + 4].copy_from_slice(&14_u32.to_be_bytes());
    std::fs::write(&path, bytes).unwrap();
    let before = kept(&folder);

    let (refusal, _) = refused(&folder);

    is_ahead(&refusal, ("schema", "14", "13"));
    assert_eq!(kept(&folder), before);
}

/// The same store, as this build left it, starts as before: entries in earlier spellings, a turn
/// in this build's, a schema this build moved forward at its first opening.
///
/// Scenario: the directory served once by this build, started again.
///
/// Expected behavior:
/// - the start says it is ready.
#[test]
fn a_store_this_build_left_starts_again() {
    let folder = served_once("munus-ahead-not");

    let mut running = Running::start_in(&folder, &WORDS);

    assert!(running.ready().is_some(), "{}", running.err());
    running.killed();
}
