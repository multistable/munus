// SPDX-License-Identifier: Apache-2.0
//! The stages that hold, in `verify` itself, what of the ten rules neither
//! the compiler nor Clippy can hold: every crate inherits the
//! workspace's lints ([`inherit`]), the sizes of files and folders
//! ([`size`]), the structural rules that ast-grep runs ([`structural`]), each
//! test's docstring, which the structural stage reads ([`docstring`]) and
//! judges by its form ([`form`]) over its blocks ([`commonmark`]), what
//! would change what ast-grep reads ([`parser`]), and each test's time
//! allowance ([`time`]).
//!
//! The compiler, Clippy and rustdoc hold the rest of what this repository
//! holds today, from `[workspace.lints]` of the root `Cargo.toml` and the
//! thresholds and lists of `clippy.toml`. Each stage here, as each lint
//! there, ships with cases that must fail.

pub mod commonmark;
pub mod docstring;
pub mod form;
pub mod inherit;
pub mod parser;
pub mod size;
pub mod structural;
pub mod time;

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::stage::Stage;
use crate::stage::tool::Tool;
use crate::system::{Invocation, Parser, System};

/// Returns the stages of this module, in the order their notes are shown.
/// The time allowance is no stage of its own: the test stage applies it to
/// the report it reads.
#[must_use]
pub fn standard() -> Vec<Box<dyn Stage>> {
    vec![
        Box::new(inherit::Inheritance),
        Box::new(size::Sizes),
        Box::new(structural::Structural),
    ]
}

/// Returns the folder of each crate that the change affects, from the root,
/// in the order of the workspace's members.
#[must_use]
pub fn crate_folders(context: &Context) -> Vec<String> {
    let chosen: Vec<String> = match affected::scope(context) {
        Scope::Nothing => Vec::new(),
        Scope::Workspace => context
            .packages
            .iter()
            .map(|package| package.name.clone())
            .collect(),
        Scope::Crates(crates) => crates.into_iter().map(|found| found.package).collect(),
    };
    context
        .packages
        .iter()
        .filter(|package| chosen.contains(&package.name))
        .map(|package| {
            package
                .manifest
                .trim_end_matches("Cargo.toml")
                .trim_end_matches('/')
                .to_owned()
        })
        .collect()
}

/// Returns the folder of each TypeScript member that the change touches, from
/// the root; every member when the change is unknown.
#[must_use]
pub fn node_folders(context: &Context) -> Vec<String> {
    (context.node_projects.iter())
        .filter(|project| context.change.touches(&format!("{project}/")))
        .cloned()
        .collect()
}

/// Returns what `found` reads from ast-grep's scan of `folders`, given `args` before them, as
/// `tool` judges the scan.
pub fn scan(
    tool: &Tool,
    system: &dyn System,
    context: &Context,
    args: &[&str],
    folders: &[String],
    found: impl FnOnce(&str) -> Vec<Finding>,
) -> Outcome {
    let mut args = args.to_vec();
    args.extend(folders.iter().map(String::as_str));
    let scan = Invocation::parser(Parser::Scan, &context.home, &args, &context.root);
    match tool.launch(system, &scan) {
        Ok(output) => {
            let findings = found(&output.stdout);
            tool.judge(&scan, &output, findings)
        }
        Err(failed) => failed,
    }
}
