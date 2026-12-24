// SPDX-License-Identifier: Apache-2.0
//! The settings' layers with no file, a variable of another kind, each rule of the check, the
//! table's defaults, each setting's entry, the ranges a door's bell may reach and A2A's settings, one case each; the file's cases are the program's tests (`tests/cli/settings.rs`).

use std::ffi::OsString;

use serde_json::{Map, Value, json};
use wire::Refusal;

use super::{Layers, Mode, SETTINGS, Settings, Source};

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

/// A2A's port, where none is given, is the one after the API's, and any free one where that is
/// `0` or has none after it.
///
/// Scenario: the port read for `listen.port` 7117, 7200, 0 and 65535; and for 7200 with
/// `MUNUS_A2A_PORT=9000`; then in production at 7200.
///
/// Expected behavior:
/// - it is 7118, 7201, 0 and 0, each from `default`;
/// - the one given is 9000, from `environment`, and production's own 7118, from `mode`.
#[test]
fn a2a_s_port_is_the_one_after_the_api_s() {
    let port = |options: Value, variables: &[(&str, &str)]| {
        let settings = read(&options, variables).unwrap();
        let port = settings.value("a2a.port").and_then(Value::as_u64);
        (port, settings.source("a2a.port"))
    };

    let came = [7_117, 7_200, 0, 65_535].map(|port_of| port(json!({ "port": port_of }), &[]));
    let given = port(json!({ "port": 7_200 }), &[("MUNUS_A2A_PORT", "9000")]);
    let production = port(json!({ "mode": "production", "port": 7_200 }), &[]);

    let after = [7_118, 7_201, 0, 0].map(|port| (Some(port), Some(Source::Default)));
    assert_eq!(came, after);
    assert_eq!(given, (Some(9_000), Some(Source::Environment)));
    assert_eq!(production, (Some(7_118), Some(Source::Mode)));
}

/// Each setting of A2A takes what its kind says and refuses the rest, naming itself.
///
/// Scenario: for each, values its variable gives: addresses with and without a port and a path,
/// one of IPv6; then with another scheme, no host, a user, a query, a fragment, a space, a port
/// past the last, an unclosed bracket; callers as a table, an empty one, one that gives a
/// principal twice, a seat with no key, and a list; a root with and without a `/`; and words for
/// whether cards are for anyone.
///
/// Expected behavior:
/// - each of the first is taken, and each of the others is `settings_refused` naming its setting
///   from `environment`.
#[test]
fn each_setting_of_a2a_takes_what_its_kind_says() {
    let taken = |variable: &str, value: &str| match read(&json!({}), &[(variable, value)]) {
        Ok(_) => Ok(()),
        Err(refusal) => {
            let (setting, source, _) = named(&refusal);
            Err((setting, source))
        }
    };
    let cases: [(&str, &str, &[&str], &[&str]); 4] = [
        (
            "MUNUS_A2A_PUBLIC_URL",
            "a2a.public_url",
            &[
                "https://agents.example",
                "http://127.0.0.1:7118",
                "https://agents.example:8443/munus/",
                "http://[::1]:7118",
            ],
            &[
                "agents.example",
                "ftp://agents.example",
                "https://",
                "https:///a2a",
                "https://ana@agents.example",
                "https://agents.example?x=1",
                "https://agents.example/#a",
                "https://agents example",
                "https://agents.example:65536",
                "https://[::1",
                "https://::1",
            ],
        ),
        (
            "MUNUS_A2A_CALLERS",
            "a2a.callers",
            &[r#"{"app:agent:7":"client/7"}"#, "{}"],
            &[
                r#"{"app:agent:7":"client/7","app:agent:7":"client/8"}"#,
                r#"{"app:agent:7":"client"}"#,
                r#"{"":"client/7"}"#,
                r#"["client/7"]"#,
            ],
        ),
        (
            "MUNUS_A2A_ROOT",
            "a2a.root",
            &["agent/desk", "review/cases/7"],
            &["agent", "/desk", "agent/"],
        ),
        (
            "MUNUS_A2A_PUBLIC_CARDS",
            "a2a.public_cards",
            &["true", "false"],
            &["yes", "1", ""],
        ),
    ];

    for (variable, setting, takes, refuses) in cases {
        for value in takes {
            assert_eq!(taken(variable, value), Ok(()), "{value}");
        }
        for value in refuses {
            let refused = Err((setting.to_owned(), "environment".to_owned()));
            assert_eq!(taken(variable, value), refused, "{value}");
        }
    }
}

/// Production serves A2A only where its address is named, and refuses a setting of A2A's that
/// would then do nothing; and A2A never takes the API's port.
///
/// Scenario: production's settings with nothing of A2A's; with the address; with each other setting
/// alone, and beside the address; and, in development, `a2a.port` given the API's own port, and both
/// given `0`.
///
/// Expected behavior:
/// - A2A is served with the address, and not without;
/// - each other setting alone breaks a rule, named, and none does beside the address;
/// - the API's own port breaks one, named `a2a.port`, and `0` twice breaks none.
#[test]
fn production_serves_a2a_only_at_the_address_it_names() {
    let broken = |options: Value, variables: &[(&str, &str)]| {
        let settings = read(&options, variables).unwrap();
        (
            settings.serves_a2a(),
            super::a2a::broken(&settings).map(|(path, _)| path),
        )
    };
    let production = json!({ "mode": "production" });
    let url = ("MUNUS_A2A_PUBLIC_URL", "https://agents.example");
    let others = [
        (("MUNUS_A2A_PORT", "7118"), "a2a.port"),
        (("MUNUS_A2A_CALLERS", "{}"), "a2a.callers"),
        (("MUNUS_A2A_ROOT", "agent/desk"), "a2a.root"),
        (("MUNUS_A2A_PUBLIC_CARDS", "true"), "a2a.public_cards"),
    ];

    assert_eq!(broken(production.clone(), &[]), (false, None));
    assert_eq!(broken(production.clone(), &[url]), (true, None));
    for (other, path) in others {
        assert_eq!(broken(production.clone(), &[other]), (false, Some(path)));
        assert_eq!(broken(production.clone(), &[url, other]), (true, None));
    }
    let same = [("MUNUS_A2A_PORT", "7200")];
    let free = [("MUNUS_A2A_PORT", "0")];
    assert_eq!(
        broken(json!({ "port": 7_200 }), &same),
        (true, Some("a2a.port"))
    );
    assert_eq!(broken(json!({ "port": 0 }), &free), (true, None));
}

/// Each setting's entry is its row of the table: its path, what it takes, what it says and its
/// variable, with its default, production's and its option where it has them.
///
/// Scenario: the entries `described()` gives, beside the table; and the entries of `listen.port`,
/// with a default and an option; `listen.address`, with production's default and no option; `store.kind`,
/// whose option gives it a value of its own; and `store.url`, with none of the three.
///
/// Expected behavior:
/// - the entries' names are the table's paths, in its order;
/// - each of the four entries is asserted whole, its `takes` and `meaning` the table's own.
#[test]
fn each_setting_s_entry_is_its_row_of_the_table() {
    let entries = super::schema::described().unwrap();
    let row = |path: &str| {
        SETTINGS
            .iter()
            .find(|setting| setting.path == path)
            .unwrap()
    };
    let entry = |path: &str| {
        let entry = entries.iter().find(|entry| entry.name() == path).unwrap();
        serde_json::to_value(entry).unwrap()
    };
    let names: Vec<&str> = entries.iter().map(wire::SettingEntry::name).collect();
    let paths: Vec<&str> = SETTINGS.iter().map(|setting| setting.path).collect();

    assert_eq!(names, paths);
    assert_eq!(
        entry("listen.port"),
        json!({
            "name": "listen.port", "takes": row("listen.port").kind.takes(),
            "meaning": row("listen.port").about, "default": "7117",
            "variable": "MUNUS_LISTEN_PORT", "option": "--port"
        })
    );
    assert_eq!(
        entry("listen.address"),
        json!({
            "name": "listen.address", "takes": row("listen.address").kind.takes(),
            "meaning": row("listen.address").about, "default": "127.0.0.1", "production": "0.0.0.0",
            "variable": "MUNUS_LISTEN_ADDRESS"
        })
    );
    assert_eq!(
        entry("store.kind"),
        json!({
            "name": "store.kind", "takes": row("store.kind").kind.takes(),
            "meaning": row("store.kind").about, "default": "memory",
            "variable": "MUNUS_STORE_KIND", "option": "--data, which gives it `directory`"
        })
    );
    assert_eq!(
        entry("store.url"),
        json!({
            "name": "store.url", "takes": row("store.url").kind.takes(),
            "meaning": row("store.url").about, "variable": "MUNUS_STORE_URL"
        })
    );
}
