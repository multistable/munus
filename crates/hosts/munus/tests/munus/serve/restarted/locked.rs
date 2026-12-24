// SPDX-License-Identifier: Apache-2.0
//! A restore of a data directory whose lock another holds, end to end: `munus restore` takes the
//! lock without waiting, so it is refused at once.

use std::fs::File;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::serve::missing;
use crate::serve::running::{RULE, Running, act, dev};

/// How long the test waits for the restore's answer before it takes it to be waiting on the lock,
/// and lets the lock go.
const AT_ONCE: Duration = Duration::from_secs(20);

/// A plan of a restore in a directory whose lock file another holds the lock of is refused
/// `store_unrestored`, its `why` `locked`, at once.
///
/// Scenario: the built program served a directory of the test's own, the owner's rule the one act,
/// and was stopped; `munus backup` copied its store. The test opens the directory's file `token`
/// and holds its lock, then runs `munus restore --data <data> --from <copy> --plan`.
///
/// Expected behavior:
/// - the backup exits `0`;
/// - the restore answers within the test's bound, while the test still holds the lock, as no
///   wait on the lock would;
/// - it prints one line, the refusal `store_unrestored` of `restore`, its `why` `locked`, and
///   exits `1`.
#[test]
fn a_plan_beside_a_lock_another_holds_is_refused_store_unrestored_locked_at_once() {
    let data = missing("munus-restore-locked");
    let copy = missing("munus-restore-locked.copy");
    let mut running = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    assert!(running.signalled("INT").is_some(), "{}", running.err());
    let (data, copy) = (data.to_str().unwrap(), copy.to_str().unwrap());
    let backed = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["backup", "--data", data, "--to", copy])
        .env_clear()
        .status()
        .unwrap();
    let held = File::open(format!("{data}/token")).unwrap();
    held.lock().unwrap();

    let restore = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["restore", "--data", data, "--from", copy, "--plan"])
        .env_clear()
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let (answered, answer) = mpsc::channel();
    let waiting = thread::spawn(move || answered.send(restore.wait_with_output().unwrap()));
    let at_once = answer.recv_timeout(AT_ONCE);
    drop(held);
    let ended = at_once.is_ok();
    let output = at_once.or_else(|_| answer.recv()).unwrap();
    waiting.join().unwrap().unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    let refusal: Value = serde_json::from_str(line.trim_end()).unwrap_or_default();

    assert_eq!(backed.code(), Some(0));
    assert!(ended, "the restore waited on the lock");
    assert_eq!(line.lines().count(), 1, "{line}");
    assert_eq!(
        (
            &refusal["command"],
            &refusal["error"]["reason"],
            &refusal["error"]["details"]["why"]
        ),
        (
            &"restore".into(),
            &"store_unrestored".into(),
            &"locked".into()
        ),
        "{line}"
    );
    assert_eq!(output.status.code(), Some(1));
}
