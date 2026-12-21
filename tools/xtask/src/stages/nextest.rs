// SPDX-License-Identifier: Apache-2.0
//! The workspace's tests, run by cargo-nextest under the `verify` profile of
//! `tools/xtask/nextest.toml`, and read back from the `JUnit` report it writes.
//! That file is nextest's whole configuration: the repository's own,
//! `.config/nextest.toml`, is not read. Every test of each affected crate
//! runs ([`crate::affected`]).
//!
//! What the stages that run tests share is here too: the variables that
//! tell a test to rewrite what it compares with, which they start their
//! programs without ([`rewrite`]), and the keys of a manifest that switch a
//! crate's tests off, which they refuse ([`switched`]).
//!
//! nextest keeps its reports in `target/nextest` under the workspace's root,
//! wherever cargo builds. `verify` moves that folder under cargo's target
//! directory with a second configuration, written for each run.
//!
//! A failed test is a finding that says what its panic said ([`failed`]).
//! Each test's time allowance is judged here too, on the same report, by
//! [`crate::rules::time`]. The tests of the store on Postgres are given a throwaway Postgres
//! ([`postgres`]), and those of the anchor as an object a throwaway object store ([`objects`]),
//! each a container ([`containers`]).

pub mod containers;
pub mod failed;
pub mod objects;
pub mod postgres;
pub mod rewrite;
pub mod switched;

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::affected;
use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::junit::{self, Timed};
use crate::rules::time;
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::{Tool, cargo, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

use self::containers::Server;

/// The profile of `tools/xtask/nextest.toml` that `verify` runs.
const PROFILE: &str = "verify";

/// The folder under nextest's store that keeps the report of each test timed again alone, a store
/// of its own for each, numbered in turn from 1, so that a run's report holds every one.
const KEPT: &str = "alone";

/// The workspace's tests.
#[derive(Clone, Copy, Debug)]
pub struct Nextest;

impl Stage for Nextest {
    fn name(&self) -> &'static str {
        "nextest"
    }

    fn kind(&self) -> Kind {
        Kind::Test
    }

    fn decide(&self, context: &Context) -> Decision {
        rust_decision(context)
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let version = context.pin("cargo-nextest").unwrap_or("its pinned version");
        let tool = Tool::new(
            "cargo-nextest",
            &format!("Install it with `cargo install --locked cargo-nextest --version {version}`."),
        );
        let set = rewrite::entries(context, system);
        if !set.is_empty() {
            return Outcome::found(set);
        }
        let (report, store) = match prepare(context, system) {
            Ok(prepared) => prepared,
            Err(failed) => return failed,
        };
        let scope = affected::scope(context);
        let servers = match started(context, system, &scope) {
            Ok(servers) => servers,
            Err(failed) => return failed,
        };
        let (mut outcome, timed) = tested(
            context,
            system,
            (&tool, &scope, &servers),
            (&report, &store),
        );
        for server in &servers {
            outcome.absorb(containers::stopped(context, system, server));
        }
        let said: Vec<String> = servers.iter().filter_map(Server::said).collect();
        let said = (outcome.note.take()).or_else(|| (!said.is_empty()).then(|| said.join(" ")));
        outcome.note = [said, timed]
            .into_iter()
            .flatten()
            .reduce(|said, timed| format!("{said} {timed}"));
        outcome
    }
}

/// Starts the throwaway servers the tests `scope` chooses need, Postgres's and the object
/// store's, in that order; where the second fails, the first is removed.
fn started(
    context: &Context,
    system: &dyn System,
    scope: &affected::Scope,
) -> Result<[Server; 2], Outcome> {
    let postgres = postgres::started(context, system, scope)?;
    match objects::started(context, system, scope) {
        Ok(objects) => Ok([postgres, objects]),
        Err(mut failed) => {
            failed.absorb(containers::stopped(context, system, &postgres));
            Err(failed)
        }
    }
}

/// Returns `invocation`, given the address of each server the stage started.
fn given(servers: &[Server], invocation: Invocation) -> Invocation {
    servers
        .iter()
        .fold(invocation, |invocation, server| server.given(invocation))
}

/// Runs the tests `scope` chooses under the stage's profile, each run given the servers'
/// addresses, and judges what they found, their time allowance and the keys that switch tests
/// off; with what the note says of the tests timed again alone, where any was.
fn tested(
    context: &Context,
    system: &dyn System,
    (tool, scope, servers): (&Tool, &affected::Scope, &[Server]),
    (report, store): (&Path, &Path),
) -> (Outcome, Option<String>) {
    let chosen = affected::packages(scope, "--workspace");
    let mut selection: Vec<&str> = chosen.iter().map(String::as_str).collect();
    match scope {
        // Every test of each affected crate runs, and an affected crate
        // that holds no test is no failure.
        affected::Scope::Crates(_) => selection.extend(["--no-tests", "warn"]),
        affected::Scope::Nothing | affected::Scope::Workspace => {}
    }
    let invocation = given(servers, invocation(context, store, PROFILE, &selection));
    let output = match tool.launch(system, &invocation) {
        Ok(output) => output,
        Err(failed) => return (failed, None),
    };
    let mut outcome = if output.succeeded() {
        Outcome::default()
    } else {
        failures(tool, &invocation, &output, report, context, system)
    };
    let (late, timed) = allowance(context, system, servers, report);
    outcome.absorb(Outcome::found(late));
    outcome.absorb(Outcome::found(switched::manifest_keys(
        context,
        system,
        Staged::Nextest,
        &["autotests", "test", "harness"],
    )));
    (outcome, timed)
}

/// Returns cargo's invocation of nextest under `profile`, on the crates and
/// tests that `selection` chooses, with the store's configuration at `store`.
fn invocation(context: &Context, store: &Path, profile: &str, selection: &[&str]) -> Invocation {
    // Given as nextest's configuration, so that the repository's own,
    // `.config/nextest.toml`, is never read: a filter or a profile there
    // cannot leave a test out of `verify`'s run.
    let config = context
        .root
        .join(&context.home)
        .join(affected::NEXTEST_CONFIG);
    let config = config.to_string_lossy();
    let store = format!("xtask-store:{}", store.display());
    let mut args: Vec<&str> = vec!["nextest", "run"];
    args.extend_from_slice(selection);
    args.extend([
        "--profile",
        profile,
        "--config-file",
        &config,
        "--tool-config-file",
        &store,
        "--user-config-file",
        "none",
        "--cargo-message-format",
        "json",
    ]);
    rewrite::without(cargo(context, &args))
}

/// The outcome of a run that did not pass: what the build found, and each
/// failed test of the report.
fn failures(
    tool: &Tool,
    invocation: &Invocation,
    output: &Output,
    report: &Path,
    context: &Context,
    system: &dyn System,
) -> Outcome {
    let mut findings = compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc");
    // A lint of cargo's own that stops the build, which nextest passes on from
    // cargo's standard error.
    findings.extend(cargo_findings(&output.stderr, &context.root));
    // With no report, the build or the tool stopped first; what the build
    // found is above, and a tool that found nothing is judged below.
    match tool.cases(system, report) {
        Ok(cases) => findings.extend(cases.iter().map(|case| failed::finding(case, context))),
        Err(failure) => {
            return Outcome {
                findings,
                failures: vec![failure],
                note: None,
            };
        }
    }
    tool.judge(invocation, output, findings)
}

/// The findings of `TEST-027` on the report at `report`: each test past its
/// allowance, timed again alone. A report that cannot be read gives no time;
/// the run's own outcome says why. With them, what the note says of the tests
/// timed again alone, a line each, where any was.
fn allowance(
    context: &Context,
    system: &dyn System,
    servers: &[Server],
    report: &Path,
) -> (Vec<Finding>, Option<String>) {
    let cases = system
        .read(report)
        .ok()
        .and_then(|xml| junit::timed(&xml).ok())
        .unwrap_or_default();
    let mut lines = Vec::new();
    let found = time::judge(
        &cases,
        |case| {
            let turn = lines.len() + 1;
            let again = alone(context, system, servers, case, turn);
            lines.push(format!("\n  {}", time::again(turn, case, again)));
            again
        },
        |case| time::place(case, context, system),
    );
    let kept = context.target.join("nextest").join(KEPT).join("<turn>");
    let kept = relative(&kept.join(time::ALONE).to_string_lossy(), &context.root);
    let timed = (!lines.is_empty()).then(|| {
        format!(
            "It timed {} test(s) again alone, each with a report of its own in `{kept}/junit.xml`:{}",
            lines.len(),
            lines.concat()
        )
    });
    (found, timed)
}

/// Runs one case alone under the profile [`time::ALONE`], the `turn`-th timed
/// again, with a store of its own under [`KEPT`] whose report stays there, and
/// returns how long it took; `None` when it could not be run or timed.
fn alone(
    context: &Context,
    system: &dyn System,
    servers: &[Server],
    case: &Timed,
    turn: usize,
) -> Option<Duration> {
    let kept = context
        .target
        .join("nextest")
        .join(KEPT)
        .join(turn.to_string());
    let store = context.scratch(&format!("nextest-store-alone-{turn}.toml"));
    system.write(&store, &store_config(&kept)).ok()?;
    let report = kept.join(time::ALONE).join("junit.xml");
    system.remove(&report).ok()?;
    let package = case.class.split("::").next()?;
    let expression = format!("binary_id(={}) & test(={})", case.class, case.name);
    let selection = ["-p", package, "-E", expression.as_str()];
    system
        .run(&given(
            servers,
            invocation(context, &store, time::ALONE, &selection),
        ))
        .ok()?;
    let xml = system.read(&report).ok()?;
    junit::timed(&xml)
        .ok()?
        .into_iter()
        .find(|timed| timed.class == case.class && timed.name == case.name)
        .map(|timed| timed.took)
}

/// Removes the report of an earlier run, which must never stand in for this
/// one's, and writes the configuration that puts nextest's store under the
/// target directory. Returns the report's path and the configuration's.
fn prepare(context: &Context, system: &dyn System) -> Result<(PathBuf, PathBuf), Outcome> {
    let fail = |message: String| {
        Outcome::failed(ToolFailure::new(
            "cargo-nextest",
            &message,
            &format!(
                "Make `{}` writable, and run `cargo xtask verify` again.",
                context.target.display()
            ),
        ))
    };
    let store = context.target.join("nextest");
    let report = report(context);
    system.remove(&report).map_err(|why| {
        fail(format!(
            "The old report `{}` cannot be removed: {why}",
            report.display()
        ))
    })?;
    let config = context.scratch("nextest-store.toml");
    system
        .write(&config, &store_config(&store))
        .map_err(|why| fail(format!("`{}` cannot be written: {why}", config.display())))?;
    Ok((report, config))
}

/// Returns the report that nextest writes of the run, under its store in the build folder.
#[must_use]
pub fn report(context: &Context) -> PathBuf {
    context
        .target
        .join("nextest")
        .join(PROFILE)
        .join("junit.xml")
}

/// Returns nextest's configuration that keeps its store at `store`.
#[must_use]
pub fn store_config(store: &Path) -> String {
    // A JSON string is a TOML basic string: the same quotes, the same escapes.
    let quoted = serde_json::Value::from(store.to_string_lossy().into_owned()).to_string();
    format!("[store]\ndir = {quoted}\n")
}

#[cfg(test)]
mod tests {
    use super::store_config;
    use std::path::Path;

    /// The folder of nextest's store is written in its configuration as a TOML
    /// string, with its escapes.
    ///
    /// Scenario: the store's folder under the build folder `/r/target`, and a
    /// folder whose name holds a backslash and a quote.
    ///
    /// Expected behavior:
    /// - the first is written as `[store]` with `dir` set to
    ///   `/r/target/nextest` in quotes;
    /// - the second is written with its backslash and its quote each escaped.
    #[test]
    fn the_store_is_written_as_a_toml_string_with_its_escapes() {
        assert_eq!(
            store_config(Path::new("/r/target/nextest")),
            "[store]\ndir = \"/r/target/nextest\"\n"
        );
        assert_eq!(
            store_config(Path::new("C:\\t\"q")),
            "[store]\ndir = \"C:\\\\t\\\"q\"\n"
        );
    }
}
