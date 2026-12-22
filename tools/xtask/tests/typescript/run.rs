// SPDX-License-Identifier: Apache-2.0
//! The member's suite, run by Node's own test runner with the stage's own arguments, and read back
//! from the `JUnit` report Node writes. Each report is Node 26.15.1's for a scratch project
//! (`cases/node/`).

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::{Member, tree};

/// Where the stage has Node write its report.
pub const REPORT: &str = "/r/target/xtask/node/sdk-typescript.xml";

/// Node's report of a run whose two cases passed.
pub const PASSED: &str = include_str!("cases/node/pass.xml");

/// Node's report of a run in which a case's `assert.equal(2, 3)` threw, at line 7 of its file,
/// beside two that passed; Node exited 1 and printed nothing.
const FAILED: &str = include_str!("cases/node/fail.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over `tests/pass.test.ts`, the file of
/// [`PASSED`]'s run.
const PASSED_SCAN: &str = include_str!("cases/node/pass-scan.txt");

/// Node's report of a run that skipped three cases and left two to do, beside two that passed;
/// Node exited 0 and printed nothing.
const SKIPPED: &str = include_str!("cases/node/skip.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`SKIPPED`]'s run.
const SKIPPED_SCAN: &str = include_str!("cases/node/skip-scan.txt");

/// Node's report of a run in which `tests/load.test.ts` threw while it loaded, before its one test,
/// beside the two cases of `tests/pass.test.ts` that passed; Node exited 1.
const LOADED: &str = include_str!("cases/node/load.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`LOADED`]'s run.
const LOADED_SCAN: &str = include_str!("cases/node/load-scan.txt");

/// Node's report of a run of `tests/expect.test.ts`, whose two tests are marked `{ expectFailure:
/// true }`: one fails as expected and is reported as passing, the other passes and is reported as
/// failed; beside the two cases of `tests/pass.test.ts`; Node exited 1.
const EXPECTED: &str = include_str!("cases/node/expect.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`EXPECTED`]'s run.
const EXPECTED_SCAN: &str = include_str!("cases/node/expect-scan.txt");

/// Node's report of a run whose case `a case past four seconds`, at line 5 of `tests/slow.test.ts`,
/// waited 4.5 seconds, beside the two cases of `tests/pass.test.ts`; Node exited 0.
pub const SLOW: &str = include_str!("cases/node/slow.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`SLOW`]'s run.
pub const SLOW_SCAN: &str = include_str!("cases/node/slow-scan.txt");

/// Node's report of that case run alone, by its file and its whole name, as the stage runs it.
pub const ALONE: &str = include_str!("cases/node/alone.xml");

/// Where the stage has Node write the report of a case run alone.
pub const ALONE_REPORT: &str = "/r/target/xtask/node/sdk-typescript-alone.xml";

/// The tree in git with the member, a change of one of its files, the program built, and Node
/// writing `report`.
pub fn member(report: &str) -> Fake {
    tree("M\0sdk/typescript/src/index.ts\0", Member::Held).with_file(REPORT, report)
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
///   case that fails` failed: Expected values to be strictly equal: 2 !== 3. — fix: Run `node --test --test-forbid-only
///   --test-timeout=60000 tests/fail.test.ts` in `sdk/typescript` to read its output, and correct the test or
///   the code.``.
#[test]
fn a_failed_case_is_a_finding_at_the_line_of_its_file_where_it_threw() {
    let fake = member(FAILED).answering("node --test", exits(1, ""));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/fail.test.ts:7: The test `a case that fails` failed: Expected values to be strictly equal: 2 !== 3. — fix: Run `node --test --test-forbid-only --test-timeout=60000 tests/fail.test.ts` in `sdk/typescript` to read its output, and correct the test or the code."
        ]
    );
}

/// A case the run skipped, or left to do, is a finding at its test's line, as its source gives
/// it, since the run holds no result of it and Node names no case's line.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; Node's run exits 0, its
/// report as Node 26.15.1 wrote it for `tests/skip.test.ts`: a case skipped by `test.skip` at
/// line 4, one left to do by `test.todo` at line 8, one skipped by `{ skip: true }` at line 12,
/// one left to do by `{ todo: 'later' }` at line 16, and one that called `t.skip('not here')` at
/// line 20; beside two cases of `tests/pass.test.ts` that passed; ast-grep reads the two files
/// as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives five findings, each at its test's line of `sdk/typescript/tests/skip.test.ts`:
///   three that say the case is skipped, one of them saying `not here` as its call did, and two
///   that say it is left to do, one of them saying `later`; none says a reason for a call that
///   gave none, which Node's report holds as `true`.
#[test]
fn a_case_skipped_or_left_to_do_is_a_finding_at_its_test_s_line() {
    let fake = member(SKIPPED)
        .answering("id: rust-test", exits(0, SKIPPED_SCAN))
        .with_file("/r/sdk/typescript/tests/skip.test.ts", "")
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "");

    let run = run("verify --tests", &fake);

    let fix = "Remove what skips it or leaves it to do, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it.";
    let at = |line: u32, said: &str| {
        format!(
            "[node] sdk/typescript/tests/skip.test.ts:{line}: The test {said}, so the run holds no result of it. — fix: {fix}"
        )
    };
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            at(4, "`a case skipped by its call` is skipped"),
            at(8, "`a case left to do by its call` is left to do"),
            at(12, "`a case skipped by its options` is skipped"),
            at(
                16,
                "`a case left to do by its options` is left to do, saying `later`"
            ),
            at(
                20,
                "`a case that skips itself` is skipped, saying `not here`"
            ),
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
///   named `a case never reached`, which the run did not run; none for the tests of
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
            "[node] sdk/typescript/tests/load.test.ts:1: The test `tests/load.test.ts` failed: test failed. — fix: Run `node --test --test-forbid-only --test-timeout=60000 tests/load.test.ts` in `sdk/typescript` to read its output, and correct the test or the code.",
            "[node] sdk/typescript/tests/load.test.ts:6: The suite of `sdk/typescript` holds the test `a case never reached`, and the report holds no case of it: the run did not run it, or ran it as a group of subtests. — fix: Run `node --test --test-forbid-only --test-timeout=60000 tests/load.test.ts` in `sdk/typescript` to read what keeps it out, and let it run as a test with no subtest; a test that must go is removed, with a `Test-Change` trailer that names it.",
        ]
    );
}

/// A test that its source marks expected to fail counts as a skip: the run holds no result of it,
/// though its report holds it as a case that passed.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `expect.test.ts`, with a test at line 4 and one at line 8, each marked `{ expectFailure: true
/// }`, the first failing and the second passing, and `pass.test.ts`, whose two tests pass; Node
/// exits 1, its report as Node 26.15.1 wrote it; ast-grep reads the two files as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives two findings: the one that failed as expected, at its line 4, as marked in its
///   source so that the run holds no result of it, and the test that passed though expected to
///   fail, as a failed case at its line 8, which its source gives since Node gives none; none for
///   the tests of `pass.test.ts`.
#[test]
fn a_test_its_source_marks_expected_to_fail_counts_as_a_skip() {
    let fake = member(EXPECTED)
        .answering("node --test", exits(1, ""))
        .answering("id: rust-test", exits(0, EXPECTED_SCAN))
        .with_file("/r/sdk/typescript/tests/expect.test.ts", "")
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/expect.test.ts:4: The test `a case expected to fail that fails` is marked in its source to be skipped or expected to fail, so the run holds no result of it. — fix: Remove what marks it, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it.",
            "[node] sdk/typescript/tests/expect.test.ts:8: The test `a case expected to fail that passes` failed: test was expected to fail but passed. — fix: Run `node --test --test-forbid-only --test-timeout=60000 tests/expect.test.ts` in `sdk/typescript` to read its output, and correct the test or the code.",
        ]
    );
}

/// A case past its time allowance is timed again alone, by its file and its whole name, and is
/// `TEST-027` at its test's line when it is still past it.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `slow.test.ts`, whose test at line 5 waits 4.5 seconds, and `pass.test.ts`, whose two tests
/// pass; Node exits 0, its report giving the slow case 4.50 seconds; run alone, as Node 26.15.1
/// ran it, it takes 4.50 seconds again; ast-grep reads the two files as 0.51.3 did.
///
/// Expected behavior:
/// - the case is run again once, alone: `node --test --test-forbid-only --test-timeout=60000
///   --test-reporter=junit
///   --test-reporter-destination=/r/target/xtask/node/sdk-typescript-alone.xml
///   --test-name-pattern=^a case past four seconds$ tests/slow.test.ts`;
/// - `verify --tests` exits 1, with the one finding `TEST-027` at line 5 of `tests/slow.test.ts`,
///   saying both times.
#[test]
fn a_case_past_its_allowance_is_timed_again_alone_and_is_test_027_at_its_line() {
    let fake = member(SLOW)
        .answering("id: rust-test", exits(0, SLOW_SCAN))
        .with_file("/r/sdk/typescript/tests/slow.test.ts", "")
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "")
        .with_file(ALONE_REPORT, ALONE);

    let run = run("verify --tests", &fake);

    assert_eq!(
        fake.lines("--test-name-pattern"),
        [format!(
            "node --test --test-forbid-only --test-timeout=60000 --test-reporter=junit --test-reporter-destination={ALONE_REPORT} --test-name-pattern=^a case past four seconds$ tests/slow.test.ts"
        )]
    );
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[TEST-027] sdk/typescript/tests/slow.test.ts:5: The test `a case past four seconds` took 4.50 s, and 4.50 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
}

/// Node missing is a failed tool, whose fix names the pinned version.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; no program `node` is on
/// `PATH`.
///
/// Expected behavior:
/// - `verify --tests` exits 2, with the one failed tool `node`, which was not found, and whose fix
///   is to install Node 26.15.1, the pin, and to read `cargo xtask doctor`.
#[test]
fn node_missing_is_a_failed_tool_whose_fix_names_its_pin() {
    let fake = member(PASSED).answering("node --test", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `node` failed: The program `node` was not found on `PATH`. — fix: Install Node 26.15.1 and put it on `PATH`; `cargo xtask doctor` shows the version."
        ]
    );
}

/// A run that passed and wrote no report is a failed tool: what the suite ran is unknown.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; Node exits 0 and prints
/// nothing, as a run that passed does, and writes no report.
///
/// Expected behavior:
/// - `verify --tests` exits 2, with the one failed tool `node`, which wrote no report, and whose
///   fix is to run the suite in `sdk/typescript` and remove what keeps it from writing one.
#[test]
fn a_run_that_passed_and_wrote_no_report_is_a_failed_tool() {
    let fake = tree("M\0sdk/typescript/src/index.ts\0", Member::Held);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `node` failed: `node --test` wrote no report, so what the suite of `sdk/typescript` ran is unknown. — fix: Run `node --test --test-forbid-only --test-timeout=60000 --test-reporter=junit --test-reporter-destination=report.xml tests/*.test.ts` in `sdk/typescript`, and remove what keeps it from writing its report."
        ]
    );
}

/// A test file of the member that is not directly in its `tests/` is a finding at that file: the
/// run does not run it; one under `node_modules` is another package's.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, which holds
/// `tests/pass.test.ts`, `tests/sub/deep.test.ts`, `src/beside.test.ts` and
/// `node_modules/other/kept.test.ts`; Node's two cases of `tests/pass.test.ts` pass, and ast-grep
/// reads that file's two tests as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives two findings, in order, each the whole line ``[node] <file>:1: The test file is not
///   directly in `sdk/typescript/tests/`, where the member's tests live, so the run does not run
///   it. — fix: Move it into `sdk/typescript/tests/`, beside the member's other test files and in
///   no folder of its own: the stage runs `tests/*.test.ts` there.``, at
///   `sdk/typescript/src/beside.test.ts` and at `sdk/typescript/tests/sub/deep.test.ts`.
#[test]
fn a_test_file_not_directly_in_tests_is_a_finding_at_that_file() {
    let fake = member(PASSED)
        .answering("id: rust-test", exits(0, PASSED_SCAN))
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "")
        .with_file("/r/sdk/typescript/tests/sub/deep.test.ts", "")
        .with_file("/r/sdk/typescript/src/beside.test.ts", "")
        .with_file("/r/sdk/typescript/node_modules/other/kept.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    let line = |file: &str| {
        format!(
            "[node] sdk/typescript/{file}:1: The test file is not directly in `sdk/typescript/tests/`, where the member's tests live, so the run does not run it. — fix: Move it into `sdk/typescript/tests/`, beside the member's other test files and in no folder of its own: the stage runs `tests/*.test.ts` there."
        )
    };
    let found: Vec<&String> = (run.out.iter())
        .filter(|found| found.starts_with('['))
        .collect();
    assert_eq!(
        found,
        [&line("src/beside.test.ts"), &line("tests/sub/deep.test.ts")]
    );
}

/// Node's report of a run of `tests/names.test.ts`, whose seven tests are named by strings with
/// escapes, each passing; Node exited 0.
const NAMES: &str = include_str!("cases/node/names.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over `tests/names.test.ts`.
const NAMES_SCAN: &str = include_str!("cases/node/names-scan.txt");

/// A test named by a string with escapes is matched to its case by the text the string says, as
/// Node names the case.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `names.test.ts`, with seven tests named `'it\'s quoted'`, `"a \"double\" name"`, `"a
/// tab\tname"`, `"unicode \u00e9 escape"`, `"back\\slash"`, `"literal é and \u{1F600} and
/// \x41"` and `"a\nnew line"`; Node's run passes each, its report as Node 26.15.1 wrote it;
/// ast-grep reads the file as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 0, with no finding: each test is the case its string names.
#[test]
fn a_test_named_by_a_string_with_escapes_is_matched_to_its_case_by_the_text_it_says() {
    let fake = member(NAMES)
        .answering("id: rust-test", exits(0, NAMES_SCAN))
        .with_file("/r/sdk/typescript/tests/names.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean, "{:?}", run.out);
    assert!(
        run.out.iter().all(|line| !line.starts_with('[')),
        "{:?}",
        run.out
    );
}

/// Node's report of a run of `tests/slowfail.test.ts`, whose one case waited 4.5 seconds and then
/// failed, its `assert.equal(1, 2)` at line 6; Node exited 1.
const SLOW_FAILED: &str = include_str!("cases/node/slow-fail.xml");

/// A case that failed is not timed again alone, however long it took: its failure is the finding.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`; Node's run exits 1, its
/// report as Node 26.15.1 wrote it for a case that took 4.50 s and failed at line 6 of
/// `tests/slowfail.test.ts`.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - Node runs once, and never with `--test-name-pattern`;
/// - the one finding is the failed case's, at line 6, and none is `TEST-027`.
#[test]
fn a_case_that_failed_is_not_timed_again_alone() {
    let fake = member(SLOW_FAILED).answering("node --test", exits(1, ""));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(fake.lines("node --test").len(), 1);
    assert_eq!(fake.lines("--test-name-pattern"), Vec::<String>::new());
    let found: Vec<&str> = (run.out.iter())
        .filter_map(|line| line.split_once(": The test").map(|(head, _)| head))
        .collect();
    assert_eq!(found, ["[node] sdk/typescript/tests/slowfail.test.ts:6"]);
    assert!(
        run.out.iter().all(|line| !line.starts_with("[TEST-027]")),
        "{:?}",
        run.out
    );
}

/// Node's report of a run of `tests/twins.test.ts`, whose two tests, at lines 4 and 8, are each
/// named `twin` and pass; Node exited 0.
const TWINS: &str = include_str!("cases/node/twins.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over `tests/twins.test.ts`.
const TWINS_SCAN: &str = include_str!("cases/node/twins-scan.txt");

/// Two tests of one name in one file are a finding at the second: the run cannot tell their cases
/// apart.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose
/// `tests/twins.test.ts` holds a test named `twin` at line 4 and another at line 8; Node's run
/// passes both, its report as Node 26.15.1 wrote it; ast-grep reads the file as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - its one finding is the whole line ``[node] sdk/typescript/tests/twins.test.ts:8: The test
///   `twin` has the name of the test at line 4 of its file, so the run cannot tell their cases
///   apart. — fix: Rename one of them, so that each test of a file has its own name.``
#[test]
fn two_tests_of_one_name_in_a_file_are_a_finding_at_the_second() {
    let fake = member(TWINS)
        .answering("id: rust-test", exits(0, TWINS_SCAN))
        .with_file("/r/sdk/typescript/tests/twins.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/twins.test.ts:8: The test `twin` has the name of the test at line 4 of its file, so the run cannot tell their cases apart. — fix: Rename one of them, so that each test of a file has its own name."
        ]
    );
}
