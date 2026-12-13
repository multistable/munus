// SPDX-License-Identifier: Apache-2.0
//! The settings' layers with no file, a variable of another kind, each rule of the check, the
//! table's defaults and the ranges a door's bell may reach, one case each; the file's cases are the program's tests (`tests/cli/settings.rs`).

use std::ffi::OsString;

use serde_json::{Map, Value, json};
use wire::Refusal;

use super::{Layers, Mode, Settings, Source};

/// Returns the settings that `options` and the variables `variables` give, with no working
/// directory.
fn read(options: &Value, variables: &[(&str, &str)]) -> Result<Settings, Box<Refusal>> {
    let options: Map<String, Value> = serde_json::from_value(options.clone()).unwrap();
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

/// Returns the refusal's setting, source and change.
fn named(refusal: &Refusal) -> (String, String, String) {
    let detail = |key: &str| refusal.details()[key].as_str().unwrap().to_owned();
    assert_eq!(
        *refusal.reason(),
        wire::Open::Known(wire::Reason::SettingsRefused)
    );
    (detail("setting"), detail("source"), detail("change"))
}

/// Each layer but the file is over the one before: a default, production's own, a variable, the
/// line.
///
/// Scenario: the port read with nothing given, with `MUNUS_LISTEN_PORT=2`, then with it and
/// `--port 3`; the address read in production, then with `MUNUS_LISTEN_ADDRESS=10.0.0.1`.
///
/// Expected behavior:
/// - the port is `7117` from `default`, `2` from `environment`, `3` from `flag`;
/// - production's address is `0.0.0.0` from `mode`, then `10.0.0.1` from `environment`.
#[test]
fn each_layer_but_the_file_is_over_the_one_before() {
    let port = |options: Value, variables: &[(&str, &str)]| {
        let settings = read(&options, variables).unwrap();
        (settings.port(), settings.source("listen.port").unwrap())
    };
    let variable = [("MUNUS_LISTEN_PORT", "2")];
    let address = |variables: &[(&str, &str)]| {
        let settings = read(&json!({ "mode": "production" }), variables).unwrap();
        let held = settings.text("listen.address").unwrap().to_owned();
        (
            settings.mode(),
            held,
            settings.source("listen.address").unwrap(),
        )
    };

    assert_eq!(port(json!({}), &[]), (7117, Source::Default));
    assert_eq!(port(json!({}), &variable), (2, Source::Environment));
    assert_eq!(port(json!({ "port": 3 }), &variable), (3, Source::Flag));
    assert_eq!(
        address(&[]),
        (Mode::Production, "0.0.0.0".to_owned(), Source::Mode)
    );
    assert_eq!(
        address(&[("MUNUS_LISTEN_ADDRESS", "10.0.0.1")]),
        (Mode::Production, "10.0.0.1".to_owned(), Source::Environment)
    );
}

/// A variable of another kind than its setting takes is refused, naming the setting and the
/// variable.
///
/// Scenario: `MUNUS_LISTEN_PORT=seven`.
///
/// Expected behavior:
/// - `settings_refused` naming `listen.port` from `environment`, its change naming
///   `MUNUS_LISTEN_PORT`.
#[test]
fn a_variable_of_another_kind_is_refused() {
    let refusal = read(&json!({}), &[("MUNUS_LISTEN_PORT", "seven")]).unwrap_err();
    let (setting, source, change) = named(&refusal);
    assert_eq!(
        (setting.as_str(), source.as_str()),
        ("listen.port", "environment")
    );
    assert!(change.contains("MUNUS_LISTEN_PORT"), "{change}");
}

/// Each rule of the check refuses the setting that breaks it, with where its value came from;
/// the defaults pass.
///
/// Scenario: the defaults; development at `0.0.0.0` by a variable; a directory store with no
/// directory, by a variable; a memory store given a directory by a variable; production on a
/// held clock with a directory store; production in memory; and production with a directory
/// store on the system's clock.
///
/// Expected behavior:
/// - the defaults pass;
/// - each other is `settings_refused` naming, in order, `listen.address` from `environment`,
///   `store.data` from `default`, `store.data` from `environment`, `clock` from `flag`,
///   `store.kind` from `default` and `identity.kind` from `default`.
#[test]
fn each_rule_of_the_check_refuses_the_setting_that_breaks_it() {
    let checked = |options: Value, variables: &[(&str, &str)]| {
        read(&options, variables)
            .unwrap()
            .check()
            .map_err(|refusal| {
                let (setting, source, _) = named(&refusal);
                (setting, source)
            })
    };
    let refused = |setting: &str, source: &str| Err((setting.to_owned(), source.to_owned()));
    let production = json!({ "mode": "production", "data": "kept" });

    assert_eq!(checked(json!({}), &[]), Ok(()));
    assert_eq!(
        checked(json!({}), &[("MUNUS_LISTEN_ADDRESS", "0.0.0.0")]),
        refused("listen.address", "environment")
    );
    assert_eq!(
        checked(json!({}), &[("MUNUS_STORE_KIND", "directory")]),
        refused("store.data", "default")
    );
    assert_eq!(
        checked(json!({}), &[("MUNUS_STORE_DATA", "kept")]),
        refused("store.data", "environment")
    );
    let mut held = production.clone();
    held["clock"] = json!("held");
    assert_eq!(checked(held, &[]), refused("clock", "flag"));
    assert_eq!(
        checked(json!({ "mode": "production" }), &[]),
        refused("store.kind", "default")
    );
    assert_eq!(
        checked(production, &[]),
        refused("identity.kind", "default")
    );
}

/// The table's defaults are the ones the start and its leaf give.
///
/// Scenario: the defaults read with nothing given.
///
/// Expected behavior:
/// - the port is `serve::PORT`, the address `serve::LOOPBACK`, and the mode development.
#[test]
fn the_table_s_defaults_are_the_start_s() {
    let settings = read(&json!({}), &[]).unwrap();
    assert_eq!(settings.port(), crate::serve::PORT);
    assert_eq!(
        settings.text("listen.address"),
        Some(crate::serve::LOOPBACK.to_string().as_str())
    );
    assert_eq!(settings.mode(), Mode::Development);
}

/// The ranges a door's bell may reach are this machine's in development, none in production, and
/// what a variable names as JSON; a text that is no address or range, or a list past the cap, is
/// refused.
///
/// Scenario: the defaults in development and in production; `MUNUS_DOORS_ALLOW` naming
/// `10.0.0.0/8`, `127.0.0.1` and `fd00::/8`; and naming, each alone, `10.0.0.0/33`, `ten`,
/// `10.0.0.0/+8`, `10.0.0.0/8` as a bare text and not a list, and 33 addresses; and
/// `MUNUS_DOORS_TOKEN` naming a file.
///
/// Expected behavior:
/// - development allows `127.0.0.1`, production nothing, and the variable its three, in order;
/// - each other value is `settings_refused` naming `doors.allow` from `environment`;
/// - the token's file is the variable's.
#[test]
fn the_ranges_a_bell_may_reach_are_read_and_a_text_that_is_none_is_refused() {
    let allowed = |options: Value, variables: &[(&str, &str)]| {
        read(&options, variables).map(|settings| settings.allowed())
    };
    let many = format!(
        "[{}]",
        (0..33)
            .map(|n| format!("\"10.0.0.{n}\""))
            .collect::<Vec<_>>()
            .join(",")
    );

    assert_eq!(allowed(json!({}), &[]).unwrap(), ["127.0.0.1"]);
    assert_eq!(
        allowed(json!({ "mode": "production" }), &[]).unwrap(),
        Vec::<String>::new()
    );
    assert_eq!(
        allowed(
            json!({}),
            &[(
                "MUNUS_DOORS_ALLOW",
                r#"["10.0.0.0/8","127.0.0.1","fd00::/8"]"#
            )]
        )
        .unwrap(),
        ["10.0.0.0/8", "127.0.0.1", "fd00::/8"]
    );
    for refused in [
        r#"["10.0.0.0/33"]"#,
        r#"["ten"]"#,
        r#"["10.0.0.0/+8"]"#,
        "10.0.0.0/8",
        many.as_str(),
    ] {
        let refusal = read(&json!({}), &[("MUNUS_DOORS_ALLOW", refused)]).unwrap_err();
        let (setting, source, _) = named(&refusal);
        assert_eq!(
            (setting.as_str(), source.as_str()),
            ("doors.allow", "environment"),
            "{refused}"
        );
    }
    let token = read(&json!({}), &[("MUNUS_DOORS_TOKEN", "/var/run/token")]).unwrap();
    assert_eq!(token.text("doors.token"), Some("/var/run/token"));
}
