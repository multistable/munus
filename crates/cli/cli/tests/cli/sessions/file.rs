// SPDX-License-Identifier: Apache-2.0
//! A session's file: written whole, by a draft renamed over it under its lock, by two writers at
//! once too.
#[cfg(unix)]
use std::collections::BTreeMap;
#[cfg(unix)]
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use munus_cli::SystemRandom;
use munus_cli::session::Sessions;

#[cfg(unix)]
use super::mode;
use super::{Failed, KEY, Place};

/// Two leaves writing one session at once leave one whole file, the last one written, and no
/// draft.
///
/// Scenario: in a place, four threads at once, each writing the session `ana` twenty times, each
/// time with a count of its own; then the file read.
///
/// Expected behavior:
/// - every write succeeds;
/// - the file reads as a whole session, whose count is one some thread wrote;
/// - no draft is left in `sessions`.
#[test]
fn two_leaves_writing_one_session_at_once_leave_one_whole_file() -> Result<(), Failed> {
    let place = Place::new("writers")?;
    let sessions = Arc::new(Sessions::at(&place.state())?);
    let base = place.session(KEY);

    let writers: Vec<_> = (0..4_u64)
        .map(|thread| {
            let (sessions, mut session) = (Arc::clone(&sessions), base.clone());
            std::thread::spawn(move || {
                (0..20).all(|time| {
                    session.count = thread * 100 + time;
                    sessions.write(&session, &SystemRandom).is_ok()
                })
            })
        })
        .collect();
    let all = writers
        .into_iter()
        .all(|writer| writer.join().unwrap_or(false));

    assert!(all);
    let kept = place.kept(KEY)?.ok_or("a session at `ana`")?;
    assert!(
        kept.count % 100 < 20 && kept.count / 100 < 4,
        "{}",
        kept.count
    );
    let drafts = std::fs::read_dir(place.state().join("sessions"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains("draft"))
        .count();
    assert_eq!(drafts, 0);
    Ok(())
}

/// Returns each file of `place`, by its path there, with its mode and its text, in which the
/// place's own directory is named `PLACE`.
#[cfg(unix)]
fn files(place: &Place) -> Result<BTreeMap<PathBuf, (u32, String)>, Failed> {
    let root = place.root();
    let named = root.to_str().ok_or("a directory named in UTF-8")?;
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path)?.replace(named, "PLACE");
            found.insert(path.strip_prefix(root)?.to_path_buf(), (mode(&path)?, text));
        }
    }
    Ok(found)
}

/// A place made with no flush holds, file for file, what one whose sessions the program writes
/// holds.
///
/// Scenario: two places, one made with no flush and one whose sessions the program writes, each
/// file of each read, with its mode and its text, the place's own directory named alike in both.
///
/// Expected behavior:
/// - the program's place holds the files of the sessions `ana` and `bo` and the lock of each;
/// - the two hold the same files, each with the same mode and the same text.
#[cfg(unix)]
#[test]
fn a_place_made_with_no_flush_holds_what_the_program_writes() -> Result<(), Failed> {
    let written = files(&Place::new("written")?)?;

    let unflushed = files(&Place::unflushed("unflushed")?)?;

    for name in ["ana.json", "ana.lock", "bo.json", "bo.lock"] {
        let path = PathBuf::from("state/sessions").join(name);
        assert!(written.contains_key(&path), "{name}");
    }
    assert_eq!(unflushed, written);
    Ok(())
}

/// Each write replaces the session's file whole, by renaming a draft over it, never by writing
/// into it.
///
/// Scenario: in a place, the session `ana` written twice, its file's inode read after each.
///
/// Expected behavior:
/// - the two inodes differ: the second write put a new file in the first's place.
#[cfg(unix)]
#[test]
fn each_write_renames_a_draft_over_the_file() -> Result<(), Failed> {
    use std::os::unix::fs::MetadataExt as _;
    let place = Place::new("renamed")?;
    let sessions = Sessions::at(&place.state())?;
    let file = place.state().join("sessions/ana.json");
    let first = std::fs::metadata(&file)?.ino();

    sessions.write(&place.session(KEY), &SystemRandom)?;

    assert_ne!(std::fs::metadata(&file)?.ino(), first);
    Ok(())
}

/// A source of random bytes that, at each draw, says it was asked and waits to be let go: a write
/// draws its draft's name under its lock, so a test sees the lock held mid-write.
struct Gated {
    /// Says that a draw was asked.
    asked: Mutex<std::sync::mpsc::Sender<()>>,
    /// Lets a draw go on.
    go: Mutex<std::sync::mpsc::Receiver<()>>,
}

impl munus_cli::Random for Gated {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), munus_cli::Error> {
        let asked = self
            .asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .send(());
        let go = self
            .go
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .recv();
        if asked.is_err() || go.is_err() {
            return Err(munus_cli::Error::Random);
        }
        munus_cli::Random::fill(&SystemRandom, bytes)
    }
}

/// A write holds the session's lock from before its draft until its rename, so no other write
/// runs between.
///
/// Scenario: in a place, a thread writing the session `ana` with the count 7, its source of
/// random bytes stopping it at its draft's name; the test trying the lock `ana.lock` then, and
/// again once the write is let go and joined.
///
/// Expected behavior:
/// - mid-write, the lock is held: the test's try would block;
/// - once the write ends, the lock is free, and the file's count is 7.
#[test]
fn a_write_holds_the_session_s_lock_until_its_rename() -> Result<(), Failed> {
    let place = Place::new("locked")?;
    let (asked, on_asked) = std::sync::mpsc::channel();
    let (go, on_go) = std::sync::mpsc::channel();
    let gated = Gated {
        asked: Mutex::new(asked),
        go: Mutex::new(on_go),
    };
    let mut session = place.session(KEY);
    session.count = 7;
    let state = place.state();
    let lock = std::fs::OpenOptions::new()
        .write(true)
        .open(place.state().join("sessions/ana.lock"))?;

    let writer = std::thread::spawn(move || {
        Sessions::at(&state).and_then(|sessions| sessions.write(&session, &gated))
    });
    on_asked.recv()?;
    let mid = lock.try_lock();
    go.send(())?;
    let written = writer.join().map_err(|_| "the writer ended")?;
    let after = lock.try_lock();

    assert!(
        matches!(mid, Err(std::fs::TryLockError::WouldBlock)),
        "{mid:?}"
    );
    written?;
    assert!(after.is_ok(), "{after:?}");
    assert_eq!(place.kept(KEY)?.ok_or("a session at `ana`")?.count, 7);
    Ok(())
}

/// A key that is no file's name is kept under a name of its own inside `sessions`, and read back.
///
/// Scenario: in a place, the session at the key `a/b` written, then read.
///
/// Expected behavior:
/// - its file is `sessions/a%2Fb.json`, and nothing is written in a folder `sessions/a`;
/// - it reads back at `a/b`.
#[test]
fn a_key_that_is_no_file_s_name_is_kept_inside_sessions() -> Result<(), Failed> {
    let place = Place::new("named")?;
    let sessions = Sessions::at(&place.state())?;

    sessions.write(&place.session("a/b"), &SystemRandom)?;

    assert!(place.state().join("sessions/a%2Fb.json").is_file());
    assert!(!place.state().join("sessions/a").exists());
    assert_eq!(
        place.kept("a/b")?.map(|session| session.seat),
        Some("agent/a/b".to_owned())
    );
    Ok(())
}
