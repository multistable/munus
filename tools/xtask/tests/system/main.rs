// SPDX-License-Identifier: Apache-2.0
//! The machine itself, where a stage rests on what it does with files: a copy
//! of some of a tree's files, which the licence check reads, and the lock on it,
//! held while that check runs (`licence.rs`); the script that copies CI's
//! images, run by bash against a fake `skopeo` (`ci_images.rs`); and where
//! `land` and `remainder` rest on what git does: a merge judged by plain git,
//! whatever the machine's git is given, the fetch of a commit, and the files
//! of a pull request (`plain.rs`), and on the names of the machine's environment, which plain
//! git starts without some of; and a run to a deadline, whose watcher ends
//! its group with the tool (`watch.rs`). These tests touch files, those of
//! the script start bash, those of git start git, each in a folder of its own
//! under the build folder, and those of the watcher start `sh`.

mod ci_images;
mod licence;
mod plain;
mod watch;

use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use xtask::system::{OsSystem, System};

/// How many turns of the scheduler a second run over one copy is given to show that it did not
/// wait for the first.
const TURNS: u32 = 1_000;

/// A tree and the folder its files are copied to, each empty, for the test
/// `name`.
fn places(name: &str) -> io::Result<(PathBuf, PathBuf)> {
    let own = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("system-{name}"));
    let _ = fs::remove_dir_all(&own);
    let tree = own.join("tree");
    fs::create_dir_all(&tree)?;
    Ok((tree, own.join("copy")))
}

/// Writes each of `files` into `folder`, its path as its text.
fn written(folder: &Path, files: &[&str]) -> Result<(), String> {
    (files.iter()).try_for_each(|file| OsSystem::default().write(&folder.join(file), file))
}

/// Every file under `folder` by its path from it, with its text, in order.
fn held(folder: &Path) -> io::Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in OsSystem::default().list(&at) {
            if entry.is_dir() {
                pending.push(entry);
            } else {
                let path = entry.strip_prefix(folder).map_err(io::Error::other)?;
                let text = fs::read_to_string(&entry)?;
                found.push((path.to_string_lossy().into_owned(), text));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The names given, as a stage lists them.
fn named(files: &[&str]) -> Vec<String> {
    files.iter().map(|file| (*file).to_owned()).collect()
}

/// A copy holds the files named and nothing else, whatever the folder held and
/// whatever else the tree holds.
///
/// Scenario: a tree holds `a.rs`, `docs/b.md`, `site/node_modules/p/c.js`, a
/// link to `docs` and a link to `a.rs`; the first two, both links, `gone.rs`,
/// which is not there, and `a.rs/gone.rs`, of a folder that a file replaced, are
/// copied to a folder in which an earlier copy left `docs/old.md`.
///
/// Expected behavior:
/// - the folder holds `a.rs` and `docs/b.md`, each with its text, and no other
///   file: not the one left, the one unnamed, nor anything for a link or for
///   either file that is gone.
#[test]
fn a_copy_holds_the_files_named_and_nothing_else() {
    let (tree, copy) = places("named").unwrap();
    written(&tree, &["a.rs", "docs/b.md", "site/node_modules/p/c.js"]).unwrap();
    symlink("docs", tree.join("linked")).unwrap();
    symlink("a.rs", tree.join("linked.rs")).unwrap();
    written(&copy, &["docs/old.md"]).unwrap();

    let made = OsSystem::default().copy(
        &tree,
        &named(&[
            "a.rs",
            "a.rs/gone.rs",
            "docs/b.md",
            "linked",
            "linked.rs",
            "gone.rs",
        ]),
        &copy,
    );

    assert!(made.is_ok(), "{made:?}");
    assert_eq!(
        held(&copy).unwrap(),
        [("a.rs", "a.rs"), ("docs/b.md", "docs/b.md")]
            .map(|(path, text)| (path.to_owned(), text.to_owned()))
    );
}

/// A file that is there and cannot be copied is an error, and never left out.
///
/// Scenario: a tree holds `a.rs`, and `b.rs`, which no one may read; both are
/// copied.
///
/// Expected behavior:
/// - the copy is an error, which names `b.rs`;
/// - the tree then holds `a.rs` and `b.rs`, each read back with its text, so the test leaves no file
///   that refuses a read: CI keeps the build folder for later runs by reading all of it.
#[test]
fn a_file_that_is_there_and_cannot_be_copied_is_an_error() {
    let (tree, copy) = places("unreadable").unwrap();
    written(&tree, &["a.rs", "b.rs"]).unwrap();
    let unread = tree.join("b.rs");
    let readable = fs::metadata(&unread).unwrap().permissions();
    fs::set_permissions(&unread, Permissions::from_mode(0o000)).unwrap();

    let made = OsSystem::default().copy(&tree, &named(&["a.rs", "b.rs"]), &copy);
    // Before any assertion, so that one that fails leaves nothing unreadable behind.
    fs::set_permissions(&unread, readable).unwrap();

    let why = made.unwrap_err();
    assert!(why.starts_with("`b.rs`: "), "{why}");
    assert_eq!(
        held(&tree).unwrap(),
        [("a.rs", "a.rs"), ("b.rs", "b.rs")].map(|(path, text)| (path.to_owned(), text.to_owned()))
    );
}

/// A copy that would hold nothing is an error, as a tool passes a folder with no file.
///
/// Scenario: a tree holds `a.rs`; a copy is asked of no file, and one of `gone.rs` alone, which is
/// not there.
///
/// Expected behavior:
/// - each is an error.
#[test]
fn a_copy_that_would_hold_nothing_is_an_error() {
    let (tree, copy) = places("nothing").unwrap();
    written(&tree, &["a.rs"]).unwrap();

    for files in [&[][..], &["gone.rs"]] {
        let made = OsSystem::default().copy(&tree, &named(files), &copy);

        assert!(made.is_err(), "{files:?}");
    }
}

/// A second copy to a folder waits until the first is let go.
///
/// Scenario: a tree's one file is copied, and the value returned is kept; on another thread the
/// same copy is asked for, and given turns of the scheduler enough to be made if it did not wait;
/// then the first says that it lets go, and does. No clock is read: a machine too slow to give the
/// second its turns can hide that it did not wait, and can never fail one that did.
///
/// Expected behavior:
/// - the second is made, and only after the first said that it lets go.
#[test]
fn a_second_copy_to_a_folder_waits_until_the_first_is_let_go() {
    let (tree, copy) = places("waited").unwrap();
    written(&tree, &["a.rs"]).unwrap();
    let files = named(&["a.rs"]);
    let let_go = AtomicBool::new(false);
    let first = OsSystem::default().copy(&tree, &files, &copy).unwrap();

    let second = thread::scope(|scope| {
        let second = scope.spawn(|| {
            let made = OsSystem::default().copy(&tree, &files, &copy);
            (made.is_ok(), let_go.load(Ordering::SeqCst))
        });
        for _ in 0..TURNS {
            if second.is_finished() {
                break;
            }
            thread::yield_now();
        }
        let_go.store(true, Ordering::SeqCst);
        drop(first);
        second.join()
    });

    assert_eq!(second.unwrap(), (true, true));
}

/// A copy is held against any other program's until it is let go.
///
/// Scenario: a tree's one file is copied, and the value returned is kept; the
/// lock beside the copy is asked for, as another run over the same build folder
/// would ask; then the value is dropped, and the lock is asked for again.
///
/// Expected behavior:
/// - the lock is another's while the value lives, and free once it is dropped.
#[test]
fn a_copy_is_held_until_it_is_let_go() {
    let (tree, copy) = places("locked").unwrap();
    written(&tree, &["a.rs"]).unwrap();

    let kept = OsSystem::default()
        .copy(&tree, &named(&["a.rs"]), &copy)
        .unwrap();
    let during = OsSystem::default()
        .lock(&copy.with_added_extension("lock"))
        .unwrap();
    drop(kept);
    let after = OsSystem::default()
        .lock(&copy.with_added_extension("lock"))
        .unwrap();

    assert!(during.is_none(), "{during:?}");
    assert!(after.is_some());
}

/// The machine names each variable of the environment it was started with, one the harness sets among them.
///
/// Scenario: the machine itself is asked the names of its environment's
/// variables, in a test that cargo or nextest started; each sets
/// `CARGO_PKG_NAME` for the test it runs.
///
/// Expected behavior:
/// - the names hold `CARGO_PKG_NAME` and `PATH`, so that a program that
///   must start without some of them, as plain git does, is given each.
#[test]
fn the_machine_names_each_variable_of_its_environment() {
    let names = OsSystem::default().names();

    let held = |name: &str| names.iter().any(|held| held == name);
    assert!(held("CARGO_PKG_NAME") && held("PATH"), "{names:?}");
}
