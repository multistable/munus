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
//! Each test's time allowance is judged here too, on the same report, by
//! [`crate::rules::time`]. The tests of the store on Postgres are given a throwaway Postgres
//! ([`postgres`]), and those of the anchor as an object a throwaway object store ([`objects`]),
//! each a container ([`containers`]).

pub mod containers;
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
use crate::junit::{self, Failed, Timed};
use crate::rules::time;
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::cargo_messages::{Levels, compiler_findings, place};
use crate::stage::tool::{Tool, cargo, rust_decision};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

use self::containers::Server;

/// The profile of `tools/xtask/nextest.toml` that `verify` runs.
const PROFILE: &str = "verify";

/// The most of a failed test's panic that its finding quotes, in characters: as much as the stage
/// quotes of what Docker printed ([`containers::QUOTED`]). It holds an assertion's message and the
/// two values it compared, as a test prints them, and cuts a value printed as a whole document,
/// so that the finding stays a line to read. The whole is in the run's report ([`report`]).
pub const SAID: usize = containers::QUOTED;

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
        let mut outcome = tested(
            context,
            system,
            (&tool, &scope, &servers),
            (&report, &store),
        );
        for server in &servers {
            outcome.absorb(containers::stopped(context, system, server));
        }
        let said: Vec<String> = servers.iter().filter_map(Server::said).collect();
        outcome.note = outcome
            .note
            .or_else(|| (!said.is_empty()).then(|| said.join(" ")));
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
/// off.
fn tested(
    context: &Context,
    system: &dyn System,
    (tool, scope, servers): (&Tool, &affected::Scope, &[Server]),
    (report, store): (&Path, &Path),
) -> Outcome {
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
        Err(failed) => return failed,
    };
    let mut outcome = if output.succeeded() {
        Outcome::default()
    } else {
        failures(tool, &invocation, &output, report, context, system)
    };
    outcome.absorb(Outcome::found(allowance(
        context,
        system,
        (store, servers),
        report,
    )));
    outcome.absorb(Outcome::found(switched::manifest_keys(
        context,
        system,
        Staged::Nextest,
        &["autotests", "test", "harness"],
    )));
    outcome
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
        Ok(cases) => findings.extend(cases.iter().map(|case| finding(case, context))),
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
/// the run's own outcome says why.
fn allowance(
    context: &Context,
    system: &dyn System,
    (store, servers): (&Path, &[Server]),
    report: &Path,
) -> Vec<Finding> {
    let cases = system
        .read(report)
        .ok()
        .and_then(|xml| junit::timed(&xml).ok())
        .unwrap_or_default();
    time::judge(
        &cases,
        |case| alone(context, system, (store, servers), case),
        |case| time::place(case, context, system),
    )
}

/// Runs one case alone under the profile [`time::ALONE`], and returns how
/// long it took; `None` when it could not be run or timed.
fn alone(
    context: &Context,
    system: &dyn System,
    (store, servers): (&Path, &[Server]),
    case: &Timed,
) -> Option<Duration> {
    let report = context
        .target
        .join("nextest")
        .join(time::ALONE)
        .join("junit.xml");
    system.remove(&report).ok()?;
    let package = case.class.split("::").next()?;
    let expression = format!("binary_id(={}) & test(={})", case.class, case.name);
    let selection = ["-p", package, "-E", expression.as_str()];
    system
        .run(&given(
            servers,
            invocation(context, store, time::ALONE, &selection),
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

/// Returns the finding for one failed test: at the line where it panicked,
/// else at the manifest of the crate it belongs to. It says what the test's
/// panic said, its lines in one, up to the note on a backtrace: an
/// assertion's message and the values it compared. Past [`SAID`] characters
/// it is cut, and the finding names the report that holds the whole.
#[must_use]
pub fn finding(case: &Failed, context: &Context) -> Finding {
    let panic = case
        .text
        .lines()
        .chain(case.message.lines())
        .find_map(|line| line.split_once(" panicked at ").map(|(_, place)| place));
    let crate_name = case.class.split("::").next().unwrap_or_default();
    let (path, line) = panic.map_or_else(
        || {
            let manifest = context
                .packages
                .iter()
                .find(|package| package.name == crate_name)
                .map_or("Cargo.toml", |package| package.manifest.as_str());
            (manifest.to_owned(), 1)
        },
        |place_text| place(place_text.trim_end_matches(':')),
    );
    let said = (case.text.lines())
        .skip_while(|line| !line.contains(" panicked at "))
        .skip(1)
        .take_while(|line| {
            !line.contains(" panicked at ")
                && !line.starts_with("note: run with `RUST_BACKTRACE")
                && !line.starts_with("stack backtrace:")
        })
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let message = if said.is_empty() {
        format!("The test `{}` failed.", case.name)
    } else if said.chars().count() > SAID {
        let start: String = said.chars().take(SAID).collect();
        let whole = relative(&report(context).to_string_lossy(), &context.root);
        format!(
            "The test `{}` failed: {start}…, cut at {SAID} characters; the whole of its output is in `{whole}`",
            case.name
        )
    } else {
        format!("The test `{}` failed: {said}", case.name)
    };
    Finding::new(
        Staged::Nextest,
        &relative(&path, &context.root),
        line,
        &message,
        &format!(
            "Run `cargo nextest run --workspace {}` to read its output, and correct the test or the code.",
            case.name
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::{finding, store_config};
    use crate::context::{Context, Package};
    use crate::junit::Failed;
    use std::path::{Path, PathBuf};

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

    fn context() -> Context {
        Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: vec![Package {
                name: "a".to_owned(),
                manifest: "crates/a/Cargo.toml".to_owned(),
                published: None,
                tests_take: Vec::new(),
            }],
            models: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: crate::context::Change::Unknown(String::new()),
            measured: None,
            reads: crate::context::Reads::Known(Vec::new()),
        }
    }

    /// A failed test is a finding where it panicked, with what it said.
    ///
    /// Scenario: a workspace of one crate `a` at `crates/a`, and its test
    /// `tests::fails`, which panicked at line 27 of its crate's root, saying
    /// its assertion failed.
    ///
    /// Expected behavior:
    /// - the finding is the whole
    ///   ``[nextest] crates/a/src/lib.rs:27: The test `tests::fails` failed: assertion failed: one and one. — fix: Run `cargo nextest run --workspace tests::fails` to read its output, and correct the test or the code.``.
    #[test]
    fn a_failed_test_is_found_where_it_panicked_with_what_it_said() {
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\nassertion failed: one and one\n".to_owned(),
            ..Failed::default()
        };

        assert_eq!(
            finding(&case, &context()).to_string(),
            "[nextest] crates/a/src/lib.rs:27: The test `tests::fails` failed: assertion failed: one and one. — fix: Run `cargo nextest run --workspace tests::fails` to read its output, and correct the test or the code."
        );
    }

    /// A failed assertion's finding holds the two values it compared, its lines in one.
    ///
    /// Scenario: the same workspace, and the test `tests::fails`, which panicked at line 27 of its
    /// crate's root on an `assert_eq!` that says its seed, printing the values it compared on a
    /// line each, then the note on a backtrace.
    ///
    /// Expected behavior:
    /// - the finding's message is the whole ``The test `tests::fails` failed: assertion `left ==
    ///   right` failed: seed 6 left: [1, 2] right: [1, 3].``, one line.
    #[test]
    fn a_failed_assertion_s_finding_holds_the_two_values_it_compared() {
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
                   assertion `left == right` failed: seed 6\n  left: [1, 2]\n right: [1, 3]\n\
                   note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"
                .to_owned(),
            ..Failed::default()
        };

        assert_eq!(
            finding(&case, &context()).message,
            "The test `tests::fails` failed: assertion `left == right` failed: seed 6 left: [1, 2] right: [1, 3]."
        );
    }

    /// A panic longer than the stage quotes is cut, and its finding names where the whole is.
    ///
    /// Scenario: the same test, whose assertion compared a value of 5000 characters with a short
    /// one.
    ///
    /// Expected behavior:
    /// - the message is the start of the panic's words, its first 4000 characters, the assertion
    ///   and the start of the long value among them, then that it was cut at 4000 characters and
    ///   that the whole of the test's output is in `target/nextest/verify/junit.xml`.
    #[test]
    fn a_panic_past_the_bound_is_cut_and_its_finding_names_where_the_whole_is() {
        let long = "x".repeat(5_000);
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: format!(
                "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
                 assertion `left == right` failed: seed 6\n  left: \"{long}\"\n right: \"y\"\n"
            ),
            ..Failed::default()
        };
        let said =
            format!("assertion `left == right` failed: seed 6 left: \"{long}\" right: \"y\"");
        let start: String = said.chars().take(4_000).collect();

        assert_eq!(
            finding(&case, &context()).message,
            format!(
                "The test `tests::fails` failed: {start}…, cut at 4000 characters; the whole of its output is in `target/nextest/verify/junit.xml`."
            )
        );
    }

    /// A failed test that did not panic is a finding at its crate's manifest.
    ///
    /// Scenario: the same workspace, and the test `hangs` of the binary
    /// `a::outer`, which failed with no text.
    ///
    /// Expected behavior:
    /// - the finding is at line 1 of `crates/a/Cargo.toml`;
    /// - its message is ``The test `hangs` failed.``.
    #[test]
    fn a_test_that_did_not_panic_is_found_at_its_crate_s_manifest() {
        let case = Failed {
            class: "a::outer".to_owned(),
            name: "hangs".to_owned(),
            ..Failed::default()
        };

        let found = finding(&case, &context());

        assert_eq!(
            (found.path.as_str(), found.line),
            ("crates/a/Cargo.toml", 1)
        );
        assert_eq!(found.message, "The test `hangs` failed.");
    }
}
