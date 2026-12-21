// SPDX-License-Identifier: Apache-2.0
//! Every test of a changed crate runs, under the tool's configuration of
//! nextest alone, shown on faults in the tree's own replay tool.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, metadata, run};

// A changed file of a crate runs every test of the crate. Each case below is
// a fault in the replay tool's source that only the tool's integration tests,
// `tests/replay/`, find. When `verify` chose the tests of the changed module
// alone, nextest ran none of them and each fault passed; the reports under
// `cases/selection/` are what nextest wrote once `verify` ran every test of
// `replay`, the tree's root written `/r`.

/// The tree's tool and the replay tool, as `cargo metadata --no-deps`
/// printed them, cut to their names, manifests, dependencies and targets.
fn tool_and_replay() -> String {
    metadata("0.13.6").replace(
        "],\"workspace_root\"",
        r#",{"name":"replay","manifest_path":"/r/tools/replay/Cargo.toml","dependencies":[{"name":"schemars","kind":null},{"name":"serde","kind":null},{"name":"serde_json","kind":null},{"name":"jsonschema","kind":"dev"}],"targets":[{"name":"replay","kind":["lib"]},{"name":"replay","kind":["bin"]},{"name":"schema","kind":["example"]},{"name":"replay","kind":["test"]}]}],"workspace_root""#,
    )
}

/// Where nextest writes the report of the profile `verify`.
const REPORT: &str = "/r/target/nextest/verify/junit.xml";

/// The run of every test of `replay`, as `verify` starts nextest: the crate,
/// and no narrower choice.
const EVERY_TEST_OF_REPLAY: &str = "cargo nextest run -p replay --no-tests warn --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\"";

/// The tree with `path` of the replay tool changed against `main`, where
/// nextest fails with `report` when it runs every test of `replay`, and
/// passes any other run.
fn replay_changed(path: &str, report: &str) -> Fake {
    Fake::clean()
        .answering("cargo metadata", exits(0, &tool_and_replay()))
        .answering(EVERY_TEST_OF_REPLAY, exits(100, ""))
        .with_file(REPORT, report)
        .in_git(&format!("M\0{path}\0"), "")
}

/// Runs `verify` on a fault in `path` and returns the findings it printed;
/// nextest must have been started once, on every test of `replay`.
fn found_in_replay(path: &str, report: &str) -> Vec<String> {
    let fake = replay_changed(path, report);

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings, "{:?}", run.err);
    assert_eq!(fake.lines("nextest run"), [EVERY_TEST_OF_REPLAY]);
    run.out
}

/// The fix that the finding of a failed test of `replay` prints.
fn rerun(test: &str) -> String {
    format!(
        "fix: Run `cargo nextest run --workspace {test}` to read its output, and correct the test or the code."
    )
}

/// What the panic of each failed test of `replay` said in the reports of the real runs, as its
/// finding quotes it: the assertion, and the two values it compared.
const SAID: [(&str, &str); 4] = [
    (
        "vectors.rs:200",
        r#"assertion `left == right` failed left: Failed { line: 8, mismatch: Mismatch { at: "step 7 outcome", why: "expected \"admitted\", got \"refused\"" } } right: Failed { line: 5, mismatch: Mismatch { at: "step 4 read {\"task\": \"@task1\"}.position", why: "expected \"waiting\", got \"taken\"" } }"#,
    ),
    (
        "said.rs:30",
        r#"assertion `left == right` failed left: Some("[replay] tests/replay/vectors/fails-at-a-read-after-a-step.jsonl:4: The vector `fails-at-a-read-after-a-step` failed at step 3 read {\"task\": \"@task1\"}.position: expected \"taken\", got \"waiting\". — fix: Replay it alone with `cargo run -q -p replay -- tests/replay/vectors/fails-at-a-read-after-a-step.jsonl`, and mend what gave the observation, never the vector, which is what the model observed.") right: Some("[replay] tests/replay/vectors/fails-at-a-step-s-answer.jsonl:3: The vector `fails-at-a-step-s-answer` failed at step 2 outcome: expected \"gated\", got \"admitted\". — fix: Replay it alone with `cargo run -q -p replay -- tests/replay/vectors/fails-at-a-step-s-answer.jsonl`, and mend what gave the observation, never the vector, which is what the model observed.")"#,
    ),
    (
        "said.rs:46",
        r#"assertion `left == right` failed left: ["12 vectors, 23 steps: 6 passed, 4 failed, 2 out of scope", "out of scope: 1 vectors at the first input or read not built: courier", "out of scope: 1 vectors at the first input or read not built: read seat"] right: ["12 vectors, 21 steps: 5 passed, 5 failed, 2 out of scope", "out of scope: 1 vectors at the first input or read not built: courier", "out of scope: 1 vectors at the first input or read not built: read seat"]"#,
    ),
    (
        "vectors.rs:48",
        r#"assertion `left == right` failed left: Passed { steps: 2 } right: Failed { line: 3, mismatch: Mismatch { at: "step 2 outcome", why: "expected \"gated\", got \"admitted\"" } }"#,
    ),
];

/// Returns what the panic of the failed test at `place` said, from [`SAID`].
fn said(place: &str) -> &'static str {
    SAID.iter()
        .find(|(at, _)| *at == place)
        .map_or("", |(_, said)| *said)
}

/// A standing read dropped in the replay tool is found by its integration test.
///
/// Scenario: in git, a workspace of the tool and the replay tool; a change to
/// the replay tool's `replay.rs` drops a standing read, a fault that only its
/// integration tests find, and nextest fails with the report it wrote in a real
/// run of every test of `replay`.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - nextest ran once, on every test of `replay` and no narrower choice;
/// - its one finding is `[nextest]` at
///   `tools/replay/tests/replay/vectors.rs:200`, which names the failed test
///   and its assertion, with the two values it compared, and the fix to run
///   it again.
#[test]
fn a_standing_read_dropped_in_the_replay_tool_is_found_by_its_integration_test() {
    let test = "vectors::a_fault_in_the_state_that_no_answer_shows_for_three_steps_is_caught_at_the_step_that_makes_it";

    assert_eq!(
        found_in_replay(
            "tools/replay/src/replay.rs",
            include_str!("../cases/selection/standing-reads.xml")
        ),
        [format!(
            "[nextest] tools/replay/tests/replay/vectors.rs:200: The test `{test}` failed: {}. — {}",
            said("vectors.rs:200"),
            rerun(test)
        )]
    );
}

/// An outcome left uncompared in the replay tool is found by its integration tests.
///
/// Scenario: in git, a workspace of the tool and the replay tool; a change to
/// the replay tool's `replay.rs` leaves an outcome uncompared, and nextest
/// fails with the report it wrote in a real run of every test of `replay`.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - nextest ran once, on every test of `replay` and no narrower choice;
/// - it gives three `[nextest]` findings, in order, at
///   `tools/replay/tests/replay/said.rs:30`, at line 46 of the same file, and
///   at `tools/replay/tests/replay/vectors.rs:48`, each naming its failed test
///   and its assertion, with the two values it compared, and the fix to run
///   it again.
#[test]
fn an_outcome_left_uncompared_in_the_replay_tool_is_found_by_its_integration_tests() {
    let found = found_in_replay(
        "tools/replay/src/replay.rs",
        include_str!("../cases/selection/outcome-not-compared.xml"),
    );

    assert_eq!(
        found,
        [
            ("said", 30, "said::a_failed_vector_is_one_finding_in_the_repository_s_form_and_no_other_result_is"),
            ("said", 46, "said::the_summary_counts_each_result_apart_and_each_input_or_read_not_built"),
            ("vectors", 48, "vectors::a_vector_fails_at_its_first_difference_in_a_step_s_answer_or_in_a_read_after_a_step"),
        ]
        .map(|(file, line, test)| format!(
            "[nextest] tools/replay/tests/replay/{file}.rs:{line}: The test `{test}` failed: {}. — {}",
            said(&format!("{file}.rs:{line}")),
            rerun(test)
        ))
    );
}

/// A report that fails on anything not passed is found by the replay tool's integration test.
///
/// Scenario: in git, a workspace of the tool and the replay tool; a change to
/// the replay tool's `report.rs` makes a run fail on any vector that did not
/// pass, and nextest fails with the report it wrote in a real run of every
/// test of `replay`.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - nextest ran once, on every test of `replay` and no narrower choice;
/// - its one finding is `[nextest]` at `tools/replay/tests/replay/said.rs:73`,
///   which names the failed test and its assertion,
///   `!report::failed(&vectors)`, with the fix to run it again.
#[test]
fn a_report_that_fails_on_anything_not_passed_is_found_by_the_replay_tool_s_integration_test() {
    let test = "said::against_the_kernel_none_passes_none_fails_and_the_run_does_not_fail_for_what_is_not_built";

    assert_eq!(
        found_in_replay(
            "tools/replay/src/report.rs",
            include_str!("../cases/selection/report-fails-on-anything-not-passed.xml")
        ),
        [format!(
            "[nextest] tools/replay/tests/replay/said.rs:73: The test `{test}` failed: assertion failed: !report::failed(&vectors). — {}",
            rerun(test)
        )]
    );
}

/// The run of every test of the workspace, as `verify` starts nextest: its
/// configuration is the tool's, given as the one file nextest reads.
const EVERY_TEST: &str = "cargo nextest run --workspace --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\"";

/// A repository's own nextest configuration is never read, so it leaves no test out.
///
/// Scenario: in git, a workspace of the tool and the replay tool, with the
/// fault of a standing read dropped in `replay.rs`; nextest, given the
/// tool's configuration, fails every test of the workspace with that fault's
/// report.
/// The real run beside it added `.config/nextest.toml`, whose profile
/// `verify` sets `default-filter = "not binary_id(replay::replay)"`, to the
/// first fault: before, nextest read it, left the replay tool's integration
/// binary out and passed. nextest is never given that file now.
///
/// Expected behavior:
/// - `verify --tests --base main` exits 1;
/// - nextest ran once, on every test of the workspace, with the tool's
///   configuration as the one file it reads;
/// - its first finding is `[nextest]` at
///   `tools/replay/tests/replay/vectors.rs:200`.
#[test]
fn a_repository_s_own_nextest_configuration_is_never_read_so_it_leaves_no_test_out() {
    let fake = Fake::clean()
        .answering("cargo metadata", exits(0, &tool_and_replay()))
        .answering(EVERY_TEST, exits(100, ""))
        .with_file(
            REPORT,
            include_str!("../cases/selection/standing-reads.xml"),
        )
        .in_git(
            "A\0.config/nextest.toml\0M\0tools/replay/src/replay.rs\0",
            "",
        );

    let run = run("verify --tests --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(fake.lines("nextest run"), [EVERY_TEST]);
    assert!(
        run.out.first().is_some_and(
            |line| line.starts_with("[nextest] tools/replay/tests/replay/vectors.rs:200: ")
        ),
        "{:?}",
        run.out
    );
}
