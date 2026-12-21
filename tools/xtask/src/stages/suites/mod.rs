// SPDX-License-Identifier: Apache-2.0
//! The stages that run a member's own suite, each with the runner of the
//! member's language, and read back the report that runner writes:
//! [`pytest`], for a model, a client or an example in Python, and [`node`],
//! for a member in TypeScript. A client's suite runs the program that
//! [`program`] builds and names to it; each suite is started by [`launched`].

pub mod node;
pub mod program;
pub mod pytest;

use std::path::Path;

use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Output, System};

/// Runs `invocation` of the suite of `folder` with `tool`, given the program
/// ([`program::given`]), once the suite's last report at `report` is removed,
/// so that the report read after is this run's; returns the invocation as it
/// ran, and what it printed.
///
/// # Errors
///
/// Returns the outcome of a tool that failed: the old report that cannot be
/// removed, the program's build, or `tool` that cannot start.
pub fn launched(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    (folder, report): (&str, &Path),
    invocation: Invocation,
) -> Result<(Invocation, Output), Outcome> {
    if let Err(why) = system.remove(report) {
        let message = format!(
            "The old report `{}` cannot be removed: {why}",
            report.display()
        );
        return Err(Outcome::failed(ToolFailure::new(
            &tool.name,
            &message,
            "Remove the file by hand, and run `cargo xtask verify` again.",
        )));
    }
    let invocation = program::given(context, system, folder, invocation)?;
    let output = tool.launch(system, &invocation)?;
    Ok((invocation, output))
}
