// SPDX-License-Identifier: Apache-2.0
//! What a stage asks of the machine, as one value: run a program, read, write,
//! list, copy and remove files, read a variable, read the clock. A hook asks four
//! things more: standard input, a program run to a deadline, when a file was
//! last written, and a lock.
//!
//! [`OsSystem`] is the machine itself. The crate's tests pass a fake, so that
//! no test starts a program, touches a file or reads the time; those of the copy
//! and its lock alone, `tests/system/`, write files, as they hold what files do,
//! and those of plain git there start git, in a scratch repository of their own,
//! as they hold what git does.
//!
//! A program run to a deadline is killed at it with every program of its
//! process group, and so is one whose tool ends first (`system/deadline.rs`).
//!
//! The tool starts ast-grep, the parser of its structural scans, one way
//! alone: [`Invocation::parser`]. The stage `ast-grep` finds what could
//! still change what it reads (`rules/parser.rs`), and the structural rules
//! `parser-start`, `parser-name` and `parser-program` a start of it that goes
//! another way. The tool asks git one way alone too, [`Invocation::git`] and
//! [`ask_git`], which only ask, and judges a merge by plain git one way,
//! [`Invocation::plain`] and [`ask_plain`] (`system/git.rs`).

mod copy;
mod deadline;
mod git;
mod lock;
mod output;

pub use git::{NO_USER_ATTRIBUTES, OPTIONAL_LOCKS, PLAIN, Unanswered, ask_git, ask_plain};
pub use lock::Lock;
pub use output::Output;

use std::io;
use std::os::unix::process::ExitStatusExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Instant, SystemTime};

/// The folder of the tool's own configuration of ast-grep, under the tool's
/// folder: `sgconfig.yml`, the structural rules and their cases.
pub const PARSER_FOLDER: &str = "src/rules/ast-grep";

/// Names a command of ast-grep that the tool starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Parser {
    /// `scan`: rules over the files under the paths it is given.
    Scan,
    /// `run`: one pattern or kind over the files under the paths it is given.
    Run,
    /// `test`: the structural rules' own cases.
    Test,
}

/// Holds one program to run: what, with which arguments, where, and with which
/// variables added to the environment it inherits, and which taken from it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invocation {
    /// The program, as found on `PATH`, or a path to it.
    pub program: String,
    /// The arguments, in order.
    pub args: Vec<String>,
    /// The directory it runs in.
    pub cwd: PathBuf,
    /// Variables set for this program alone.
    pub env: Vec<(String, String)>,
    /// Variables of the environment it inherits that this program starts
    /// without. A variable that `env` sets is set all the same.
    pub unset: Vec<String>,
}

impl Invocation {
    /// Returns an invocation of `program` with `args`, run in `cwd`.
    #[must_use]
    pub fn new(program: &str, args: &[&str], cwd: &Path) -> Self {
        Self {
            program: program.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
            cwd: cwd.to_path_buf(),
            env: Vec::new(),
            unset: Vec::new(),
        }
    }

    /// Returns an invocation of ast-grep's `command` with `args`, run in
    /// `root`, under the tool's own configuration, the `sgconfig.yml` of
    /// [`PARSER_FOLDER`] in `home`, the tool's folder from the root, so that
    /// no configuration in the tree or above it changes what it reads. A
    /// command that walks folders also obeys no `.ignore` file, in the tree
    /// or above it, and enters a folder whose name opens with a dot, which it
    /// passes over otherwise (a hidden file it reads either way), but git's
    /// own folder at any depth. It still obeys git's ignore rules, which say
    /// what the tree holds.
    #[must_use]
    pub fn parser(command: Parser, home: &str, args: &[&str], root: &Path) -> Self {
        let config = format!("{home}/{PARSER_FOLDER}/sgconfig.yml");
        let (name, walks) = match command {
            Parser::Scan => ("scan", true),
            Parser::Run => ("run", true),
            Parser::Test => ("test", false),
        };
        let mut all = vec![name, "--config", config.as_str()];
        if walks {
            // `--no-ignore hidden` alone would walk into git's own folder.
            all.extend([
                "--no-ignore",
                "dot",
                "--no-ignore",
                "hidden",
                "--globs",
                "!.git",
            ]);
        }
        all.extend_from_slice(args);
        Self::new("ast-grep", &all, root)
    }

    /// Returns this invocation with one more variable set.
    #[must_use]
    pub fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Returns this invocation, started without one more variable of the
    /// environment it inherits.
    #[must_use]
    pub fn without_env(mut self, name: &str) -> Self {
        self.unset.push(name.to_owned());
        self
    }

    /// Returns the command line as a person would type it, the program named
    /// without its folder.
    #[must_use]
    pub fn shown(&self) -> String {
        let mut words = vec![self.name()];
        words.extend(self.args.iter().cloned());
        words.join(" ")
    }

    /// Returns the program and the words before its first option, such as
    /// `cargo nextest run`: the command's name.
    #[must_use]
    pub fn short(&self) -> String {
        let mut words = vec![self.name()];
        words.extend(
            self.args
                .iter()
                .take_while(|arg| !arg.starts_with('-'))
                .cloned(),
        );
        words.join(" ")
    }

    /// Returns the program's name, without its folder.
    #[must_use]
    pub fn name(&self) -> String {
        Path::new(&self.program).file_name().map_or_else(
            || self.program.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

/// Names why a program did not start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// No program of that name is on `PATH`.
    NotFound,
    /// The program exists and could not start; the text is the system's reason.
    Refused(String),
}

impl RunError {
    /// Returns the sentence that says `program` did not start, and why: the
    /// tool's one wording of it.
    #[must_use]
    pub fn sentence(&self, program: &str) -> String {
        match self {
            Self::NotFound => format!("The program `{program}` was not found on `PATH`."),
            Self::Refused(why) => format!("The program `{program}` could not start: {why}"),
        }
    }
}

/// Names how a program run to a deadline ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ended {
    /// It ended by itself: what it left behind.
    Exited(Output),
    /// The deadline came first, and it was killed: what it had printed
    /// until then.
    Cut(Output),
}

/// What a stage may ask of the machine. The one value that every stage gets.
///
/// The last six methods, a copy, the four that only a hook asks and the names
/// of the environment, each have a default body: a test's machine that does
/// not give one gets the harmless answer (nothing copied, no input, a program
/// that runs to its end, no time, a lock that is free, no name). The real
/// machine, [`OsSystem`], gives all six.
pub trait System: Sync {
    /// Runs a program to its end and returns what it printed.
    ///
    /// # Errors
    ///
    /// Returns [`RunError`] when the program could not start.
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError>;

    /// Returns a file's text.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the file cannot be read.
    fn read(&self, path: &Path) -> Result<String, String>;

    /// Removes a file; a file that does not exist is already removed.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the file exists and stays.
    fn remove(&self, path: &Path) -> Result<(), String>;

    /// Writes `text` to a file, making the folders above it first.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the file cannot be written.
    fn write(&self, path: &Path, text: &str) -> Result<(), String>;

    /// Returns the entries of a directory, sorted; none when it cannot be read.
    fn list(&self, directory: &Path) -> Vec<PathBuf>;

    /// Returns a variable of the environment this program was started with.
    fn var(&self, name: &str) -> Option<String>;

    /// Returns the time now, for the notes that say how long a stage took.
    fn now(&self) -> Instant;

    /// Makes `folder` hold a copy of each of `files`, given from `root`, and
    /// nothing else, for a tool that walks all that it finds. No other program
    /// that asks for the same folder touches it for as long as the value
    /// returned lives; it waits its turn. What is gone since it was listed, a
    /// link and a folder are left out. By default, nothing is copied.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the folder cannot be made, or a file
    /// that is there cannot be copied; and says so when a name listed holds
    /// U+FFFD, by which no file is found, or when nothing listed is there.
    fn copy(&self, root: &Path, files: &[String], folder: &Path) -> Result<Lock, String> {
        let _ = (root, files, folder);
        Ok(Lock::default())
    }

    /// Returns the whole of standard input, on which a hook's payload
    /// arrives. By default, nothing.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when it cannot be read.
    fn input(&self) -> Result<String, String> {
        Ok(String::new())
    }

    /// Runs a program until it ends or the clock reaches `deadline`. At the
    /// deadline it kills the program, with every program of its group, and
    /// returns what was printed until then; if the tool ends first, the group
    /// is killed with it. By default the program runs to
    /// its end.
    ///
    /// # Errors
    ///
    /// Returns [`RunError`] when the program could not start.
    fn run_until(&self, invocation: &Invocation, deadline: Instant) -> Result<Ended, RunError> {
        let _ = deadline;
        self.run(invocation).map(Ended::Exited)
    }

    /// Returns when a file was last written; none when it cannot be read.
    /// By default, none.
    fn modified(&self, path: &Path) -> Option<SystemTime> {
        let _ = path;
        None
    }

    /// Takes the lock at `path`, for as long as the value returned lives;
    /// `None` when another program holds it. By default the lock is free.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when the lock's file cannot be made.
    fn lock(&self, path: &Path) -> Result<Option<Lock>, String> {
        let _ = path;
        Ok(Some(Lock::default()))
    }

    /// Returns the name of each variable of the environment this program was
    /// started with, for a program that must start without some of them
    /// ([`Invocation::plain`]). By default, none.
    fn names(&self) -> Vec<String> {
        Vec::new()
    }

    /// Makes the folder `folder`, with each folder above it that is missing,
    /// for a program that writes into it and makes none. By default, nothing
    /// is made.
    ///
    /// # Errors
    ///
    /// Returns the system's reason when a folder cannot be made.
    fn make_folder(&self, folder: &Path) -> Result<(), String> {
        let _ = folder;
        Ok(())
    }
}

/// The machine itself: programs, files, the environment and the clock. It is
/// made once, in `main`, before any program is started, and holds the pipe
/// whose end tells each watcher of a bounded run that the tool has ended
/// (`system/deadline.rs`).
#[derive(Debug, Default)]
pub struct OsSystem {
    /// The tool's one pipe, whose writing end closes when the tool ends.
    ending: deadline::Ending,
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
    use super::{Invocation, Parser, command};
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

    /// An invocation is shown as a person types it, its program named without
    /// its folder.
    ///
    /// Scenario: an invocation of `/t/bin/cargo` with the words
    /// `nextest run --workspace`.
    ///
    /// Expected behavior:
    /// - it is shown as `cargo nextest run --workspace`;
    /// - its short form, the words before its first option, is
    ///   `cargo nextest run`.
    #[test]
    fn an_invocation_is_shown_as_typed_with_the_program_s_name() {
        let invocation = Invocation::new(
            "/t/bin/cargo",
            &["nextest", "run", "--workspace"],
            Path::new("/r"),
        );

        assert_eq!(invocation.shown(), "cargo nextest run --workspace");
        assert_eq!(invocation.short(), "cargo nextest run");
    }

    /// Every command of ast-grep starts under the tool's own configuration,
    /// and one that walks folders obeys no `.ignore` file and passes over no
    /// hidden folder but git's own.
    ///
    /// Scenario: the tool's folder `tools/xtask`, and each command of ast-grep
    /// that the tool starts, `scan`, `run` and `test`, given one argument of
    /// its own.
    ///
    /// Expected behavior:
    /// - `scan` runs as `ast-grep scan --config
    ///   tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot
    ///   --no-ignore hidden --globs !.git` and its argument;
    /// - `run` the same, with `run`;
    /// - `test` runs with the same `--config` and its argument, and no
    ///   `--no-ignore` nor `--globs`, since it walks no folder;
    /// - each runs at the root.
    #[test]
    fn ast_grep_starts_under_the_tool_s_configuration_and_a_walk_passes_over_only_git_s_own() {
        let root = Path::new("/r");
        let line = |command| Invocation::parser(command, "tools/xtask", &["x"], root);

        let started = [Parser::Scan, Parser::Run, Parser::Test].map(line);

        assert_eq!(
            started.iter().map(Invocation::shown).collect::<Vec<_>>(),
            [
                "ast-grep scan --config tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot --no-ignore hidden --globs !.git x",
                "ast-grep run --config tools/xtask/src/rules/ast-grep/sgconfig.yml --no-ignore dot --no-ignore hidden --globs !.git x",
                "ast-grep test --config tools/xtask/src/rules/ast-grep/sgconfig.yml x",
            ]
        );
        assert!(started.iter().all(|one| one.cwd == root));
    }
}
