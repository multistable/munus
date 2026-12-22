// SPDX-License-Identifier: Apache-2.0
//! `TEST-016`: a test that the change removes, marks to be skipped, or
//! loosens is a finding, unless a commit of the branch carries a
//! `Test-Change` trailer that names that test and says why.
//!
//! Every changed Rust file is read, every changed Python file that pytest
//! would collect (`test_*.py`, `*_test.py`), and every changed TypeScript file
//! of a member's tests (`*.test.ts`), each in the base and in the change,
//! through [`Reader`]; [`crate::known::facts`] says what is read of each. A test is
//! matched by its name in its file, two of one name in their order. One that
//! the base holds and the change does not is removed: a test moved to another
//! file or renamed is a removal there and an addition elsewhere. Loosened is
//! what a machine can see of it: fewer oracles in a test that remains.
//!
//! A file that the change leaves with no `mod` line that stands takes every
//! test in it ([`declared`]): each is a finding at its own file, read at the
//! base. A comment in a changed file that would silence the reader is
//! refused as `LINTS-002`, in the words of the stage `ast-grep`, whatever
//! trailer the branch carries.
//!
//! A trailer names a test when its value is the test's path, `::`, and its
//! name in the file, such as
//! `tools/xtask/src/finding.rs::tests::a_finding_exits_one`, and then the
//! reason.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::json;

use crate::context::{Changed, Context};
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome};
use crate::known::branch::{self, Spelling, TEST_CHANGE, Trailer};
use crate::known::declared::{self, Roots, Taken, Unhooked};
use crate::known::facts::Test;
use crate::known::reader::{DISREGARD, Reader};
use crate::rules::structural;
use crate::system::System;

/// The reader's scan, for the stages that read tests as `TEST-016` does.
pub use crate::known::reader::{given, scanned};

/// The id of a test removed, skipped or loosened without its trailer.
pub const LINT: House = House::Test016;

/// Returns whether a file at `path` holds tests that `TEST-016` reads.
#[must_use]
pub fn holds_tests(path: &str) -> bool {
    let file = Path::new(path);
    let stem = file
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    match file.extension().and_then(|extension| extension.to_str()) {
        Some("rs") => true,
        Some("py") => stem.starts_with("test_") || stem.ends_with("_test"),
        Some("ts") => Path::new(stem)
            .extension()
            .is_some_and(|extension| extension == "test"),
        Some(_) | None => false,
    }
}

/// Names how a test promises less in the change than in the base.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Weakening {
    /// The base holds it and the change does not.
    Removed,
    /// The change marks it to be skipped.
    Skipped,
    /// It holds fewer oracles.
    Loosened {
        /// The base's count.
        before: usize,
        /// The change's count.
        after: usize,
    },
    /// The change takes away the `mod` line that leads to its file.
    Unhooked(Unhooked),
}

/// Holds one test that promises less, and how.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Weakened {
    /// The test's name in its file.
    pub test: String,
    /// Its line in the change; 1 when it is removed.
    pub line: u32,
    /// How it promises less.
    pub how: Weakening,
}

/// Returns each test of `base` that promises less in `head`, in the base's
/// order. Two tests of one name in a file are matched in their order.
#[must_use]
pub fn compare(base: &[Test], head: &[Test]) -> Vec<Weakened> {
    let mut by_name: BTreeMap<&str, Vec<&Test>> = BTreeMap::new();
    for test in head.iter().rev() {
        by_name.entry(&test.name).or_default().push(test);
    }
    let mut found = Vec::new();
    for was in base {
        let Some(now) = by_name.get_mut(was.name.as_str()).and_then(Vec::pop) else {
            found.push(weakened(was, 1, Weakening::Removed));
            continue;
        };
        if now.skipped && !was.skipped {
            found.push(weakened(now, now.line, Weakening::Skipped));
        }
        if now.oracles < was.oracles {
            let how = Weakening::Loosened {
                before: was.oracles,
                after: now.oracles,
            };
            found.push(weakened(now, now.line, how));
        }
    }
    found
}

fn weakened(test: &Test, line: u32, how: Weakening) -> Weakened {
    Weakened {
        test: test.name.clone(),
        line,
        how,
    }
}

/// Returns the finding for each test of the file at `path` that promises
/// less and that no `Test-Change` trailer names with its reason.
#[must_use]
pub fn findings(path: &str, weakened: &[Weakened], trailers: &[Trailer]) -> Vec<Finding> {
    weakened
        .iter()
        .filter_map(|weakened| {
            let test = &weakened.test;
            let id = format!("{path}::{test}");
            let named = branch::named(trailers, TEST_CHANGE, &id, Spelling::Flat);
            let unanswered = branch::unanswered(named, TEST_CHANGE)?;
            let what = match &weakened.how {
                Weakening::Removed => {
                    format!("The change removes the test `{test}`, which the base holds")
                }
                Weakening::Skipped => {
                    format!("The change marks the test `{test}` to be skipped, so it may not run")
                }
                Weakening::Loosened { before, after } => format!(
                    "The test `{test}` holds {after} oracle(s) where the base holds {before}"
                ),
                Weakening::Unhooked(Unhooked { name, parent, how }) => {
                    let taken = match how {
                        Taken::Removed => format!("removes `mod {name};` from `{parent}`"),
                        Taken::Deleted => {
                            format!("deletes `{parent}`, which declares `mod {name};`")
                        }
                        Taken::Skipped => {
                            format!("marks `mod {name};` of `{parent}` to be skipped")
                        }
                    };
                    format!(
                        "The change {taken}, so the test `{test}` of this file may not be compiled"
                    )
                }
            };
            Some(Finding::new(
                LINT,
                path,
                weakened.line,
                &format!("{what}, and {unanswered}."),
                &format!(
                    "Keep the test and change the code, or add the trailer `{TEST_CHANGE}: {id} <reason>` to a commit of the branch."
                ),
            ))
        })
        .collect()
}

/// Reads the tests of each changed file that holds tests, in the base at
/// `from` and in the change, and returns what `TEST-016` finds, and the
/// `LINTS-002` finding of each comment in the change that would silence the
/// reader.
#[must_use]
pub fn judge(
    context: &Context,
    system: &dyn System,
    from: Option<&str>,
    changed: &[&Changed],
    trailers: &[Trailer],
) -> Outcome {
    let Some(from) = from else {
        return Outcome::default();
    };
    let mut reader = Reader::new(context, system, from);
    let mut outcome = match weakenings(&mut reader, &Roots::new(context), changed) {
        Ok(found) => Outcome::found(
            found
                .iter()
                .flat_map(|(path, weakened)| findings(path, weakened, trailers))
                .collect(),
        ),
        Err(failed) => failed,
    };
    outcome.findings.extend(silencing(&reader, context));
    // A file that could not be read is a failure beside what the rest gave.
    outcome.failures.extend(reader.failures);
    outcome
}

/// Every test that promises less, by its file: those of the changed files,
/// then those of the files that the change leaves with no `mod` line.
fn weakenings(
    reader: &mut Reader<'_>,
    roots: &Roots,
    changed: &[&Changed],
) -> Result<BTreeMap<String, Vec<Weakened>>, Outcome> {
    let paths: Vec<&str> = changed.iter().map(|file| file.path.as_str()).collect();
    let deleted: Vec<&str> = changed
        .iter()
        .filter(|file| file.deleted)
        .map(|file| file.path.as_str())
        .collect();
    let read = reader.read(&paths, &deleted)?;
    let added: Vec<String> = paths
        .iter()
        .filter(|path| !read.iter().any(|held| held == *path) && !deleted.contains(path))
        .map(|path| (*path).to_owned())
        .collect();
    let mut found: BTreeMap<String, Vec<Weakened>> = BTreeMap::new();
    for path in &read {
        let was = reader.base.get(path).map_or(&[][..], |facts| &facts.tests);
        let now = reader.head.get(path).map_or(&[][..], |facts| &facts.tests);
        found.insert(path.clone(), compare(was, now));
    }
    for (file, line) in declared::orphaned(reader, roots, &deleted, &added)? {
        let tests = reader.base.get(&file).map_or(&[][..], |facts| &facts.tests);
        let known = found.entry(file).or_default();
        for test in tests {
            // A test that the change also removes is told once, as removed.
            if !known.iter().any(|weakened| weakened.test == test.name) {
                let how = Weakening::Unhooked(line.clone());
                known.push(weakened(test, test.line, how));
            }
        }
    }
    Ok(found)
}

/// The `LINTS-002` finding of each comment of a changed file, as the change
/// holds it, that tells ast-grep to disregard its matches: the stage
/// `ast-grep` gives the same one for a file of a crate it reads, so a run
/// prints it once.
fn silencing(reader: &Reader<'_>, context: &Context) -> Vec<Finding> {
    let mut stream: Vec<String> = Vec::new();
    for (path, facts) in &reader.head {
        let Some(text) = reader.texts.get(path) else {
            continue;
        };
        for (line, start, end) in &facts.ignored {
            let at = |byte: &u64| usize::try_from(*byte).unwrap_or(usize::MAX);
            let comment = text.get(at(start)..at(end)).unwrap_or(DISREGARD);
            let found = json!({
                "text": comment,
                "range": { "start": { "line": line.saturating_sub(1) } },
                "file": path,
            });
            stream.push(found.to_string());
        }
    }
    structural::suppressions(&stream.join("\n"), &context.root)
}

#[cfg(test)]
mod tests {
    use super::{Weakened, Weakening, compare, findings, holds_tests};
    use crate::known::branch::Trailer;
    use crate::known::facts::Test;

    fn test(name: &str, line: u32, oracles: usize) -> Test {
        Test {
            name: name.to_owned(),
            line,
            oracles,
            skipped: false,
            said: None,
        }
    }

    fn skipped(name: &str, line: u32, oracles: usize) -> Test {
        Test {
            skipped: true,
            ..test(name, line, oracles)
        }
    }

    /// The files read for weakened tests are every Rust file and the Python
    /// files that pytest collects.
    ///
    /// Scenario: six paths: a Rust file of the tool; a model's test file named
    /// `test_*.py`, and one named `*_test.py`; a `conftest.py`; a file whose
    /// name only begins as a Python file; and a Python file in a folder whose
    /// name begins with `test_`.
    ///
    /// Expected behavior:
    /// - the Rust file and the two test files are read;
    /// - the `conftest.py`, the file whose name only begins as a Python file,
    ///   and the file in the folder named `test_` are not.
    #[test]
    fn the_files_read_are_every_rust_file_and_the_python_files_pytest_collects() {
        assert!(holds_tests("tools/xtask/src/finding.rs"));
        assert!(holds_tests("models/reference/tests/test_judged.py"));
        assert!(holds_tests("models/a/tests/judged_test.py"));
        assert!(!holds_tests("models/reference/tests/conftest.py"));
        assert!(!holds_tests("models/reference/kernel/test.py.txt"));
        assert!(!holds_tests("models/test_dir/kernel.py"));
    }

    /// A TypeScript file is read when its name ends in `.test.ts`, as a
    /// member's suite names its files.
    ///
    /// Scenario: three paths of the member `sdk/typescript`: a test file, a file
    /// of its source, and a file of its tests named as Python names one.
    ///
    /// Expected behavior:
    /// - the test file is read; the other two are not.
    #[test]
    fn a_typescript_file_is_read_when_its_name_ends_in_test_ts() {
        assert!(holds_tests("sdk/typescript/tests/digest.test.ts"));
        assert!(!holds_tests("sdk/typescript/src/digest.ts"));
        assert!(!holds_tests("sdk/typescript/tests/test_digest.ts"));
    }

    /// A TypeScript test is named in a trailer by its file and its name as the
    /// facts read it, each space as `_`.
    ///
    /// Scenario: the change removes the test `a digest is stable` at line 5 of
    /// `sdk/typescript/tests/digest.test.ts`; a commit of the branch carries a
    /// `Test-Change` trailer that names another file's test of that name, or
    /// one that names it.
    ///
    /// Expected behavior:
    /// - with the trailer of another file, the finding is the whole removal at
    ///   line 5, whose fix names the trailer
    ///   `Test-Change: sdk/typescript/tests/digest.test.ts::a_digest_is_stable
    ///   <reason>`;
    /// - with the trailer that names it, there is none.
    #[test]
    fn a_typescript_test_is_named_by_its_file_and_its_name_with_each_space_as_an_underscore() {
        let weakened = [Weakened {
            test: "a_digest_is_stable".to_owned(),
            line: 5,
            how: Weakening::Removed,
        }];
        let named = |value: &str| {
            let trailers = [Trailer {
                key: "Test-Change".to_owned(),
                value: value.to_owned(),
            }];
            findings("sdk/typescript/tests/digest.test.ts", &weakened, &trailers)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<String>>()
        };

        assert_eq!(
            named("sdk/typescript/tests/other.test.ts::a_digest_is_stable moved there"),
            [
                "[TEST-016] sdk/typescript/tests/digest.test.ts:5: The change removes the test `a_digest_is_stable`, which the base holds, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep the test and change the code, or add the trailer `Test-Change: sdk/typescript/tests/digest.test.ts::a_digest_is_stable <reason>` to a commit of the branch."
            ]
        );
        assert_eq!(
            named(
                "sdk/typescript/tests/digest.test.ts::a_digest_is_stable moved to the wire's tests"
            ),
            Vec::<String>::new()
        );
    }

    /// A test that the change removes, skips or makes assert less is found, and
    /// one it keeps is not.
    ///
    /// Scenario: the tests of a file at the base and in the change: `kept`,
    /// unchanged; `gone`, removed; `ignored`, skipped in the change, at line 8;
    /// `looser`, down from three assertions to one, at line 14; `was_skipped`,
    /// skipped at both and down from one assertion to none, at line 22; and
    /// `added`, skipped and new in the change.
    ///
    /// Expected behavior:
    /// - the weakened tests are, in order: `gone`, removed, at line 1;
    ///   `ignored`, skipped, at line 8; `looser`, loosened from 3 to 1, at line
    ///   14; and `was_skipped`, loosened from 1 to 0, at line 22;
    /// - `kept` and `added` are not found.
    #[test]
    fn a_test_removed_skipped_or_asserting_less_is_found_and_one_kept_is_not() {
        let base = [
            test("tests::kept", 3, 2),
            test("tests::gone", 9, 1),
            test("tests::ignored", 12, 1),
            test("tests::looser", 20, 3),
            skipped("tests::was_skipped", 30, 1),
        ];
        let head = [
            test("tests::kept", 3, 2),
            skipped("tests::ignored", 8, 1),
            test("tests::looser", 14, 1),
            skipped("tests::was_skipped", 22, 0),
            skipped("tests::added", 40, 0),
        ];

        assert_eq!(
            compare(&base, &head),
            [
                Weakened {
                    test: "tests::gone".to_owned(),
                    line: 1,
                    how: Weakening::Removed
                },
                Weakened {
                    test: "tests::ignored".to_owned(),
                    line: 8,
                    how: Weakening::Skipped
                },
                Weakened {
                    test: "tests::looser".to_owned(),
                    line: 14,
                    how: Weakening::Loosened {
                        before: 3,
                        after: 1
                    }
                },
                Weakened {
                    test: "tests::was_skipped".to_owned(),
                    line: 22,
                    how: Weakening::Loosened {
                        before: 1,
                        after: 0
                    }
                },
            ]
        );
    }

    /// Two tests of one name are matched in their order, and the one that is
    /// gone is found.
    ///
    /// Scenario: a file whose base holds two tests named `works`, at lines 3
    /// and 9, and whose change holds one, at line 3.
    ///
    /// Expected behavior:
    /// - one test is found;
    /// - it is found as removed.
    #[test]
    fn two_tests_of_one_name_are_matched_in_order_and_the_second_gone_is_found() {
        let base = [test("works", 3, 1), test("works", 9, 1)];
        let head = [test("works", 3, 1)];

        let found = compare(&base, &head);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found.first().map(|found| &found.how),
            Some(&Weakening::Removed)
        );
    }

    /// Two tests of one name are each held against the one at its place in the file's order.
    ///
    /// Scenario: a file whose base and change each hold two tests named
    /// `works`: the first at line 3 with two oracles, the second at line 9
    /// with one, in both.
    ///
    /// Expected behavior:
    /// - nothing is found.
    #[test]
    fn two_tests_of_one_name_are_each_held_against_the_one_at_its_place() {
        let both = [test("works", 3, 2), test("works", 9, 1)];

        assert_eq!(compare(&both, &both), []);
    }

    /// A `Test-Change` trailer names one test by its first word, and admits
    /// that test alone.
    ///
    /// Scenario: two tests of `a.rs` removed, `tests::gone` and
    /// `tests::gone_too`, whose id begins with the other's; once with a trailer
    /// that names `a.rs::tests::gone` and gives a reason, and once with one
    /// that names `a.rs::tests::gone_too`.
    ///
    /// Expected behavior:
    /// - with the trailer of `gone`, the one finding is the whole
    ///   ``[TEST-016] a.rs:1: The change removes the test `tests::gone_too`, which the base holds, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep the test and change the code, or add the trailer `Test-Change: a.rs::tests::gone_too <reason>` to a commit of the branch.``;
    /// - with the trailer of `gone_too`, the one finding names `tests::gone`.
    #[test]
    fn a_trailer_names_one_test_by_its_first_word_and_admits_it_alone() {
        let weakened = [
            Weakened {
                test: "tests::gone".to_owned(),
                line: 1,
                how: Weakening::Removed,
            },
            Weakened {
                test: "tests::gone_too".to_owned(),
                line: 1,
                how: Weakening::Removed,
            },
        ];
        let named = |value: &str| {
            let trailers = [Trailer {
                key: "Test-Change".to_owned(),
                value: value.to_owned(),
            }];
            findings("a.rs", &weakened, &trailers)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<String>>()
        };

        assert_eq!(
            named("a.rs::tests::gone folded into `tests::kept`"),
            [
                "[TEST-016] a.rs:1: The change removes the test `tests::gone_too`, which the base holds, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep the test and change the code, or add the trailer `Test-Change: a.rs::tests::gone_too <reason>` to a commit of the branch."
            ]
        );
        // A trailer that names `gone_too` does not name `gone`, whose id is a
        // prefix of it.
        assert_eq!(
            named("a.rs::tests::gone_too folded into `tests::kept`")
                .iter()
                .map(|line| line.contains("`tests::gone`"))
                .collect::<Vec<bool>>(),
            [true]
        );
    }
}
