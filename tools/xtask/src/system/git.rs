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
//! One git of the tool's is no question, and is not started here: the one
//! that lays out the scratch repository of a semantic case, which writes.

use std::path::Path;

use super::{Invocation, Output, RunError, System};

/// The variable by which git is told to take no lock it can do without.
pub const OPTIONAL_LOCKS: &str = "GIT_OPTIONAL_LOCKS";

impl Invocation {
    /// Returns an invocation of git with `args`, run in `folder`, with
    /// git's optional locks off.
    #[must_use]
    pub fn git(args: &[&str], folder: &Path) -> Self {
        Self::new("git", args, folder).with_env(OPTIONAL_LOCKS, "0")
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
    /// Returns git's command that was asked, its first word, such as
    /// `rev-parse`.
    #[must_use]
    pub fn command(&self) -> &str {
        self.asked.first().map_or("", String::as_str)
    }

    /// Returns the question as a person would type it.
    #[must_use]
    pub fn shown(&self) -> String {
        format!("git {}", self.asked.join(" "))
    }

    /// Returns `git` and the question's words before its first option, such
    /// as `git rev-parse`.
    #[must_use]
    pub fn short(&self) -> String {
        let named = self.asked.iter().take_while(|word| !word.starts_with('-'));
        std::iter::once("git")
            .chain(named.map(String::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// Returns the tool's one sentence for a git that did not answer while
    /// something was read, which `during` says as a clause, such as "the
    /// branch was read". A git that failed gives its reason: git ends a
    /// failure with a hint on its usage, so the reason is its line that
    /// opens with `fatal:`, or else its last words.
    #[must_use]
    pub fn sentence(&self, during: &str) -> String {
        let command = self.command();
        match &self.left {
            Ok(output) => {
                let said = output
                    .stderr
                    .lines()
                    .find(|line| line.starts_with("fatal:"))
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

#[cfg(test)]
mod tests {
    use super::{Invocation, OPTIONAL_LOCKS, Output, RunError, Unanswered};
    use std::path::Path;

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
}
