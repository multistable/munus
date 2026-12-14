// SPDX-License-Identifier: Apache-2.0
//! The runners' own lists, as the job `kept` writes them into a side's
//! folder, read into the tests each runner holds and how it holds them.
//!
//! - **nextest's list** (`nextest.json`, `cargo nextest list
//!   --message-format json`): each test is its suite's `binary-id` and its
//!   full name. It runs when its `filter-match` is `matches`; a test
//!   `mismatch`ed is listed and left out, as `ignored` or by the reason
//!   nextest gives (`default-filter`, …). A suite whose `status` is not
//!   `listed` holds no test that runs.
//! - **pytest's collection** (`models/<model>.txt`, and `sdk/<client>.txt`
//!   for a client, `pytest --collect-only -q`): each line before the first
//!   empty one that holds `::` is a node id, which runs.
//!
//! A list that cannot be read, or that holds no test, is no list: the job
//! fails rather than judge against it.

use std::collections::BTreeMap;

use serde_json::Value;

/// One test as its runner names it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Test {
    /// A Rust test: its binary's id and its full name in that binary.
    Rust {
        /// The suite's `binary-id`, such as `xtask::verify`.
        binary: String,
        /// The test's full name, its modules and its own name.
        name: String,
    },
    /// A model's test: the model's folder and the test's node id.
    Python {
        /// The model's folder, from the root, such as `models/reference`.
        model: String,
        /// The node id, from the model's folder, with its parameters.
        node: String,
    },
}

/// Names how a runner holds a test that it lists.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Held {
    /// The runner runs it.
    Runs,
    /// The runner lists it as ignored.
    Ignored,
    /// The runner leaves it out, for the reason it gives.
    Filtered(String),
}

/// Holds what a Rust binary is: the folder of its crate, from the root, its
/// kind and its name, as nextest lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Target {
    /// Its crate's folder, from the root.
    pub folder: String,
    /// `lib`, `bin`, `test`, `proc-macro` and the rest.
    pub kind: String,
    /// The binary's name.
    pub name: String,
}

/// Holds what one side's runners list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed {
    /// Every test listed, and how its runner holds it.
    pub tests: BTreeMap<Test, Held>,
    /// Each Rust binary, by its id.
    pub targets: BTreeMap<String, Target>,
}

/// Reads nextest's list, its paths taken from `root`, into `listed`.
///
/// # Errors
///
/// Returns why, as a sentence, when the text is not nextest's list, a
/// suite's folder is outside `root`, or it lists no test.
pub fn nextest(text: &str, root: &str, listed: &mut Listed) -> Result<(), String> {
    let value: Value =
        serde_json::from_str(text).map_err(|error| format!("It is not JSON: {error}"))?;
    let suites = value
        .get("rust-suites")
        .and_then(Value::as_object)
        .ok_or("It holds no object `rust-suites`.")?;
    let mut count = 0;
    for (binary, suite) in suites {
        let text = |key: &str| suite.get(key).and_then(Value::as_str).unwrap_or_default();
        let folder = text("cwd")
            .strip_prefix(root)
            .and_then(|inner| inner.strip_prefix('/').or(inner.is_empty().then_some("")))
            .map(str::to_owned)
            .ok_or_else(|| {
                format!(
                    "The suite `{binary}` runs in `{}`, outside the root `{root}`.",
                    text("cwd")
                )
            })?;
        listed.targets.insert(
            binary.clone(),
            Target {
                folder,
                kind: text("kind").to_owned(),
                name: text("binary-name").to_owned(),
            },
        );
        if text("status") != "listed" {
            continue;
        }
        let cases = suite
            .get("testcases")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("The suite `{binary}` holds no object `testcases`."))?;
        for (name, case) in cases {
            count += 1;
            listed.tests.insert(
                Test::Rust {
                    binary: binary.clone(),
                    name: name.clone(),
                },
                held(case),
            );
        }
    }
    if count == 0 {
        return Err("It lists no test.".to_owned());
    }
    Ok(())
}

/// How nextest holds one listed test.
fn held(case: &Value) -> Held {
    let matched = case.pointer("/filter-match/status").and_then(Value::as_str);
    let reason = case
        .pointer("/filter-match/reason")
        .and_then(Value::as_str)
        .unwrap_or("its filter");
    match (matched, reason) {
        (Some("matches"), _) => Held::Runs,
        (_, "ignored") => Held::Ignored,
        (_, reason) => Held::Filtered(reason.to_owned()),
    }
}

/// Reads pytest's collection of the model at `model` into `listed`.
///
/// # Errors
///
/// Returns why, as a sentence, when it names no test.
pub fn pytest(text: &str, model: &str, listed: &mut Listed) -> Result<(), String> {
    let mut count = 0;
    for node in text
        .lines()
        .take_while(|line| !line.trim().is_empty())
        .filter(|line| line.contains("::") && !line.starts_with(char::is_whitespace))
    {
        count += 1;
        listed.tests.insert(
            Test::Python {
                model: model.to_owned(),
                node: node.trim_end().to_owned(),
            },
            Held::Runs,
        );
    }
    if count == 0 {
        return Err("It names no test.".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{Held, Listed, Test, nextest, pytest};

    /// What nextest 0.9.152 lists for a suite of three tests: one that runs,
    /// one ignored, one left out by the profile's default filter; and a
    /// binary with no test.
    const LIST: &str = r#"{"rust-build-meta":{},"test-count":3,"rust-suites":{"a::t":{"package-name":"a","binary-id":"a::t","binary-name":"t","kind":"test","cwd":"/r/crates/a","status":"listed","testcases":{"m::runs":{"kind":"test","ignored":false,"filter-match":{"status":"matches"}},"m::ignored":{"kind":"test","ignored":true,"filter-match":{"status":"mismatch","reason":"ignored"}},"m::filtered":{"kind":"test","ignored":false,"filter-match":{"status":"mismatch","reason":"default-filter"}}}},"a::bin/a":{"binary-id":"a::bin/a","binary-name":"a","kind":"bin","cwd":"/r/crates/a","status":"listed","testcases":{}}}}"#;

    /// nextest's list gives each test, by its binary and name, with how the
    /// runner holds it, and each binary's crate folder.
    ///
    /// Scenario: nextest's list of a crate at `crates/a` under the root `/r`,
    /// whose test binary `t` holds a test that runs, one ignored and one
    /// left out by the default filter, beside a binary with no test.
    ///
    /// Expected behavior:
    /// - the three tests are read, as runs, ignored, and filtered by
    ///   `default-filter`;
    /// - the binary `a::t` is a `test` named `t` in `crates/a`.
    #[test]
    fn nextest_s_list_gives_each_test_with_how_it_is_held_and_each_binary_s_folder() {
        let mut listed = Listed::default();

        assert_eq!(nextest(LIST, "/r", &mut listed), Ok(()));

        let rust = |name: &str| Test::Rust {
            binary: "a::t".to_owned(),
            name: name.to_owned(),
        };
        assert_eq!(
            listed.tests.into_iter().collect::<Vec<_>>(),
            [
                (
                    rust("m::filtered"),
                    Held::Filtered("default-filter".to_owned())
                ),
                (rust("m::ignored"), Held::Ignored),
                (rust("m::runs"), Held::Runs),
            ]
        );
        assert_eq!(
            listed.targets.get("a::t").map(|target| (
                target.folder.as_str(),
                target.kind.as_str(),
                target.name.as_str()
            )),
            Some(("crates/a", "test", "t"))
        );
    }

    /// A list that is not nextest's, lists no test, or runs outside the root
    /// is no list.
    ///
    /// Scenario: four texts read as nextest's list under the root `/r`: a
    /// list cut in its middle; JSON with no `rust-suites`; a list whose one
    /// binary holds no test; and the list of three tests read under the
    /// root `/elsewhere`, and under `/r/cr`, which only begins its folder.
    ///
    /// Expected behavior:
    /// - the cut list is refused as not JSON;
    /// - the JSON with no suites is refused for that;
    /// - the empty list is refused as listing no test;
    /// - the list under each other root is refused, naming the suite's
    ///   folder.
    #[test]
    fn a_list_that_is_cut_empty_or_elsewhere_is_no_list() {
        let read = |text: &str, root: &str| nextest(text, root, &mut Listed::default());

        assert!(
            read(LIST.get(..LIST.len() / 2).unwrap_or_default(), "/r")
                .is_err_and(|why| why.starts_with("It is not JSON"))
        );
        assert_eq!(
            read("{}", "/r"),
            Err("It holds no object `rust-suites`.".to_owned())
        );
        assert_eq!(
            read(
                r#"{"rust-suites":{"a":{"cwd":"/r/a","status":"listed","testcases":{}}}}"#,
                "/r"
            ),
            Err("It lists no test.".to_owned())
        );
        for root in ["/elsewhere", "/r/cr"] {
            assert!(
                read(LIST, root).is_err_and(|why| why.contains("`/r/crates/a`")),
                "{root}"
            );
        }
    }

    /// pytest's collection gives each node id before its summary, and one
    /// with none is no list.
    ///
    /// Scenario: what `pytest --collect-only -q` printed for a model of two
    /// tests, one parametrised, then its summary; and what it prints when
    /// it collects nothing.
    ///
    /// Expected behavior:
    /// - the two node ids are read, each as running, with its parameters;
    /// - the summary is no test;
    /// - the empty collection is refused as naming no test.
    #[test]
    fn pytest_s_collection_gives_each_node_id_and_an_empty_one_is_no_list() {
        let mut listed = Listed::default();
        let collected =
            "tests/test_a.py::test_x\ntests/test_a.py::test_y[one]\n\n2 tests collected in 0.01s\n";

        assert_eq!(pytest(collected, "models/m", &mut listed), Ok(()));
        assert_eq!(
            listed.tests.keys().cloned().collect::<Vec<_>>(),
            [
                Test::Python {
                    model: "models/m".to_owned(),
                    node: "tests/test_a.py::test_x".to_owned()
                },
                Test::Python {
                    model: "models/m".to_owned(),
                    node: "tests/test_a.py::test_y[one]".to_owned()
                },
            ]
        );
        assert_eq!(
            pytest(
                "\nno tests collected in 0.01s\n",
                "models/m",
                &mut Listed::default()
            ),
            Err("It names no test.".to_owned())
        );
    }
}
