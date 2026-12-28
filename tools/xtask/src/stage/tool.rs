// SPDX-License-Identifier: Apache-2.0
//! What every stage shares to run a tool: starting it, telling its
//! findings from its failure, the cargo command at the root, the decision
//! of a stage that runs cargo, and a finding about a whole file.

use std::path::Path;
use std::time::Instant;

use crate::affected;
use crate::context::Context;
use crate::finding::{Code, Finding, Outcome, ToolFailure};
use crate::stage::Decision;
use crate::stage::junit::{self, Failed};
use crate::stage::unreached;
use crate::system::{Ended, Invocation, Output, RunError, System};

/// How to install cargo, which every cargo command needs.
pub const CARGO_INSTALL: &str =
    "Install the Rust toolchain with `rustup`, and put `cargo` on `PATH`.";

/// Holds a tool's name as a person installs it, and how to install it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tool {
    /// The tool's name.
    pub name: String,
    /// What to do when it is missing, as an instruction.
    pub install: String,
}

impl Tool {
    /// Returns a tool with its name and how to install it.
    #[must_use]
    pub fn new(name: &str, install: &str) -> Self {
        Self {
            name: name.to_owned(),
            install: install.to_owned(),
        }
    }

    /// Runs `invocation` as this tool. A program that cannot start is the
    /// failure of that program, which is cargo when this tool is a cargo
    /// command.
    ///
    /// # Errors
    ///
    /// Returns an [`Outcome`] that holds the failure when it cannot start.
    pub fn launch(&self, system: &dyn System, invocation: &Invocation) -> Result<Output, Outcome> {
        system
            .run(invocation)
            .map_err(|error| self.unstarted(invocation, &error))
    }

    /// Runs `invocation` as this tool until it ends or the clock reaches
    /// `deadline`, at which the program is killed with every program it
    /// started ([`System::run_until`]). A program that cannot start is
    /// failed as [`Tool::launch`] fails it.
    ///
    /// # Errors
    ///
    /// Returns an [`Outcome`] that holds the failure when it cannot start.
    pub fn launch_until(
        &self,
        system: &dyn System,
        invocation: &Invocation,
        deadline: Instant,
    ) -> Result<Ended, Outcome> {
        system
            .run_until(invocation, deadline)
            .map_err(|error| self.unstarted(invocation, &error))
    }

    /// The failure of the program of `invocation`, which could not start.
    fn unstarted(&self, invocation: &Invocation, error: &RunError) -> Outcome {
        let program = invocation.name();
        let message = error.sentence(&program);
        let install = if program == "cargo" && self.name != "cargo" {
            CARGO_INSTALL
        } else {
            &self.install
        };
        Outcome::failed(ToolFailure::new(&program, &message, install))
    }

    /// Returns the failed cases of the `JUnit` report at `report`. No report
    /// is no case: the tool stopped before it wrote one, and its exit decides.
    ///
    /// # Errors
    ///
    /// Returns this tool's failure when the report is there and cannot be read.
    pub fn cases(&self, system: &dyn System, report: &Path) -> Result<Vec<Failed>, ToolFailure> {
        let Ok(xml) = system.read(report) else {
            return Ok(Vec::new());
        };
        junit::failed(&xml).map_err(|why| {
            ToolFailure::new(
                &self.name,
                &format!("The report `{}` cannot be read: {why}", report.display()),
                &format!(
                    "Read `{}` by hand, and run `cargo xtask verify` again.",
                    report.display()
                ),
            )
        })
    }

    /// Returns the outcome of a run: its findings when it reported any, clean
    /// when it exited 0, and else this tool's failure. A cargo command that
    /// cargo does not have is a tool that is not installed, and a tool that
    /// says so in the words of [`unreached`] could not reach its far side.
    #[must_use]
    pub fn judge(
        &self,
        invocation: &Invocation,
        output: &Output,
        findings: Vec<Finding>,
    ) -> Outcome {
        if !findings.is_empty() || output.succeeded() {
            return Outcome::found(findings);
        }
        if output.stderr.contains("error: no such command") {
            let message = format!(
                "`{}` is not a command that cargo has, so `{}` is not installed.",
                invocation.short(),
                self.name
            );
            return Outcome::failed(ToolFailure::new(&self.name, &message, &self.install));
        }
        if let Some(unreached) = unreached::read(&self.name, invocation, output) {
            return Outcome::failed(unreached);
        }
        let code = output
            .code
            .map_or_else(|| "a signal".to_owned(), |code| format!("code {code}"));
        let message = format!(
            "`{}` ended with {code} and reported no finding. It printed: {}",
            invocation.short(),
            output.last_words()
        );
        let fix = format!(
            "Run `{}` alone to read the whole of its output, and correct what stops it.",
            invocation.shown()
        );
        Outcome::failed(ToolFailure::new(&self.name, &message, &fix))
    }
}

/// The word by which cargo stops where it would write `Cargo.lock`.
pub const LOCKED: &str = "--locked";

/// Returns an invocation of cargo at the repository's root that asserts the
/// lockfile, [`LOCKED`] at the end of `args`, so that cargo stops where it
/// would write `Cargo.lock` (`PIN-002`); where they hold [`LOCKED`], it
/// stands once. Where `args` hold `--`, the end is another program's and
/// nothing is added: Clippy, the replayer and the generators start as they
/// are. What covers them is the early assertion: `verify` asserts the
/// lockfile before any stage starts (`doctor::lockfile`), so a command
/// started without [`LOCKED`] meets a fitting lockfile all the same.
#[must_use]
pub fn cargo(context: &Context, args: &[&str]) -> Invocation {
    let mut words = args.to_vec();
    if !words.contains(&LOCKED) && !words.contains(&"--") {
        words.push(LOCKED);
    }
    cargo_as_given(context, &words)
}

/// Returns an invocation of cargo at the repository's root with `args` as
/// they are: for a tool that takes [`LOCKED`] only at a place of its own,
/// whose caller says why it goes without, and for [`description`].
#[must_use]
pub fn cargo_as_given(context: &Context, args: &[&str]) -> Invocation {
    Invocation::new(&context.cargo, args, &context.root)
}

/// Returns `cargo metadata --format-version 1 --no-deps`, the workspace's
/// own description. It resolves nothing, so [`LOCKED`] would assert nothing
/// there, and it goes without.
#[must_use]
pub fn description(context: &Context) -> Invocation {
    cargo_as_given(context, &["metadata", "--format-version", "1", "--no-deps"])
}

/// Returns whether the change affects a crate of the Rust workspace, the
/// decision of every stage that runs cargo.
#[must_use]
pub fn rust_decision(context: &Context) -> Decision {
    match affected::scope(context) {
        affected::Scope::Nothing => Decision::Skip(no_crate(context)),
        affected::Scope::Workspace | affected::Scope::Crates(_) => Decision::Run,
    }
}

/// Returns why a stage that runs cargo does not run for a change that
/// affects no crate.
#[must_use]
pub fn no_crate(context: &Context) -> String {
    context
        .change
        .untouched("no Rust crate and no file of the workspace's build")
}

/// Returns a finding at `path`'s first line, for a fact about a whole file.
#[must_use]
pub fn at_file(lint: impl Into<Code>, path: &str, message: &str, fix: &str) -> Finding {
    Finding::new(lint, path, 1, message, fix)
}
