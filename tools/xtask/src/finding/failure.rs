// SPDX-License-Identifier: Apache-2.0
//! The one shape of a tool that did not do its work: one that failed, and one
//! whose far side was out of reach, a stage of `verify` or perch, each on a
//! line that opens in its own words, by which what reads the lines tells them
//! apart.

use std::fmt;

use super::{FIX, sentence};

/// Names why a tool did not do its work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cause {
    /// It failed.
    Failed,
    /// Its far side, a package index, a registry or a service it asks, was
    /// out of its reach. Of a stage of `verify`, only what a tool says in the
    /// words of a closed list is so ([`crate::stage::unreached`]); of perch,
    /// its exit 1. All else failed.
    Unreached(Asker),
}

/// Names what asked a far side that was out of reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Asker {
    /// A stage of `verify`, by its name.
    Stage,
    /// A tool that no stage runs, which is perch.
    Tool,
}

impl Cause {
    /// Returns the words around the name in the line that this cause prints:
    /// the one home of them, for what prints the line and for what finds it
    /// among others.
    const fn around(self) -> (&'static str, &'static str) {
        match self {
            Self::Failed => ("tool `", "` failed: "),
            Self::Unreached(Asker::Stage) => ("stage `", "` could not reach its far side: "),
            Self::Unreached(Asker::Tool) => ("tool `", "` could not reach its far side: "),
        }
    }

    /// Returns the name that `line` holds, where it is one that this cause
    /// prints, by how it opens.
    fn names(self, line: &str) -> Option<&str> {
        let (opens, closes) = self.around();
        let (name, _) = line.strip_prefix(opens)?.split_once(closes)?;
        (!name.contains('`')).then_some(name)
    }
}

/// Holds a tool that could not do its work. One that failed is never the
/// change's fault; one whose far side was out of reach may be, where the
/// change names what no far side holds.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToolFailure {
    /// The program that failed, as a person would install it; of a stage
    /// whose far side was out of reach, the stage's name.
    pub tool: String,
    /// What happened, as full sentences.
    pub message: String,
    /// What to do, as an instruction in full sentences.
    pub fix: String,
    /// Why it did not do its work.
    pub cause: Cause,
}

impl ToolFailure {
    /// Returns whether `line` is one that a tool that failed prints, by how
    /// it opens.
    #[must_use]
    pub fn prints(line: &str) -> bool {
        Cause::Failed.names(line).is_some()
    }

    /// Returns the name that `line` holds, where it is one that a stage or
    /// perch prints whose far side was out of reach.
    #[must_use]
    pub fn names_unreached(line: &str) -> Option<&str> {
        [Asker::Stage, Asker::Tool]
            .into_iter()
            .find_map(|asker| Cause::Unreached(asker).names(line))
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

    /// Returns the `asker` named `name` as one that could not reach its far
    /// side, with `message` and `fix` made full sentences.
    #[must_use]
    pub fn unreached(asker: Asker, name: &str, message: &str, fix: &str) -> Self {
        Self {
            cause: Cause::Unreached(asker),
            ..Self::new(name, message, fix)
        }
    }
}

impl fmt::Display for ToolFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (opens, closes) = self.cause.around();
        write!(
            formatter,
            "{opens}{}{closes}{}{FIX}{}",
            self.tool, self.message, self.fix
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Asker, ToolFailure};

    /// The line of a far side out of reach names the stage or the tool, and is no failed tool's.
    ///
    /// Scenario: the line that the stage `reuse` prints and the line that the
    /// tool `perch` prints, the far side of each out of reach, and the line of
    /// the failed tool `uv`, which quotes the first.
    ///
    /// Expected behavior:
    /// - the first is ``stage `reuse` could not reach its far side: It says so.
    ///   — fix: Run it again.``, and names `reuse`;
    /// - the second opens ``tool `perch` could not reach its far side: ``, and
    ///   names `perch`;
    /// - neither is a failed tool's line, and the third is one and names
    ///   nothing out of reach.
    #[test]
    fn the_line_of_a_far_side_out_of_reach_names_the_stage_or_the_tool_and_is_no_failed_tool_s() {
        let line = |asker, name| {
            ToolFailure::unreached(asker, name, "it says so", "run it again").to_string()
        };
        let (stage, tool) = (line(Asker::Stage, "reuse"), line(Asker::Tool, "perch"));
        let failed = ToolFailure::new("uv", &stage, "f").to_string();

        assert_eq!(
            stage,
            "stage `reuse` could not reach its far side: It says so. — fix: Run it again."
        );
        assert_eq!(
            tool,
            "tool `perch` could not reach its far side: It says so. — fix: Run it again."
        );
        assert_eq!(ToolFailure::names_unreached(&stage), Some("reuse"));
        assert_eq!(ToolFailure::names_unreached(&tool), Some("perch"));
        assert!(!ToolFailure::prints(&stage) && !ToolFailure::prints(&tool));
        assert!(ToolFailure::prints(&failed));
        assert_eq!(ToolFailure::names_unreached(&failed), None);
    }
}
