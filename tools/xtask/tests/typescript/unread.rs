// SPDX-License-Identifier: Apache-2.0
//! What the run holds that the source does not: each case of Node's report that passed must be a
//! test the facts read, by its file and its name. Each report is Node 26.15.1's for a scratch
//! project, and each scan ast-grep 0.51.3's over its files (`cases/node/`).

use xtask::finding::Exit;

use crate::fake::{exits, run};
use crate::run::member;

/// Node's report of a run of `tests/empty.test.ts`, which registers no test, and
/// `tests/named.test.ts`, whose one test is named `tests/named.test.ts`; Node exited 0.
const EMPTY: &str = include_str!("cases/node/empty.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the two files of [`EMPTY`]'s run.
const EMPTY_SCAN: &str = include_str!("cases/node/empty-scan.txt");

/// Node's report of a run of four files, each of whose tests is reached in a way the facts do not
/// read: a subtest made by an alias of its test's context (`alias.test.ts`), a test of `import()`
/// (`dyn.test.ts`), of another file's re-export (`reexport.test.ts`) and of `require`
/// (`req.test.ts`); Node exited 0.
const UNREAD: &str = include_str!("cases/node/unread.xml");

/// What ast-grep 0.51.3 printed for the facts' rules over the four files of [`UNREAD`]'s run.
const UNREAD_SCAN: &str = include_str!("cases/node/unread-scan.txt");

/// A test file that ran no test is a finding at it, and a test named by its own file's path is a
/// test, not the file's own case.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds
/// `empty.test.ts`, which registers no test, and `named.test.ts`, whose test at line 5 is named
/// `tests/named.test.ts`; Node exits 0, its report holding a passing case named by each file's
/// path; ast-grep reads the two files as 0.51.3 did.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives one finding, at line 1 of `empty.test.ts`, which ran no test; none for
///   `named.test.ts`, whose case is its test.
#[test]
fn a_file_that_ran_no_test_is_a_finding_and_a_test_named_by_its_path_is_a_test() {
    let fake = member(EMPTY)
        .answering("node --test", exits(0, ""))
        .answering("id: rust-test", exits(0, EMPTY_SCAN))
        .with_file("/r/sdk/typescript/tests/empty.test.ts", "")
        .with_file("/r/sdk/typescript/tests/named.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/empty.test.ts:1: The test file ran no test: Node reported the file's own run as its one case. — fix: Write its tests as `test(\"<name>\", …)` calls standing at its top level, or remove the file."
        ]
    );
}

/// Each case that passed and is no test of the source is a finding that names it, whatever reached
/// it; a test that ran as a group of subtests is said so.
///
/// Scenario: in git, a change of a file of the member `sdk/typescript`, whose `tests/` holds the
/// four files of [`UNREAD`]'s run and the helper `helpers.ts`; Node exits 0, its report holding
/// `by an alias` as a suite of the one case `alias inner`, and the cases `by import()`, `by a
/// re-export` and `by require`; ast-grep reads the four files as 0.51.3 did, finding the one test
/// `by an alias`, at line 5 of `alias.test.ts`.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - it gives five findings: each of the four cases, at line 1 of its file, named, as a subtest or
///   a test or group called by another name; and `by an alias`, at its line 5, which the report
///   holds no case of, since it ran as a group.
#[test]
fn a_case_that_is_no_test_of_the_source_is_a_finding_that_names_it() {
    let fake = member(UNREAD)
        .answering("node --test", exits(0, ""))
        .answering("id: rust-test", exits(0, UNREAD_SCAN))
        .with_file("/r/sdk/typescript/tests/alias.test.ts", "")
        .with_file("/r/sdk/typescript/tests/dyn.test.ts", "")
        .with_file("/r/sdk/typescript/tests/helpers.ts", "")
        .with_file("/r/sdk/typescript/tests/reexport.test.ts", "")
        .with_file("/r/sdk/typescript/tests/req.test.ts", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[node] sdk/typescript/tests/alias.test.ts:1: The run holds the case `alias inner`, which is no test of its file as the stage and `TEST-016` read them: a subtest, or a test or a group called by another name. — fix: Write it as a test of its own, `test(\"alias inner\", …)`, a statement at its file's top level named by a plain string, with `test` imported by its own name from `node:test`.",
            "[node] sdk/typescript/tests/alias.test.ts:5: The suite of `sdk/typescript` holds the test `by an alias`, and the report holds no case of it: the run did not run it, or ran it as a group of subtests. — fix: Run `node --test --test-forbid-only --test-timeout=60000 tests/alias.test.ts` in `sdk/typescript` to read what keeps it out, and let it run as a test with no subtest; a test that must go is removed, with a `Test-Change` trailer that names it.",
            "[node] sdk/typescript/tests/dyn.test.ts:1: The run holds the case `by import()`, which is no test of its file as the stage and `TEST-016` read them: a subtest, or a test or a group called by another name. — fix: Write it as a test of its own, `test(\"by import()\", …)`, a statement at its file's top level named by a plain string, with `test` imported by its own name from `node:test`.",
            "[node] sdk/typescript/tests/reexport.test.ts:1: The run holds the case `by a re-export`, which is no test of its file as the stage and `TEST-016` read them: a subtest, or a test or a group called by another name. — fix: Write it as a test of its own, `test(\"by a re-export\", …)`, a statement at its file's top level named by a plain string, with `test` imported by its own name from `node:test`.",
            "[node] sdk/typescript/tests/req.test.ts:1: The run holds the case `by require`, which is no test of its file as the stage and `TEST-016` read them: a subtest, or a test or a group called by another name. — fix: Write it as a test of its own, `test(\"by require\", …)`, a statement at its file's top level named by a plain string, with `test` imported by its own name from `node:test`.",
        ]
    );
}
