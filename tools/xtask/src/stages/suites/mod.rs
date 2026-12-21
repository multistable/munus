// SPDX-License-Identifier: Apache-2.0
//! The stages that run a member's own suite, each with the runner of the
//! member's language, and read back the report that runner writes:
//! [`pytest`], for a model, a client or an example in Python, and [`node`],
//! for a member in TypeScript. A client's suite runs the program that
//! [`program`] builds and names to it; each suite is made ready to start by
//! [`prepared`], and pytest's is started by [`launched`].

pub mod node;
pub mod program;
pub mod pytest;

use std::path::Path;

use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::system::{Invocation, Output, System};

/// Runs `invocation` of the suite of `folder` with `tool`, made ready by
/// [`prepared`]; returns the invocation as it ran, and what it printed.
///
/// # Errors
///
/// Returns the outcome of a tool that failed: what [`prepared`] fails, or
/// `tool` that cannot start.
pub fn launched(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    suite: (&str, &Path),
    invocation: Invocation,
) -> Result<(Invocation, Output), Outcome> {
    let invocation = prepared(context, system, tool, suite, invocation)?;
    let output = tool.launch(system, &invocation)?;
    Ok((invocation, output))
}

/// Makes `invocation` of the suite of `folder` ready to start with `tool`:
/// the folder of its report at `report` is made, since Node makes none and
/// fails its run without it, the suite's last report there is removed, so
/// that the report read after is this run's, and the program is given
/// ([`program::given`]); returns the invocation as it is to run.
///
/// # Errors
///
/// Returns the outcome of a tool that failed: the report's folder that cannot
/// be made, the old report that cannot be removed, or the program's build.
pub fn prepared(
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    (folder, report): (&str, &Path),
    invocation: Invocation,
) -> Result<Invocation, Outcome> {
    let made = report
        .parent()
        .map_or(Ok(()), |kept| system.make_folder(kept));
    if let Err(why) = made {
        let message = format!(
            "The folder of the report `{}` cannot be made: {why}",
            report.display()
        );
        return Err(Outcome::failed(ToolFailure::new(
            &tool.name,
            &message,
            "Make the folder by hand, and run `cargo xtask verify` again.",
        )));
    }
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
    program::given(context, system, folder, invocation)
}
