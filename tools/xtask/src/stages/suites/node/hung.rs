// SPDX-License-Identifier: Apache-2.0
//! A run of a TypeScript member's suite that did not end within its bound ([`super::RUN`]).
//!
//! Node writes its report when the whole run ends, so a run killed at its bound leaves a report
//! that names no case, and no file. The stage then runs each of the suite's files alone, in the
//! order Node runs them, each under a bound of its own ([`super::FILE`]), and stops at the first
//! that does not end: whether a process ended is the one fact read, and it needs no reading of
//! what the process wrote. Either way the stage fails as a tool, never with a finding, which
//! could read as a test's failure: it names the file that does not end alone, or says that each
//! ends alone and the files together do not.
//!
//! The cost falls on this path alone: the run's bound, then each file before the first that does
//! not end, to its end, and that file's bound.

use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::stages::suites::program;
use crate::system::{Ended, System};

use super::{FILE, Node, RUN};

/// Runs each of `files`, the suite's test files from the root in the order Node runs them, alone
/// under its bound, and returns the failure of the run that did not end: at the first file that
/// does not end alone, or at the suite when each does.
#[must_use]
pub fn outcome(
    stage: &Node,
    context: &Context,
    system: &dyn System,
    tool: &Tool,
    files: &[String],
) -> Outcome {
    let report = (context.scratch("node")).join(format!("{}-file.xml", stage.key()));
    for file in files {
        let inner = (file.strip_prefix(&format!("{}/", stage.project))).unwrap_or(file);
        let invocation = stage.invocation(context, &report.to_string_lossy(), &[inner]);
        let ended = program::given(context, system, &stage.project, invocation)
            .and_then(|invocation| tool.launch_until(system, &invocation, system.now() + FILE));
        match ended {
            Ok(Ended::Exited(_)) => {}
            Ok(Ended::Cut(_)) => return alone(&stage.project, file),
            Err(failed) => return failed,
        }
    }
    together(&stage.project, files.len())
}

/// The failure of the suite of `project`, whose file `file` does not end alone.
fn alone(project: &str, file: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(
        "node",
        &format!(
            "The suite of `{project}` did not end within {} s, and its file `{file}` run alone did not end within {} s: something the file starts still runs, such as a timer, a server or a socket, and keeps its process alive. The files after it, in the order Node runs them, were not tried.",
            RUN.as_secs(),
            FILE.as_secs()
        ),
        "Close what the file's tests open, in the test or in an `after` hook, and run `cargo xtask verify --tests` again, which runs the suite under its bound; run alone by hand, the file would not end.",
    ))
}

/// The failure of the suite of `project`, whose `count` files each end alone.
fn together(project: &str, count: usize) -> Outcome {
    Outcome::failed(ToolFailure::new(
        "node",
        &format!(
            "The suite of `{project}` did not end within {} s, though each of its {count} file(s) ends alone within {} s: something the files share stays open, or waits on another file, such as a port, a lock, or a server one file leaves for the next.",
            RUN.as_secs(),
            FILE.as_secs()
        ),
        "Find what one file leaves open for another, or waits on from it, and close it in the file that opens it; then run `cargo xtask verify --tests` again.",
    ))
}
