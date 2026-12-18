// SPDX-License-Identifier: Apache-2.0
//! The machine itself, where a stage rests on what it does with files: a copy
//! of some of a tree's files, which the licence check reads. These tests touch
//! files, each in a folder of its own under the build folder.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use xtask::system::{OsSystem, System};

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
    (files.iter()).try_for_each(|file| OsSystem.write(&folder.join(file), file))
}

/// Every file under `folder` by its path from it, with its text, in order.
fn held(folder: &Path) -> io::Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(at) = pending.pop() {
        for entry in OsSystem.list(&at) {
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
/// link to `docs` and a link to `a.rs`; the first two, both links and
/// `gone.rs`, which is not there, are copied to a folder in which an earlier
/// copy left `docs/old.md`.
///
/// Expected behavior:
/// - the folder holds `a.rs` and `docs/b.md`, each with its text, and no other
///   file: not the one left, the one unnamed, nor anything for a link or for the
///   file that is gone.
#[test]
fn a_copy_holds_the_files_named_and_nothing_else() {
    let (tree, copy) = places("named").unwrap();
    written(&tree, &["a.rs", "docs/b.md", "site/node_modules/p/c.js"]).unwrap();
    std::os::unix::fs::symlink("docs", tree.join("linked")).unwrap();
    std::os::unix::fs::symlink("a.rs", tree.join("linked.rs")).unwrap();
    written(&copy, &["docs/old.md"]).unwrap();

    let made = OsSystem.copy(
        &tree,
        &named(&["a.rs", "docs/b.md", "linked", "linked.rs", "gone.rs"]),
        &copy,
    );

    assert!(made.is_ok(), "{made:?}");
    assert_eq!(
        held(&copy).unwrap(),
        [("a.rs", "a.rs"), ("docs/b.md", "docs/b.md")]
            .map(|(path, text)| (path.to_owned(), text.to_owned()))
    );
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

    let kept = OsSystem.copy(&tree, &named(&["a.rs"]), &copy).unwrap();
    let during = OsSystem.lock(&copy.with_added_extension("lock")).unwrap();
    drop(kept);
    let after = OsSystem.lock(&copy.with_added_extension("lock")).unwrap();

    assert!(during.is_none(), "{during:?}");
    assert!(after.is_some());
}
