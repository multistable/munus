// SPDX-License-Identifier: Apache-2.0
//! `TEST-016` in TypeScript: the facts of a member's tests that ast-grep gives, from
//! `cases/known/facts-typescript.txt`: a sample file, and what ast-grep 0.51.3 printed for it with
//! the rules of the facts and of TypeScript, as the reader runs it.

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
