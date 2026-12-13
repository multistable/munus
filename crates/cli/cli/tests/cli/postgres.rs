// SPDX-License-Identifier: Apache-2.0
//! The settings of a store on Postgres, through `serve`, `config check` and `migrate` alike: each
//! rule refuses its case naming the setting and the change, production speaking TLS as
//! `verify-full` alone; `config show` never shows the password; and `migrate` on a store
//! kept otherwise says it needs nothing, while one on Postgres in a world with no composition is a
//! fault of the program.

use serde_json::{Value, json};

use crate::config::{answered, fresh, tree};
use crate::planted::Failed;

/// A store on Postgres in development, its anchor in `{data}`, at a database with no TLS.
const DEVELOPMENT: &str = "[store]\nkind = \"postgres\"\ndata = \"{data}\"\nurl = \"postgresql://munus@db.example:5432/munus\"\n";

/// Production known by a platform's issuer and owned by an operator its tokens name, before its
/// store's table.
const PRODUCTION: &str = "mode = \"production\"\nowner = \"pf:operator:7\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://platform.example\"\njwks = \"https://platform.example/keys\"\naudience = \"munus-dev\"\nprefix = \"pf\"\n";

/// The address of a database with no TLS.
const PLAIN: &str = "postgresql://munus@db.example:5432/munus";

/// The same, with TLS as `verify-full` against a bundle.
const VERIFIED: &str =
    "postgresql://munus@db.example:5432/munus?sslmode=verify-full&sslrootcert=/etc/ca.pem";

/// What a leaf whose run met a fault of the program says, in place of an answer.
const FAULT: &str = "a fault";

/// One case: its name, its settings file, its variables, and the setting it is refused at, its
/// source and a word of its change, or none where it passes.
struct Case {
    /// Its name, which its folder takes.
    name: &'static str,
    /// Its settings file, its data directory written `{data}`.
    text: String,
    /// Its variables.
    variables: &'static [(&'static str, &'static str)],
    /// The setting it is refused at, from where, and a word of the change; none where it passes.
    refused: Option<(&'static str, &'static str, &'static str)>,
}

/// Returns a case refused at `setting`, its value from `source`, with a change that holds `word`.
fn refused(
    name: &'static str,
    text: String,
    (setting, source, word): (&'static str, &'static str, &'static str),
) -> Case {
    Case {
        name,
        text,
        variables: &[],
        refused: Some((setting, source, word)),
    }
}

/// Returns production's settings of a store on Postgres at `url`, with `more` in its table.
fn production(url: &str, more: &str) -> String {
    format!(
        "{PRODUCTION}[store]\nkind = \"postgres\"\ndata = \"{{data}}\"\nurl = \"{url}\"\n{more}"
    )
}

/// Returns the cases, in the order of the test's scenario.
fn cases() -> Vec<Case> {
    let passing = |name, text| Case {
        name,
        text,
        variables: &[],
        refused: None,
    };
    let tls = "`store.ca`";
    vec![
        passing("development", DEVELOPMENT.to_owned()),
        passing("ca", production(PLAIN, "ca = \"/etc/ca.pem\"\n")),
        passing("verified", production(VERIFIED, "")),
        refused("plain", production(PLAIN, ""), ("store.url", "file", tls)),
        refused(
            "require",
            production(&format!("{PLAIN}?sslmode=require"), ""),
            ("store.url", "file", tls),
        ),
        refused(
            "disable",
            production(&format!("{PLAIN}?sslmode=disable"), ""),
            ("store.url", "file", tls),
        ),
        refused(
            "direct",
            production(VERIFIED, &format!("migrate_url = \"{PLAIN}\"\n")),
            ("store.migrate_url", "file", tls),
        ),
        refused(
            "unnamed",
            "[store]\nkind = \"postgres\"\ndata = \"{data}\"\n".to_owned(),
            ("store.url", "default", "postgresql://"),
        ),
        refused(
            "directory",
            format!("[store]\nkind = \"directory\"\ndata = \"{{data}}\"\nurl = \"{PLAIN}\"\n"),
            ("store.url", "file", "`postgres`"),
        ),
        refused(
            "password",
            DEVELOPMENT.replace("munus@db", "munus:secret@db"),
            ("store.url", "file", "MUNUS_STORE_PASSWORD"),
        ),
        refused(
            "written",
            format!("{DEVELOPMENT}password = \"secret\"\n"),
            ("store.password", "file", "MUNUS_STORE_PASSWORD"),
        ),
        Case {
            variables: &[("MUNUS_STORE_PASSWORD", "secret")],
            ..refused(
                "twice",
                format!("{DEVELOPMENT}password_file = \"password\"\n"),
                ("store.password_file", "file", "not both"),
            )
        },
        refused(
            "unreadable",
            format!("{DEVELOPMENT}password_file = \"nowhere\"\n"),
            ("store.password_file", "file", "can read"),
        ),
        refused(
            "bundled",
            production(VERIFIED, "ca = \"/etc/ca.pem\"\n"),
            ("store.url", "file", "once"),
        ),
        refused(
            "anchorless",
            DEVELOPMENT.replace("data = \"{data}\"\n", ""),
            ("store.data", "default", "anchor"),
        ),
        refused(
            "held",
            format!("clock = \"held\"\n{DEVELOPMENT}"),
            ("clock", "file", "database's clock"),
        ),
    ]
}

/// Returns the verdict of an answer: `passed`, or the refused setting, its source, and whether
/// its change holds `word`.
fn verdict(answer: &Value, word: &str) -> String {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        return "passed".to_owned();
    }
    let at = |pointer: &str| {
        (answer.pointer(pointer).and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned()
    };
    let named = at("/error/details/change").contains(word);
    format!(
        "{} {} from {}{}",
        at("/error/reason"),
        at("/error/details/setting"),
        at("/error/details/source"),
        if named { "" } else { ", another change" }
    )
}

/// Returns what `serve`, `config check` and `migrate` say of `case`, in a folder of its own: each
/// one's verdict, or [`FAULT`] where its run met a fault of the program.
fn said(case: &Case) -> Result<Vec<String>, Failed> {
    let folder = fresh(&format!("postgres-{}", case.name))?;
    let data = folder.join("kept").to_string_lossy().into_owned();
    std::fs::write(
        folder.join("munus.toml"),
        case.text.replace("{data}", &data),
    )?;
    std::fs::write(folder.join("password"), "secret\n")?;
    let tree = tree(&folder, case.variables)?;
    let word = case.refused.map_or("", |(_, _, word)| word);
    Ok(["serve", "config check", "migrate"]
        .iter()
        .map(|leaf| {
            let mut words: Vec<&str> = leaf.split(' ').collect();
            words.extend(["--config", "munus.toml"]);
            answered(&tree, &words)
                .map_or_else(|_| FAULT.to_owned(), |answer| verdict(&answer, word))
        })
        .collect())
}

/// Each rule of a store on Postgres's settings refuses its case through `serve`, `config check`
/// and `migrate` alike, naming the setting and its change; and the cases that keep each rule pass.
///
/// Scenario: in a folder of its own, each case's file and variables: development at an address
/// with no TLS; production with its CA in `store.ca`; production with `verify-full` and a bundle
/// in the address; production with no `sslmode`, with `sslmode=require`, and with `disable`;
/// production with a direct address for migrations in plain text; no address; an address under a
/// store in a directory; an address with a password; a password written in the file; a password
/// in the environment beside a password file; a password file this server cannot read; the
/// bundle named twice; no data directory; and a held clock. Then `serve`, `config check` and
/// `migrate`, each with `--config munus.toml`.
///
/// Expected behavior:
/// - the first three pass `serve` and `config check`, and `migrate` in the tree's own world, which
///   holds no composition to migrate a store, is a fault;
/// - each other is `settings_refused` by all three, from `file`, or from `default` where the
///   setting is missing, naming its setting with its own change: `store.url` three times,
///   `store.migrate_url`, `store.url` three times, `store.password`, `store.password_file` twice,
///   `store.url`, `store.data` and `clock`.
#[test]
fn each_rule_of_a_store_on_postgres_refuses_its_case_through_serve_check_and_migrate()
-> Result<(), Failed> {
    let cases = cases();

    let found: Vec<Vec<String>> = cases.iter().map(said).collect::<Result<_, _>>()?;

    let expected: Vec<Vec<String>> = (cases.iter())
        .map(|case| match case.refused {
            None => vec!["passed".to_owned(), "passed".to_owned(), FAULT.to_owned()],
            Some((setting, source, _)) => {
                vec![format!("settings_refused {setting} from {source}"); 3]
            }
        })
        .collect();
    assert_eq!(found, expected);
    Ok(())
}

/// `config show` never shows a store's password, and the start never says one.
///
/// Scenario: development settings of a store on Postgres, its password `hunter-two-secret` in
/// `MUNUS_STORE_PASSWORD`; `munus config show`, then `munus serve`, each with `--config
/// munus.toml`.
///
/// Expected behavior:
/// - `config show` gives `store.password` as `(hidden)`, from `environment`;
/// - neither answer holds the password, and the start says it is given in `MUNUS_STORE_PASSWORD`.
#[test]
fn neither_config_show_nor_the_start_says_the_store_s_password() -> Result<(), Failed> {
    let folder = fresh("postgres-hidden")?;
    let data = folder.join("kept").to_string_lossy().into_owned();
    std::fs::write(
        folder.join("munus.toml"),
        DEVELOPMENT.replace("{data}", &data),
    )?;
    let tree = tree(&folder, &[("MUNUS_STORE_PASSWORD", "hunter-two-secret")])?;

    let shown = answered(&tree, &["config", "show", "--config", "munus.toml"])?;
    let started = answered(&tree, &["serve", "--config", "munus.toml"])?;

    assert_eq!(
        shown["result"]["config"]["store.password"],
        json!({ "value": "(hidden)", "source": "environment" })
    );
    for answer in [&shown, &started] {
        assert!(
            !answer.to_string().contains("hunter-two-secret"),
            "{answer}"
        );
    }
    assert_eq!(
        started["result"]["serve"]["postgres"]["password"],
        json!("MUNUS_STORE_PASSWORD")
    );
    Ok(())
}

/// `migrate` on a store kept in memory or a directory says it needs nothing; one on Postgres in a
/// world that holds no composition of the program's is a fault.
///
/// Scenario: `munus migrate --plan` with no settings, `munus migrate --data <kept>`, and `munus
/// migrate` on development settings of a store on Postgres, each in the tree's own world.
///
/// Expected behavior:
/// - the first two pass, their storage `memory` and `directory`, the first a plan;
/// - the third is a fault of the program, `Error::Unmigrated`, which the program answers
///   `internal_error`.
#[test]
fn migrate_needs_nothing_of_a_store_kept_otherwise_and_a_composition_for_postgres()
-> Result<(), Failed> {
    let folder = fresh("postgres-migrate")?;
    let data = folder.join("kept").to_string_lossy().into_owned();
    std::fs::write(
        folder.join("munus.toml"),
        DEVELOPMENT.replace("{data}", &data),
    )?;
    let tree = tree(&folder, &[])?;

    let answers = [
        answered(&tree, &["migrate", "--plan"])?,
        answered(&tree, &["migrate", "--data", &data])?,
    ];
    let unmigrated = answered(&tree, &["migrate", "--config", "munus.toml"]);

    assert_eq!(
        answers[0]["result"],
        json!({ "migrate": { "storage": "memory", "plan": true } })
    );
    assert_eq!(
        answers[1]["result"],
        json!({ "migrate": { "storage": "directory", "plan": false } })
    );
    assert!(unmigrated.is_err(), "{unmigrated:?}");
    Ok(())
}
