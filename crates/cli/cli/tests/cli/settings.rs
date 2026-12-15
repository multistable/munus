// SPDX-License-Identifier: Apache-2.0
//! The settings file: its layer between the mode's and the variables', and its strict reading,
//! each case a file of its own under the target's folder for tests.

use std::ffi::OsString;
use std::path::PathBuf;

use munus_cli::serve::settings::{Layers, Mode, Reading, Settings, Source};
use serde_json::{Map, Value, json};
use wire::Refusal;

use crate::planted::Failed;

/// Writes `text` as `munus.toml` in a fresh folder for the case `name`, and returns its path.
fn file(name: &str, text: &str) -> Result<String, Failed> {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("settings-{name}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("munus.toml");
    std::fs::write(&path, text)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Returns the settings that `options` and the variables `variables` give, with no working
/// directory.
fn read(options: &Value, variables: &[(&str, &str)]) -> Result<Settings, Box<Refusal>> {
    let options: Map<String, Value> = serde_json::from_value(options.clone()).unwrap_or_default();
    let variables: Vec<(String, OsString)> = (variables.iter())
        .map(|(name, value)| ((*name).to_owned(), OsString::from(*value)))
        .collect();
    let variable = |name: &str| {
        (variables.iter())
            .find(|(held, _)| held == name)
            .map(|(_, value)| value.clone())
    };
    Settings::layered(&Layers {
        options: &options,
        variables: &variable,
        directory: None,
    })
}

/// Returns the refused setting, its source and its change, where `refusal` is `settings_refused`.
fn named(refusal: &Refusal) -> Option<(String, String, String)> {
    let detail = |key: &str| {
        (refusal.details().get(key))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    (*refusal.reason() == wire::Open::Known(wire::Reason::SettingsRefused))
        .then(|| Some((detail("setting")?, detail("source")?, detail("change")?)))
        .flatten()
}

/// The file is over production's own default and under a variable and the line.
///
/// Scenario: a file giving `[listen] port = 1`, read alone, with `MUNUS_LISTEN_PORT=2`, then with
/// both and `--port 3`; and a file giving `mode = "production"` and `[listen] address =
/// "10.0.0.1"`.
///
/// Expected behavior:
/// - the port is `1` from `file`, `2` from `environment`, and `3` from `flag`;
/// - the second file's mode is production, and its address, over production's own, `10.0.0.1`
///   from `file`.
#[test]
fn the_file_is_over_the_mode_and_under_a_variable_and_the_line() -> Result<(), Failed> {
    let config = file("layers", "[listen]\nport = 1\n")?;
    let port = |options: Value, variables: &[(&str, &str)]| {
        read(&options, variables)
            .ok()
            .map(|settings| (settings.port(), settings.source("listen.port")))
    };
    let variable = [("MUNUS_LISTEN_PORT", "2")];
    let addressed = file(
        "address",
        "mode = \"production\"\n[listen]\naddress = \"10.0.0.1\"\n",
    )?;
    let addressed = read(&json!({ "config": addressed }), &[]).map_err(|_| "a reading")?;

    assert_eq!(
        port(json!({ "config": config }), &[]),
        Some((1, Some(Source::File)))
    );
    assert_eq!(
        port(json!({ "config": config }), &variable),
        Some((2, Some(Source::Environment)))
    );
    assert_eq!(
        port(json!({ "config": config, "port": 3 }), &variable),
        Some((3, Some(Source::Flag)))
    );
    assert_eq!(
        (
            addressed.mode(),
            addressed.text("listen.address"),
            addressed.source("listen.address")
        ),
        (Mode::Production, Some("10.0.0.1"), Some(Source::File))
    );
    Ok(())
}

/// A2A's settings are read from the file as the page writes them, a table and a boolean among them.
///
/// Scenario: a file of production that holds `[a2a]` with the address `https://agents.example/munus/`,
/// a root, cards for anyone, and `[a2a.callers]` with one principal; then one whose
/// `public_cards` is the text `true`.
///
/// Expected behavior:
/// - each setting is the file's, from `file`, the callers as a table;
/// - the second is `settings_refused` from `file`, naming `a2a.public_cards`.
#[test]
fn a2a_s_settings_are_read_from_the_file() -> Result<(), Failed> {
    let config = file(
        "a2a",
        "mode = \"production\"\n[a2a]\npublic_url = \"https://agents.example/munus/\"\nroot = \"agent/desk\"\npublic_cards = true\n[a2a.callers]\n\"app:agent:7\" = \"client/7\"\n",
    )?;
    let settings = read(&json!({ "config": config }), &[]).map_err(|_| "a reading")?;
    let text = file("a2a-text", "[a2a]\npublic_cards = \"true\"\n")?;
    let refusal = read(&json!({ "config": text }), &[]);

    let held = [
        "a2a.public_url",
        "a2a.root",
        "a2a.public_cards",
        "a2a.callers",
    ]
    .map(|path| (settings.value(path).cloned(), settings.source(path)));
    let due = [
        json!("https://agents.example/munus/"),
        json!("agent/desk"),
        json!(true),
        json!({ "app:agent:7": "client/7" }),
    ];
    assert_eq!(held, due.map(|value| (Some(value), Some(Source::File))));
    let (setting, source, _) = named(&*refusal.err().ok_or("a refusal")?).ok_or("a setting")?;
    assert_eq!(
        (setting.as_str(), source.as_str()),
        ("a2a.public_cards", "file")
    );
    Ok(())
}

/// The file is read strictly: a key no setting names, at the top, in a table or as a table, and
/// a value of another kind, are each refused, naming the key.
///
/// Scenario: files holding `[listen] adress`, `[server] port`, `listen = 1`, `[listen] port =
/// "x"`, `clock = "fast"`, `Mode = "production"`, `[Listen] port = 1` and `"" = 1`.
///
/// Expected behavior:
/// - each is `settings_refused` from `file`, naming `listen.adress`, `server`, `listen`,
///   `listen.port`, `clock`, `Mode`, `Listen` and `""`: a key in another case than a setting's is
///   a key that no setting names;
/// - the port's change says what it takes, `an integer from 0 to 65535`;
/// - the unknown key's change lists the settings, `listen.port` among them.
#[test]
fn the_file_is_read_strictly() -> Result<(), Failed> {
    let cases = [
        (
            "adress",
            "[listen]\nadress = \"127.0.0.1\"\n",
            "listen.adress",
        ),
        ("server", "[server]\nport = 1\n", "server"),
        ("scalar", "listen = 1\n", "listen"),
        ("kind", "[listen]\nport = \"x\"\n", "listen.port"),
        ("word", "clock = \"fast\"\n", "clock"),
        ("capital", "Mode = \"production\"\n", "Mode"),
        ("table", "[Listen]\nport = 1\n", "Listen"),
        ("empty", "\"\" = 1\n", "\"\""),
    ];
    for (name, text, setting) in cases {
        let config = file(name, text)?;
        let refusal = read(&json!({ "config": config }), &[]).err().ok_or(name)?;
        let (refused, source, change) = named(&refusal).ok_or(name)?;
        assert_eq!(
            (refused.as_str(), source.as_str()),
            (setting, "file"),
            "{name}"
        );
        if name == "kind" {
            assert!(change.contains("an integer from 0 to 65535"), "{change}");
        }
        if name == "adress" {
            assert!(change.contains("`listen.port`"), "{change}");
        }
    }
    Ok(())
}

/// A file that is missing, or no TOML, is refused naming `config`, from the line.
///
/// Scenario: `--config` naming a path where nothing is; then a file holding `port = = 1`.
///
/// Expected behavior:
/// - each is `settings_refused` naming `config` from `flag`;
/// - the second's change says the file is no TOML document.
#[test]
fn a_missing_file_or_one_that_is_no_toml_is_refused_naming_config() -> Result<(), Failed> {
    let missing = read(&json!({ "config": "/nonexistent/munus.toml" }), &[])
        .err()
        .ok_or("a refusal")?;
    let (setting, source, _) = named(&missing).ok_or("settings_refused")?;
    assert_eq!((setting.as_str(), source.as_str()), ("config", "flag"));
    let config = file("garbled", "port = = 1\n")?;
    let garbled = read(&json!({ "config": config }), &[])
        .err()
        .ok_or("a refusal")?;
    let (setting, source, change) = named(&garbled).ok_or("settings_refused")?;
    assert_eq!((setting.as_str(), source.as_str()), ("config", "flag"));
    assert!(change.contains("no TOML document"), "{change}");
    Ok(())
}

/// A workload token's file the server cannot read, or one that holds no token, is refused; one that
/// holds a token passes; a migration, which rings no door, holds none of the three.
///
/// Scenario: `MUNUS_DOORS_TOKEN` naming a file that does not exist, one that holds white space
/// alone, and one that holds a token, each in a folder of its own, checked as `serve` checks it,
/// then as `migrate` does.
///
/// Expected behavior:
/// - as `serve` checks them, the first two are `settings_refused` naming `doors.token` from
///   `environment`, and the third passes;
/// - as `migrate` checks them, all three pass.
#[test]
fn a_token_s_file_that_cannot_be_read_is_refused() -> Result<(), Failed> {
    let blank = file("token-blank", " \n")?;
    let held = file("token-held", "tok-1\n")?;
    let missing = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("settings-token-missing/token");
    let readable = |path: &str, reading: Reading| -> Result<Option<(String, String)>, Failed> {
        let settings = read(&json!({}), &[("MUNUS_DOORS_TOKEN", path)])
            .map_err(|refusal| format!("the settings were refused: {refusal:?}"))?;
        Ok(match settings.readable(None, reading) {
            Ok(()) => None,
            Err(refusal) => named(&refusal).map(|(setting, source, _)| (setting, source)),
        })
    };
    let paths = [missing.to_string_lossy().into_owned(), blank, held];

    let served: Vec<_> = (paths.iter())
        .map(|path| readable(path, Reading::Serving))
        .collect::<Result<_, _>>()?;
    let migrated: Vec<_> = (paths.iter())
        .map(|path| readable(path, Reading::Migrating))
        .collect::<Result<_, _>>()?;

    let refused = Some(("doors.token".to_owned(), "environment".to_owned()));
    assert_eq!(served, [refused.clone(), refused, None]);
    assert_eq!(migrated, [None, None, None]);
    Ok(())
}
