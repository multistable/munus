// SPDX-License-Identifier: Apache-2.0
//! What the results of the leaves a setting backs say: each key that restates a setting says the
//! setting's own sentence, and each closed list they hold takes the values it took before.

use serde_json::Value;

use crate::serve::settings::SETTINGS;

/// Returns the declared result of the leaf at `path` of the program's tree.
fn result(path: &str) -> Value {
    let tree = crate::tree().unwrap();
    Value::Object(tree.command(path).unwrap().leaf().result.clone())
}

/// Returns the sentence the settings' table gives the setting at `path`.
fn about(path: &str) -> &'static str {
    let setting = SETTINGS.iter().find(|setting| setting.path == path);
    setting
        .unwrap_or_else(|| panic!("no setting `{path}`"))
        .about
}

/// Each key of a result that restates a setting says that setting's sentence, as the settings'
/// table gives it, and no sentence of its own.
///
/// Scenario: the results of `config show`, `config check`, `serve` and `migrate`; and each key
/// of them that holds a setting's value, by its pointer, with the setting it restates: each of
/// `config show`'s 28, the mode `config check` runs in, `serve`'s mode, drain, space, owner,
/// storage, data, clock, issuers, doors, charter, A2A and store on Postgres, and `migrate`'s
/// storage and schema.
///
/// Expected behavior:
/// - the description at each pointer is the setting's sentence in the table, word for word.
#[test]
fn each_key_that_restates_a_setting_says_its_sentence() {
    let serve = "/properties/serve/properties";
    let mut restated: Vec<(&str, String, &str)> = (SETTINGS.iter())
        .map(|setting| {
            let at = format!("/properties/config/properties/{}", setting.path);
            ("config show", at, setting.path)
        })
        .collect();
    restated.push((
        "config check",
        "/properties/config/properties/mode".to_owned(),
        "mode",
    ));
    let served = [
        ("mode", "mode"),
        ("drain", "listen.drain"),
        ("space", "space"),
        ("owner", "owner"),
        ("storage", "store.kind"),
        ("data", "store.data"),
        ("clock", "clock"),
        ("issuers", "identity.issuers"),
        ("doors/properties/allow", "doors.allow"),
        ("doors/properties/token", "doors.token"),
        ("charter/properties/roles", "charter.roles"),
        ("charter/properties/limits", "charter.limits"),
        ("a2a/properties/port", "a2a.port"),
        ("a2a/properties/url", "a2a.public_url"),
        ("a2a/properties/callers", "a2a.callers"),
        ("a2a/properties/root", "a2a.root"),
        ("a2a/properties/public_cards", "a2a.public_cards"),
        ("postgres/properties/url", "store.url"),
        ("postgres/properties/migrate_url", "store.migrate_url"),
        ("postgres/properties/password", "store.password"),
        ("postgres/properties/password_file", "store.password_file"),
        ("postgres/properties/schema", "store.schema"),
        ("postgres/properties/pool", "store.pool"),
        ("postgres/properties/timeout", "store.timeout"),
    ];
    for (key, path) in served {
        restated.push(("serve", format!("{serve}/{key}"), path));
    }
    for (key, path) in [("storage", "store.kind"), ("schema", "store.schema")] {
        restated.push((
            "migrate",
            format!("/properties/migrate/properties/{key}"),
            path,
        ));
    }

    for (leaf, at, path) in restated {
        let said = result(leaf).pointer(&format!("{at}/description")).cloned();
        assert_eq!(said, Some(Value::from(about(path))), "{leaf} at `{at}`");
    }
}

/// A closed list of a result: the leaf, its pointer, and the values it took before.
type List = (&'static str, String, &'static [&'static str]);

/// Returns each closed list of the results of the leaves a setting backs, with the values it
/// took when it was written as an `enum`.
fn lists() -> Vec<List> {
    let config = "/properties/config/properties";
    let serve = "/properties/serve/properties";
    let role =
        "/properties/config/properties/charter.roles/properties/value/anyOf/0/items/properties";
    vec![
        (
            "config show",
            "/$defs/Source".to_owned(),
            &["default", "mode", "file", "environment", "flag"],
        ),
        (
            "config show",
            "/$defs/Origin".to_owned(),
            &["default", "file", "environment", "line"],
        ),
        (
            "config show",
            "/properties/profile/properties/output/properties/value".to_owned(),
            &["json", "human"],
        ),
        (
            "config show",
            format!("{config}/mode/properties/value/anyOf/0"),
            &["development", "production"],
        ),
        (
            "config show",
            format!("{config}/clock/properties/value/anyOf/0"),
            &["system", "held"],
        ),
        (
            "config show",
            format!("{config}/store.kind/properties/value/anyOf/0"),
            &["memory", "directory", "postgres"],
        ),
        (
            "config show",
            format!("{config}/identity.kind/properties/value/anyOf/0"),
            &["development", "oidc"],
        ),
        ("config show", format!("{role}/match"), &["exact", "prefix"]),
        ("config show", format!("{role}/lease"), &["none"]),
        ("config show", format!("{role}/scope"), &["key", "none"]),
        ("config show", format!("{role}/eligible"), &["any"]),
        (
            "config check",
            format!("{config}/mode"),
            &["development", "production"],
        ),
        (
            "serve",
            format!("{serve}/mode"),
            &["development", "production"],
        ),
        (
            "serve",
            format!("{serve}/storage"),
            &["memory", "directory", "postgres"],
        ),
        ("serve", format!("{serve}/clock"), &["system", "held"]),
        (
            "migrate",
            "/properties/migrate/properties/storage".to_owned(),
            &["memory", "directory", "postgres"],
        ),
        (
            "migrate",
            "/properties/migrate/properties/moved".to_owned(),
            &["made", "forward", "current"],
        ),
    ]
}

/// Each closed list the results of the leaves a setting backs hold, each member with its text,
/// takes the same values it took when it was written as an `enum`.
///
/// Scenario: each list of `config show`, `config check`, `serve` and `migrate`, by its pointer,
/// with the values it took before.
///
/// Expected behavior:
/// - the list's constants are those values, in that order, each with a text.
#[test]
fn each_closed_list_takes_the_values_it_took() {
    for (leaf, at, values) in lists() {
        let result = result(leaf);
        let list = result
            .pointer(&format!("{at}/oneOf"))
            .and_then(Value::as_array);
        let list = list.unwrap_or_else(|| panic!("{leaf} at `{at}` is no choice"));
        let constants: Vec<&str> = (list.iter())
            .filter_map(|member| member.get("const").and_then(Value::as_str))
            .collect();
        assert_eq!(constants, values, "{leaf} at `{at}`");
        for member in list.iter().filter(|member| member.get("const").is_some()) {
            assert!(
                member.get("description").is_some(),
                "{leaf} at `{at}`: {member}"
            );
        }
    }
}
