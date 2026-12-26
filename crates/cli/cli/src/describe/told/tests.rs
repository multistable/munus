// SPDX-License-Identifier: Apache-2.0
//! What the tests of the results that `told` writes read of a leaf's declared result: the result
//! itself, and the constants of a closed list in it, each with its text. A module of tests' own,
//! so that `describe` reaches no leaf through the tree outside a test.

use serde_json::Value;

/// Returns the declared result of the leaf at `path` of the program's tree, for a test that reads
/// what it says.
pub(crate) fn result(path: &str) -> Value {
    let tree = crate::tree().unwrap();
    let declared = tree.command(path).unwrap().leaf().result.clone();
    Value::Object(declared.unwrap())
}

/// Returns the constants of the closed list at `at` in the declared result of the leaf `leaf`, in
/// order, for a test that holds its values; it panics where `at` holds no choice, or where a
/// constant has no text.
pub(crate) fn constants(leaf: &str, at: &str) -> Vec<String> {
    let result = result(leaf);
    let list = result
        .pointer(&format!("{at}/oneOf"))
        .and_then(Value::as_array);
    let list = list.unwrap_or_else(|| panic!("{leaf} at `{at}` is no choice"));
    for member in list.iter().filter(|member| member.get("const").is_some()) {
        assert!(
            member.get("description").and_then(Value::as_str).is_some(),
            "{leaf} at `{at}`: {member}"
        );
    }
    (list.iter())
        .filter_map(|member| member.get("const").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}
