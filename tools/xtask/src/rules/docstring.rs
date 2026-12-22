// SPDX-License-Identifier: Apache-2.0
//! `TEST-005`: every test carries a docstring in the one form, so that a
//! reader of a failing test learns what it holds, the situation it sets up
//! and what it expects. The rule holds three parts, in their order, read from
//! the doc's blocks as `CommonMark` reads them: a first paragraph that opens
//! with neither label; a paragraph that opens with the label `Scenario:`; and
//! the label `Expected behavior:` as a paragraph by itself, followed by a list
//! with at least one item ([`form`] states each). It gives one finding for
//! each test, at the test's line, naming every part missing, with the doc's
//! skeleton as the fix. It judges the form alone: the items' punctuation, and
//! whether each item is asserted, are review's.
//!
//! ast-grep, the tree's one reader of syntax, reads the tests and their docs
//! for it, inside the stage `ast-grep` and over the same crates; this module
//! judges what it read. ast-grep's own rules cannot hold it: a rule prints one
//! fixed message under an id that no other rule may share, so one finding that
//! names every missing part would be one rule for each set of parts.
//!
//! - **A test** is a function under an attribute whose path ends in `test`
//!   (`#[test]`, `#[tokio::test(…)]`), as `TEST-017` reads one, in the file
//!   itself or in a `mod` with a body, a `#[cfg(test)]` one among them. A
//!   function inside a function's body or a `const` block is none, since the
//!   harness does not collect it.
//! - **Its doc** is its `///` lines, above its attributes or between them and
//!   `fn`, other attributes and comments among them, as rustdoc reads them:
//!   each line without its marker, then without the margin that every line
//!   opens with. A block comment or a `doc` attribute reads as no doc.
//! - **Not seen:** a test that a macro makes (a property test's block, a table
//!   macro), which is no function to a reader of syntax; review holds it. A
//!   doc test is an example, and owes none.
//! - **A TypeScript test** is a call of `test` standing as a statement at its
//!   file's top level, as the facts of `known` read one, named by its string;
//!   **its doc** is the `/** … */` just above it, each line without the `*`
//!   that opens it and then without the margin that every line opens with
//!   ([`TYPESCRIPT`]).
//!
//! What a language gives the rule is a [`Language`]: how its tests and their
//! docs are read, and where its fix says a doc sits. The parts, their order
//! and the finding's words are every language's.
//!
//! [`form`]: crate::rules::form

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome, relative};
use crate::rules::form::{self, EXPECTED, SCENARIO};
use crate::rules::scan;
use crate::stage::tool::Tool;
use crate::system::System;

/// The id of a test whose docstring is missing or not in the form.
pub const LINT: House = House::Test005;

/// The fix's sentence that every language shares.
const FIX: &str = "Write the doc in three parts, in this order: a first line that says what the test holds, a paragraph that opens with `Scenario:`, and `Expected behavior:` followed by a list of what must come of it, each item on a line that opens with `- `.";

/// Holds what one language gives the rule.
#[derive(Clone, Copy, Debug)]
pub struct Language {
    /// The file of rules by which ast-grep reads the language's tests and
    /// their docs, under this crate's folder.
    pub rules: &'static str,
    /// Returns the tests that ast-grep printed by [`Language::rules`], from the
    /// root.
    pub read: fn(&str, &Path) -> Vec<Test>,
    /// The fix's sentence on where the language's doc sits.
    pub placed: &'static str,
}

/// Rust, read by the rules of `docstring.yml` beside this module.
pub const RUST: Language = Language {
    rules: "src/rules/docstring.yml",
    read: rust_tests,
    placed: "As `///` lines above the test: `/// <what the test holds>`, `///`, `/// Scenario: <what is set up>`, `///`, `/// Expected behavior:`, `/// - <an outcome>`.",
};

/// A TypeScript member's tests, read by the rules of `docstring-typescript.yml`
/// beside this module.
pub const TYPESCRIPT: Language = Language {
    rules: "src/rules/docstring-typescript.yml",
    read: typescript_tests,
    placed: "As a `/** … */` just above the `test(`: `/**`, ` * <what the test holds>`, ` *`, ` * Scenario: <what is set up>`, ` *`, ` * Expected behavior:`, ` * - <an outcome>`, ` */`.",
};

/// Holds one test as the rule reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its file, from the root.
    pub path: String,
    /// The line of its `fn`, counted from 1.
    pub line: u32,
    /// Its function's own name.
    pub name: String,
    /// Each line of its doc, in order, without its marker; none when it has
    /// no doc.
    pub doc: Vec<String>,
}

/// Returns what happened to the test named `name` whose doc is `lines`, as
/// the finding words it, or `None` when the doc is in the form.
#[must_use]
pub fn message(name: &str, lines: &[String]) -> Option<String> {
    if lines.is_empty() {
        return Some(format!(
            "The test `{name}` has no doc, so nothing states its scenario or what it expects."
        ));
    }
    let judged = form::judge(lines);
    let mut said = Vec::new();
    let words: Vec<&str> = judged.missing.iter().map(|part| part.words()).collect();
    match words.as_slice() {
        [] => {}
        [one] => said.push(format!("holds {one}")),
        [rest @ .., last] => said.push(format!("holds {} and {last}", rest.join(", "))),
    }
    if judged.out_of_order {
        said.push(format!("states `{EXPECTED}` before `{SCENARIO}`"));
    }
    (!said.is_empty()).then(|| format!("The doc of the test `{name}` {}.", said.join(", and ")))
}

/// Returns the finding for `test` in `language`, or `None` when its doc is in
/// the form.
#[must_use]
pub fn finding(test: &Test, language: &Language) -> Option<Finding> {
    let what = message(&test.name, &test.doc)?;
    Some(Finding::new(
        LINT,
        &test.path,
        test.line,
        &what,
        &format!("{FIX} {}", language.placed),
    ))
}

/// Returns the findings of the rule over `folders`, each from the root, as
/// `tool` reads them in `language`.
#[must_use]
pub fn judged(
    tool: &Tool,
    system: &dyn System,
    context: &Context,
    language: &Language,
    folders: &[String],
) -> Outcome {
    let rules = format!("{}/{}", context.home, language.rules);
    let args = ["--rule", rules.as_str(), "--json=stream"];
    scan(tool, system, context, &args, folders, |stdout| {
        ((language.read)(stdout, &context.root).iter())
            .filter_map(|test| finding(test, language))
            .collect()
    })
}

/// The tests that ast-grep printed, each with no doc yet, by the place they start: a file from
/// the root and a byte.
type Tests = BTreeMap<(String, u64), Test>;

/// Each match that ast-grep printed as a line of `stdout`: its rule's id, its file from `root`,
/// the byte it starts at, and the whole match.
fn matched(stdout: &str, root: &Path) -> Vec<(String, String, u64, Value)> {
    (stdout.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter_map(|found| {
            let field = |at: &str| found.pointer(at).and_then(Value::as_str);
            let rule = field("/ruleId")?.to_owned();
            let path = relative(field("/file")?, root);
            let start = (found.pointer("/range/byteOffset/start")).and_then(Value::as_u64)?;
            Some((rule, path, start, found))
        })
        .collect()
}

/// The text at `at` in the match `found`; empty where it holds none.
fn text<'a>(found: &'a Value, at: &str) -> &'a str {
    found
        .pointer(at)
        .and_then(Value::as_str)
        .unwrap_or_default()
}

/// The test named `name` that the match `found` in `path` is, at the line it starts on, with no
/// doc yet.
fn test_at(path: &str, found: &Value, name: &str) -> Test {
    let line = (found.pointer("/range/start/line"))
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Test {
        path: path.to_owned(),
        // ast-grep counts lines from 0.
        line: u32::try_from(line + 1).unwrap_or(u32::MAX),
        name: name.to_owned(),
        doc: Vec::new(),
    }
}

/// The test of `tests` that a doc starting at the byte `start` of `path` belongs to: the first
/// test after it in its file.
fn owner<'a>(tests: &'a mut Tests, path: &str, start: u64) -> Option<&'a mut Test> {
    (tests.range_mut((path.to_owned(), start)..).next())
        .filter(|((file, _), _)| file == path)
        .map(|(_, test)| test)
}

/// The tests, by their file and then their line.
fn sorted(tests: Tests) -> Vec<Test> {
    let mut found: Vec<Test> = tests.into_values().collect();
    found.sort_by(|one, other| (&one.path, one.line).cmp(&(&other.path, other.line)));
    found
}

/// Returns the Rust tests that ast-grep printed by [`RUST`]'s rules, each with
/// its doc: a doc's line belongs to the first test after it in its file.
#[must_use]
pub fn rust_tests(stdout: &str, root: &Path) -> Vec<Test> {
    let mut tests = Tests::new();
    let mut lines: Vec<(String, u64, String)> = Vec::new();
    for (rule, path, start, found) in matched(stdout, root) {
        match rule.as_str() {
            "docstring-test" => {
                let test = test_at(
                    &path,
                    &found,
                    text(&found, "/metaVariables/single/NAME/text"),
                );
                tests.insert((path, start), test);
            }
            "docstring-line" => {
                let line = text(&found, "/text").trim_end();
                let line = line.strip_prefix("///").unwrap_or(line);
                lines.push((path, start, line.to_owned()));
            }
            _ => {}
        }
    }
    lines.sort();
    for (path, start, line) in lines {
        if let Some(test) = owner(&mut tests, &path, start) {
            test.doc.push(line);
        }
    }
    sorted(tests)
}

/// Returns the TypeScript tests that ast-grep printed by [`TYPESCRIPT`]'s
/// rules, each with its doc: the `/** … */` just above it.
#[must_use]
pub fn typescript_tests(stdout: &str, root: &Path) -> Vec<Test> {
    let mut tests = Tests::new();
    let mut docs: Vec<(String, u64, Vec<String>)> = Vec::new();
    for (rule, path, start, found) in matched(stdout, root) {
        match rule.as_str() {
            "docstring-typescript-test" => {
                let mut name = text(&found, "/metaVariables/single/NAME/text").chars();
                name.next();
                name.next_back();
                tests.insert((path.clone(), start), test_at(&path, &found, name.as_str()));
            }
            "docstring-typescript-doc" => {
                docs.push((path, start, block(text(&found, "/text"))));
            }
            _ => {}
        }
    }
    for (path, start, lines) in docs {
        if let Some(test) = owner(&mut tests, &path, start) {
            test.doc = lines;
        }
    }
    sorted(tests)
}

/// The lines of a `/** … */` comment: without its marks, each line without
/// the `*` that opens it and then without the margin that every line opens
/// with, and with no empty line before the first or after the last.
fn block(text: &str) -> Vec<String> {
    let inner = text.trim();
    let inner = inner.strip_prefix("/**").unwrap_or(inner);
    let inner = inner.strip_suffix("*/").unwrap_or(inner);
    let lines: Vec<&str> = inner
        .lines()
        .map(|line| {
            let line = line.trim_start();
            line.strip_prefix('*').unwrap_or(line)
        })
        .collect();
    let margin = (lines.iter())
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let mut found: Vec<String> = (lines.iter())
        .map(|line| line.get(margin..).unwrap_or_default().trim_end().to_owned())
        .collect();
    while found.first().is_some_and(String::is_empty) {
        found.remove(0);
    }
    while found.last().is_some_and(String::is_empty) {
        found.pop();
    }
    found
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{RUST, Test, finding, message, rust_tests};

    /// Each doc gives the words of what it lacks, every part named once.
    ///
    /// Scenario: a table of docs of a test named `t`, each beside what the
    /// finding says of it: the form whole, with a part over two lines; the
    /// form with an indented item; each part missing alone, a first line of
    /// spaces among them; the labels out of order; two and three parts
    /// missing; two missing with the labels out of order; a `Scenario:` with
    /// no empty line above it; a first line that opens with `Scenario:`, which
    /// is no first line; each label written inside a sentence and opening no
    /// line; and a line that opens with `- ` above `Expected behavior:`, a
    /// paragraph and no item below it. What varies is the doc.
    ///
    /// Expected behavior:
    /// - each doc gives the words beside it, and the docs in the form give
    ///   none.
    #[test]
    fn each_doc_gives_the_words_of_what_it_lacks_every_part_named_once() {
        let cases = [
            (
                "A.\n\nScenario: x\nover two.\n\nExpected behavior:\n- y;\n  z.",
                None,
            ),
            ("A.\n\nScenario: x.\n\nExpected behavior:\n  - y.", None),
            (
                "  \n\nScenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no first line that says what the test holds."),
            ),
            (
                "A.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "A.\n\nScenario: x.",
                Some("holds no `Expected behavior:` list."),
            ),
            (
                "A.\n\nScenario: x.\n\nExpected behavior:\n\nnone.",
                Some("holds no item under `Expected behavior:`."),
            ),
            (
                "A.\n\nExpected behavior:\n- y.\n\nScenario: x.",
                Some("states `Expected behavior:` before `Scenario:`."),
            ),
            (
                "A.",
                Some(
                    "holds no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
                ),
            ),
            (
                "",
                Some(
                    "holds no first line that says what the test holds, no paragraph that opens with `Scenario:` and no `Expected behavior:` list.",
                ),
            ),
            (
                "\nExpected behavior:\n\nScenario: x.",
                Some(
                    "holds no first line that says what the test holds and no item under `Expected behavior:`, and states `Expected behavior:` before `Scenario:`.",
                ),
            ),
            (
                "A.\nScenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "Scenario: x.\n\nExpected behavior:\n- y.",
                Some("holds no first line that says what the test holds."),
            ),
            (
                "A.\n\nIt names Scenario: inside a sentence.\n\nExpected behavior:\n- y.",
                Some("holds no paragraph that opens with `Scenario:`."),
            ),
            (
                "A.\n\nScenario: x.\n\nIt names Expected behavior: inside a sentence.\n- y.",
                Some("holds no `Expected behavior:` list."),
            ),
            (
                "A.\n\nScenario: x.\n- an item above the label.\n\nExpected behavior:\n\nnone.",
                Some("holds no item under `Expected behavior:`."),
            ),
        ];
        for (text, expected) in cases {
            let lines: Vec<String> = text.split('\n').map(str::to_owned).collect();
            let expected = expected.map(|said| format!("The doc of the test `t` {said}"));
            assert_eq!(message("t", &lines), expected, "{text:?}");
        }
    }

    /// A test with no doc is the finding that says so, with the skeleton as
    /// its fix.
    ///
    /// Scenario: a Rust test `t` at line 9 of `a/src/lib.rs` whose doc holds
    /// no line.
    ///
    /// Expected behavior:
    /// - its finding is the whole `TEST-005` finding at `a/src/lib.rs:9`, which
    ///   says the test has no doc, with the fix to write the doc in three
    ///   parts as `///` lines above the test.
    #[test]
    fn a_test_with_no_doc_is_the_finding_that_says_so_with_the_skeleton_as_its_fix() {
        let test = Test {
            path: "a/src/lib.rs".to_owned(),
            line: 9,
            name: "t".to_owned(),
            doc: Vec::new(),
        };

        assert_eq!(
            finding(&test, &RUST)
                .map(|found| found.to_string())
                .as_deref(),
            Some(
                "[TEST-005] a/src/lib.rs:9: The test `t` has no doc, so nothing states its scenario or what it expects. — fix: Write the doc in three parts, in this order: a first line that says what the test holds, a paragraph that opens with `Scenario:`, and `Expected behavior:` followed by a list of what must come of it, each item on a line that opens with `- `. As `///` lines above the test: `/// <what the test holds>`, `///`, `/// Scenario: <what is set up>`, `///`, `/// Expected behavior:`, `/// - <an outcome>`."
            )
        );
    }

    /// Each doc line belongs to the first test after it in its file, without
    /// its marker.
    ///
    /// Scenario: what ast-grep printed by the rules of Rust, cut to the fields
    /// that are read: in `/r/a/src/lib.rs`, a doc line at byte 0, a test `one`
    /// at byte 40 on line 2, counted from 0, a doc line at byte 60 written with
    /// no space after its marker, and a test `two` at byte 90 on line 6; in
    /// `/r/a/src/b.rs`, a test `bare` at byte 10 on line 0; a match of another
    /// rule; and a line that is not JSON.
    ///
    /// Expected behavior:
    /// - the tests are, in order, `bare` of `a/src/b.rs` at line 1 with no
    ///   doc, `one` of `a/src/lib.rs` at line 3 with its line ` A.`, the
    ///   space after the marker kept for the judge, and `two` at line 7 with
    ///   its line `B.`.
    #[test]
    fn each_doc_line_belongs_to_the_first_test_after_it_without_its_marker() {
        let printed = concat!(
            r#"{"text":"/// A.\n","range":{"byteOffset":{"start":0}},"file":"/r/a/src/lib.rs","ruleId":"docstring-line"}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":40},"start":{"line":2}},"file":"/r/a/src/lib.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"one"}}}}"#,
            "\n",
            r#"{"text":"///B.\n","range":{"byteOffset":{"start":60}},"file":"/r/a/src/lib.rs","ruleId":"docstring-line"}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":90},"start":{"line":6}},"file":"/r/a/src/lib.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"two"}}}}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":10},"start":{"line":0}},"file":"/r/a/src/b.rs","ruleId":"docstring-test","metaVariables":{"single":{"NAME":{"text":"bare"}}}}"#,
            "\n",
            r#"{"range":{"byteOffset":{"start":5}},"file":"/r/a/src/b.rs","ruleId":"PORT-001"}"#,
            "\nnot a match\n",
        );

        let found: Vec<(String, u32, String, Vec<String>)> = rust_tests(printed, Path::new("/r"))
            .into_iter()
            .map(|test| (test.path, test.line, test.name, test.doc))
            .collect();

        assert_eq!(
            found,
            [
                ("a/src/b.rs".to_owned(), 1, "bare".to_owned(), Vec::new()),
                (
                    "a/src/lib.rs".to_owned(),
                    3,
                    "one".to_owned(),
                    vec![" A.".to_owned()]
                ),
                (
                    "a/src/lib.rs".to_owned(),
                    7,
                    "two".to_owned(),
                    vec!["B.".to_owned()]
                ),
            ]
        );
    }
}
