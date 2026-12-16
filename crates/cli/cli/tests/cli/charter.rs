// SPDX-License-Identifier: Apache-2.0
//! The roles a server's settings declare, `charter.roles`, through `serve` and `config check`
//! alike: each table read strictly, each rule refusing its case naming the setting and where its
//! value came from; and a start's result naming its charter by a digest that its roles alone make.

mod limits;

use serde_json::{Value, json};

use crate::config::{answered, fresh, tree};
use crate::planted::Failed;

/// The role `agent`, as a file names it: matched exactly, no lease, its seats its keys, any
/// principal eligible.
const AGENT: &str = "[[charter.roles]]\nname = \"agent\"\nmatch = \"exact\"\nlease = \"none\"\nscope = \"key\"\neligible = \"any\"\n";

/// The role `runner`, as a file names it: matched by prefix, no lease, no scope, two principals
/// eligible.
const RUNNER: &str = "[[charter.roles]]\nname = \"runner\"\nmatch = \"prefix\"\nlease = \"none\"\nscope = \"none\"\neligible = [\"app:runner:2\", \"app:runner:1\"]\n";

/// A case: its name, its settings file, and its variables.
type Case = (&'static str, String, Vec<(&'static str, &'static str)>);

/// Returns `AGENT` with `from` written as `to`.
fn agent(from: &str, to: &str) -> String {
    AGENT.replace(from, to)
}

/// Returns the verdict of an answer: `passed`, or the refused reason, its setting and its source.
fn verdict(answer: &Value) -> String {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        return "passed".to_owned();
    }
    let at = |pointer: &str| {
        (answer.pointer(pointer).and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned()
    };
    format!(
        "{} {} from {}",
        at("/error/reason"),
        at("/error/details/setting"),
        at("/error/details/source")
    )
}

/// Returns the verdicts of `serve` and `config check` on the settings file `text` and the
/// variables `variables`, in a folder of its own named for `name`.
fn verdicts(
    name: &str,
    text: &str,
    variables: &[(&str, &str)],
) -> Result<(String, String), Failed> {
    let folder = fresh(&format!("charter-{name}"))?;
    std::fs::write(folder.join("munus.toml"), text)?;
    let tree = tree(&folder, variables)?;
    let served = answered(&tree, &["serve", "--config", "munus.toml"])?;
    let checked = answered(&tree, &["config", "check", "--config", "munus.toml"])?;
    Ok((verdict(&served), verdict(&checked)))
}

/// Returns the start's result of `serve` on the settings file `text`, in a folder of its own named
/// for `name`.
fn started(name: &str, text: &str) -> Result<Value, Failed> {
    let folder = fresh(&format!("charter-{name}"))?;
    std::fs::write(folder.join("munus.toml"), text)?;
    let tree = tree(&folder, &[])?;
    let started = answered(&tree, &["serve", "--config", "munus.toml"])?;
    Ok(started
        .pointer("/result/serve")
        .cloned()
        .unwrap_or_default())
}

/// Each rule of `charter.roles` refuses its case, through `serve` and `config check` alike, naming
/// the setting and where its value came from; a charter of roles that keeps them passes.
///
/// Scenario: in a folder of its own, each case's file and variables, then `munus serve --config
/// munus.toml` and `munus config check --config munus.toml`. The cases: `agent` and `runner`; the
/// two in `MUNUS_CHARTER_ROLES`, as a JSON list; a role named with 32 characters; `agent` eligible
/// to a principal of 128 characters; then `agent` with no `eligible`; with `places` beside its
/// five keys; named `Agent`; named `owner`, the scope's built-in role; named with 33 characters;
/// named twice; with the lease `pt30s`; matched by `glob`; scoped to `seat`; eligible to no
/// principal; to `app:a` twice; to `declarer`; to an empty principal; to a principal of 129
/// characters; and, in the variable, a list whose role has no `scope`, and one whose role gives
/// `name` twice, `agent` then `runner`.
///
/// Expected behavior:
/// - the two verdicts of each case are the same;
/// - the first four pass;
/// - each of the next fourteen is `settings_refused` of `charter.roles` from `file`;
/// - the last two are `settings_refused` of `charter.roles` from `environment`.
#[test]
fn each_rule_of_the_charter_refuses_its_case_through_serve_and_config_check() -> Result<(), Failed>
{
    let both = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any"},{"name":"runner","match":"prefix","lease":"none","scope":"none","eligible":["app:runner:1"]}]"#;
    let scopeless = r#"[{"name":"agent","match":"exact","lease":"none","eligible":"any"}]"#;
    let renamed = r#"[{"name":"agent","match":"exact","lease":"none","scope":"key","eligible":"any","name":"runner"}]"#;
    let long = format!("a{}", "b".repeat(31));
    let longer = format!("a{}", "b".repeat(32));
    let widest = format!("[\"app:{}\"]", "w".repeat(124));
    let wider = format!("[\"app:{}\"]", "w".repeat(125));
    let cases: Vec<Case> = vec![
        ("both", format!("{AGENT}{RUNNER}"), vec![]),
        (
            "variable",
            String::new(),
            vec![("MUNUS_CHARTER_ROLES", both)],
        ),
        (
            "longest",
            agent("\"agent\"", &format!("\"{long}\"")),
            vec![],
        ),
        ("widest", agent("\"any\"", &widest), vec![]),
        ("unchosen", agent("eligible = \"any\"\n", ""), vec![]),
        ("places", format!("{AGENT}places = 2\n"), vec![]),
        ("capitals", agent("\"agent\"", "\"Agent\""), vec![]),
        ("owner", agent("\"agent\"", "\"owner\""), vec![]),
        (
            "longer",
            agent("\"agent\"", &format!("\"{longer}\"")),
            vec![],
        ),
        ("twice", format!("{AGENT}{AGENT}"), vec![]),
        ("leased", agent("\"none\"", "\"pt30s\""), vec![]),
        ("glob", agent("\"exact\"", "\"glob\""), vec![]),
        ("seat", agent("\"key\"", "\"seat\""), vec![]),
        ("nobody", agent("\"any\"", "[]"), vec![]),
        ("again", agent("\"any\"", "[\"app:a\", \"app:a\"]"), vec![]),
        ("declarer", agent("\"any\"", "\"declarer\""), vec![]),
        ("empty", agent("\"any\"", "[\"\"]"), vec![]),
        ("wider", agent("\"any\"", &wider), vec![]),
        (
            "scopeless",
            String::new(),
            vec![("MUNUS_CHARTER_ROLES", scopeless)],
        ),
        (
            "renamed",
            String::new(),
            vec![("MUNUS_CHARTER_ROLES", renamed)],
        ),
    ];
    let mut said = Vec::new();
    for (name, text, variables) in &cases {
        let (served, checked) = verdicts(name, text, variables)?;
        assert_eq!(served, checked, "{name}");
        said.push(served);
    }

    let file = "settings_refused charter.roles from file";
    let environment = "settings_refused charter.roles from environment";
    let mut expected = vec!["passed"; 4];
    expected.extend([file; 14]);
    expected.extend([environment; 2]);
    assert_eq!(said, expected);
    Ok(())
}

/// A start's result names its charter by its digest and its roles in the order of their names,
/// each list of principals in the order of theirs, so that the same roles in another order are the
/// same charter; a start whose settings declare no role names none.
///
/// Scenario: `munus serve --config munus.toml` on four files: `runner` then `agent`, the
/// principals of `runner` as `app:runner:2` then `app:runner:1`; `agent` then `runner`, its
/// principals the other way; `agent` matched by `prefix` instead; and no role at all.
///
/// Expected behavior:
/// - the first's charter is, whole: a digest of `sha256:` and 64 lowercase hexadecimal digits, and
///   `agent` then `runner`, its principals `app:runner:1` then `app:runner:2`;
/// - the second's charter is the first's;
/// - the third's digest is not the first's;
/// - the fourth's result has no `charter`.
#[test]
fn a_start_names_its_charter_by_a_digest_its_roles_alone_make() -> Result<(), Failed> {
    let first = started("first", &format!("{RUNNER}{AGENT}"))?;
    let second = started(
        "second",
        &format!(
            "{AGENT}{}",
            RUNNER.replace("2\", \"app:runner:1", "1\", \"app:runner:2")
        ),
    )?;
    let third = started(
        "third",
        &format!("{RUNNER}{}", agent("\"exact\"", "\"prefix\"")),
    )?;
    let fourth = started("fourth", "")?;

    let digest = first["charter"]["digest"].as_str().unwrap_or_default();
    let digits = digest.strip_prefix("sha256:").unwrap_or_default();
    assert_eq!(digits.len(), 64, "{digest}");
    assert!(
        digits
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );
    assert_eq!(
        first["charter"]["roles"],
        json!([
            { "name": "agent", "match": "exact", "lease": "none", "scope": "key", "eligible": "any" },
            { "name": "runner", "match": "prefix", "lease": "none", "scope": "none", "eligible": ["app:runner:1", "app:runner:2"] },
        ])
    );
    assert_eq!(second["charter"], first["charter"]);
    assert_ne!(third["charter"]["digest"], first["charter"]["digest"]);
    assert_eq!(fourth.get("charter"), None, "{fourth}");
    Ok(())
}
