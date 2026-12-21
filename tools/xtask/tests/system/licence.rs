// SPDX-License-Identifier: Apache-2.0
//! The licence stage on a tree and a copy of real files, where git and `reuse`
//! alone are answered for: what it holds while `reuse` runs, and what it does
//! with a name that no file is found by.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use xtask::context::{Change, Context, Pin, Reads};
use xtask::finding::Outcome;
use xtask::stage::Stage;
use xtask::stages::reuse::Reuse;
use xtask::system::{Invocation, Lock, OsSystem, Output, RunError, System};

use super::{places, written};

/// The machine itself, whose git lists the files given, and whose `reuse` finds
/// nothing.
struct Machine {
    /// What git lists, each path ended by a NUL.
    listed: &'static str,
    /// The lock beside the copy.
    lock: PathBuf,
    /// For each run of `reuse`, whether another program held the lock.
    held: Mutex<Vec<bool>>,
}

impl System for Machine {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let mut output = Output {
            code: Some(0),
            ..Output::default()
        };
        if invocation.name() == "uvx" {
            let held = OsSystem::default()
                .lock(&self.lock)
                .is_ok_and(|lock| lock.is_none());
            if let Ok(mut seen) = self.held.lock() {
                seen.push(held);
            }
        } else {
            self.listed.clone_into(&mut output.stdout);
        }
        Ok(output)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        OsSystem::default().read(path)
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        OsSystem::default().remove(path)
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        OsSystem::default().write(path, text)
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        OsSystem::default().list(directory)
    }

    fn var(&self, _name: &str) -> Option<String> {
        None
    }

    fn now(&self) -> Instant {
        OsSystem::default().now()
    }

    fn copy(&self, root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
        OsSystem::default().copy(root, files, folder)
    }
}

/// Runs the licence stage over the tree at `root`, whose git lists `listed`,
/// and returns its outcome, with the machine it ran on.
fn checked(root: &Path, listed: &'static str) -> (Outcome, Machine) {
    let context = Context {
        root: root.to_path_buf(),
        target: root.join("target"),
        cargo: "cargo".to_owned(),
        packages: Vec::new(),
        models: Vec::new(),
        node_projects: Vec::new(),
        pins: vec![Pin {
            tool: "reuse".to_owned(),
            version: "6.3.0".to_owned(),
        }],
        home: "tools/xtask".to_owned(),
        change: Change::Unknown("A test asks.".to_owned()),
        measured: None,
        reads: Reads::Known(Vec::new()),
    };
    let machine = Machine {
        listed,
        lock: context.scratch("reuse").with_added_extension("lock"),
        held: Mutex::new(Vec::new()),
    };
    (Reuse.run(&context, &machine), machine)
}

/// The copy is the licence stage's own until `reuse` has ended, and free after.
///
/// Scenario: a tree holds `a.rs`, which its git lists; `reuse` runs in the copy,
/// and while it runs the lock beside the copy is asked for, as another run over
/// the same build folder would ask; once the stage has ended it is asked for
/// again.
///
/// Expected behavior:
/// - the stage is clean;
/// - `reuse` ran once, and the lock was another's then;
/// - the lock is free after.
#[test]
fn the_copy_is_held_until_reuse_has_ended() {
    let (tree, _) = places("stage").unwrap();
    written(&tree, &["a.rs"]).unwrap();

    let (outcome, machine) = checked(&tree, "a.rs\0");

    assert_eq!(outcome, Outcome::default());
    assert_eq!(*machine.held.lock().unwrap(), [true]);
    assert!(OsSystem::default().lock(&machine.lock).unwrap().is_some());
}

/// A file whose name is not UTF-8 is a failure that names it, and never left out.
///
/// Scenario: a tree holds `a.rs`; its git lists it, and a file under `src/`
/// whose name is not UTF-8, which is read with U+FFFD for what is not.
///
/// Expected behavior:
/// - the stage fails, with one failure and no finding;
/// - the failure names the path, and says to name each file in UTF-8;
/// - `reuse` did not run.
#[test]
fn a_file_whose_name_is_not_utf_8_is_a_failure_that_names_it() {
    let (tree, _) = places("not-utf-8").unwrap();
    written(&tree, &["a.rs"]).unwrap();

    let (outcome, machine) = checked(&tree, "a.rs\0src/\u{fffd}.rs\0");

    assert_eq!(outcome.findings, []);
    let [failure] = &outcome.failures[..] else {
        panic!("{outcome:?}");
    };
    assert!(failure.message.contains("`src/\u{fffd}.rs`"), "{failure:?}");
    assert!(failure.fix.contains("named in UTF-8"), "{failure:?}");
    assert!(machine.held.lock().unwrap().is_empty());
}
