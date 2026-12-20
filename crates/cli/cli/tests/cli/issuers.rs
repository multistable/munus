// SPDX-License-Identifier: Apache-2.0
//! The issuers a server trusts, through `serve` and `config check` alike: production starts with an
//! issuer and is refused without one; each rule of `identity.issuers` refuses its case naming the
//! change; a production start's result says its issuers and no token; and `config check` warns of
//! each issuer named with no `org`, whose tokens are taken as a workload's.

use serde_json::{Value, json};

use crate::config::{answered, fresh, tree};
use crate::planted::Failed;

/// The platform's issuer, as a file names it.
const PLATFORM: &str = "[[identity.issuers]]\nissuer = \"https://platform.example/auth\"\njwks = \"https://api.example/auth/jwks.json\"\naudience = \"munus-dev\"\nprefix = \"pl\"\n";

/// A platform's issuer that mints the plane's token, as a file names it, with the organisation its
/// tokens must name.
const MINTING: &str = "[[identity.issuers]]\nissuer = \"https://platform.example\"\njwks = \"https://platform.example/keys\"\naudience = \"munus-dev\"\nprefix = \"pf\"\norg = \"acme\"\n";

/// An EKS cluster's issuer, as a file names it.
const CLUSTER: &str = "[[identity.issuers]]\nissuer = \"https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE\"\njwks = \"https://oidc.eks.eu-west-1.amazonaws.com/id/EXAMPLED539D4633E53DE1B71EXAMPLE/keys\"\naudience = \"munus\"\nprefix = \"eks\"\n";

/// A production start in a directory of the case's folder, before its identity, its owner a
/// principal that the platform's tokens name.
const PRODUCTION: &str = "mode = \"production\"\nowner = \"pl:operator:7\"\n[store]\nkind = \"directory\"\ndata = \"{data}\"\n";

/// The owner that the production start names.
const OWNER: &str = "owner = \"pl:operator:7\"\n";

/// Returns `PLATFORM` with `from` written as `to`.
fn platform(from: &str, to: &str) -> String {
    PLATFORM.replace(from, to)
}

/// Returns the verdict of an answer: `passed`, or the refused setting, its source and a word of
/// its change, where it holds `word`.
fn verdict(answer: &Value, word: &str) -> String {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        return "passed".to_owned();
    }
    let at = |pointer: &str| {
        (answer.pointer(pointer).and_then(Value::as_str))
            .unwrap_or_default()
            .to_owned()
    };
    let change = at("/error/details/change");
    format!(
        "{} {} from {}{}",
        at("/error/reason"),
        at("/error/details/setting"),
        at("/error/details/source"),
        if change.contains(word) {
            ""
        } else {
            ", another change"
        }
    )
}

/// A case: its name, its settings file, its variables, a word of the change it is refused with,
/// and its verdict.
type Case = (
    &'static str,
    String,
    Vec<(&'static str, &'static str)>,
    &'static str,
    &'static str,
);

/// The identity of `oidc`, as a file names it.
const OIDC: &str = "[identity]\nkind = \"oidc\"\n";

/// Returns the cases that pass: production with the platform's issuer, with it and a cluster's,
/// development with keys on the loopback in `http`, and production with the issuers in a variable.
fn passing() -> Vec<Case> {
    let wide = format!("{PRODUCTION}{OIDC}");
    let local = platform("https://api.example", "http://127.0.0.1:8080");
    let variable = r#"[{"issuer":"https://platform.example/auth","jwks":"https://api.example/auth/jwks.json","audience":"munus-dev","prefix":"pl"}]"#;
    vec![
        (
            "platform",
            format!("{wide}{PLATFORM}"),
            vec![],
            "",
            "passed",
        ),
        (
            "both",
            format!("{wide}{PLATFORM}{CLUSTER}"),
            vec![],
            "",
            "passed",
        ),
        (
            "loopback",
            format!("{OWNER}{OIDC}{local}"),
            vec![],
            "",
            "passed",
        ),
        (
            "variable",
            wide,
            vec![("MUNUS_IDENTITY_ISSUERS", variable)],
            "",
            "passed",
        ),
    ]
}

/// Returns the text that the cases write in an issuer's addresses, as a password or after one: it
/// is in no answer.
fn planted() -> String {
    format!("planted{}", std::process::id())
}

/// Returns the cases each rule refuses, in the order of the test's scenario, each with a word of
/// its change.
fn refusing() -> Vec<Case> {
    let wide = format!("{PRODUCTION}{OIDC}");
    let file = "settings_refused identity.issuers from file";
    let changed = |name, text: String, word| (name, format!("{wide}{text}"), vec![], word, file);
    let other = CLUSTER.replace("\"eks\"", "\"pl\"");
    let mut cases = vec![
        (
            "development",
            PRODUCTION.to_owned(),
            vec![],
            "`oidc`",
            "settings_refused identity.kind from default",
        ),
        (
            "none",
            wide.clone(),
            vec![],
            "Name the issuers",
            "settings_refused identity.issuers from default",
        ),
        (
            "unread",
            PLATFORM.to_owned(),
            vec![],
            "reads no issuer",
            file,
        ),
        changed(
            "prefix",
            format!("{PLATFORM}{other}"),
            "`pl` is given twice",
        ),
        changed(
            "twice",
            format!("{PLATFORM}{}", platform("\"pl\"", "\"pl2\"")),
            "`https://platform.example/auth` is named twice",
        ),
        changed(
            "plain",
            platform("https://api.example", "http://api.example"),
            "in `https`",
        ),
    ];
    cases.extend(
        (hidden().into_iter().chain(unread())).map(|(name, text, word)| changed(name, text, word)),
    );
    cases.extend([
        changed(
            "user",
            platform("https://api", "https://reader@api"),
            "no user or password",
        ),
        changed(
            "nowhere",
            platform("https://api.example/auth/jwks.json", "jwks"),
            "in `https`",
        ),
        changed("capitals", platform("\"pl\"", "\"PL\""), "lowercase letter"),
        changed("colon", platform("\"pl\"", "\"p:l\""), "lowercase letter"),
        changed(
            "org",
            format!("{PLATFORM}{}", MINTING.replace("\"acme\"", "\"\"")),
            "`audience` and `org` of 1 to",
        ),
        changed(
            "algorithms",
            format!("{PLATFORM}algorithms = \"HS256\"\n"),
            "each of `issuer`, `jwks`, `audience` and `prefix`",
        ),
    ]);
    cases
}

/// Returns the cases of an issuer whose password is a text the run makes, alone, after `pass#` and
/// after `pass?`, refused as named twice or for its keys' address, each with its name, the issuers
/// and a word of its change: the issuer is named with no password, or by its scheme alone.
fn hidden() -> Vec<(&'static str, String, &'static str)> {
    let planted = planted();
    let secret = platform(
        "https://platform.example/auth",
        &format!("https://me:{planted}@platform.example/auth"),
    );
    let marked = |mark: &str| {
        let user = format!("me:pass{mark}{planted}");
        let issuer = format!("https://{user}@platform.example/auth");
        let keys = format!("https://{user}@api.example/auth/jwks.json");
        let named = platform("https://platform.example/auth", &issuer);
        (
            named.clone(),
            named.replace("https://api.example/auth/jwks.json", &keys),
        )
    };
    let (hash, hash_keys) = marked("#");
    let (query, query_keys) = marked("?");
    let doubled = "`https://(hidden)` is named twice, under the prefixes `pl` and `pl2`";
    let unpinned = "the issuer `https://(hidden)`, under the prefix `pl`, a `jwks`";
    vec![
        (
            "twice-hidden",
            twice(&secret),
            "`https://(hidden)@platform.example/auth` is named twice",
        ),
        (
            "plain-hidden",
            secret.replace("https://api.example", "http://api.example"),
            "the issuer `https://(hidden)@platform.example/auth`, under the prefix `pl`, a `jwks`",
        ),
        ("twice-hash", twice(&hash), doubled),
        ("twice-query", twice(&query), doubled),
        ("keys-hash", hash_keys, unpinned),
        ("keys-query", query_keys, unpinned),
    ]
}

/// The forms of an `issuer` that is no URL, or none to the check, before a user and a password and
/// a host, `{user}`, each with the names of its two cases.
const UNREAD: [(&str, &str, &str); 6] = [
    (
        "twice-space",
        "keys-space",
        " https://{user}@platform.example/auth",
    ),
    (
        "twice-colon",
        "keys-colon",
        "https:{user}@platform.example/auth",
    ),
    (
        "twice-slash",
        "keys-slash",
        "https:/{user}@platform.example/auth",
    ),
    ("twice-bare", "keys-bare", "{user}@platform.example/auth"),
    (
        "twice-unmarked",
        "keys-unmarked",
        "https//{user}@platform.example/auth",
    ),
    (
        "twice-digit",
        "keys-digit",
        "1http://{user}@platform.example/auth",
    ),
];

/// Returns the cases of an issuer that is no URL, each of [`UNREAD`]'s forms with a password that is
/// a text the run makes and then `platform`, refused as named twice or for its keys' address, each
/// with its name, the issuers and a word of its change: the issuer is named `(hidden: no URL)`
/// where it holds an `@`, and as it was set where it does not, with its prefixes.
fn unread() -> Vec<(&'static str, String, &'static str)> {
    let user = format!("me:{}", planted());
    let named = (UNREAD.iter())
        .map(|(twice, keys, form)| (*twice, *keys, form.replace("{user}", &user)))
        .chain([("twice-name", "keys-name", "platform".to_owned())]);
    let mut cases = Vec::new();
    for (doubled, unpinned, issuer) in named {
        let words = if issuer == "platform" {
            (
                "`platform` is named twice, under the prefixes `pl` and `pl2`",
                "the issuer `platform`, under the prefix `pl`, a `jwks`",
            )
        } else {
            (
                "`(hidden: no URL)` is named twice, under the prefixes `pl` and `pl2`",
                "the issuer `(hidden: no URL)`, under the prefix `pl`, a `jwks`",
            )
        };
        let text = platform("https://platform.example/auth", &issuer);
        cases.push((doubled, twice(&text), words.0));
        let plain = text.replace("https://api.example", "http://api.example");
        cases.push((unpinned, plain, words.1));
    }
    cases
}

/// Returns `issuer`, a file's issuers, and the same again under the prefix `pl2`: one `iss` named
/// twice.
fn twice(issuer: &str) -> String {
    format!("{issuer}{}", issuer.replace("\"pl\"", "\"pl2\""))
}

/// Returns the cases of the owner under `oidc`: the default `owner`, which no token names; `pl:`,
/// with no subject; and `eks:operator:7`, under no issuer the file names.
fn owners() -> Vec<Case> {
    let unowned = format!("{}{OIDC}{PLATFORM}", PRODUCTION.replace(OWNER, ""));
    let owned = |owner: &str| unowned.replacen('\n', &format!("\nowner = \"{owner}\"\n"), 1);
    let file = "settings_refused owner from file";
    vec![
        (
            "unowned",
            unowned.clone(),
            vec![],
            "under `pl:`",
            "settings_refused owner from default",
        ),
        ("subjectless", owned("pl:"), vec![], "under `pl:`", file),
        (
            "elsewhere",
            owned("eks:operator:7"),
            vec![],
            "under `pl:`",
            file,
        ),
    ]
}

/// Each rule of the issuers refuses its case, through `serve` and `config check` alike, naming the
/// setting, its source and its change; production starts once an issuer is named.
///
/// Scenario: in a folder of its own, each case's file and variables, then `munus serve --config
/// munus.toml` and `munus config check --config munus.toml`. The cases: production with the
/// platform's issuer; with it and a cluster's; development with an issuer's keys on the loopback in
/// `http`; production with the issuers in `MUNUS_IDENTITY_ISSUERS`; production with development's
/// identity; `oidc` naming no issuer; development's identity naming one; two issuers of one prefix;
/// one issuer named twice; keys in `http` on another machine; the same two of an issuer whose
/// password is a text the run makes; one issuer named twice whose password is `pass#` and that
/// text, then `pass?` and it; an issuer of each of those two passwords whose keys' address holds
/// the same; the same two of an issuer whose password is that text, written as no URL in each of
/// six forms (a space before the scheme, `https:` with no `//`, `https:/`, no scheme, `https//` and
/// `1http://`); and of the issuer `platform`; keys at an address with a user; keys at no address; a prefix in capitals; a prefix
/// holding `:`; an issuer with a key no issuer takes; a minting issuer's organisation that is
/// empty; and with `oidc`, an owner that is the default, `pl:`, and `eks:operator:7`.
///
/// Expected behavior:
/// - the two verdicts of each case are the same;
/// - the first four pass;
/// - then `settings_refused`: `identity.kind` from `default`; `identity.issuers` from `default`,
///   then from `file` twenty-six times, each with its own change, which names an issuer with no
///   password, by its scheme alone where its password holds a `#` or a `?`, as `(hidden: no URL)`
///   where it is written as no URL, and `platform` as it is, with its prefix; then from `file`
///   four times, as no value of the kind the setting takes; then `owner` from `default`, then from
///   `file` twice, each naming the prefix `pl:` it must be under;
/// - the text the run makes is in no answer.
#[test]
fn each_rule_of_the_issuers_refuses_its_case_through_serve_and_config_check() -> Result<(), Failed>
{
    let cases: Vec<Case> = (passing().into_iter())
        .chain(refusing())
        .chain(owners())
        .collect();
    let planted = planted();
    let mut verdicts = Vec::new();
    for (name, text, variables, word, _) in &cases {
        let folder = fresh(&format!("issuers-{name}"))?;
        let data = folder.join("kept").to_string_lossy().into_owned();
        std::fs::write(folder.join("munus.toml"), text.replace("{data}", &data))?;
        let tree = tree(&folder, variables)?;
        let served = answered(&tree, &["serve", "--config", "munus.toml"])?;
        let checked = answered(&tree, &["config", "check", "--config", "munus.toml"])?;
        for answer in [&served, &checked] {
            assert!(!answer.to_string().contains(&planted), "{name}: {answer}");
        }
        let served = verdict(&served, word);
        assert_eq!(served, verdict(&checked, word), "{name}");
        verdicts.push(served);
    }

    let expected: Vec<&str> = cases.iter().map(|(_, _, _, _, verdict)| *verdict).collect();
    assert_eq!(verdicts, expected);
    Ok(())
}

/// A production start with an issuer gives, as its result, its mode, its address and its issuers,
/// and no token; its directory keeps none, but an empty file `lock`, whose lock orders the starts on
/// it.
///
/// Scenario: a file of production listening on `0.0.0.0` at a port the system chooses, a store in
/// a directory of the case's folder, the platform's issuer, and a platform's issuer that mints the
/// plane's token, of the organisation `acme`; then `munus serve --config
/// munus.toml`, whose run makes the start and serves nothing.
///
/// Expected behavior:
/// - its result's start is, whole: the mode `production`, the API at `http://0.0.0.0:0`, production's drain of 5 seconds, the space
///   `dev`, the owner `pl:operator:7`, the storage `directory` at the data given, the clock `system`, and
///   the issuers as the file names them, the second's organisation `acme` too, and its doors,
///   production's, which reach no address that is not public;
/// - the directory keeps an empty `lock`, and no `token`.
#[test]
fn a_production_start_says_its_issuers_and_no_token() -> Result<(), Failed> {
    let folder = fresh("issuers-start")?;
    let data = folder.join("kept").to_string_lossy().into_owned();
    let text =
        format!("{PRODUCTION}[listen]\nport = 0\n[identity]\nkind = \"oidc\"\n{PLATFORM}{MINTING}");
    std::fs::write(folder.join("munus.toml"), text.replace("{data}", &data))?;
    let tree = tree(&folder, &[])?;

    let started = answered(&tree, &["serve", "--config", "munus.toml"])?;

    assert_eq!(
        started["result"]["serve"],
        json!({
            "mode": "production",
            "api": "http://0.0.0.0:0",
            "drain": 5,
            "space": "dev",
            "owner": "pl:operator:7",
            "storage": "directory",
            "data": data,
            "clock": "system",
            "issuers": [{
                "issuer": "https://platform.example/auth",
                "jwks": "https://api.example/auth/jwks.json",
                "audience": "munus-dev",
                "prefix": "pl",
            }, {
                "issuer": "https://platform.example",
                "jwks": "https://platform.example/keys",
                "audience": "munus-dev",
                "prefix": "pf",
                "org": "acme",
            }],
            "doors": { "allow": [] },
        }),
        "{started}"
    );
    assert_eq!(std::fs::read_to_string(folder.join("kept/lock"))?, "");
    assert!(!folder.join("kept/token").exists());
    Ok(())
}

/// `config check` warns of each issuer named with no `org`, by its place and its prefix, that its
/// tokens are taken as a workload's and three claims go unchecked, and of no issuer with one.
///
/// Scenario: in a folder of its own, a file of production with `oidc` trusting the platform's
/// issuer, of the prefix `pl` and no `org`; a platform's issuer of the prefix `pf` and the `org`
/// `acme`; and a cluster's, of the prefix `eks` and no `org`; then `munus config check --config
/// munus.toml`. In another, the issuer of `pf` alone, the owner `pf:operator:7`.
///
/// Expected behavior:
/// - the first passes, its `config` asserted whole: the mode `production`, `passed`, and two
///   warnings of the setting `identity.issuers`, of the issuer at place 0, `pl`, then at place 2,
///   `eks`, each saying that `org` and `principal_kind` are not checked and `run` neither checked
///   nor asserted, and its fix to add `org`, the space's organisation, for a person's, an
///   operator's or a run's tokens, nothing for a workload's;
/// - the second passes, its `config` the mode and `passed` alone, with no `warnings`.
#[test]
fn config_check_warns_of_each_issuer_named_with_no_org_and_of_none_with_one() -> Result<(), Failed>
{
    let checked = |name: &str, text: String| -> Result<Value, Failed> {
        let folder = fresh(&format!("issuers-{name}"))?;
        let data = folder.join("kept").to_string_lossy().into_owned();
        std::fs::write(folder.join("munus.toml"), text.replace("{data}", &data))?;
        let tree = tree(&folder, &[])?;
        answered(&tree, &["config", "check", "--config", "munus.toml"])
    };
    let wide = format!("{PRODUCTION}{OIDC}");

    let three = checked("warned", format!("{wide}{PLATFORM}{MINTING}{CLUSTER}"))?;
    let minting = checked("minting", format!("{wide}{MINTING}").replace("pl:", "pf:"))?;

    let warned = |place: u8, prefix: &str| {
        json!({
            "setting": "identity.issuers",
            "says": format!("The issuer at place {place}, of the prefix `{prefix}`, names no `org`, so its tokens are taken as a workload's, which assert nothing: `org` and `principal_kind` are not checked, and `run` is neither checked nor asserted, so a guard that counts by `run` counts all of an agent's runs as one."),
            "fix": "If its tokens are a person's, an operator's or a run's, add `org`, the space's organisation, which they must name, so that each is checked; if they are a workload's, as a cluster's, nothing is needed.",
        })
    };
    assert_eq!(
        three["result"]["config"],
        json!({
            "mode": "production",
            "check": "passed",
            "warnings": [warned(0, "pl"), warned(2, "eks")],
        }),
        "{three}"
    );
    assert_eq!(
        minting["result"]["config"],
        json!({ "mode": "production", "check": "passed" }),
        "{minting}"
    );
    Ok(())
}
