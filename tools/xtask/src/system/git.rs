// SPDX-License-Identifier: Apache-2.0
//! The one way the tool asks git: [`Invocation::git`], which only asks, and
//! [`ask_git`], which runs it and gives a git that did not answer its one
//! sentence ([`Unanswered::sentence`]).
//!
//! git's optional locks are off for it, so that a question such as
//! `git status` does not write the index back as it answers: `land` asks it
//! of its checkout so, and the hooks of theirs. They are
//! switched off by the variable and not by the option `--no-optional-locks`,
//! which git reads as the same: a git that git starts inherits the
//! variable, and the command line stays the one a person types.
//!
//! One thing the switch does not stop: `git diff` against a commit still
//! brings up to date the times that the index keeps of files whose content
//! has not moved, and git has no switch for that which leaves its answer as
//! it is.
//!
//! A merge is judged by plain git, [`Invocation::plain`] and [`ask_plain`]:
//! git with none of the settings of the machine's that change a merge, so
//! that a merge driver or a setting of the user's never decides what git's
//! own merge is. It reads no settings of the user's or of the system's, none
//! given by a git above the tool or by the environment, no attributes of the
//! user's or of the system's, no attributes of another tree, and no
//! replacement ref or grafts file; and it speaks English (`LC_ALL=C`),
//! since a line it prints is known by its first words. Left in force are
//! the checkout's own `.git/config` and `.git/info/attributes`, and git's
//! version: a judging
//! call's `--attr-source` needs git 2.43, since the option came in 2.41 and
//! `merge-tree` crashed with it until 2.43. A judging call reads the tree's
//! `.gitattributes` from a commit of `main` that it names
//! (`args/land/merges.rs`), and never from the checkout. A checkout owned
//! by another user is refused, since `safe.directory` lives in the settings
//! that are off: a git that did not answer, never a wrong answer.
//!
//! Two gits of the tool's write, and are no question: the one that lays out
//! the scratch repository of a semantic case, which is not started here, and
//! `land`'s fetch of a pull request's commits, which writes objects and no
//! ref (`args/land/merges.rs`). A judging `merge-tree --write-tree` writes
//! the objects of the tree it gives.

use std::path::Path;

use super::{Invocation, Output, RunError, System};

/// The variable by which git is told to take no lock it can do without.
pub const OPTIONAL_LOCKS: &str = "GIT_OPTIONAL_LOCKS";

/// The setting by which plain git reads no attributes file of the user's,
/// at the path a setting names or at the default one.
pub const NO_USER_ATTRIBUTES: &str = "core.attributesFile=/dev/null";

/// The variables that plain git is started with, beside [`OPTIONAL_LOCKS`]:
/// no settings of the user's or of the system's, no attributes of the
/// system's, no replacement ref or grafts file, and git's own words in
/// English, `LC_ALL=C`, since the tool knows a line git prints, of a
/// failure or a conflict, by its first words.
pub const PLAIN: [(&str, &str); 6] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
    ("GIT_ATTR_NOSYSTEM", "1"),
    ("GIT_NO_REPLACE_OBJECTS", "1"),
    ("GIT_GRAFT_FILE", "/dev/null"),
    ("LC_ALL", "C"),
];

impl Invocation {
    /// Returns an invocation of git with `args`, run in `folder`, with
    /// git's optional locks off.
    #[must_use]
    pub fn git(args: &[&str], folder: &Path) -> Self {
        Self::new("git", args, folder).with_env(OPTIONAL_LOCKS, "0")
    }

    /// Returns an invocation of plain git with `args`, run in `folder`:
    /// [`Invocation::git`]'s, after `-c` [`NO_USER_ATTRIBUTES`], with the
    /// variables of [`PLAIN`], and started without each of `inherited`, the
    /// names of the environment it would inherit, that gives git settings or
    /// attributes: every one that begins `GIT_CONFIG`, and `GIT_ATTR_SOURCE`.
    #[must_use]
    pub fn plain(args: &[&str], folder: &Path, inherited: &[String]) -> Self {
        let mut words = vec!["-c", NO_USER_ATTRIBUTES];
        words.extend_from_slice(args);
        let mut asked = Self::git(&words, folder);
        for name in inherited {
            if name.starts_with("GIT_CONFIG") || name == "GIT_ATTR_SOURCE" {
                asked = asked.without_env(name);
            }
        }
        PLAIN
            .iter()
            .fold(asked, |asked, (name, value)| asked.with_env(name, value))
    }
}

/// Holds a question that git did not answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unanswered {
    /// The words that git was asked, its command first.
    pub asked: Vec<String>,
    /// What git left where it ran and failed; why, where it did not start.
    pub left: Result<Output, RunError>,
}

impl Unanswered {
    /// Returns git's command that was asked, its first word after the
    /// options given before it, a setting by `-c` among them, such as
    /// `rev-parse`.
    #[must_use]
    pub fn command(&self) -> &str {
        self.question().first().map_or("", String::as_str)
    }

    /// Returns the words that were asked after the options given before the
    /// command: `-c` and its setting, and an option of one word such as
    /// `--attr-source=<commit>`.
    fn question(&self) -> &[String] {
        let mut rest = self.asked.as_slice();
        loop {
            match rest {
                [option, _, after @ ..] if option == "-c" => rest = after,
                [option, after @ ..] if option.starts_with("--") => rest = after,
                _ => return rest,
            }
        }
    }

    /// Returns the question as a person would type it.
    #[must_use]
    pub fn shown(&self) -> String {
        format!("git {}", self.asked.join(" "))
    }

    /// Returns `git` and the question's words before its first option, after
    /// the options given before the command, such as `git rev-parse`.
    #[must_use]
    pub fn short(&self) -> String {
        let named = (self.question().iter()).take_while(|word| !word.starts_with('-'));
        std::iter::once("git")
            .chain(named.map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Returns the tool's one sentence for a git that did not answer while
    /// something was read, which `during` says as a clause, such as "the
    /// branch was read". A git that a signal ended is said so, with the
    /// signal. A git that failed gives its reason: git ends a failure with a
    /// hint on its usage, so the reason is its line that opens with
    /// `unknown option`, which an older git prints for an option it lacks,
    /// else its line that opens with `fatal:`, or else its last words.
    #[must_use]
    pub fn sentence(&self, during: &str) -> String {
        let command = self.command();
        match &self.left {
            Ok(Output {
                signal: Some(signal),
                ..
            }) => format!("`git {command}` was ended by the signal {signal} while {during}."),
            Ok(output) => {
                let line =
                    |opening: &str| (output.stderr.lines()).find(|line| line.starts_with(opening));
                let said = line("unknown option")
                    .or_else(|| line("fatal:"))
                    .map_or_else(|| output.last_words(), str::to_owned);
                if said.is_empty() {
                    format!("`git {command}` failed while {during}.")
                } else {
                    format!("`git {command}` failed while {during}. It printed: {said}")
                }
            }
            Err(error) => format!(
                "`git {command}` did not run while {during}. {}",
                error.sentence("git")
            ),
        }
    }
}

/// Asks git with `args` in `folder`, the one way ([`Invocation::git`]), and
/// returns what it left when it exited 0.
///
/// # Errors
///
/// Returns the question as [`Unanswered`] when git did not start, or
/// exited other than 0.
pub fn ask_git(system: &dyn System, args: &[&str], folder: &Path) -> Result<Output, Unanswered> {
    let asked = Invocation::git(args, folder);
    match system.run(&asked) {
        Ok(output) if output.succeeded() => Ok(output),
        left => Err(Unanswered {
            asked: asked.args,
            left,
        }),
    }
}

/// Asks plain git ([`Invocation::plain`]) with `args` in `folder`, started
/// without the variables of the machine's environment that give git
/// settings, and returns what it left when it exited with one of `answers`:
/// `0` alone for most questions; `0` and `1` for one that answers yes or no
/// by its exit, or that writes a tree at a conflict too.
///
/// # Errors
///
/// Returns the question as [`Unanswered`] when git did not start, or
/// exited with none of `answers`.
pub fn ask_plain(
    system: &dyn System,
    args: &[&str],
    folder: &Path,
    answers: &[i32],
) -> Result<Output, Unanswered> {
    let asked = Invocation::plain(args, folder, &system.names());
    match system.run(&asked) {
        Ok(output) if output.code.is_some_and(|code| answers.contains(&code)) => Ok(output),
        left => Err(Unanswered {
            asked: asked.args,
            left,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{Invocation, OPTIONAL_LOCKS, Output, RunError, Unanswered};
    use std::path::Path;

    /// Returns each of `names` as the tool holds a name.
    fn owned(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    /// A git that failed is said in one sentence, with its reason.
    ///
    /// Scenario: the question `log`, asked while the branch was read, to
    /// which git answered a line that opens with `fatal:` and then a hint on
    /// its usage; and the same question, to which git printed nothing.
    ///
    /// Expected behavior:
    /// - the first is said with what was asked, what was being read and
    ///   git's `fatal:` line, never the hint after it;
    /// - the second is said with no word on what git printed.
    #[test]
    fn a_git_that_failed_is_said_in_one_sentence_with_its_reason() {
        let failed = |stderr: &str| Unanswered {
            asked: vec!["log".to_owned(), "x..HEAD".to_owned()],
            left: Ok(Output {
                code: Some(128),
                signal: None,
                stdout: String::new(),
                stderr: stderr.to_owned(),
            }),
        };

        assert_eq!(
            failed("fatal: bad revision 'x..HEAD'\nusage: git log\n")
                .sentence("the branch was read"),
            "`git log` failed while the branch was read. It printed: fatal: bad revision 'x..HEAD'"
        );
        assert_eq!(
            failed("").sentence("the branch was read"),
            "`git log` failed while the branch was read."
        );
    }

    /// A git that did not start is said in one sentence, with why.
    ///
    /// Scenario: the question `status`, asked while the checkout was read,
    /// on a machine with no `git` on `PATH`.
    ///
    /// Expected behavior:
    /// - it is said with what was asked, what was being read, and the
    ///   tool's one wording of a program that was not found.
    #[test]
    fn a_git_that_did_not_start_is_said_in_one_sentence_with_why() {
        let unstarted = Unanswered {
            asked: vec!["status".to_owned(), "--porcelain".to_owned()],
            left: Err(RunError::NotFound),
        };

        assert_eq!(
            unstarted.sentence("the checkout was read"),
            "`git status` did not run while the checkout was read. The program `git` was not found on `PATH`."
        );
    }

    /// git is started with its optional locks off, and with the words it is
    /// given and no other.
    ///
    /// Scenario: an invocation of git with the words `status --porcelain`,
    /// in the folder `/r`.
    ///
    /// Expected behavior:
    /// - it is shown as `git status --porcelain`, and runs in `/r`;
    /// - the one variable it sets is `GIT_OPTIONAL_LOCKS`, to `0`.
    #[test]
    fn git_is_started_with_its_optional_locks_off_and_with_the_words_it_is_given() {
        let asked = Invocation::git(&["status", "--porcelain"], Path::new("/r"));

        assert_eq!(asked.shown(), "git status --porcelain");
        assert_eq!(asked.cwd, Path::new("/r"));
        assert_eq!(asked.env, [(OPTIONAL_LOCKS.to_owned(), "0".to_owned())]);
    }

    /// Plain git reads no attributes of the user's, is started with the
    /// variables that turn the machine's settings off, and without each it
    /// would inherit that gives git settings or attributes.
    ///
    /// Scenario: an invocation of plain git with the words `merge-tree
    /// --write-tree a b`, in the folder `/r`, by a tool whose environment
    /// holds `HOME`, `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_0`,
    /// `GIT_CONFIG_PARAMETERS`, which a `git -c` above the tool leaves,
    /// `GIT_CONFIG_GLOBAL`, `GIT_ATTR_SOURCE` and `GIT_DIR`.
    ///
    /// Expected behavior:
    /// - it is shown as `git -c core.attributesFile=/dev/null merge-tree
    ///   --write-tree a b`, and runs in `/r`;
    /// - it sets `GIT_OPTIONAL_LOCKS` to `0`, `GIT_CONFIG_GLOBAL` to
    ///   `/dev/null`, `GIT_CONFIG_NOSYSTEM` and `GIT_ATTR_NOSYSTEM` to `1`,
    ///   `GIT_NO_REPLACE_OBJECTS` to `1`, `GIT_GRAFT_FILE` to `/dev/null`
    ///   and `LC_ALL` to `C`, in that order;
    /// - it starts without the five that begin `GIT_CONFIG` or are
    ///   `GIT_ATTR_SOURCE`, in the order they were given, and keeps `HOME`
    ///   and `GIT_DIR`.
    #[test]
    fn plain_git_reads_no_attributes_of_the_user_s_and_starts_without_the_settings_it_would_inherit()
     {
        let inherited = owned(&[
            "HOME",
            "GIT_CONFIG_COUNT",
            "GIT_CONFIG_KEY_0",
            "GIT_CONFIG_PARAMETERS",
            "GIT_CONFIG_GLOBAL",
            "GIT_ATTR_SOURCE",
            "GIT_DIR",
        ]);

        let asked = Invocation::plain(
            &["merge-tree", "--write-tree", "a", "b"],
            Path::new("/r"),
            &inherited,
        );

        assert_eq!(
            asked.shown(),
            "git -c core.attributesFile=/dev/null merge-tree --write-tree a b"
        );
        assert_eq!(asked.cwd, Path::new("/r"));
        let set: Vec<(&str, &str)> = (asked.env.iter())
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            set,
            [
                (OPTIONAL_LOCKS, "0"),
                ("GIT_CONFIG_GLOBAL", "/dev/null"),
                ("GIT_CONFIG_NOSYSTEM", "1"),
                ("GIT_ATTR_NOSYSTEM", "1"),
                ("GIT_NO_REPLACE_OBJECTS", "1"),
                ("GIT_GRAFT_FILE", "/dev/null"),
                ("LC_ALL", "C"),
            ]
        );
        assert_eq!(
            asked.unset,
            owned(&[
                "GIT_CONFIG_COUNT",
                "GIT_CONFIG_KEY_0",
                "GIT_CONFIG_PARAMETERS",
                "GIT_CONFIG_GLOBAL",
                "GIT_ATTR_SOURCE",
            ])
        );
    }

    /// A question of plain git that failed is said by its command, past the
    /// options given before it.
    ///
    /// Scenario: plain git's question `--attr-source=m merge-tree
    /// --write-tree a b`, to which
    /// git answered `fatal: not something we can merge`, asked while a merge
    /// was judged.
    ///
    /// Expected behavior:
    /// - its command is `merge-tree`, and its short form `git merge-tree`;
    /// - it is said as `git merge-tree` that failed, with git's line, and
    ///   shown whole, the options among it.
    #[test]
    fn a_question_of_plain_git_that_failed_is_said_by_its_command_past_the_options_before_it() {
        let words = ["--attr-source=m", "merge-tree", "--write-tree", "a", "b"];
        let asked = Invocation::plain(&words, Path::new("/r"), &[]);
        let failed = Unanswered {
            asked: asked.args,
            left: Ok(Output {
                code: Some(128),
                signal: None,
                stdout: String::new(),
                stderr: "fatal: not something we can merge\n".to_owned(),
            }),
        };

        assert_eq!(failed.command(), "merge-tree");
        assert_eq!(failed.short(), "git merge-tree");
        assert_eq!(
            failed.sentence("a merge was judged"),
            "`git merge-tree` failed while a merge was judged. It printed: fatal: not something we can merge"
        );
        assert_eq!(
            failed.shown(),
            "git -c core.attributesFile=/dev/null --attr-source=m merge-tree --write-tree a b"
        );
    }
}
