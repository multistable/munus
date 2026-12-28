// SPDX-License-Identifier: Apache-2.0
//! The one shape of a finding, the one shape of a tool's failure, and the exit
//! code that a run's [`Outcome`] earns.
//!
//! A finding prints as one line, `[LINT-ID] path:line: what — fix: how`. A
//! finding outranks a tool's failure: a run with both exits `1`. A tool that
//! failed outranks a stage or perch that could not reach its far side
//! ([`Cause`]).
//!
//! A finding's id is a [`Code`]: a lint of the tool's own, which only an
//! entry of [`lints`] gives, or another tool's code as its report gives it.

pub mod failure;
pub mod lints;

use std::cmp::Ordering;
use std::fmt;
use std::path::Path;

pub use failure::{Asker, Cause, ToolFailure};
use lints::{House, Lint, Staged};

/// Separates what happened from what to do, in every printed line.
pub const FIX: &str = " — fix: ";

/// Names a finding's id: a lint of the tool's own, or another tool's code.
#[derive(Clone, Debug)]
pub enum Code {
    /// A lint of the tool's own, which an entry of [`lints`] holds.
    Lint(Lint),
    /// Another tool's code, as its report gives it: the compiler's, Clippy's,
    /// rustdoc's, cargo's, cargo-deny's or cargo-shear's, or the tool's name
    /// where its report gives none. No entry holds it.
    Foreign(String),
}

impl Code {
    /// Returns another tool's code, as its report gives it.
    #[must_use]
    pub fn foreign(code: &str) -> Self {
        Self::Foreign(code.to_owned())
    }

    /// Returns the id as a finding prints it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::Lint(lint) => lint.id(),
            Self::Foreign(code) => code,
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

// Two codes are one when they print one text, and order as their texts do,
// so that findings sort and drop repeats by what is printed.
impl PartialEq for Code {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Code {}

impl PartialOrd for Code {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Code {
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl From<Lint> for Code {
    fn from(lint: Lint) -> Self {
        Self::Lint(lint)
    }
}

impl From<House> for Code {
    fn from(lint: House) -> Self {
        Self::Lint(Lint::House(lint))
    }
}

impl From<Staged> for Code {
    fn from(lint: Staged) -> Self {
        Self::Lint(Lint::Staged(lint))
    }
}

/// Holds one thing wrong with the change, where it is, and what to do.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Finding {
    /// The path, from the repository's root, with `/` between its parts.
    pub path: String,
    /// The line, counted from 1; 1 when the finding is about a whole file.
    pub line: u32,
    /// The lint's id, or the tool's own code when the tool gives one.
    pub lint: Code,
    /// What happened, as one or more full sentences.
    pub message: String,
    /// What to do, as an instruction in full sentences.
    pub fix: String,
}

impl Finding {
    /// Returns a finding, with `message` and `fix` made full sentences.
    ///
    /// # Examples
    ///
    /// ```
    /// use xtask::finding::Finding;
    /// use xtask::finding::lints::Staged;
    ///
    /// let finding = Finding::new(Staged::Rustfmt, "src/lib.rs", 3, "the file is not formatted", "run `cargo fmt --all`");
    /// assert_eq!(
    ///     finding.to_string(),
    ///     "[rustfmt] src/lib.rs:3: The file is not formatted. — fix: Run `cargo fmt --all`."
    /// );
    /// ```
    #[must_use]
    pub fn new(id: impl Into<Code>, path: &str, line: u32, message: &str, fix: &str) -> Self {
        Self {
            path: path.replace('\\', "/"),
            line: line.max(1),
            lint: id.into(),
            message: sentence(message),
            fix: sentence(fix),
        }
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "[{}] {}:{}: {}{FIX}{}",
            self.lint, self.path, self.line, self.message, self.fix
        )
    }
}

/// Holds what one stage, or a whole run, found and which tools failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// Every finding, in no order until [`Outcome::settle`] sorts them.
    pub findings: Vec<Finding>,
    /// Every tool that did not do its work.
    pub failures: Vec<ToolFailure>,
    /// What the run adds to its stage's note, as a sentence, where what it
    /// found has a word to say: preferred over what the stage says from the
    /// context alone.
    pub note: Option<String>,
}

impl Outcome {
    /// Returns an outcome that holds one tool's failure.
    #[must_use]
    pub fn failed(failure: ToolFailure) -> Self {
        Self {
            findings: Vec::new(),
            failures: vec![failure],
            note: None,
        }
    }

    /// Returns an outcome that holds these findings.
    #[must_use]
    pub fn found(findings: Vec<Finding>) -> Self {
        Self {
            findings,
            failures: Vec::new(),
            note: None,
        }
    }

    /// Moves every finding and every failure that `other` holds into this
    /// outcome.
    pub fn absorb(&mut self, other: Self) {
        self.findings.extend(other.findings);
        self.failures.extend(other.failures);
    }

    /// Returns this outcome with `note` as what the run adds to its stage's
    /// note.
    #[must_use]
    pub fn noted(mut self, note: String) -> Self {
        self.note = Some(note);
        self
    }

    /// Sorts the findings and the failures, and drops repeats, so that two
    /// runs over one tree print the same lines in the same order.
    pub fn settle(&mut self) {
        self.findings.sort();
        self.findings.dedup();
        self.failures.sort();
        self.failures.dedup();
    }

    /// Returns the exit that this outcome earns: a finding's first, then a
    /// failed tool's, then that of a far side out of reach.
    #[must_use]
    pub fn exit(&self) -> Exit {
        if !self.findings.is_empty() {
            Exit::Findings
        } else if (self.failures.iter()).any(|failure| failure.cause == Cause::Failed) {
            Exit::ToolFailed
        } else if !self.failures.is_empty() {
            Exit::Unanswered
        } else {
            Exit::Clean
        }
    }
}

/// Names the ways a command of the tool ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exit {
    /// Nothing was found, and every tool ran: exit `0`.
    Clean,
    /// At least one finding, printed on standard output: exit `1`.
    Findings,
    /// No finding, and a tool could not run: exit `2`.
    ToolFailed,
    /// No finding and no failed tool, and a far side was out of reach, a
    /// stage's of `verify` or perch's: exit `3`.
    Unanswered,
}

impl Exit {
    /// Returns the process's exit code.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Clean => 0,
            Self::Findings => 1,
            Self::ToolFailed => 2,
            Self::Unanswered => 3,
        }
    }
}

/// Returns `text` as a full sentence: one line, a capital, a full stop.
#[must_use]
pub fn sentence(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = flat.trim_end_matches([':', ',', ';']).trim();
    let mut characters = trimmed.chars();
    let Some(first) = characters.next() else {
        return String::new();
    };
    let mut out: String = first.to_uppercase().chain(characters).collect();
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// Returns `path` from the repository's root when it lies under `root`, with
/// `/` between its parts; any other path is returned as it was printed.
#[must_use]
pub fn relative(path: &str, root: &Path) -> String {
    let candidate = Path::new(path);
    let shown = candidate.strip_prefix(root).unwrap_or(candidate);
    shown.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::{Asker, Code, Exit, Finding, Outcome, ToolFailure, relative, sentence};
    use crate::finding::lints::Staged;
    use std::path::Path;

    fn finding(path: &str) -> Finding {
        Finding::new(Staged::Rustfmt, path, 1, "not formatted", "run `cargo fmt`")
    }

    fn failure() -> ToolFailure {
        ToolFailure::new("uv", "the program was not found", "install `uv`")
    }

    /// A finding prints in the one format,
    /// `[LINT-ID] path:line: what — fix: how`.
    ///
    /// Scenario: a finding of `E0425` at line 7 of `a/b.rs`, whose message and
    /// fix are each given in lower case with no full stop.
    ///
    /// Expected behavior:
    /// - it prints as ``[E0425] a/b.rs:7: Cannot find `x`. — fix: Declare
    ///   `x`.``, its message and its fix each made a sentence.
    #[test]
    fn a_finding_prints_in_the_one_format() {
        let line = Finding::new(
            Code::foreign("E0425"),
            "a/b.rs",
            7,
            "cannot find `x`",
            "declare `x`",
        )
        .to_string();

        assert_eq!(
            line,
            "[E0425] a/b.rs:7: Cannot find `x`. — fix: Declare `x`."
        );
    }

    /// A finding given line 0 is at the first line.
    ///
    /// Scenario: a finding at line 1 of `a.rs`, and a finding given line 0.
    ///
    /// Expected behavior:
    /// - the first finding is at line 1;
    /// - the finding given line 0 is at line 1.
    #[test]
    fn a_line_of_zero_is_shown_as_the_first_line() {
        assert_eq!(finding("a.rs").line, 1);
        assert_eq!(
            Finding::new(Code::foreign("x"), "a.rs", 0, "m", "f").line,
            1
        );
    }

    /// A tool failure prints on one line, with its fix.
    ///
    /// Scenario: the tool `uv` failed because the program was not found, with
    /// the fix to install `uv`, each given in lower case with no full stop.
    ///
    /// Expected behavior:
    /// - it prints as ``tool `uv` failed: The program was not found. — fix:
    ///   Install `uv`.``.
    #[test]
    fn a_tool_failure_prints_on_one_line_with_its_fix() {
        assert_eq!(
            failure().to_string(),
            "tool `uv` failed: The program was not found. — fix: Install `uv`."
        );
    }

    /// A line is a failed tool's exactly where it opens as one prints.
    ///
    /// Scenario: the line that the failure of the tool `uv` prints, a
    /// finding's line that names a tool in its words, and a note.
    ///
    /// Expected behavior:
    /// - the first is a failed tool's line;
    /// - the other two are not.
    #[test]
    fn a_line_is_a_failed_tool_s_exactly_where_it_opens_as_one_prints() {
        assert!(ToolFailure::prints(&failure().to_string()));
        assert!(!ToolFailure::prints(
            "[pin] Cargo.toml:1: The tool `uv` has no pin. — fix: Pin it."
        ));
        assert!(!ToolFailure::prints(
            "note: `reuse` ran in 0.00 s, with 0 finding(s) and 1 failed tool(s)."
        ));
    }

    /// An outcome with no finding and no tool failure is clean.
    ///
    /// Scenario: an outcome that holds nothing.
    ///
    /// Expected behavior:
    /// - its exit is clean;
    /// - the code of the clean exit is 0.
    #[test]
    fn an_empty_outcome_is_clean() {
        assert_eq!(Outcome::default().exit(), Exit::Clean);
        assert_eq!(Exit::Clean.code(), 0);
    }

    /// An outcome with a finding exits 1.
    ///
    /// Scenario: an outcome that holds one finding and no tool failure.
    ///
    /// Expected behavior:
    /// - its exit is that of findings;
    /// - the code of that exit is 1.
    #[test]
    fn a_finding_exits_one() {
        let outcome = Outcome::found(vec![finding("a.rs")]);

        assert_eq!(outcome.exit(), Exit::Findings);
        assert_eq!(Exit::Findings.code(), 1);
    }

    /// An outcome with a tool failure and no finding exits 2.
    ///
    /// Scenario: an outcome that holds one tool failure and no finding.
    ///
    /// Expected behavior:
    /// - its exit is that of a failed tool;
    /// - the code of that exit is 2.
    #[test]
    fn a_failed_tool_alone_exits_two() {
        let outcome = Outcome::failed(failure());

        assert_eq!(outcome.exit(), Exit::ToolFailed);
        assert_eq!(Exit::ToolFailed.code(), 2);
    }

    /// A finding outranks a tool failure, and the outcome keeps both.
    ///
    /// Scenario: an outcome that holds one tool failure, which then takes in an
    /// outcome that holds one finding.
    ///
    /// Expected behavior:
    /// - its exit is that of findings;
    /// - it holds the one finding and the one tool failure.
    #[test]
    fn a_finding_outranks_a_failed_tool() {
        let mut outcome = Outcome::failed(failure());
        outcome.absorb(Outcome::found(vec![finding("a.rs")]));

        assert_eq!(outcome.exit(), Exit::Findings);
        assert_eq!((outcome.findings.len(), outcome.failures.len()), (1, 1));
    }

    /// A stage or perch that could not reach its far side exits 3 alone, 2 beside a failed tool, and 1 beside a finding.
    ///
    /// Scenario: an outcome that holds the stage `reuse` and one that holds the
    /// tool `perch`, the far side of each out of reach; each then takes in a
    /// failed tool, then a finding.
    ///
    /// Expected behavior:
    /// - alone, its exit is that of a far side that did not answer, whose code
    ///   is 3;
    /// - with the failed tool, it is that of a failed tool;
    /// - with the finding too, it is that of findings.
    #[test]
    fn a_stage_or_perch_out_of_reach_exits_three_alone_and_ranks_under_a_failed_tool_and_a_finding()
    {
        assert_eq!(Exit::Unanswered.code(), 3);
        for (asker, name) in [(Asker::Stage, "reuse"), (Asker::Tool, "perch")] {
            let mut outcome = Outcome::failed(ToolFailure::unreached(asker, name, "m", "f"));

            assert_eq!(outcome.exit(), Exit::Unanswered, "{name}");
            outcome.absorb(Outcome::failed(failure()));
            assert_eq!(outcome.exit(), Exit::ToolFailed, "{name}");
            outcome.absorb(Outcome::found(vec![finding("a.rs")]));
            assert_eq!(outcome.exit(), Exit::Findings, "{name}");
        }
    }

    /// Settling an outcome sorts its findings by path and drops a repeated one.
    ///
    /// Scenario: an outcome that holds three findings, alike but for their
    /// paths: `b.rs`, `a.rs` and `b.rs` again.
    ///
    /// Expected behavior:
    /// - once settled, its findings are those of `a.rs` and `b.rs`, in that
    ///   order, and no other.
    #[test]
    fn settling_sorts_by_path_and_drops_repeats() {
        let mut outcome = Outcome::found(vec![finding("b.rs"), finding("a.rs"), finding("b.rs")]);

        outcome.settle();

        let paths: Vec<&str> = outcome.findings.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["a.rs", "b.rs"]);
    }

    /// Findings at one place sort and drop repeats by the text their codes print, a lint's or another tool's.
    ///
    /// Scenario: four findings at line 1 of `a.rs`, alike but for their codes:
    /// the stage `rustfmt`'s own lint, Clippy's `clippy::x` given as another
    /// tool's code, the house's `MAP-002`, and `rustfmt` given as another
    /// tool's code.
    ///
    /// Expected behavior:
    /// - once settled, their codes are `MAP-002`, `clippy::x` and `rustfmt`, in
    ///   that order, the order of their texts;
    /// - the two that print `rustfmt` are one, and one of them is dropped.
    #[test]
    fn findings_at_one_place_sort_and_drop_repeats_by_the_text_of_their_codes() {
        let at = |code: Code| Finding::new(code, "a.rs", 1, "m", "f");
        let mut outcome = Outcome::found(vec![
            at(Code::from(Staged::Rustfmt)),
            at(Code::foreign("clippy::x")),
            at(Code::from(crate::finding::lints::House::Map002)),
            at(Code::foreign("rustfmt")),
        ]);

        outcome.settle();

        let codes: Vec<&str> = outcome.findings.iter().map(|f| f.lint.as_str()).collect();
        assert_eq!(codes, ["MAP-002", "clippy::x", "rustfmt"]);
    }

    /// A message made a sentence gains a capital and a full stop, and loses its
    /// line breaks.
    ///
    /// Scenario: four texts: one in lower case that ends with a colon, one over
    /// two lines, one that is already a sentence, and one of spaces alone.
    ///
    /// Expected behavior:
    /// - ``to inherit `lints`, add:`` becomes ``To inherit `lints`, add.``;
    /// - `two` and `lines` on two lines become `Two lines.`;
    /// - `Done.` stays `Done.`;
    /// - the text of spaces becomes the empty text.
    #[test]
    fn a_sentence_gains_a_capital_and_a_full_stop_and_loses_line_breaks() {
        assert_eq!(
            sentence("to inherit `lints`, add:"),
            "To inherit `lints`, add."
        );
        assert_eq!(sentence("two\nlines"), "Two lines.");
        assert_eq!(sentence("Done."), "Done.");
        assert_eq!(sentence("  "), "");
    }

    /// A path under the root is shown from the root, and any other path as it
    /// is.
    ///
    /// Scenario: the root `/work/tree`, and three paths: one under it, one
    /// already from the root, and one outside it.
    ///
    /// Expected behavior:
    /// - `/work/tree/src/a.rs` is shown as `src/a.rs`;
    /// - `src/a.rs` is shown as it is;
    /// - `/elsewhere/a.rs` is shown as it is.
    #[test]
    fn a_path_under_the_root_is_shown_from_the_root() {
        let root = Path::new("/work/tree");

        assert_eq!(relative("/work/tree/src/a.rs", root), "src/a.rs");
        assert_eq!(relative("src/a.rs", root), "src/a.rs");
        assert_eq!(relative("/elsewhere/a.rs", root), "/elsewhere/a.rs");
    }
}
