// SPDX-License-Identifier: Apache-2.0
//! What `doctor`'s result says of its checks: each closed list takes the values it took before.

use serde_json::Value;

/// Each closed list `doctor`'s result holds, each member with its text, takes the same values it
/// took when it was written as an `enum`.
///
/// Scenario: a check's `id`, its `state` and whose move mends it, `acts`, by their pointers in
/// `doctor`'s result, with the values each took before.
///
/// Expected behavior:
/// - each list's constants are those values, in that order, each with a text.
#[test]
fn each_list_of_the_checks_takes_the_values_it_took() {
    let tree = crate::tree().unwrap();
    let result = Value::Object(tree.command("doctor").unwrap().leaf().result.clone());
    let check = "/properties/doctor/properties/checks/items/properties";
    let lists: [(&str, &[&str]); 3] = [
        (
            "id",
            &[
                "profile",
                "server",
                "version",
                "credential",
                "store",
                "waiting",
                "doors",
                "courier",
                "set_aside",
                "log",
            ],
        ),
        ("state", &["ok", "failed", "unread"]),
        ("acts", &["operator", "registrant"]),
    ];

    for (key, values) in lists {
        let list = result
            .pointer(&format!("{check}/{key}/oneOf"))
            .and_then(Value::as_array);
        let list = list.unwrap_or_else(|| panic!("`{key}` is no choice"));
        let constants: Vec<&str> = (list.iter())
            .filter_map(|member| member.get("const").and_then(Value::as_str))
            .collect();
        assert_eq!(constants, values, "`{key}`");
        for member in list {
            assert!(
                member.get("description").and_then(Value::as_str).is_some(),
                "`{key}`: {member}"
            );
        }
    }
}
