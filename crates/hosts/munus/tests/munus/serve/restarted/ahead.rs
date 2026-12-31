// SPDX-License-Identifier: Apache-2.0
//! A directory that a later release served, put back under this build: its start is refused
//! `store_ahead` before it says it is ready, and writes nothing to the store or the anchor; the
//! same directory, as this build left it, starts as before, and a start marks the store before it
//! says it is ready.
//!
//! Each case starts from the directory that 0.1.0-alpha.4's program left (`older/`), served once
//! by this build, which moves its schema forward at the opening and marks the store with its
//! spelling, and stopped by `SIGINT`, which leaves the store whole in its file. A later release is
//! then stood in for by the store's mark given the next spelling, 10, through the store's port, or
//! the file's schema the next version, 14: what a later release's start leaves there, as this
//! build's start never writes it.

use std::path::{Path, PathBuf};

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal as Kind, Space};
use machine::spell::mark;
use store::{Beside as _, Kept};
use store_embedded::File;
use wire::{AgentSeat, Pull, Signal, Text};

use super::restored::{Still, ran};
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
    refused_with(folder, &WORDS)
}

/// Starts the program on `folder` with `words`, and returns as [`refused`] does.
fn refused_with(folder: &Path, words: &[&str]) -> (serde_json::Value, String) {
    let mut start = Running::start_in(folder, words);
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

/// The same store, as this build left it, starts as before: alpha.4's store opened, marked, and
/// opened again, with entries in earlier spellings, a turn in this build's, a schema this build
/// moved forward at its first opening, and its mark at this build's spelling.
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

/// Gives the store at `path`, whose mark is this build's 9, the mark of `spelling`, kept through
/// the store's own port at the time it was kept before.
fn marked_as(path: &Path, spelling: u64) {
    let (space, about) = (
        Space(Name(mark::STORE.to_owned())),
        Id(mark::ABOUT.to_owned()),
    );
    let nowhere = Bookmark {
        generation: Generation(0),
        revision: Revision(0),
    };
    let store = File::at(path, Still).unwrap().open().unwrap();
    let kept = ran(store.signal(&space, Kind::Progress, &about)).unwrap();
    let kept = kept.expect("the store holds a mark");
    assert_eq!(kept.value, b"9");
    let ahead = Kept {
        value: mark::bytes(spelling),
        ..kept
    };
    ran(store.keep(&space, Kind::Progress, &about, ahead, nowhere)).unwrap();
}

/// A store a later release started on, which left its mark at its own spelling, is refused
/// `store_ahead`, whatever else that release did after, and left as it was.
///
/// Scenario: the directory served once by this build, its mark given the spelling 10;
/// started on the system's clock more than a second after the store last gave its time, so that a
/// read of the store's time before the mark would move the store's clock, and so its bytes.
///
/// Expected behavior:
/// - the start prints one line, the refusal `store_ahead` of `serve`, of `spelling`, at 10 where 9
///   is read, and exits `1` without saying it is ready;
/// - its note says that a later release wrote the store;
/// - the store, its log and the anchor hold what they held before the start.
#[test]
fn a_store_a_later_release_marked_is_refused_and_left_as_it_was() {
    let folder = served_once("munus-ahead-mark");
    marked_as(&folder.join("kept/ledger"), 10);
    let before = kept(&folder);
    // A channel no one sends on waits out the second, as the tests' starts pace their looks.
    let (_tell, pace) = std::sync::mpsc::channel::<()>();
    let _waited = pace.recv_timeout(std::time::Duration::from_millis(1_100));

    let (refusal, err) = refused_with(&folder, &["--port", "0", "--data", "kept"]);

    is_ahead(&refusal, ("spelling", "10", "9"));
    assert!(
        err.contains("a later release of munus wrote this store"),
        "{err}"
    );
    assert_eq!(kept(&folder), before);
}

/// A start marks the store before it says it is ready, so that a store a release served is marked
/// whenever it was ended after.
///
/// Scenario: the program started on a directory of the test's own with nothing in it, and killed
/// as soon as it says it is ready.
///
/// Expected behavior:
/// - the store, in its file or in the log beside it, holds the mark.
#[test]
fn a_start_marks_the_store_before_it_says_it_is_ready() {
    let folder = kept_folder_named("munus-ahead-marked");
    let mut running = Running::start_in(&folder, &WORDS);
    assert!(running.ready().is_some(), "{}", running.err());
    running.killed();

    let (ledger, _, log) = kept(&folder);

    let key = b"spelling mark";
    let holds = |bytes: &[u8]| bytes.windows(key.len()).any(|window| window == key);
    assert!(holds(&ledger) || holds(&log));
}
