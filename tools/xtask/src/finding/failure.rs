// SPDX-License-Identifier: Apache-2.0
//! The one shape of a tool that did not do its work: one that failed, and a
//! check that could not reach its far side, each on a line that opens in its
//! own words, by which what reads the lines tells the two apart.

use std::fmt;

use super::{FIX, sentence};

/// Names why a tool did not do its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    /// It failed.
    Failed,
    /// Its far side, a package index, a registry or a service it asks, was
    /// out of its reach. Only what a tool says in the words of a closed list
    /// is so ([`crate::stage::unreached`]); all else failed.
    Unreached,
}

/// Holds a tool that could not do its work. One that failed is never the
/// change's fault; one whose far side was out of reach may be, where the
/// change names what no far side holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolFailure {
    /// The program that failed, as a person would install it; of a check
    /// that could not reach its far side, the check's name.
    pub tool: String,
    /// What happened, as full sentences.
    pub message: String,
    /// What to do, as an instruction in full sentences.
    pub fix: String,
    /// Why it did not do its work.
    pub cause: Cause,
}

impl ToolFailure {
    /// The words that open the line a tool's failure prints: the one home of
    /// them, for what prints the line and for what finds it among others.
    pub const OPENS: &str = "tool `";

    /// The words around the name of a check that could not reach its far
    /// side, in the line it prints: their one home, as [`Self::OPENS`] is.
    const AROUND: (&str, &str) = ("check `", "` could not reach its far side: ");

    /// Returns whether `line` is one that a tool's failure prints, by how it
    /// opens.
    #[must_use]
    pub fn prints(line: &str) -> bool {
        line.starts_with(Self::OPENS)
    }

    /// Returns the name of the check whose far side was out of reach, where
    /// `line` is one that such a check prints.
    #[must_use]
    pub fn names_unreached(line: &str) -> Option<&str> {
        let (opens, closes) = Self::AROUND;
        line.strip_prefix(opens)?
            .split_once(closes)
            .map(|(name, _)| name)
    }

    /// Returns a tool's failure, with `message` and `fix` made full sentences.
    #[must_use]
    pub fn new(tool: &str, message: &str, fix: &str) -> Self {
        Self {
            tool: tool.to_owned(),
            message: sentence(message),
            fix: sentence(fix),
            cause: Cause::Failed,
        }
    }

    /// Returns the check `check` as one that could not reach its far side,
    /// with `message` and `fix` made full sentences.
    #[must_use]
    pub fn unreached(check: &str, message: &str, fix: &str) -> Self {
        Self {
            cause: Cause::Unreached,
            ..Self::new(check, message, fix)
        }
    }
}

impl fmt::Display for ToolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (opens, closes) = match self.cause {
            Cause::Failed => (Self::OPENS, "` failed: "),
            Cause::Unreached => Self::AROUND,
        };
        write!(
            formatter,
            "{opens}{}{closes}{}{FIX}{}",
            self.tool, self.message, self.fix
        )
    }
}

#[cfg(test)]
mod tests {
    use super::ToolFailure;

    /// The line of a check that could not reach its far side names the check, and is no failed tool's.
    ///
    /// Scenario: the line that the check `reuse` prints, whose far side was
    /// out of reach, and the line of the failed tool `uv`.
    ///
    /// Expected behavior:
    /// - the first is ``check `reuse` could not reach its far side: It says so.
    ///   — fix: Run it again.``, and names `reuse`;
    /// - the first is no failed tool's line, and the second names no check.
    #[test]
    fn the_line_of_an_unreached_check_names_the_check_and_is_no_failed_tool_s() {
        let line = ToolFailure::unreached("reuse", "it says so", "run it again").to_string();

        assert_eq!(
            line,
            "check `reuse` could not reach its far side: It says so. — fix: Run it again."
        );
        assert_eq!(ToolFailure::names_unreached(&line), Some("reuse"));
        assert!(!ToolFailure::prints(&line));
        assert_eq!(
            ToolFailure::names_unreached(&ToolFailure::new("uv", "m", "f").to_string()),
            None
        );
    }
}
