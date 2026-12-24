// SPDX-License-Identifier: Apache-2.0
//! `config check` and `config show` against `serve`: one table of settings files and variables run
//! through `serve` and `config check` gives the same verdicts, and `config show` gives each value
//! and where it came from.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use munus_cli::{Settings, SystemClock, SystemPlane, SystemRandom, Tree, World};
use serde_json::Value;

use crate::planted::Failed;

/// Returns a fresh folder for the case `name`, under the target's folder for tests.
pub(crate) fn fresh(name: &str) -> Result<PathBuf, Failed> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("config-{name}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// Returns the program's tree in a world whose working directory is `directory` and whose
/// variables are `variables`.
pub(crate) fn tree(directory: &Path, variables: &[(&str, &str)]) -> Result<Tree, Failed> {
    let variables: Vec<(String, OsString)> = (variables.iter())
        .map(|(name, value)| ((*name).to_owned(), OsString::from(*value)))
        .collect();
    let world = World::new(
        move |name| {
            (variables.iter())
                .find(|(held, _)| held == name)
                .map(|(_, value)| value.clone())
        },
        Some(directory.to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    );
    Ok(munus_cli::tree_in(world)?)
}

/// Returns what `tree` answers `words`, as the output's JSON.
pub(crate) fn answered(tree: &Tree, words: &[&str]) -> Result<Value, Failed> {
    let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
    let answered = munus_cli::answer(tree, &words, &Settings::default(), &SystemClock)?;
    Ok(serde_json::to_value(answered.output())?)
}

/// A case: its name, its settings file, its variables, and its verdict.
type Case = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

/// Returns the verdict of an answer: `passed`, or the refused setting and its source.
fn verdict(answer: &Value) -> String {
    if answer.get("ok") == Some(&Value::Bool(true)) {
        return "passed".to_owned();
    }
    let at = |pointer: &str| {
        answer
            .pointer(pointer)
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    format!(
        "{} {} from {}",
        at("/error/reason"),
        at("/error/details/setting"),
        at("/error/details/source")
    )
}

/// One table of settings files and variables gives the same verdict through `serve` as through
/// `config check`.
///
/// Scenario: in a folder of its own, each case's file `munus.toml` and variables, then `munus
/// serve --config munus.toml` and `munus config check --config munus.toml`. The cases: an empty
/// file; a directory store in the folder, named by its whole path; development on `0.0.0.0`; production in memory;
/// production on a held clock, given by a variable; production with a directory store; a key no
/// setting names; a port given as a text by a variable.
///
/// Expected behavior:
/// - the two verdicts of each case are the same;
/// - they are, in order: passed, passed, then `settings_refused` naming `listen.address` from
///   `file`, `store.kind` from `default`, `clock` from `environment`, `identity.kind` from
///   `default`, `server` from `file`, and `listen.port` from `environment`.
#[test]
fn serve_and_config_check_give_the_same_verdicts() -> Result<(), Failed> {
    let cases: [Case; 8] = [
        ("empty", "", &[], "passed"),
        (
            "directory",
            "[store]\nkind = \"directory\"\ndata = \"{data}\"\n",
            &[],
            "passed",
        ),
        (
            "wide",
            "[listen]\naddress = \"0.0.0.0\"\n",
            &[],
            "settings_refused listen.address from file",
        ),
        (
            "memory",
            "mode = \"production\"\n",
            &[],
            "settings_refused store.kind from default",
        ),
        (
            "held",
            "mode = \"production\"\n[store]\nkind = \"directory\"\ndata = \"{data}\"\n",
            &[("MUNUS_CLOCK", "held")],
            "settings_refused clock from environment",
        ),
        (
            "identity",
            "mode = \"production\"\n[store]\nkind = \"directory\"\ndata = \"{data}\"\n",
            &[],
            "settings_refused identity.kind from default",
        ),
        (
            "unknown",
            "[server]\nport = 1\n",
            &[],
            "settings_refused server from file",
        ),
        (
            "text",
            "",
            &[("MUNUS_LISTEN_PORT", "seven")],
            "settings_refused listen.port from environment",
        ),
    ];
    let mut verdicts = Vec::new();
    for (name, text, variables, _) in cases {
        let folder = fresh(name)?;
        let data = folder.join("kept").to_string_lossy().into_owned();
        std::fs::write(folder.join("munus.toml"), text.replace("{data}", &data))?;
        let tree = tree(&folder, variables)?;
        let served = verdict(&answered(&tree, &["serve", "--config", "munus.toml"])?);
        let checked = verdict(&answered(
            &tree,
            &["config", "check", "--config", "munus.toml"],
        )?);
        assert_eq!(served, checked, "{name}");
        verdicts.push(served);
    }

    let expected: Vec<&str> = cases.iter().map(|(_, _, _, verdict)| *verdict).collect();
    assert_eq!(verdicts, expected);
    Ok(())
}

/// `config show` gives each setting's value and where it came from, and shows a whole that its
/// mode refuses.
///
/// Scenario: a file giving `mode = "production"` and `[listen] port = 8000`, the variable
/// `MUNUS_SPACE=kit`, then `munus config show --config munus.toml`.
///
/// Expected behavior:
/// - it answers, its result holding `mode` `production` from `file`, `listen.port` `8000` from
///   `file`, `listen.address` `0.0.0.0` from `mode`, `space` `kit` from `environment`, `clock`
///   `system` from `default`, and `store.data` null from `default`.
#[test]
fn config_show_gives_each_value_and_where_it_came_from() -> Result<(), Failed> {
    let folder = fresh("show")?;
    std::fs::write(
        folder.join("munus.toml"),
        "mode = \"production\"\n[listen]\nport = 8000\n",
    )?;
    let tree = tree(&folder, &[("MUNUS_SPACE", "kit")])?;

    let shown = answered(&tree, &["config", "show", "--config", "munus.toml"])?;

    let config = &shown["result"]["config"];
    let held = |path: &str| {
        (
            config[path]["value"].clone(),
            config[path]["source"].clone(),
        )
    };
    assert_eq!(
        held("mode"),
        ("production".into(), "file".into()),
        "{shown}"
    );
    assert_eq!(held("listen.port"), (8000.into(), "file".into()));
    assert_eq!(held("listen.address"), ("0.0.0.0".into(), "mode".into()));
    assert_eq!(held("space"), ("kit".into(), "environment".into()));
    assert_eq!(held("clock"), ("system".into(), "default".into()));
    assert_eq!(held("store.data"), (Value::Null, "default".into()));
    Ok(())
}

/// `config show` gives a principal of `a2a.callers` as it gives any other value, and the address it
/// acts as too: a URL with no user or password, or by its scheme alone in doubt; and any other text
/// as it was set, a principal that holds an `@` among them, since it names who calls.
///
/// Scenario: a text the run makes, as the password of a user before `h.example` in two principals
/// of `MUNUS_A2A_CALLERS`, written after `https://`, and after `https://` with `pass#` before it;
/// and in the address the principal `app:agent:7` acts as, `https://` and a path after the host.
/// Beside them the principal `app:user:alice@h.example`. Then `munus config show`.
///
/// Expected behavior:
/// - `a2a.callers` is `https://(hidden)@h.example`, `https://(hidden)` and
///   `app:user:alice@h.example`, each with the address it acts as, and `app:agent:7` acting as
///   `https://(hidden)@h.example/x`, from `environment`;
/// - the text is in no part of the answer.
#[test]
fn config_show_gives_a_caller_s_principal_with_no_password() -> Result<(), Failed> {
    let folder = fresh("callers")?;
    let planted = format!("planted{}", std::process::id());
    let user = format!("me:{planted}");
    let marked = format!("me:pass#{planted}");
    let callers = serde_json::json!({
        format!("https://{user}@h.example"): "client/1",
        format!("https://{marked}@h.example"): "client/2",
        "app:user:alice@h.example": "client/3",
        "app:agent:7": format!("https://{user}@h.example/x"),
    })
    .to_string();
    let tree = tree(&folder, &[("MUNUS_A2A_CALLERS", &callers)])?;

    let shown = answered(&tree, &["config", "show"])?;

    assert_eq!(
        shown["result"]["config"]["a2a.callers"],
        serde_json::json!({
            "value": {
                "https://(hidden)@h.example": "client/1",
                "https://(hidden)": "client/2",
                "app:user:alice@h.example": "client/3",
                "app:agent:7": "https://(hidden)@h.example/x",
            },
            "source": "environment",
        }),
        "{shown}"
    );
    assert!(!shown.to_string().contains(&planted), "{shown}");
    Ok(())
}

/// A refused setting says, in the house's form, to give the start up and tell the person, and
/// names the change.
///
/// Scenario: `munus serve --mode production`, with no file.
///
/// Expected behavior:
/// - it is refused `settings_refused`, code `generic`, naming `store.kind` from `default`;
/// - its change names a directory store or development;
/// - its fix opens `Give the start up, and tell the person who runs the server`, and names
///   `munus config show`.
#[test]
fn a_refused_setting_says_to_give_up_and_tell_the_person() -> Result<(), Failed> {
    let folder = fresh("house")?;
    let refused = answered(&tree(&folder, &[])?, &["serve", "--mode", "production"])?;

    let error = &refused["error"];
    assert_eq!(
        (&error["reason"], &error["code"]),
        (&"settings_refused".into(), &"generic".into())
    );
    assert_eq!(
        (&error["details"]["setting"], &error["details"]["source"]),
        (&"store.kind".into(), &"default".into())
    );
    let change = error["details"]["change"].as_str().unwrap_or_default();
    assert!(
        change.contains("directory") && change.contains("development"),
        "{change}"
    );
    let fix = refused["fix"].as_str().unwrap_or_default();
    assert!(
        fix.starts_with("Give the start up, and tell the person who runs the server")
            && fix.contains("`munus config show`"),
        "{fix}"
    );
    Ok(())
}

/// `config show`'s declared result takes what it shows, each setting of the one shape said under
/// its `$defs`, and refuses a setting's value of another kind, a source no layer is, a key beside
/// a setting's value and source, and a setting with no source.
///
/// Scenario: `munus config show` with no file and no variable; its result, then that result with
/// `mode`'s value `staging`, with `clock`'s source `nowhere`, with `space` holding the key `read`
/// beside its value and source, and with `listen.port` without its source.
///
/// Expected behavior:
/// - the leaf's declared result takes the first, and refuses each other.
#[test]
fn config_show_s_result_takes_what_it_shows_and_refuses_a_setting_of_another_shape()
-> Result<(), Failed> {
    let folder = fresh("shape")?;
    let tree = tree(&folder, &[])?;
    let show = (tree.commands().iter())
        .map(munus_cli::Command::leaf)
        .find(|leaf| leaf.path.as_str() == "config show")
        .ok_or("the leaf `config show`")?;
    let validator = jsonschema::validator_for(&Value::Object(show.result.clone()))?;

    let shown = answered(&tree, &["config", "show"])?["result"].clone();

    assert!(validator.is_valid(&shown), "{shown}");
    let moved = |path: &str, key: &str, value: Option<Value>| {
        let mut moved = shown.clone();
        let setting = moved["config"][path]
            .as_object_mut()
            .map(|setting| match value {
                Some(value) => setting.insert(key.to_owned(), value),
                None => setting.remove(key),
            });
        assert!(setting.is_some(), "{path}");
        moved
    };
    let refused = [
        moved("mode", "value", Some("staging".into())),
        moved("clock", "source", Some("nowhere".into())),
        moved("space", "read", Some(true.into())),
        moved("listen.port", "source", None),
    ];
    for one in refused {
        assert!(!validator.is_valid(&one), "{one}");
    }
    Ok(())
}

/// The settings file's schema takes what the strict reader takes, and refuses what it refuses.
///
/// Scenario: the published schema, `munus_cli::serve::settings::schema::schema()`, and four settings
/// files written as JSON: the page's own file, with A2A's settings as a file may give them; one with
/// the key `listen.adress`, which no setting names; one with `listen.port` given as a text; and
/// one whose caller acts as `client`, which names no key.
///
/// Expected behavior:
/// - the schema takes the first, and refuses each other.
#[test]
fn the_schema_takes_what_the_reader_takes() -> Result<(), Failed> {
    let schema = munus_cli::serve::settings::schema::schema();
    let validator = jsonschema::validator_for(&schema)?;
    let whole = serde_json::json!({
        "mode": "development", "space": "dev", "owner": "owner", "clock": "system",
        "listen": { "address": "127.0.0.1", "port": 7117 },
        "store": { "kind": "memory" },
        "identity": { "kind": "development" },
        "a2a": { "port": 7118, "public_cards": true, "callers": { "ana": "client/ana" } }
    });

    assert!(validator.is_valid(&whole));
    assert!(!validator.is_valid(&serde_json::json!({ "listen": { "adress": "127.0.0.1" } })));
    assert!(!validator.is_valid(&serde_json::json!({ "listen": { "port": "7117" } })));
    assert!(!validator.is_valid(&serde_json::json!({ "a2a": { "callers": { "ana": "client" } } })));
    Ok(())
}

/// A value given only on the line is read by all three leaves alike: `serve` and `config check`
/// give one verdict, and `config show` names the line as its source.
///
/// Scenario: in a folder of its own, with no settings file and no variable, the line's options
/// `--mode production --clock held` given to `munus serve`, `munus config check` and `munus
/// config show`.
///
/// Expected behavior:
/// - `serve` and `config check` are each refused `settings_refused`, naming `clock` from `flag`;
/// - `config show` answers `clock` `held` from `flag`, and `mode` `production` from `flag`.
#[test]
fn a_value_on_the_line_alone_is_read_by_all_three_leaves() -> Result<(), Failed> {
    let folder = fresh("line")?;
    let tree = tree(&folder, &[])?;
    let line = ["--mode", "production", "--clock", "held"];
    let with = |path: &[&'static str]| -> Vec<&'static str> {
        path.iter().chain(line.iter()).copied().collect()
    };

    let served = verdict(&answered(&tree, &with(&["serve"]))?);
    let checked = verdict(&answered(&tree, &with(&["config", "check"]))?);
    let shown = answered(&tree, &with(&["config", "show"]))?;

    assert_eq!(served, "settings_refused clock from flag");
    assert_eq!(checked, served);
    let held = |path: &str| {
        let at = |key: &str| {
            shown
                .pointer(&format!("/result/config/{path}/{key}"))
                .cloned()
        };
        (at("value"), at("source"))
    };
    assert_eq!(
        held("clock"),
        (Some("held".into()), Some("flag".into())),
        "{shown}"
    );
    assert_eq!(
        held("mode"),
        (Some("production".into()), Some("flag".into()))
    );
    Ok(())
}
