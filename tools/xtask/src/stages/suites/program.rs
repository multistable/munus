// SPDX-License-Identifier: Apache-2.0
//! The program a client's suite runs, built as the workspace's tests build
//! it.
//!
//! A suite under `sdk/` or `examples/` starts the program, `munus`, from the
//! path that [`VARIABLE`] names ([`runs_the_program`]). The stage builds it with `cargo test --no-run
//! --workspace`, the build that the stage `nextest` makes over the whole
//! workspace (`verify --all`, as CI runs it), with the same configuration
//! ([`rewrite::without`]): the same packages, profile and features, so cargo
//! builds the program once for both stages, whichever asks first, and the
//! suite runs the very program that the tests of `munus` run. The program
//! built alone (`cargo build -p munus`, the suite's own fallback) resolves
//! other features, so it is a second program, and with it a second build of
//! much of what it links.

use serde_json::Value;

use crate::context::{Context, EXAMPLES, SDK};
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stages::nextest::rewrite;
use crate::system::{Invocation, System};

/// The variable that names the program to a client's suite.
pub const VARIABLE: &str = "MUNUS_BIN";

/// The program: the binary target of the crate `munus`.
pub const PROGRAM: &str = "munus";

/// The build of the workspace's tests, as the stage `nextest` makes it over
/// the whole workspace, with cargo's messages as JSON.
#[must_use]
pub fn invocation(context: &Context) -> Invocation {
    rewrite::without(cargo(
        context,
        &[
            "test",
            "--no-run",
            "--workspace",
            "--message-format",
            "json",
        ],
    ))
}

/// Returns the path that cargo's messages, `stdout`, give the program: the
/// executable of the binary target [`PROGRAM`], built as a program and not
/// as a test harness. `None` when no message names it.
#[must_use]
pub fn named(stdout: &str) -> Option<String> {
    let text = |message: &Value, path: &str| {
        message
            .pointer(path)
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|message| text(message, "/reason").as_deref() == Some("compiler-artifact"))
        .filter(|message| text(message, "/target/name").as_deref() == Some(PROGRAM))
        .filter(|message| {
            message
                .pointer("/target/kind")
                .and_then(Value::as_array)
                .is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin"))
        })
        .filter(|message| message.pointer("/profile/test") == Some(&Value::Bool(false)))
        .find_map(|message| text(&message, "/executable"))
}

/// Returns whether the suite of `model`, a folder from the root, starts the
/// program: a client's, under `sdk/`, or an example's, under `examples/`.
#[must_use]
pub fn runs_the_program(model: &str) -> bool {
    [SDK, EXAMPLES]
        .iter()
        .any(|top| model.starts_with(&format!("{top}/")))
}

/// Returns `invocation`, the suite of `model`, given the program's path in
/// [`VARIABLE`] when its suite runs the program ([`runs_the_program`]); a
/// model's as it is.
///
/// # Errors
///
/// Returns the failure that keeps a client's suite from running: the
/// program's build's ([`built`]).
pub fn given(
    context: &Context,
    system: &dyn System,
    model: &str,
    invocation: Invocation,
) -> Result<Invocation, Outcome> {
    if !runs_the_program(model) {
        return Ok(invocation);
    }
    let path = built(context, system, model)?;
    Ok(invocation.with_env(VARIABLE, &path))
}

/// Builds the program, and returns its path, or the failure that keeps the
/// suite of `model` from running.
///
/// # Errors
///
/// Returns cargo's failure when cargo cannot start, when the build fails, and
/// when its messages name no program.
pub fn built(context: &Context, system: &dyn System, model: &str) -> Result<String, Outcome> {
    let invocation = invocation(context);
    let output = Tool::new("cargo", CARGO_INSTALL).launch(system, &invocation)?;
    let failed = |message: String| {
        Outcome::failed(ToolFailure::new(
            "cargo",
            &message,
            "Run `cargo test --no-run --workspace`, and correct what keeps it from building; the stages `clippy` and `nextest` name it.",
        ))
    };
    if !output.succeeded() {
        return Err(failed(format!(
            "The workspace's tests did not build, so the suite of `{model}` has no program to run: {}",
            output.last_words()
        )));
    }
    named(&output.stdout).ok_or_else(|| {
        failed(format!(
            "The build of the workspace's tests named no program `{PROGRAM}`, so the suite of `{model}` has none to run."
        ))
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{PROGRAM, invocation, named, runs_the_program};
    use crate::context::{Change, Context, Reads};

    /// The program is the binary target built as a program, and not its
    /// test harness, a library or another binary.
    ///
    /// Scenario: cargo's messages for a build of the workspace's tests: a
    /// line that is not JSON, the library `munus`, the test harness of the
    /// binary `munus` at `deps/munus-1`, another binary `other`, the program
    /// at `debug/munus`, and the build's end.
    ///
    /// Expected behavior:
    /// - the program is `debug/munus`;
    /// - with the program's line taken out, no program is named.
    #[test]
    fn the_program_is_the_binary_built_as_a_program_and_not_its_test_harness() {
        let message = |name: &str, kind: &str, test: bool, executable: &str| {
            format!(
                r#"{{"reason":"compiler-artifact","target":{{"name":"{name}","kind":["{kind}"]}},"profile":{{"test":{test}}},"executable":{executable}}}"#
            )
        };
        let program = message(PROGRAM, "bin", false, r#""/t/debug/munus""#);
        let lines = [
            "   Compiling munus".to_owned(),
            message(PROGRAM, "lib", false, "null"),
            message(PROGRAM, "bin", true, r#""/t/debug/deps/munus-1""#),
            message("other", "bin", false, r#""/t/debug/other""#),
            program.clone(),
            r#"{"reason":"build-finished","success":true}"#.to_owned(),
        ];
        let stdout = lines.join("\n");

        assert_eq!(named(&stdout), Some("/t/debug/munus".to_owned()));
        assert_eq!(named(&stdout.replace(&program, "")), None);
    }

    /// A client's suite and an example's start the program, and are given it; a model's is not.
    ///
    /// Scenario: the folders of a client, an example and a model.
    ///
    /// Expected behavior:
    /// - `sdk/python` and `examples/a2a-client` run the program;
    /// - `models/reference` does not, nor a folder whose name only begins as `examples` does.
    #[test]
    fn a_client_s_suite_and_an_example_s_run_the_program_and_a_model_s_does_not() {
        let folders = [
            "sdk/python",
            "examples/a2a-client",
            "models/reference",
            "examples-old/a2a-client",
        ];

        let runs = folders.map(runs_the_program);

        assert_eq!(runs, [true, true, false, false]);
    }

    /// The build is the one the stage `nextest` makes over the workspace.
    ///
    /// Scenario: the build's invocation in a context.
    ///
    /// Expected behavior:
    /// - cargo builds the workspace's tests without running them, from the
    ///   lockfile, with JSON messages;
    /// - the variables that rewrite a test's files are configured empty, as
    ///   for nextest.
    #[test]
    fn the_build_is_the_workspace_s_tests_as_nextest_builds_them() {
        let context = Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: Vec::new(),
            models: vec!["sdk/python".to_owned()],
            node_projects: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: Change::Unknown(String::new()),
            measured: None,
            reads: Reads::Known(Vec::new()),
        };

        let args = invocation(&context).args;

        let shown = args.join(" ");
        assert!(
            shown.starts_with("test --no-run --workspace --message-format json"),
            "{shown}"
        );
        assert!(shown.contains("--locked"), "{shown}");
        assert!(shown.contains("--config env.SNAPSHOTS=\"\""), "{shown}");
    }
}
