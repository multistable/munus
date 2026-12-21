// SPDX-License-Identifier: Apache-2.0
//! A program run to a deadline, over the machine itself: the watcher that ends its group when the
//! tool ends is gone after a run that ended, and ends the group when the end of the tool's pipe
//! closes while the program still runs. Each test starts `sh` and the programs it runs.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

use xtask::system::{Ended, Invocation, OsSystem, System};

/// How long a test gives a run before the deadline cuts it.
const DEADLINE: Duration = Duration::from_secs(10);

/// How soon a group whose end of the pipe has closed must be ended.
const BOUND: Duration = Duration::from_secs(5);

/// A run of `sh -c script` in the build folder, to the test's deadline.
fn shell(system: &OsSystem, script: &str) -> io::Result<Ended> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let invocation = Invocation::new("sh", &["-c", script], folder);
    (system.run_until(&invocation, system.now() + DEADLINE))
        .map_err(|error| io::Error::other(format!("sh did not start: {error:?}")))
}

/// Whether any process of the group `id` is alive, as `kill -0` finds it.
fn alive(id: &str) -> bool {
    (Command::new("kill").args(["-0", "--", &format!("-{id}")]))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// A run that ends by itself leaves no process of its group: its watcher is killed and reaped
/// with it.
///
/// Scenario: a machine made as the tool makes it; `sh -c 'echo $$'`, which prints its own id, its
/// group's, run to a deadline 10 s away.
///
/// Expected behavior:
/// - the run ends by itself, with code 0;
/// - `kill -0` then finds no process of the group it printed.
#[test]
fn a_run_that_ends_leaves_no_watcher_in_its_group() -> io::Result<()> {
    let system = OsSystem::default();

    let ended = shell(&system, "echo $$")?;

    let Ended::Exited(output) = ended else {
        panic!("the run was cut: {ended:?}");
    };
    assert_eq!(output.code, Some(0), "{output:?}");
    let group = output.stdout.trim();
    assert!(!group.is_empty(), "{output:?}");
    assert!(!alive(group), "a process of the group {group} is alive");
    Ok(())
}

/// When the end of the pipe that the tool holds closes while a bounded program runs, its watcher
/// ends the program's group, long before the deadline.
///
/// Scenario: a machine whose watchers read a pipe whose writing end the test holds; `sh -c 'sleep
/// 30'`, run on a thread to a deadline 10 s away; the test drops the writing end.
///
/// Expected behavior:
/// - the run ends by itself, not cut, killed by `SIGKILL`, the watcher's signal;
/// - it ends within 5 s of the start.
#[test]
fn a_closed_end_of_the_tool_s_pipe_ends_a_running_program_s_group() -> io::Result<()> {
    let (reading, writing) = io::pipe()?;
    let system = OsSystem::watched_by(reading);
    let started = system.now();

    let ended = thread::scope(|scope| {
        let run = scope.spawn(|| shell(&system, "sleep 30"));
        drop(writing);
        run.join()
    })
    .map_err(|_| io::Error::other("the run's thread panicked"))??;

    let took = system.now().duration_since(started);
    let Ended::Exited(output) = ended else {
        panic!("the run was cut at its deadline: {ended:?}");
    };
    assert_eq!(output.signal, Some(9), "{output:?}");
    assert!(took < BOUND, "the group ended after {took:?}");
    Ok(())
}
