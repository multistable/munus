// SPDX-License-Identifier: Apache-2.0
//! The machine itself, [`OsSystem`]: what [`System`] asks of it, done by the standard library
//! and the programs it starts.

use std::io;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime};

use super::{Ended, Invocation, Lock, Output, RunError, System, copy, deadline};

/// The machine itself: programs, files, the environment and the clock. It is
/// made once, in `main`, before any program is started, and holds the pipe
/// whose end tells each watcher of a bounded run that the tool has ended
/// (`system/deadline.rs`).
#[derive(Debug, Default)]
pub struct OsSystem {
    /// The tool's one pipe, whose writing end closes when the tool ends.
    ending: deadline::Ending,
}

impl OsSystem {
    /// A machine whose watchers end their runs' groups when every writing end
    /// of `reading`'s pipe has closed, as the tool's own does when the tool
    /// ends: a test holds that end, and drops it.
    #[must_use]
    pub const fn watched_by(reading: io::PipeReader) -> Self {
        Self {
            ending: deadline::Ending::read(reading),
        }
    }
}

impl System for OsSystem {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let output = command(invocation)
            .output()
            .map_err(|error| not_started(&error))?;
        Ok(Output {
            code: output.status.code(),
            signal: output.status.signal(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        std::fs::read_to_string(path).map_err(|error| error.to_string())
    }

    fn remove(&self, path: &Path) -> Result<(), String> {
        match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }

    fn write(&self, path: &Path, text: &str) -> Result<(), String> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        }
        std::fs::write(path, text).map_err(|error| error.to_string())
    }

    fn make_folder(&self, folder: &Path) -> Result<(), String> {
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        let Ok(entries) = std::fs::read_dir(directory) else {
            return Vec::new();
        };
        // An entry that cannot be read is left out, as the documented answer
        // for a directory that cannot be read is no entry at all.
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .collect();
        paths.sort();
        paths
    }

    fn var(&self, name: &str) -> Option<String> {
        // A value that is not Unicode cannot name a program or a directory
        // that a command line is built from, so it counts as unset.
        std::env::var(name).ok()
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the tool's one clock: every stage reads the time through `System`"
    )]
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn copy(&self, root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
        copy::made(root, files, folder)
    }

    fn input(&self) -> Result<String, String> {
        io::read_to_string(io::stdin()).map_err(|error| error.to_string())
    }

    fn run_until(&self, invocation: &Invocation, deadline: Instant) -> Result<Ended, RunError> {
        let left = deadline.saturating_duration_since(self.now());
        if left.is_zero() {
            return Ok(Ended::Cut(Output::default()));
        }
        let mut started = deadline::Process::start(command(invocation), self.ending.watched())
            .map_err(|error| not_started(&error))?;
        Ok(deadline::wait(&mut started, left))
    }

    fn modified(&self, path: &Path) -> Option<SystemTime> {
        std::fs::metadata(path)
            .and_then(|metadata| metadata.modified())
            .ok()
    }

    fn lock(&self, path: &Path) -> Result<Option<Lock>, String> {
        Lock::take(path)
    }

    fn names(&self) -> Vec<String> {
        (std::env::vars_os())
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect()
    }
}

/// Returns why a program did not start, from the system's own reason.
fn not_started(error: &io::Error) -> RunError {
    if error.kind() == io::ErrorKind::NotFound {
        RunError::NotFound
    } else {
        RunError::Refused(error.to_string())
    }
}

/// Returns the command that starts `invocation`'s program: in its directory,
/// in the environment this program was started with, less the variables the
/// invocation takes from it, then with those it sets.
fn command(invocation: &Invocation) -> Command {
    let mut command = Command::new(&invocation.program);
    command.args(&invocation.args).current_dir(&invocation.cwd);
    for name in &invocation.unset {
        command.env_remove(name);
    }
    command.envs(invocation.env.iter().map(|(name, value)| (name, value)));
    command
}

#[cfg(test)]
mod tests {
    use super::{Invocation, command};
    use std::ffi::OsStr;
    use std::path::Path;

    /// The machine starts a program without the variables that its invocation
    /// takes from the environment, and with those it sets: `EDITOR`, taken
    /// and set, is set. The command is built and no program is started.
    ///
    /// Scenario: an invocation of `cargo test` in `/r` that sets `EDITOR` to
    /// `ed`, takes `SNAPSHOTS` and then `EDITOR` from the environment, and sets
    /// `RUSTDOCFLAGS` to `-D warnings`.
    ///
    /// Expected behavior:
    /// - the command's changes to the environment are, in order, `EDITOR` set
    ///   to `ed`, `RUSTDOCFLAGS` set to `-D warnings` and `SNAPSHOTS` taken
    ///   away, and no other.
    #[test]
    fn a_program_starts_without_the_variables_its_invocation_takes_from_the_environment() {
        let invocation = Invocation::new("cargo", &["test"], Path::new("/r"))
            .with_env("EDITOR", "ed")
            .without_env("SNAPSHOTS")
            .without_env("EDITOR")
            .with_env("RUSTDOCFLAGS", "-D warnings");

        let command = command(&invocation);

        let changed: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
        assert_eq!(
            changed,
            [
                (OsStr::new("EDITOR"), Some(OsStr::new("ed"))),
                (OsStr::new("RUSTDOCFLAGS"), Some(OsStr::new("-D warnings"))),
                (OsStr::new("SNAPSHOTS"), None),
            ]
        );
    }
}
