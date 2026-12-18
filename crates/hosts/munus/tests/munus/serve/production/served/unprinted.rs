// SPDX-License-Identifier: Apache-2.0
//! A secret written in the wrong place: where the command that prints it goes, where the file that
//! holds it goes, or inside a server's address. What the program then prints names the setting, and
//! never holds the secret.

use super::{Place, holds_none, leaf};

/// A credential written in the profile where its command goes is in nothing the program prints,
/// whatever it looks like: the refusal names the profile's setting and says that the first word
/// must be a program, and `config show` names the setting.
///
/// Scenario: no server running, and a profile naming one whose `credential` is a list of one word:
/// first a text the run makes; then that text with a `/` inside, as a path has; then the same, longer
/// than a file's name may be. For each, `munus register`, then `munus config show`.
///
/// Expected behavior:
/// - each `register` is refused `credential_unusable`, its source `credential`, saying that the
///   first word of `credential`, in the profile's file, names no program and must be one;
/// - each `config show` gives `credential`, from the file;
/// - the text the run made is in no output.
#[test]
fn a_credential_written_where_its_command_goes_is_never_printed() {
    let place = Place::made("unprinted");
    let planted = format!("planted{}", std::process::id());
    let written = [
        planted.clone(),
        format!("{planted}/{planted}"),
        planted.repeat(60),
    ];

    let profile = place.path().join("profile/munus/profile.toml");

    let mut printed = Vec::new();
    for word in &written {
        let text = format!("server = \"http://127.0.0.1:1\"\ncredential = [\"{word}\"]\n");
        std::fs::write(&profile, text).unwrap();
        let refused = leaf(&place, "ana", &["register"], &[]);
        let shown = leaf(&place, "ana", &["config", "show"], &[]);

        let error = &refused.line["error"];
        assert_eq!(error["reason"], "credential_unusable", "{}", refused.line);
        assert_eq!(error["details"]["source"], "credential");
        let why = error["details"]["why"].as_str().unwrap();
        let file: String = profile.to_string_lossy().chars().take(100).collect();
        assert!(
            why.starts_with(&format!("the first word of `credential` in `{file}")),
            "{why}"
        );
        assert!(
            why.ends_with("` names no program: it must be one, by its path or its name on `PATH`, and never the credential itself"),
            "{why}"
        );
        assert_eq!(
            shown.line["result"]["profile"]["credential"],
            serde_json::json!({ "value": "credential", "source": "file" }),
            "{}",
            shown.line
        );
        printed.extend([refused.streams, shown.streams]);
    }

    let printed: Vec<&str> = printed.iter().map(String::as_str).collect();
    holds_none(&printed, &[&planted]);
}

/// A secret written where the file that holds it goes is in nothing the program prints, which says
/// why it hides what was set; a path that names a file is shown as it is.
///
/// Scenario: a text the run makes, given as `MUNUS_DOORS_TOKEN` and `MUNUS_STORE_PASSWORD_FILE` to
/// `munus config show`, and as `--agent-token` to `munus front`. Then `munus config show` with
/// `MUNUS_DOORS_TOKEN` naming a file that is there.
///
/// Expected behavior:
/// - the two settings are shown `(hidden: no such file here)`, each from `environment`;
/// - the front is refused `agent_unfit`, naming `--agent-token`;
/// - the text is not in the first output, nor in the front's refusal, whose line repeats its own
///   arguments beside it;
/// - the path that names a file is shown.
#[test]
fn a_secret_written_where_its_file_goes_is_never_printed() {
    let place = Place::made("unprinted-files");
    let planted = format!("planted{}", std::process::id());
    let kept = place.path().join("token");
    std::fs::write(&kept, "held\n").unwrap();
    let kept = kept.to_string_lossy().into_owned();
    let show = ["config", "show"];
    let front = [
        "front",
        "http://127.0.0.1:1/card",
        "--state",
        "front.state",
        "--agent-token",
        &planted,
    ];

    let written = [
        ("MUNUS_DOORS_TOKEN", planted.as_str()),
        ("MUNUS_STORE_PASSWORD_FILE", planted.as_str()),
    ];
    let shown = leaf(&place, "ana", &show, &written);
    let fronted = leaf(&place, "ana", &front, &[]);
    let there = leaf(&place, "ana", &show, &[("MUNUS_DOORS_TOKEN", &kept)]);

    for setting in ["doors.token", "store.password_file"] {
        assert_eq!(
            shown.line["result"]["config"][setting],
            serde_json::json!({ "value": "(hidden: no such file here)", "source": "environment" }),
            "{}",
            shown.line
        );
    }
    let error = &fronted.line["error"];
    assert_eq!(error["reason"], "agent_unfit", "{}", fronted.line);
    assert_eq!(error["details"]["named"], "--agent-token");
    holds_none(&[&shown.streams, &error.to_string()], &[&planted]);
    assert_eq!(
        there.line["result"]["config"]["doors.token"]["value"],
        kept.as_str()
    );
}

/// A secret written in the address of an issuer's keys is in nothing the program prints: an address
/// is shown with no user, no password and no query, and a text that is none is never shown.
///
/// Scenario: a text the run makes, as the password and in the query of one issuer's `jwks`, and as
/// the whole `jwks` of another, both in `MUNUS_IDENTITY_ISSUERS`, to `munus config show`.
///
/// Expected behavior:
/// - the first `jwks` is shown `https://(hidden)@keys.example/k?(hidden)`, the second
///   `(hidden: no URL)`, and the rest of each issuer as it was set;
/// - the text is not in the output.
#[test]
fn a_secret_written_in_an_address_is_never_printed() {
    let place = Place::made("unprinted-addresses");
    let planted = format!("planted{}", std::process::id());
    let issuers = serde_json::json!([
        {
            "issuer": "https://one.example",
            "jwks": format!("https://me:{planted}@keys.example/k?t={planted}"),
            "audience": "munus",
            "prefix": "one",
        },
        { "issuer": "two", "jwks": &planted, "audience": "munus", "prefix": "two" },
    ])
    .to_string();

    let shown = leaf(
        &place,
        "ana",
        &["config", "show"],
        &[("MUNUS_IDENTITY_ISSUERS", &issuers)],
    );
    assert_eq!(
        shown.line["result"]["config"]["identity.issuers"]["value"],
        serde_json::json!([
            {
                "issuer": "https://one.example",
                "jwks": "https://(hidden)@keys.example/k?(hidden)",
                "audience": "munus",
                "prefix": "one",
            },
            { "issuer": "two", "jwks": "(hidden: no URL)", "audience": "munus", "prefix": "two" },
        ]),
        "{}",
        shown.line
    );
    holds_none(&[&shown.streams], &[&planted]);
}

/// A secret written as another setting of the command line is in nothing the program prints: the
/// refusal says how long a text is, or gives an address's scheme, host and port alone.
///
/// Scenario: a text the run makes, under `munus describe grant`, as `MUNUS_SERVER`; as the password
/// of an address there, alone and after an `@` of its own; in the query of one; as the profile's
/// `server`; as `MUNUS_OUTPUT`; as `MUNUS_PROFILE`; and, forty times over, as `MUNUS_SPACE`.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, its value what it is in words, or the address's scheme, host
///   and port, `(hidden)` before them where it held a password;
/// - the text is in no output.
#[test]
fn a_secret_written_as_another_setting_is_never_printed() {
    let place = Place::made("unprinted-settings");
    let planted = format!("planted{}", std::process::id());
    let length = |text: &str| format!("a text of {} characters", text.chars().count());
    let no_url = "a text that is no URL".to_owned();
    let hidden = "http://(hidden)@127.0.0.1:1".to_owned();
    let long = planted.repeat(40);
    let cases = [
        ("MUNUS_SERVER", planted.clone(), no_url.clone()),
        (
            "MUNUS_SERVER",
            format!("http://me:{planted}@127.0.0.1:1"),
            hidden.clone(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://me:p@{planted}@127.0.0.1:1"),
            hidden,
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/?t={planted}"),
            "http://127.0.0.1:1".to_owned(),
        ),
        ("MUNUS_OUTPUT", planted.clone(), length(&planted)),
        (
            "MUNUS_PROFILE",
            planted.clone(),
            "a path to no file that this user can read".to_owned(),
        ),
        ("MUNUS_SPACE", long.clone(), length(&long)),
    ];
    let describe = ["describe", "grant"];

    let mut came: Vec<_> = (cases.iter())
        .map(|(variable, written, shown)| {
            let said = leaf(&place, "ana", &describe, &[(variable, written)]);
            (said, shown.as_str())
        })
        .collect();
    let profile = place.path().join("profile/munus/profile.toml");
    std::fs::write(profile, format!("server = \"{planted}\"\n")).unwrap();
    came.push((leaf(&place, "ana", &describe, &[]), &no_url));

    for (said, shown) in &came {
        let error = &said.line["error"];
        assert_eq!(error["reason"], "invalid_setting", "{}", said.line);
        assert_eq!(error["details"]["value"], *shown, "{}", said.line);
        holds_none(&[&said.streams], &[&planted]);
    }
}
