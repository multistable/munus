// SPDX-License-Identifier: Apache-2.0
//! Each test of ours a row names is one the tree holds, so a test renamed or removed fails here.

use super::OURS;

/// The files of `api-a2a`'s tests that rows name, each by its module's path, as compiled in.
const FILES: [(&str, &str); 9] = [
    (
        "bindings",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/bindings.rs"),
    ),
    (
        "callers",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/callers.rs"),
    ),
    (
        "cancels",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/cancels.rs"),
    ),
    (
        "conforms",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/conforms.rs"),
    ),
    (
        "hidden",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/hidden.rs"),
    ),
    (
        "sends",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/sends.rs"),
    ),
    (
        "streams",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/streams.rs"),
    ),
    (
        "tasks",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/tasks.rs"),
    ),
    (
        "types",
        include_str!("../../../../crates/contexts/plane/api/api-a2a/tests/api-a2a/types.rs"),
    ),
];

/// Each test of ours a row names is one the tree holds, as a `#[test]` that is not ignored.
///
/// Scenario: every name of the form `file::test` in [`OURS`], on each binding.
///
/// Expected behavior:
/// - each is a function of that name in `api-a2a`'s tests, at that file, marked `#[test]` and
///   not `#[ignore]`.
#[test]
fn named_tests_are_in_the_tree() {
    let names = OURS
        .iter()
        .flat_map(|(_, jsonrpc, http_json)| [*jsonrpc, *http_json])
        .filter(|reason| !reason.starts_with("doesn't apply"))
        .flat_map(|reason| reason.split([';', ' ']))
        .filter(|word| word.contains("::"));
    for name in names {
        let (path, function) = name.rsplit_once("::").unwrap_or_default();
        let file = FILES
            .iter()
            .find(|(module, _)| *module == path)
            .map_or("", |(_, text)| *text);
        // A `#[test]`, then attributes and documents alone, then the function itself.
        let marked = file.split("#[test]").skip(1).any(|after| {
            let (head, rest) = after.split_once("fn ").unwrap_or_default();
            rest.starts_with(&format!("{function}(")) && !head.contains("#[ignore")
        });
        assert!(marked, "`{name}` is no test of `api-a2a`'s tests that runs");
    }
}
