// SPDX-License-Identifier: Apache-2.0
//! The member's suite, run by Node's own test runner with the stage's own arguments, and read back
//! from the `JUnit` report Node writes. Each report is Node 26.15.1's for a scratch project
//! (`cases/node/`).

use xtask::finding::Exit;

use crate::fake::{Fake, exits, run};
use crate::tree;

/// Where the stage has Node write its report.
const REPORT: &str = "/r/target/xtask/node/sdk-typescript.xml";

/// Node's report of a run whose two cases passed.
const PASSED: &str = include_str!("cases/node/pass.xml");

/// Node's report of a run in which a case's `assert.equal(2, 3)` threw, at line 7 of its file,
/// beside two that passed; Node exited 1 and printed nothing.
const FAILED: &str = include_str!("cases/node/fail.xml");

/// Node's report of a run that skipped three cases and left two to do, beside two that passed;
/// Node exited 0 and printed nothing.
const SKIPPED: &str = include_str!("cases/node/skip.xml");

/// Node's report of a run in which `tests/load.test.ts` threw while it loaded, before its one test,
/// beside the two cases of `tests/pass.test.ts` that passed; Node exited 1.
const LOADED: &str = include_str!("cases/node/load.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`LOADED`]'s run.
const LOADED_SCAN: &str = include_str!("cases/node/load-scan.txt");

/// The tree in git with the member, a change of one of its files, the program built, and Node
/// writing `report`.
fn member(report: &str) -> Fake {
    tree("M\0sdk/typescript/src/index.ts\0", true).with_file(REPORT, report)
}

/// The suite runs under Node's own runner with the stage's arguments alone: no variable of the
/// caller's chooses what it runs, a test marked `only` fails its file, and the program is named to
/// it.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; the caller's environment
/// sets `NODE_OPTIONS` to `--test-only` and `NODE_TEST_CONTEXT` to `child`; the build of the
/// workspace's tests names the program `/r/target/debug/munus`; Node's two cases pass.
///
/// Expected behavior:
/// - Node runs once, in `/r/sdk/typescript`, as `node --test --test-forbid-only
///   --test-timeout=60000 --test-reporter=junit
///   --test-reporter-destination=/r/target/xtask/node/sdk-typescript.xml tests/*.test.ts`;
/// - it finds neither `NODE_OPTIONS` nor `NODE_TEST_CONTEXT` set, and `MUNUS_BIN` set to the
///   program.
#[test]
fn the_suite_runs_with_the_stage_s_arguments_alone_and_is_named_the_program() {
    let fake = member(PASSED)
        .with_var("NODE_OPTIONS", "--test-only")
        .with_var("NODE_TEST_CONTEXT", "child");

    run("verify --tests", &fake);

    assert_eq!(
        fake.lines("node --test"),
        [format!(
            "node --test --test-forbid-only --test-timeout=60000 --test-reporter=junit --test-reporter-destination={REPORT} tests/*.test.ts"
        )]
    );
    assert_eq!(
        fake.folders("node --test"),
        [std::path::PathBuf::from("/r/sdk/typescript")]
    );
    assert_eq!(
        [
            fake.found("node --test", "NODE_OPTIONS"),
            fake.found("node --test", "NODE_TEST_CONTEXT"),
            fake.found("node --test", "MUNUS_BIN"),
        ],
        [
            vec![None],
            vec![None],
            vec![Some("/r/target/debug/munus".to_owned())]
        ]
    );
}

/// A failed case is a finding at the line of its file where it threw.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; Node's run exits 1, its
/// report as Node 26.15.1 wrote it for a case `a case that fails` whose `assert.equal(2, 3)`
/// threw at line 7, column 10 of `tests/fail.test.ts`, beside two cases that passed.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives one finding, the whole ``[node] sdk/typescript/tests/fail.test.ts:7: The test `a
///   case that fails` failed: Expected values to be strictly equal: 2 !== 3. — fix: Run `node
///   --test tests/fail.test.ts` in `sdk/typescript` to read its output, and correct the test or
///   the code.``.
#[test]
fn a_failed_case_is_a_finding_at_the_line_of_its_file_where_it_threw() {
    let fake = member(FAILED).answering("node --test", exits(1, ""));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/fail.test.ts:7: The test `a case that fails` failed: Expected values to be strictly equal: 2 !== 3. — fix: Run `node --test tests/fail.test.ts` in `sdk/typescript` to read its output, and correct the test or the code."
        ]
    );
}

/// A case the run skipped, or left to do, is a finding at its file, since the run holds no result
/// of it.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; Node's run exits 0, its
/// report as Node 26.15.1 wrote it for `tests/skip.test.ts`: a case skipped by `test.skip`, one
/// left to do by `test.todo`, one skipped by `{ skip: true }`, one left to do by `{ todo: 'later'
/// }`, and one that called `t.skip('not here')`; beside two cases of `tests/pass.test.ts` that
/// passed.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives five findings, each at line 1 of `sdk/typescript/tests/skip.test.ts`, since the
///   report names no case's line: three that say the case is skipped, one of them saying `not
///   here` as its call did, and two that say it is left to do, one of them saying `later`; none
///   says a reason for a call that gave none, which Node's report holds as `true`.
#[test]
fn a_case_skipped_or_left_to_do_is_a_finding_at_its_file() {
    let fake = member(SKIPPED);

    let run = run("verify --tests", &fake);

    let fix = "Remove what skips it or leaves it to do, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it.";
    let at = |said: &str| format!("[node] sdk/typescript/tests/skip.test.ts:1: The test {said}, so the run holds no result of it. — fix: {fix}");
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            at("`a case left to do by its call` is left to do"),
            at("`a case left to do by its options` is left to do, saying `later`"),
            at("`a case skipped by its call` is skipped"),
            at("`a case skipped by its options` is skipped"),
            at("`a case that skips itself` is skipped, saying `not here`"),
        ]
    );
}

/// A test of the source that the report holds no case of is a finding at its line, beside the
/// failure that kept it out.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `load.test.ts`, which throws before its test `a case never reached` at line 6, and
/// `pass.test.ts`, whose two tests pass; Node exits 1, its report as Node 26.15.1 wrote it, with
/// one failed case named by the file that threw and the two cases that passed; ast-grep reads the
/// two files as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives two findings: the file that threw, at its line 1, and the test it holds, at line 6,
///   named `a_case_never_reached`, which the run did not run; none for the tests of
///   `pass.test.ts`, which the report holds by their names.
#[test]
fn a_test_of_the_source_that_the_report_holds_no_case_of_is_a_finding_at_its_line() {
    let fake = member(LOADED)
        .answering("node --test", exits(1, ""))
        .answering("id: rust-test", exits(0, LOADED_SCAN))
        .with_file("/r/sdk/typescript/tests/load.test.ts", "")
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/load.test.ts:1: The test `tests/load.test.ts` failed: test failed. — fix: Run `node --test tests/load.test.ts` in `sdk/typescript` to read its output, and correct the test or the code.",
            "[node] sdk/typescript/tests/load.test.ts:6: The suite of `sdk/typescript` holds the test `a_case_never_reached`, and the run did not run it. — fix: Run `node --test tests/load.test.ts` in `sdk/typescript` to read what keeps it out, and let it run; a test that must go is removed, with a `Test-Change` trailer that names it.",
        ]
    );
}
