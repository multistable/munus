// SPDX-License-Identifier: Apache-2.0
//! The lines of §6.7 a server's settings set, `charter.limits`, through `serve` and `config check`
//! alike: a table of lines an owner sets, each in its form, passes; a name that is no such line,
//! with the nearest names, a line nothing enforces yet and a value in another form are refused,
//! naming the setting and where its value came from; a charter of roles alone keeps its digest,
//! whether it names no limit or an empty table of them; and the chart's schema names the wire's
//! one list of the lines an owner sets.

use munus_cli::serve::settings::Charter;
use serde_json::{Value, json};

use crate::config::{answered, fresh, tree};
use crate::planted::Failed;

/// A case: its name, its settings file, and its variables.
type Case = (
    &'static str,
    &'static str,
    Vec<(&'static str, &'static str)>,
);

/// Returns the verdicts of `serve` and `config check` on the settings file `text` and the
/// variables `variables`, in a folder of its own named for `name`: `passed`, or the refused
/// reason, its setting, its source and its change.
fn verdicts(
    name: &str,
    text: &str,
    variables: &[(&str, &str)],
) -> Result<(String, String), Failed> {
    let folder = fresh(&format!("limits-{name}"))?;
    std::fs::write(folder.join("munus.toml"), text)?;
    let tree = tree(&folder, variables)?;
    let verdict = |answer: &Value| {
        if answer.get("ok") == Some(&Value::Bool(true)) {
            return "passed".to_owned();
        }
        let at = |pointer: &str| {
            (answer.pointer(pointer).and_then(Value::as_str))
                .unwrap_or_default()
                .to_owned()
        };
        format!(
            "{} {} from {}: {}",
            at("/error/reason"),
            at("/error/details/setting"),
            at("/error/details/source"),
            at("/error/details/change")
        )
    };
    let served = answered(&tree, &["serve", "--config", "munus.toml"])?;
    let checked = answered(&tree, &["config", "check", "--config", "munus.toml"])?;
    Ok((verdict(&served), verdict(&checked)))
}

/// Each rule of `charter.limits` refuses its case, through `serve` and `config check` alike, in
/// words that say what to change.
///
/// Scenario: in a folder of its own, each case's file and variables, then `munus serve --config
/// munus.toml` and `munus config check --config munus.toml`. The cases: a table of a count in a
/// window, a count as an integer, a length and a share; the same lines in
/// `MUNUS_CHARTER_LIMITS`; then `limit per pair`, misspelt; `turns`, which nothing enforces yet;
/// `limit for a pair` at a count; `open tasks`, which is no line an owner sets and near none; and,
/// in the variable, `rate` at `120 an hour`.
///
/// Expected behavior:
/// - the two verdicts of each case are the same;
/// - the first two pass;
/// - the misspelt name is refused naming the nearest, `limit for a pair`;
/// - `turns` is refused as a line nothing enforces yet;
/// - the count is refused with its line's form, a count in a window;
/// - `open tasks` is refused listing the lines an owner sets;
/// - the variable's value is refused from `environment`, with its line's form.
#[test]
fn each_rule_of_the_limits_refuses_its_case_through_serve_and_config_check() -> Result<(), Failed> {
    let table = "[charter.limits]\n\"limit for a pair\" = \"200/24h\"\nhops = 6\nfold = \"5m\"\nshare = \"1/3\"\n";
    let cases: [Case; 7] = [
        ("table", table, vec![]),
        (
            "variable",
            "",
            vec![(
                "MUNUS_CHARTER_LIMITS",
                r#"{"limit for a pair":"200/24h","hops":6,"fold":"5m","share":"1/3"}"#,
            )],
        ),
        (
            "misspelt",
            "[charter.limits]\n\"limit per pair\" = \"200/24h\"\n",
            vec![],
        ),
        ("unenforced", "[charter.limits]\nturns = \"2h\"\n", vec![]),
        (
            "form",
            "[charter.limits]\n\"limit for a pair\" = \"200\"\n",
            vec![],
        ),
        (
            "unnamed",
            "[charter.limits]\n\"open tasks\" = \"40\"\n",
            vec![],
        ),
        (
            "worded",
            "",
            vec![("MUNUS_CHARTER_LIMITS", r#"{"rate":"120 an hour"}"#)],
        ),
    ];
    let mut said = Vec::new();
    for (name, text, variables) in &cases {
        let (served, checked) = verdicts(name, text, variables)?;
        assert_eq!(served, checked, "{name}");
        said.push(served);
    }

    let file = "settings_refused charter.limits from file: ";
    assert_eq!(said[..2], ["passed", "passed"]);
    assert_eq!(
        said[2],
        format!(
            "{file}Name a line of §6.7 in place of `limit per pair` in `charter.limits`; the nearest are `limit for a pair`."
        )
    );
    assert_eq!(
        said[3],
        format!(
            "{file}Remove `turns` from `charter.limits`: it is a line that nothing enforces yet: one by the clock, or the spend on wakes."
        )
    );
    assert_eq!(
        said[4],
        format!(
            "{file}Give `limit for a pair` of `charter.limits` a count in a window, as `20/24h`."
        )
    );
    assert!(
        said[5].starts_with(&format!("{file}Remove `open tasks` from `charter.limits`: it is no line of §6.7 that an owner sets, which are `hops`, `repeats`, `rate`")),
        "{}",
        said[5]
    );
    assert_eq!(
        said[6],
        "settings_refused charter.limits from environment: Give `rate` of `charter.limits` a count in a window, as `20/24h`."
    );
    Ok(())
}

/// The roles of the two deployments' charters, each with one principal: a role whose seats are
/// keys under a prefix, and a person's own seat.
fn roles(desk: &str, operator: &str) -> Value {
    json!([
        { "name": "desk", "match": "prefix", "lease": "none", "scope": "key", "eligible": [desk] },
        { "name": "agent", "match": "exact", "lease": "none", "scope": "key", "eligible": [operator] },
    ])
}

/// A charter of roles alone keeps the digest it had before the settings set lines, whether its
/// settings name no limit or an empty table of them, so that a deployment that sets none makes
/// no new `rule` at its next start; a charter that sets a line has another digest.
///
/// Scenario: the two charters' shapes, each a role matched by prefix and a person's own seat,
/// with one principal each; each read with no `charter.limits`, and with an empty table; then
/// the first with `rate` at `120/1h`.
///
/// Expected behavior:
/// - each digest is the one the version before this setting gave the same roles, as its
///   `server.ready` said it: pinned whole;
/// - the empty table gives the same digest;
/// - a charter that sets a line has another.
#[test]
fn a_charter_of_roles_alone_keeps_its_digest() {
    let pinned = [
        (
            roles("app:agent:desk", "app:operator:1"),
            "sha256:ac5750848b88860ea9e61c4e0225872ad25c3f0e147d551ac5757c6415455f87",
        ),
        (
            roles("app:agent:desk-prod", "app:operator:2"),
            "sha256:cf107f59e235de26f0ff5a0323babd3888fed001d34db7f8ec7bea25623cd31f",
        ),
    ];

    for (roles, digest) in &pinned {
        let alone = Charter::read(Some(roles));
        let empty = Charter::read(Some(roles)).limiting(Some(&json!({})));
        assert_eq!(alone.digest(), *digest);
        assert_eq!(empty.digest(), *digest);
    }
    let limited = Charter::read(Some(&pinned[0].0)).limiting(Some(&json!({ "rate": "120/1h" })));
    assert_ne!(limited.digest(), pinned[0].1);
}

/// The chart's schema names the lines an owner sets, the wire's one list, each once, and the
/// pattern of their values, as the settings' own schema does.
///
/// Scenario: `charts/munus/values.schema.json`'s `charter.limits` and the settings' schema's.
///
/// Expected behavior:
/// - the chart's properties are the names of `LINES`, in its order, and it takes no other;
/// - the settings' properties are the same names;
/// - each value's pattern in the chart is the wire's.
#[test]
fn the_chart_s_schema_names_the_lines_an_owner_sets() {
    let read = |path: std::path::PathBuf| -> Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    };
    let chart = read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../charts/munus/values.schema.json"),
    );
    let settings =
        read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/settings.v1.json"));
    let lines: Vec<&str> = wire::LINES.iter().map(|(line, _)| *line).collect();
    let names = |limits: &Value| -> Vec<String> {
        limits["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect()
    };

    let charted = &chart["properties"]["charter"]["properties"]["limits"];
    let set = &settings["properties"]["charter"]["properties"]["limits"];
    assert_eq!(names(charted), lines);
    assert_eq!(charted["additionalProperties"], false);
    assert_eq!(names(set), lines);
    for line in &lines {
        let value = &charted["properties"][line];
        let pattern = value["pattern"]
            .as_str()
            .or_else(|| value["anyOf"][0]["pattern"].as_str());
        assert_eq!(pattern, Some(wire::LINE_VALUE_PATTERN), "{line}");
    }
}
