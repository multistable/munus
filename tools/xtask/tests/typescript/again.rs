// SPDX-License-Identifier: Apache-2.0
//! A case past its time allowance, timed again alone: each report the stage reads is its run's
//! own, the case is chosen by its whole name as Node reads a pattern, and its time alone is its
//! file's case's.

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::run::{ALONE, ALONE_REPORT, REPORT, SLOW, SLOW_SCAN, member};

/// Node's report of a run of `tests/slow.test.ts`, whose test at line 5, named `a case (4.5 s)
/// past [four] seconds: $1 ^2 *3 +4 ?5 |6 {7} \ end`, waited 4.5 seconds, and whose test at line
/// 10 has the same name with `4x5` for `4.5` and passed at once; Node exited 0.
const ESCAPED: &str = include_str!("cases/node/escaped.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over `tests/slow.test.ts` of [`ESCAPED`].
const ESCAPED_SCAN: &str = include_str!("cases/node/escaped-scan.txt");

/// Node's report of the slow case of [`ESCAPED`] run alone by the pattern the stage gives, which
/// held it alone: 4.51 seconds.
const ESCAPED_ALONE: &str = include_str!("cases/node/escaped-alone.xml");

/// The member of [`SLOW`]'s run, whose slow case Node runs alone as [`ALONE`] says, or as
/// `alone` says when one is given.
pub fn slow(alone: &str) -> crate::fake::Fake {
    member(SLOW)
        .answering("id: rust-test", exits(0, SLOW_SCAN))
        .with_file("/r/sdk/typescript/tests/slow.test.ts", "")
        .with_file("/r/sdk/typescript/tests/pass.test.ts", "")
        .with_file(ALONE_REPORT, alone)
}

/// The report of the suite, and the report of a case run alone, are each removed before the run
/// that writes it, so that a report left by an earlier run is never read as this one's.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `slow.test.ts`, whose test at line 5 waits 4.5 seconds, and `pass.test.ts`; Node exits 0, its
/// report giving the slow case 4.50 seconds, and 4.50 seconds alone.
///
/// Expected behavior:
/// - `/r/target/xtask/node/sdk-typescript.xml` is removed once, before the run that names it as
///   its report;
/// - `/r/target/xtask/node/sdk-typescript-alone.xml` is removed once, after the suite's run and
///   before the run that names it.
#[test]
fn each_report_is_removed_before_the_run_that_writes_it() {
    let fake = slow(ALONE);

    run("verify --tests", &fake);

    let [suite] = fake.runs(&format!("--test-reporter-destination={REPORT} "))[..] else {
        panic!("the suite did not run once");
    };
    let [alone] = fake.runs(&format!("--test-reporter-destination={ALONE_REPORT} "))[..] else {
        panic!("the case did not run alone once");
    };
    assert_eq!(fake.removed(REPORT).len(), 1);
    assert!(
        fake.removed(REPORT)[0] <= suite,
        "{:?}",
        fake.removed(REPORT)
    );
    assert_eq!(fake.removed(ALONE_REPORT).len(), 1);
    let removed = fake.removed(ALONE_REPORT)[0];
    assert!(
        suite < removed && removed <= alone,
        "{removed}, {suite}, {alone}"
    );
}

/// A case is run alone by a pattern of its whole name, each character that a pattern reads as
/// more than itself escaped, so that it runs that case and no other.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose
/// `tests/slow.test.ts` holds a test at line 5 named `a case (4.5 s) past [four] seconds: $1 ^2 *3
/// +4 ?5 |6 {7} \ end`, which waits 4.5 seconds, and at line 10 one of the same name with `4x5`
/// for `4.5`, which an unescaped `.` would match too; Node's run and its run alone by the pattern
/// below are Node 26.15.1's, which ran the slow case alone; ast-grep reads the file as 0.51.3 did.
///
/// Expected behavior:
/// - the case is run alone once, by `--test-name-pattern=^a case \(4\.5 s\) past \[four\]
///   seconds: \$1 \^2 \*3 \+4 \?5 \|6 \{7\} \\ end$`;
/// - `verify --tests` exits 1, with the one finding `TEST-027` at line 5 of `tests/slow.test.ts`.
#[test]
fn a_case_is_run_alone_by_its_whole_name_with_each_character_of_a_pattern_escaped() {
    let fake = member(ESCAPED)
        .answering("id: rust-test", exits(0, ESCAPED_SCAN))
        .with_file("/r/sdk/typescript/tests/slow.test.ts", "")
        .with_file(ALONE_REPORT, ESCAPED_ALONE);

    let run = run("verify --tests", &fake);

    assert_eq!(
        fake.lines("--test-name-pattern"),
        [format!(
            r"node --test --test-forbid-only --test-timeout=60000 --test-reporter=junit --test-reporter-destination={ALONE_REPORT} --test-name-pattern=^a case \(4\.5 s\) past \[four\] seconds: \$1 \^2 \*3 \+4 \?5 \|6 \{{7\}} \\ end$ tests/slow.test.ts"
        )]
    );
    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            r"[TEST-027] sdk/typescript/tests/slow.test.ts:5: The test `a case (4.5 s) past [four] seconds: $1 ^2 *3 +4 ?5 |6 {7} \ end` took 4.50 s, and 4.51 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
}

/// A case's time alone is the time of its own file's case: a case of its name in another file
/// gives it none, and it keeps the time of the run.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, as in
/// [`each_report_is_removed_before_the_run_that_writes_it`]; the report of the case run alone is
/// Node's, with its case's file named `tests/other.test.ts` and its time 0.50 seconds.
///
/// Expected behavior:
/// - `verify --tests` exits 1, with the one finding `TEST-027` at line 5 of `tests/slow.test.ts`,
///   which says 4.50 seconds in the run and 4.50 seconds alone, the time of the run kept.
#[test]
fn a_case_of_its_name_in_another_file_gives_no_time_alone() {
    let other = (ALONE.replace("tests/slow.test.ts", "tests/other.test.ts"))
        .replace("time=\"4.504138\"", "time=\"0.504138\"");
    let fake = slow(&other);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[TEST-027] sdk/typescript/tests/slow.test.ts:5: The test `a case past four seconds` took 4.50 s, and 4.50 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
}

/// Node's report of a run of `tests/slowfail.test.ts`, whose one case waited 4.5 seconds and then
/// failed, its `assert.equal(1, 2)` at line 6; Node exited 1.
const SLOW_FAILED: &str = include_str!("cases/node/slow-fail.xml");

/// A case that failed keeps no case of its name in another file from being timed again: a failed
/// case is known by its file and its name.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, as in
/// [`each_report_is_removed_before_the_run_that_writes_it`]; Node's run exits 1, its report the
/// slow run's beside the case of `tests/slowfail.test.ts` that failed, its name given as the slow
/// case's, `a case past four seconds`.
///
/// Expected behavior:
/// - Node runs the case of `tests/slow.test.ts` alone, once;
/// - `verify --tests` exits 1, with `TEST-027` at line 5 of `tests/slow.test.ts`, and the failed
///   case's finding at line 6 of `tests/slowfail.test.ts`.
#[test]
fn a_case_that_failed_in_another_file_keeps_none_of_its_name_from_its_time_alone() {
    let failed = SLOW_FAILED
        .split_once("<testcase")
        .and_then(|(_, rest)| rest.split_once("</testcase>"))
        .map_or_else(String::new, |(case, _)| {
            format!("<testcase{case}</testcase>\n\t")
        })
        .replace("a slow case that fails", "a case past four seconds");
    let report = SLOW.replacen("<!-- tests 3 -->", &format!("{failed}<!-- tests 4 -->"), 1);
    let fake = slow(ALONE).with_file(REPORT, &report).answering(
        "--test-reporter-destination=/r/target/xtask/node/sdk-typescript.xml",
        exits(1, ""),
    );

    let run = run("verify --tests", &fake);

    assert_eq!(fake.lines("--test-name-pattern").len(), 1);
    assert_eq!(run.exit, Exit::Findings);
    let places: Vec<&str> = (run.out.iter())
        .filter_map(|line| line.split_once(": The test").map(|(head, _)| head))
        .collect();
    assert_eq!(
        places,
        [
            "[TEST-027] sdk/typescript/tests/slow.test.ts:5",
            "[node] sdk/typescript/tests/slowfail.test.ts:6"
        ]
    );
}
