// SPDX-License-Identifier: Apache-2.0
//! What `backup` and `restore` say of a copy: each closed list takes the values it took before,
//! and each place the two share says one sentence.

use serde_json::Value;

/// Returns the declared result of the leaf at `path` of the program's tree.
fn result(path: &str) -> Value {
    let tree = crate::tree().unwrap();
    Value::Object(tree.command(path).unwrap().leaf().result.clone())
}

/// Where `backup`'s result keeps its keys.
const BACKUP: &str = "/properties/backup/properties";

/// Where `restore`'s result keeps its keys.
const RESTORE: &str = "/properties/restore/properties";

/// Each closed list the results of `backup` and `restore` hold, each member with its text, takes
/// the same values it took when it was written as an `enum`.
///
/// Scenario: `backup`'s `storage`, `restore`'s `storage`, and the `value` of each value of the
/// anchor `restore` raises, in `raises` and in `raised`, by their pointers, with the values each
/// took before.
///
/// Expected behavior:
/// - each list's constants are those values, in that order, each with a text.
#[test]
fn each_list_of_a_copy_takes_the_values_it_took() {
    let raise = "items/properties/value";
    let lists: [(&str, String, &[&str]); 4] = [
        (
            "backup",
            format!("{BACKUP}/storage"),
            &["directory", "postgres"],
        ),
        (
            "restore",
            format!("{RESTORE}/storage"),
            &["directory", "postgres"],
        ),
        (
            "restore",
            format!("{RESTORE}/anchor/properties/raises/{raise}"),
            &["generation", "issued", "count"],
        ),
        (
            "restore",
            format!("{RESTORE}/anchor/properties/raised/{raise}"),
            &["generation", "issued", "count"],
        ),
    ];

    for (leaf, at, values) in lists {
        let result = result(leaf);
        let list = result
            .pointer(&format!("{at}/oneOf"))
            .and_then(Value::as_array);
        let list = list.unwrap_or_else(|| panic!("{leaf} at `{at}` is no choice"));
        let constants: Vec<&str> = (list.iter())
            .filter_map(|member| member.get("const").and_then(Value::as_str))
            .collect();
        assert_eq!(constants, values, "{leaf} at `{at}`");
        for member in list {
            assert!(
                member.get("description").and_then(Value::as_str).is_some(),
                "{leaf} at `{at}`: {member}"
            );
        }
    }
}

/// Each place where `backup` and `restore` show one shape says one sentence in both: where the
/// store is kept, the copy's length, its digest, its heads, and each head's space, generation and
/// revision, which `restore`'s store, its losses and its raises share.
///
/// Scenario: each such place, by its pointer in `backup`'s result and in `restore`'s.
///
/// Expected behavior:
/// - each place has a text, and the places of one shape have the same text.
#[test]
fn backup_and_restore_say_each_place_of_a_copy_in_one_sentence() {
    let copy = format!("{RESTORE}/copy/properties");
    let head = "items/properties";
    let store_heads = format!("{RESTORE}/store/properties/heads/{head}");
    let lost = format!("{RESTORE}/lost/{head}");
    let anchor = "/anchor/properties";
    let planned = format!("{RESTORE}{anchor}/raises/{head}");
    let put_back = format!("{RESTORE}{anchor}/raised/{head}");
    let shapes: Vec<(&str, Vec<String>)> = vec![
        (
            "storage",
            vec![format!("{BACKUP}/storage"), format!("{RESTORE}/storage")],
        ),
        (
            "bytes",
            vec![format!("{BACKUP}/bytes"), format!("{copy}/bytes")],
        ),
        (
            "sha256",
            vec![format!("{BACKUP}/sha256"), format!("{copy}/sha256")],
        ),
        (
            "heads",
            vec![format!("{BACKUP}/heads"), format!("{copy}/heads")],
        ),
        (
            "space",
            vec![
                format!("{BACKUP}/heads/{head}/space"),
                format!("{copy}/heads/{head}/space"),
                format!("{store_heads}/space"),
                format!("{lost}/space"),
                format!("{planned}/space"),
                format!("{put_back}/space"),
            ],
        ),
        (
            "generation",
            vec![
                format!("{BACKUP}/heads/{head}/generation"),
                format!("{copy}/heads/{head}/generation"),
                format!("{store_heads}/generation"),
            ],
        ),
        (
            "revision",
            vec![
                format!("{BACKUP}/heads/{head}/revision"),
                format!("{copy}/heads/{head}/revision"),
                format!("{store_heads}/revision"),
            ],
        ),
    ];
    let (backup, restore) = (result("backup"), result("restore"));

    for (name, pointers) in shapes {
        let texts: Vec<&str> = (pointers.iter())
            .map(|at| {
                let result = if at.starts_with(BACKUP) {
                    &backup
                } else {
                    &restore
                };
                let text = result.pointer(&format!("{at}/description"));
                text.and_then(Value::as_str)
                    .unwrap_or_else(|| panic!("`{name}` at `{at}` has no text"))
            })
            .collect();
        let first = texts.first().copied();
        assert!(
            texts.iter().all(|text| Some(*text) == first),
            "`{name}` says {texts:?}"
        );
    }
}
