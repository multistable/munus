// SPDX-License-Identifier: Apache-2.0
//! The stages that `verify` runs over this repository, and the list that
//! composes them. What every stage shares to run a tool is
//! [`crate::stage::tool`].
//!
//! Each stage reads its tool's own report into findings. A tool that exits
//! non-zero and reports nothing that reads as a finding has failed.

pub mod chart;
pub mod clippy;
pub mod dependencies;
pub mod dependents;
pub mod doc;
pub mod doctest;
pub mod format;
pub mod graph;
pub mod guides;
pub mod jscpd;
pub mod nextest;
pub mod pnpm;
pub mod replay;
pub mod reuse;
pub mod suites;

use std::path::Path;

use crate::affected;
use crate::changed::judged;
use crate::context::Context;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::known;
use crate::known::listed::listed;
use crate::stage::Stage;
use crate::stage::tool::cargo;
use crate::stages::graph::Graph;
use crate::system::{Invocation, System};

/// The variables of the caller's environment that would add options to every
/// run of Node, a module preloaded or `--test-only` among them, or make its
/// test runner report as another runner's child. Every stage that starts
/// Node, itself or through pnpm, starts it without them, so that no variable
/// of the caller's chooses what runs or what it says.
pub const NODE_UNSET: [&str; 2] = ["NODE_OPTIONS", "NODE_TEST_CONTEXT"];

/// Returns every stage of `verify`, in the order their notes are shown: the
/// lints, the kernel's build with no `std`, the dependency policy and the
/// unused dependencies of [`dependencies`], the portal's build of [`pnpm::site`] and each TypeScript member's checks of
/// [`pnpm::typescript`], the checks of
/// [`crate::rules`], the map lint of [`crate::map`], code written twice of
/// [`jscpd`], the lints on the guides of [`guides`],
/// the known findings and the trailers of [`crate::known`], the generated
/// files of `gen::Gen`, then the tests, the kit's vectors replayed against
/// the kernel by [`replay`], the release's checks, the chart of [`chart`],
/// then one run of tests for each model. `graph` is what the doc tests read of the
/// workspace. Each stage whose findings `known.toml` may hold is wrapped by
/// [`crate::known::listed::listed`].
///
/// The check of the crates that depend on a changed one,
/// [`dependents::Dependents`], is not in the list: with it, `verify` after a
/// one-line edit of a stand-in kernel of 20,000 lines took a median past the
/// 10 seconds that the plan allows. It goes after `clippy` when it is let in.
#[must_use]
pub fn standard(context: &Context, graph: &Graph) -> Vec<Box<dyn Stage>> {
    let mut stages: Vec<Box<dyn Stage>> = vec![
        Box::new(format::Format),
        Box::new(clippy::Clippy),
        Box::new(doc::Doc),
        Box::new(dependencies::no_std::NoStd),
        Box::new(reuse::Reuse),
        Box::new(dependencies::deny::Deny),
        Box::new(dependencies::shear::Shear),
        listed(Box::new(dependencies::features::Features)),
        Box::new(dependencies::package::Package),
        Box::new(pnpm::site::Site),
    ];
    for project in &context.node_projects {
        stages.push(Box::new(pnpm::typescript::TypeScript::new(project)));
    }
    stages.extend(crate::rules::standard().into_iter().map(listed));
    stages.push(listed(Box::new(crate::map::Map)));
    stages.push(Box::new(jscpd::Jscpd));
    stages.push(Box::new(guides::Guides));
    stages.push(Box::new(known::Known));
    stages.push(Box::new(crate::r#gen::Gen));
    stages.extend([
        Box::new(nextest::Nextest) as Box<dyn Stage>,
        Box::new(replay::Replay),
        Box::new(doctest::Doctest::new(graph)),
        Box::new(crate::release::Release),
        Box::new(chart::Chart),
    ]);
    for model in &context.models {
        stages.push(Box::new(suites::pytest::Pytest::new(model)));
    }
    for project in &context.node_projects {
        stages.push(Box::new(suites::node::Node::new(project)));
    }
    stages
}

/// Returns an invocation of cargo with `command`, then the arguments that
/// choose the crates the change affects (`whole` for the workspace), then
/// `rest`.
#[must_use]
pub fn cargo_for(context: &Context, command: &[&str], whole: &str, rest: &[&str]) -> Invocation {
    let chosen = affected::packages(&affected::scope(context), whole);
    let mut args: Vec<&str> = command.to_vec();
    args.extend(chosen.iter().map(String::as_str));
    args.extend_from_slice(rest);
    cargo(context, &args)
}

/// Returns a finding, under `lint`, for each file named one of `names` that
/// lies below the root: in the change's paths, or every file that git
/// tracks or would track when the change is unknown.
#[must_use]
pub fn nested(
    context: &Context,
    system: &dyn System,
    lint: Staged,
    names: &[&str],
) -> Vec<Finding> {
    judged(context, system)
        .iter()
        .filter(|path| {
            let file = Path::new(path);
            file.parent().is_some_and(|folder| !folder.as_os_str().is_empty())
                && file
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| names.contains(&name))
        })
        .map(|path| {
            let name = Path::new(path)
                .file_name()
                .map_or_default(|name| name.to_string_lossy().into_owned());
            Finding::new(
                lint,
                path,
                1,
                &format!(
                    "The file `{name}` replaces the root's configuration for every crate below it, so a run by hand there judges by other rules than `verify`"
                ),
                &format!("Remove it, and change the root's `{name}`, which its owner reviews"),
            )
        })
        .collect()
}
