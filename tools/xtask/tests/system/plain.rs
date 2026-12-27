// SPDX-License-Identifier: Apache-2.0
//! Plain git on git itself: each way a machine gives git a merge of its own
//! is planted in an environment the test gives whole, a merge is made by it
//! as that machine's git made one, and `land`'s judging and `remainder` are
//! asked of the merge through that same environment.
//!
//! Each switch of plain git has its case here, which fails without it:
//!
//! | Switch | Its case |
//! |---|---|
//! | `GIT_CONFIG_GLOBAL=/dev/null` | a merge driver of the user's, the command `true`, in `~/.gitconfig` |
//! | `-c core.attributesFile=/dev/null` | `union` in the user's attributes, at their default path |
//! | the names that begin `GIT_CONFIG` removed | `merge.directoryRenames` given through `GIT_CONFIG_COUNT`, and a driver given through `GIT_CONFIG_PARAMETERS`, as a `git -c` above the tool leaves it |
//! | `GIT_NO_REPLACE_OBJECTS=1` | a replacement of `main`'s commit |
//! | `GIT_GRAFT_FILE=/dev/null` | a grafts file at git's default path |
//! | `--attr-source=<a commit of main>` | a `.gitattributes` in the head's own tree, the checkout at the head: `merge=union` for `land`'s judging, the merge `remainder` reads against |
//! | `--text`, in `remainder`'s diff | a NUL byte in a file's line, and `-diff` in the change's own attributes, which `--attr-source` alone also keeps out |
//!
//! `GIT_CONFIG_NOSYSTEM=1` and `GIT_ATTR_NOSYSTEM=1` are held by their words
//! alone, in `system/git.rs`'s test of `Invocation::plain`: the system's
//! files are the machine's, and no test writes them. So is the removal of
//! `GIT_ATTR_SOURCE`: its case, a tree whose `.gitattributes` gives every
//! file to `union`, named by the variable, fails only without both the
//! removal and `--attr-source`, which git takes over the variable.
//!
//! The files of a pull request that `land` reads from git are asked of plain
//! git too (`files`).
//!
//! A driver's attribute is put in the repository's own `.git/info/attributes`,
//! which plain git leaves in force: an attribute that names a driver no
//! setting defines merges as text.
//!
//! Every git a test starts to lay a scratch repository out runs with no
//! settings of the user's or of the system's, a fixed identity and date, the
//! branch it names, and a home and a folder of the test's own, so that no
//! merge driver or signing of this machine decides a test.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use xtask::args::land::github::{Commit, Github};
use xtask::args::land::merges;
use xtask::system::{Invocation, OsSystem, Output, RunError, System};

mod files;
mod read;
mod shown;
mod ways;

/// The variables of every git that lays a scratch repository out, beside
/// `PATH` and `HOME`.
const LAYING: [(&str, &str); 9] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_AUTHOR_NAME", "A Tester"),
    ("GIT_AUTHOR_EMAIL", "tester@example.com"),
    ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z"),
    ("GIT_COMMITTER_NAME", "A Tester"),
    ("GIT_COMMITTER_EMAIL", "tester@example.com"),
    ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z"),
];

/// A machine whose environment is the one given, whole: `PATH`, the test's
/// own home and what the test plants, and nothing else of this machine's. A
/// program starts as `OsSystem` starts one, from that environment: without
/// the variables its invocation takes away, then with those it sets.
struct Planted {
    /// The environment the tool was started with.
    vars: Vec<(String, String)>,
}

impl Planted {
    /// The machine of `home`, with `planted` in its environment.
    fn new(home: &Path, planted: &[(&str, &str)]) -> Self {
        let mut vars = vec![
            ("PATH".to_owned(), std::env::var("PATH").unwrap_or_default()),
            ("HOME".to_owned(), home.to_string_lossy().into_owned()),
        ];
        vars.extend(
            planted
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
        );
        Self { vars }
    }

    /// Runs git with `args` in `folder`, as this machine's git, and returns
    /// what it printed, trimmed; a git that does not start or fails is an
    /// error that says what it printed.
    fn git(&self, folder: &Path, args: &[&str]) -> io::Result<String> {
        let output = (self.run(&Invocation::new("git", args, folder)))
            .map_err(|error| io::Error::other(format!("git {args:?}: {error:?}")))?;
        if !output.succeeded() {
            return Err(io::Error::other(format!("git {args:?}: {}", output.stderr)));
        }
        Ok(output.stdout.trim().to_owned())
    }
}

impl System for Planted {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let mut command = Command::new(&invocation.program);
        command
            .args(&invocation.args)
            .current_dir(&invocation.cwd)
            .env_clear();
        command.envs(self.vars.iter().map(|(name, value)| (name, value)));
        for name in &invocation.unset {
            command.env_remove(name);
        }
        command.envs(invocation.env.iter().map(|(name, value)| (name, value)));
        let output = command
            .output()
            .map_err(|error| RunError::Refused(error.to_string()))?;
        Ok(Output {
            code: output.status.code(),
            signal: None,
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        })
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

    fn var(&self, name: &str) -> Option<String> {
        let set = self.vars.iter().rev().find(|(var, _)| var == name);
        set.map(|(_, value)| value.clone())
    }

    fn now(&self) -> Instant {
        OsSystem::default().now()
    }

    fn names(&self) -> Vec<String> {
        self.vars.iter().map(|(name, _)| name.clone()).collect()
    }
}

/// A scratch repository of a test's own: its folder, and the home of the
/// machine that judges it.
struct Scratch {
    /// The repository.
    repo: PathBuf,
    /// The home of every machine of the test.
    home: PathBuf,
}

impl Scratch {
    /// An empty repository on the branch `main`, for the test `name`, with a
    /// root manifest that states an address no test fetches from.
    fn new(name: &str) -> io::Result<Self> {
        let own = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("plain-{name}"));
        let _ = fs::remove_dir_all(&own);
        let (repo, home) = (own.join("repo"), own.join("home"));
        fs::create_dir_all(&repo)?;
        fs::create_dir_all(&home)?;
        let scratch = Self { repo, home };
        scratch.laid(&["init", "--quiet", "--initial-branch=main"])?;
        scratch.write(
            "Cargo.toml",
            "repository = \"https://example.invalid/owner/name\"\n",
        )?;
        Ok(scratch)
    }

    /// The machine that lays the repository out.
    fn laying(&self) -> Planted {
        Planted::new(&self.home, &LAYING)
    }

    /// Runs the laying git with `args` in the repository.
    fn laid(&self, args: &[&str]) -> io::Result<String> {
        self.laying().git(&self.repo, args)
    }

    /// Writes `text` to `path` in the repository, or under the home where
    /// `path` opens with `~/`.
    fn write(&self, path: &str, text: &str) -> io::Result<()> {
        let (under, path) = path
            .strip_prefix("~/")
            .map_or((&self.repo, path), |rest| (&self.home, rest));
        if let Some((folder, _)) = path.rsplit_once('/') {
            fs::create_dir_all(under.join(folder))?;
        }
        fs::write(under.join(path), text)
    }

    /// Commits every file of the repository with `message`, and returns the
    /// commit's id.
    fn commit(&self, message: &str) -> io::Result<String> {
        self.laid(&["add", "--all"])?;
        self.laid(&["commit", "--quiet", "--message", message])?;
        self.laid(&["rev-parse", "HEAD"])
    }

    /// Lays out two branches that git's own merge cannot join in `a.txt`
    /// ([`Self::conflicting_in`]).
    fn conflicting(&self) -> io::Result<(String, String)> {
        self.conflicting_in("a.txt")
    }

    /// Lays out two branches that git's own merge cannot join: from a base
    /// in which `file` reads `one`, `main` makes it `main` and `side` makes
    /// it `side`. Returns the ids of `side` and of `main`.
    fn conflicting_in(&self, file: &str) -> io::Result<(String, String)> {
        self.write(file, "one\n")?;
        self.commit("base")?;
        self.laid(&["switch", "--quiet", "--create", "side"])?;
        self.write(file, "side\n")?;
        let side = self.commit("side")?;
        self.laid(&["switch", "--quiet", "main"])?;
        self.write(file, "main\n")?;
        Ok((side, self.commit("main")?))
    }

    /// Lays out a folder that `main` renames while `side` adds a file to it:
    /// from a base that holds `dir/x.txt`, `main` moves `dir` to `new`, and
    /// `side` adds `dir/b.txt`. Returns the ids of `side` and of `main`.
    fn renaming(&self) -> io::Result<(String, String)> {
        self.write("dir/x.txt", "x\n")?;
        self.commit("base")?;
        self.laid(&["switch", "--quiet", "--create", "side"])?;
        self.write("dir/b.txt", "b\n")?;
        let side = self.commit("side")?;
        self.laid(&["switch", "--quiet", "main"])?;
        self.laid(&["mv", "dir", "new"])?;
        Ok((side, self.commit("main")?))
    }

    /// Returns the merge of `main` into `side` that `machine`'s git makes: its
    /// tree is that git's merge of the two, and its parents `side` and
    /// `main`.
    fn merged_by(&self, machine: &Planted, (side, main): (&str, &str)) -> io::Result<Commit> {
        let args = [
            "merge-tree",
            "--write-tree",
            "--no-messages",
            "-z",
            side,
            main,
        ];
        let printed = (machine.run(&Invocation::new("git", &args, &self.repo)))
            .map_err(|error| io::Error::other(format!("{error:?}")))?;
        let tree = printed
            .stdout
            .split('\0')
            .next()
            .unwrap_or_default()
            .to_owned();
        let id = self.laid(&[
            "commit-tree",
            &tree,
            "-p",
            side,
            "-p",
            main,
            "-m",
            "Merge `main` into the branch",
        ])?;
        Ok(Commit {
            id,
            message: "Merge `main` into the branch\n".to_owned(),
            tree,
            parents: vec![side.to_owned(), main.to_owned()],
        })
    }

    /// Returns `land`'s notes of a pull request whose head is `merge`, as
    /// `machine` judges them, `main` being at `main`.
    fn notes(&self, machine: &Planted, main: &str, merge: &Commit) -> io::Result<Vec<String>> {
        let github = Github::new(machine, &self.repo);
        let commits = [merge.clone()];
        merges::notes(&github, machine, &self.repo, (main, &merge.id), &commits)
            .map_err(|failure| io::Error::other(format!("{failure:?}")))
    }
}

/// Returns the note `land` gives of `merge`, whose tree differs from plain
/// git's own merge of its parents in `files`.
fn differs(merge: &Commit, files: &str) -> String {
    format!(
        "The commit `{}` merges `main` into the branch, and git's own merge of its parents, with no setting of the user's or of the system's (the checkout's own count), does not give its tree: it differs in {files}. That part was written by a hand or a tool, and is read before a record names the head; `cargo xtask remainder <the commit that was read> {}` shows it with all else added since the read.",
        short(&merge.id),
        merge.id
    )
}

/// Returns the first ten characters of `id`, as the tool names a commit.
fn short(id: &str) -> String {
    id.chars().take(10).collect()
}

/// Lays out the two branches that cannot be joined, gives the attribute of
/// a driver named `t` to every file in the repository's own attributes, and
/// returns the merge that `planted`, a machine of the test's home, makes of
/// them, with `main`'s id; `before` writes the planted files first.
fn driven(
    name: &str,
    before: impl Fn(&Scratch) -> io::Result<()>,
    planted: &[(&str, &str)],
) -> io::Result<(Scratch, Planted, Commit, String)> {
    let scratch = Scratch::new(name)?;
    let (side, main) = scratch.conflicting()?;
    scratch.write(".git/info/attributes", "* merge=t\n")?;
    before(&scratch)?;
    let machine = Planted::new(&scratch.home, planted);
    let merge = scratch.merged_by(&machine, (&side, &main))?;
    Ok((scratch, machine, merge, main))
}
