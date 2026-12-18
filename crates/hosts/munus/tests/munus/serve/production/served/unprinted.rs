// SPDX-License-Identifier: Apache-2.0
//! A secret written in the wrong place: where the command that prints it goes, where the file that
//! holds it goes, or inside a server's address. What the program then prints names the setting, and
//! never holds the secret; nor does the line a server writes as it starts.

use super::{Place, holds_none, leaf};
use crate::serve::running::Running;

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
/// is shown with no user, no password, no query and no fragment, even where these hold an `@`, and a
/// text that is none is never shown.
///
/// Scenario: a text the run makes, as the password and in the query of one issuer's `jwks`; as the
/// whole `jwks` of another; and after an email address, in the query of a third's, and in the
/// fragment of a fourth's; all in `MUNUS_IDENTITY_ISSUERS`, to `munus config show`.
///
/// Expected behavior:
/// - the first `jwks` is shown `https://(hidden)@keys.example/k?(hidden)`, the second
///   `(hidden: no URL)`, the third `https://keys.example/k?(hidden)`, the fourth
///   `https://keys.example/k#(hidden)`, and the rest of each issuer as it was set;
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
        {
            "issuer": "three",
            "jwks": format!("https://keys.example/k?client=me@corp.example&secret={planted}"),
            "audience": "munus",
            "prefix": "three",
        },
        {
            "issuer": "four",
            "jwks": format!("https://keys.example/k#me@corp.example&{planted}"),
            "audience": "munus",
            "prefix": "four",
        },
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
            {
                "issuer": "three",
                "jwks": "https://keys.example/k?(hidden)",
                "audience": "munus",
                "prefix": "three",
            },
            {
                "issuer": "four",
                "jwks": "https://keys.example/k#(hidden)",
                "audience": "munus",
                "prefix": "four",
            },
        ]),
        "{}",
        shown.line
    );
    holds_none(&[&shown.streams], &[&planted]);
}

/// A secret written as another setting of the command line is in nothing the program prints: the
/// refusal says how long a text is, or gives an address's scheme, host and port, and says of what
/// else it holds only that it is there.
///
/// Scenario: a text the run makes, under `munus describe grant`, as `MUNUS_SERVER`; as the password
/// of an address there, alone and after an `@` of its own; in the query of one, alone and after an
/// email address; after one in a fragment; as a path; as a path with a query holding an `@` before
/// it; as the profile's `server`; as `MUNUS_OUTPUT`; as `MUNUS_PROFILE`; and, forty times over, as
/// `MUNUS_SPACE`.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, its value what it is in words, or the address's scheme, host
///   and port, `(hidden)` before them where it held a password, and after them in place of a path
///   that is not `/` alone, of a query and of a fragment;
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
            "http://127.0.0.1:1/?(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/?user=me@corp.example&token={planted}"),
            "http://127.0.0.1:1/?(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1#me@corp.example&{planted}"),
            "http://127.0.0.1:1#(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/{planted}"),
            "http://127.0.0.1:1/(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/x?a=b@{planted}"),
            "http://127.0.0.1:1/(hidden)?(hidden)".to_owned(),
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

/// A secret written in an issuer's addresses is not in the line a server writes as it starts, which
/// gives them as `config show` does.
///
/// Scenario: a text the run makes, as the password in the `issuer` of a production server's one
/// issuer, and in the query of its `jwks`; the server started on those settings.
///
/// Expected behavior:
/// - `server.ready` gives the issuer `https://(hidden)@platform.example/auth`, its `jwks`
///   `http://127.0.0.1:1/auth/jwks.json?(hidden)`, and its audience and prefix as they were set;
/// - the text is in nothing the server printed.
#[test]
fn a_secret_written_in_an_issuer_s_address_is_not_in_the_start_s_line() {
    let place = Place::made("unprinted-start");
    let planted = format!("planted{}", std::process::id());
    let data = place.path().join("data");
    let text = format!(
        "mode = \"production\"\nowner = \"pl:operator:7\"\n[listen]\naddress = \"127.0.0.1\"\nport = 0\n[store]\nkind = \"directory\"\ndata = \"{}\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://me:{planted}@platform.example/auth\"\njwks = \"http://127.0.0.1:1/auth/jwks.json?t={planted}\"\naudience = \"munus-dev\"\nprefix = \"pl\"\n",
        data.display()
    );
    std::fs::write(place.path().join("munus.toml"), text).unwrap();

    let running = Running::start_in(place.path(), &["--config", "munus.toml"]);
    let ready = running.ready().unwrap();

    assert_eq!(ready["event"], "server.ready", "{ready}");
    assert_eq!(
        ready["issuers"],
        serde_json::json!([{
            "issuer": "https://(hidden)@platform.example/auth",
            "jwks": "http://127.0.0.1:1/auth/jwks.json?(hidden)",
            "audience": "munus-dev",
            "prefix": "pl",
        }]),
        "{ready}"
    );
    holds_none(&[&ready.to_string(), &running.err()], &[&planted]);
}
