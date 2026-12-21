// SPDX-License-Identifier: Apache-2.0
//! `TEST-016` in TypeScript: the facts of a member's tests that ast-grep gives, from
//! `cases/known/facts-typescript.txt`: a sample file, the rules of the facts for TypeScript as they
//! were when it was recorded, and what ast-grep 0.51.3 printed for it with them, as the reader runs
//! it.

use xtask::known::facts::rules::TYPESCRIPT;
use xtask::known::facts::{Test, read};

/// The test that its string names `said`, its name that text with each space as `_`.
fn test(said: &str, line: u32, oracles: usize) -> Test {
    Test {
        name: said.replace(' ', "_"),
        line,
        oracles,
        skipped: false,
        said: Some(said.to_owned()),
    }
}

fn skipped(said: &str, line: u32, oracles: usize) -> Test {
    Test {
        skipped: true,
        ..test(said, line, oracles)
    }
}

/// Each test at a TypeScript file's top level has its name, its oracles and its skip; one in a
/// `describe`, or named by a template, is no test.
///
/// Scenario: the sample's tests: `a plain case` at line 4, with `assert.equal` and `assert`; in a
/// `describe`, an `it` with `t.assert.ok` and two `test`s, one `{ skip: true }`; `test.skip` at
/// line 19 and `test.todo` at line 20; `{ expectFailure: true }` at line 21, with `assert.equal`;
/// one that calls `t.skip("no")` at line 22; `{ skip }` at line 24; one named by a template at line
/// 25; and one named with escaped quotes at line 27, under a comment that would silence the
/// reader at line 26.
///
/// Expected behavior:
/// - the tests are, in order: `a_plain_case` at line 4, with two oracles; `a_call_skip`,
///   `a_todo`, `expected_to_fail` (one oracle), `skips_itself` and `a_shorthand_skip`, each
///   skipped; and `a_name_with_"quotes"_inside` at line 27, its string decoded;
/// - none is read in the `describe`, nor the one named by a template;
/// - the comment at line 26 is one that would silence the reader.
#[test]
fn each_top_level_typescript_test_has_its_name_its_oracles_and_its_skip() {
    let case = include_str!("../cases/known/facts-typescript.txt");
    let (_, scan) = case.split_once("--json=stream").unwrap_or_default();

    let facts = read(scan).remove("facts.test.ts").unwrap_or_default();

    assert_eq!(
        facts.tests,
        [
            test("a plain case", 4, 2),
            skipped("a call skip", 19, 0),
            skipped("a todo", 20, 0),
            skipped("expected to fail", 21, 1),
            skipped("skips itself", 22, 0),
            skipped("a shorthand skip", 24, 0),
            test("a name with \"quotes\" inside", 27, 0),
        ]
    );
    assert_eq!(
        (facts.ignored.iter())
            .map(|(line, _, _)| *line)
            .collect::<Vec<u32>>(),
        [26]
    );
}

/// The sample was scanned with the TypeScript rules that the reader gives today, so that a change
/// to their text, such as the form of a skip it reads, is recorded again before its tests pass.
///
/// Scenario: the rules of the facts for TypeScript that the case holds, and [`TYPESCRIPT`], the
/// text of the rules that the reader joins to the others for a scan of a TypeScript file.
///
/// Expected behavior:
/// - the two are the same text, so that the reading of each form the sample holds, such as the
///   `t.skip("no")` at line 22, is held by the case's scan.
#[test]
fn the_case_was_scanned_with_the_typescript_rules_that_the_reader_gives() {
    let case = include_str!("../cases/known/facts-typescript.txt");
    let (_, rest) = case
        .split_once("\n=== rules of TypeScript\n")
        .unwrap_or_default();
    let (rules, _) = rest.split_once("=== $ ").unwrap_or_default();

    assert_eq!(rules, TYPESCRIPT);
}
