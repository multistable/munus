// SPDX-License-Identifier: Apache-2.0
//! A secret written in the wrong place: where the command that prints it goes, where the file that
//! holds it goes, or inside a server's address. What the program then prints names the setting, and
//! never holds the secret; nor does the line a server writes as it starts.

use serde_json::{Value, json};

use super::{Issuer, Place, holds_none, leaf, now, served};
use crate::serve::running::Running;

/// A credential written in the profile where its command goes is in nothing the program prints,
/// whatever it looks like: the refusal names the profile's setting and says that the first word
/// must be a program, and `config show` names the setting.
///
/// Scenario: no server running, and a profile naming one whose `credential` is a list of one word:
/// first a text the run makes; then that text with a `/` inside, as a path has; then the same,
/// longer than a file's name may be. For each, `munus register --role agent`, then `munus config
/// show`.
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
        let refused = leaf(&place, "ana", &["register", "--role", "agent"], &[]);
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
        "--role",
        "agent",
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
/// is shown with no user, no password, no query and no fragment, and by its scheme alone where an
/// `@` follows a query's `?` or a fragment's `#`, or where the rest reads as no URL; a text that is
/// none is never shown.
///
/// Scenario: a text the run makes, as the password and in the query of one issuer's `jwks`; as the
/// whole `jwks` of another; and after an email address, in the query of a third's, and in the
/// fragment of a fourth's; and as the password of a fifth's `issuer`, whose port is past 65535; all
/// in `MUNUS_IDENTITY_ISSUERS`, to `munus config show`.
///
/// Expected behavior:
/// - the first `jwks` is shown `https://(hidden)@keys.example/k?(hidden)`, the second
///   `(hidden: no URL)`, the third and the fourth `https://(hidden)`, the fifth's `issuer`
///   `https://(hidden)`, and the rest of each issuer as it was set;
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
        {
            "issuer": format!("https://me:{planted}@five.example:65536"),
            "jwks": "https://keys.example/k",
            "audience": "munus",
            "prefix": "five",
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
                "jwks": "https://(hidden)",
                "audience": "munus",
                "prefix": "three",
            },
            {
                "issuer": "four",
                "jwks": "https://(hidden)",
                "audience": "munus",
                "prefix": "four",
            },
            {
                "issuer": "https://(hidden)",
                "jwks": "https://keys.example/k",
                "audience": "munus",
                "prefix": "five",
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
/// it; after a path's `@`, with no user, the path begun by `/` and then by `\`; as the profile's
/// `server`; as `MUNUS_OUTPUT`; as
/// `MUNUS_PROFILE`; and, forty times over, as `MUNUS_SPACE`.
///
/// Expected behavior:
/// - each is refused `invalid_setting`, its value what it is in words, or the address's scheme, host
///   and port, `(hidden)` before them where it held a password, and after them in place of a path
///   that is not `/` alone, of a query and of a fragment; or its scheme alone, `http://(hidden)`,
///   where an `@` follows a query's `?` or a fragment's `#`, or a `/` comes before an `@`;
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
            "http://(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1#me@corp.example&{planted}"),
            "http://(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/{planted}"),
            "http://127.0.0.1:1/(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/x?a=b@{planted}"),
            "http://(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1/p@{planted}"),
            "http://(hidden)".to_owned(),
        ),
        (
            "MUNUS_SERVER",
            format!("http://127.0.0.1:1\\p@{planted}"),
            "http://(hidden)".to_owned(),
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
/// Scenario: a text the run makes, as the password in the `issuer` of a production server's first
/// issuer, and in the query of its `jwks`; after `pass#` in the password of the second's `issuer`,
/// and after `pass?` in the third's; the server started on those settings.
///
/// Expected behavior:
/// - `server.ready` gives the first issuer `https://(hidden)@platform.example/auth`, its `jwks`
///   `http://127.0.0.1:1/auth/jwks.json?(hidden)`, and its audience and prefix as they were set;
///   the second and the third `https://(hidden)`, and the rest of each as it was set;
/// - the text is in nothing the server printed.
#[test]
fn a_secret_written_in_an_issuer_s_address_is_not_in_the_start_s_line() {
    let place = Place::made("unprinted-start");
    let planted = format!("planted{}", std::process::id());
    let data = place.path().join("data");
    let marked = |mark: &str, prefix: &str| {
        let user = format!("me:pass{mark}{planted}");
        format!(
            "[[identity.issuers]]\nissuer = \"https://{user}@platform.example/auth\"\njwks = \"http://127.0.0.1:1/auth/jwks.json\"\naudience = \"munus-dev\"\nprefix = \"{prefix}\"\n"
        )
    };
    let marked = format!("{}{}", marked("#", "pa"), marked("?", "pb"));
    let text = format!(
        "mode = \"production\"\nowner = \"pl:operator:7\"\n[listen]\naddress = \"127.0.0.1\"\nport = 0\n[store]\nkind = \"directory\"\ndata = \"{}\"\n[identity]\nkind = \"oidc\"\n[[identity.issuers]]\nissuer = \"https://me:{planted}@platform.example/auth\"\njwks = \"http://127.0.0.1:1/auth/jwks.json?t={planted}\"\naudience = \"munus-dev\"\nprefix = \"pl\"\n{marked}",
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
        }, {
            "issuer": "https://(hidden)",
            "jwks": "http://127.0.0.1:1/auth/jwks.json",
            "audience": "munus-dev",
            "prefix": "pa",
        }, {
            "issuer": "https://(hidden)",
            "jwks": "http://127.0.0.1:1/auth/jwks.json",
            "audience": "munus-dev",
            "prefix": "pb",
        }]),
        "{ready}"
    );
    holds_none(&[&ready.to_string(), &running.err()], &[&planted]);
}

/// An issuer whose `issuer` is no URL, or none to the program's addresses, is in nothing the
/// program prints where it holds a password: it is shown `(hidden: no URL)` where it holds an `@`,
/// and a name that holds none as it is.
///
/// Scenario: a text the run makes, as the password of a user before `platform.example`, in an
/// `issuer` written in each of six forms: a space before `https://`; `https:` with no `//`;
/// `https:/`; no scheme; `https//`; and `1http://`. Each the `issuer` of an issuer of its own, beside
/// one named `platform`, its keys on this machine; given in `MUNUS_IDENTITY_ISSUERS` to `munus
/// config show`, then in a file of production to `munus serve`.
///
/// Expected behavior:
/// - `config show` and the start's line give each of the six issuers `(hidden: no URL)`, and the
///   seventh `platform`;
/// - the text is in nothing printed.
#[test]
fn an_issuer_that_is_no_url_is_never_printed_with_its_password() {
    let place = Place::made("unprinted-unread");
    let planted = format!("planted{}", std::process::id());
    let user = format!("me:{planted}");
    let issuers: Vec<(String, String)> = [
        format!(" https://{user}@platform.example/auth"),
        format!("https:{user}@platform.example/auth"),
        format!("https:/{user}@platform.example/auth"),
        format!("{user}@platform.example/auth"),
        format!("https//{user}@platform.example/auth"),
        format!("1http://{user}@platform.example/auth"),
        "platform".to_owned(),
    ]
    .into_iter()
    .enumerate()
    .map(|(n, issuer)| {
        (
            issuer,
            if n == 6 {
                "pl".to_owned()
            } else {
                format!("p{n}")
            },
        )
    })
    .collect();
    let jwks = "http://127.0.0.1:1/auth/jwks.json";
    let listed: Vec<Value> = (issuers.iter())
        .map(|(issuer, prefix)| {
            json!({ "issuer": issuer, "jwks": jwks, "audience": "munus-dev", "prefix": prefix })
        })
        .collect();
    let named: String = (issuers.iter())
        .map(|(issuer, prefix)| {
            format!("[[identity.issuers]]\nissuer = \"{issuer}\"\njwks = \"{jwks}\"\naudience = \"munus-dev\"\nprefix = \"{prefix}\"\n")
        })
        .collect::<Vec<_>>()
        .concat();
    let text = format!(
        "mode = \"production\"\nowner = \"pl:operator:7\"\n[listen]\naddress = \"127.0.0.1\"\nport = 0\n[store]\nkind = \"directory\"\ndata = \"{}\"\n[identity]\nkind = \"oidc\"\n{named}",
        place.path().join("data").display()
    );
    std::fs::write(place.path().join("munus.toml"), text).unwrap();

    let listed = Value::from(listed).to_string();
    let shown = leaf(
        &place,
        "ana",
        &["config", "show"],
        &[("MUNUS_IDENTITY_ISSUERS", &listed)],
    );
    let running = Running::start_in(place.path(), &["--config", "munus.toml"]);
    let ready = running.ready().unwrap();

    let given = |issuers: &Value| -> Vec<Value> {
        issuers.as_array().map_or_else(Vec::new, |issuers| {
            (issuers.iter())
                .map(|issuer| issuer["issuer"].clone())
                .collect()
        })
    };
    let mut expected = vec![json!("(hidden: no URL)"); 6];
    expected.push(json!("platform"));
    let config = &shown.line["result"]["config"]["identity.issuers"]["value"];
    assert_eq!(given(config), expected, "{}", shown.line);
    assert_eq!(given(&ready["issuers"]), expected, "{ready}");
    holds_none(
        &[&shown.streams, &ready.to_string(), &running.err()],
        &[&planted],
    );
}

/// A user's part that holds a `#` or a `?`, which may begin a fragment or a query, is in nothing
/// the program prints: where an `@` follows such a mark, an address is shown by its scheme alone,
/// whether or not the rest reads as a URL.
///
/// Scenario: a text the run makes, after `12#`, `12?`, `pass#` and `pass?` in the password of an
/// address; before `#x` as the whole of its user's part, and before `/x#y`; and after `1/x#` in its
/// password. Each address as `MUNUS_SERVER` under `munus describe grant`; and each as the `issuer`
/// and the `jwks` of an issuer of its own in `MUNUS_IDENTITY_ISSUERS`, to `munus config show`.
///
/// Expected behavior:
/// - each server is refused `invalid_setting`, its value `http://(hidden)`;
/// - each `issuer` and each `jwks` is shown `https://(hidden)`;
/// - the text is in no output.
#[test]
fn a_password_holding_a_hash_or_a_question_mark_is_never_printed() {
    let place = Place::made("unprinted-marks");
    let planted = format!("planted{}", std::process::id());
    let users = [
        format!("me:12#{planted}"),
        format!("me:12?{planted}"),
        format!("me:pass#{planted}"),
        format!("me:pass?{planted}"),
        format!("{planted}#x"),
        format!("{planted}/x#y"),
        format!("me:1/x#{planted}"),
    ];
    let issuers: Vec<Value> = (users.iter().enumerate())
        .map(|(n, user)| {
            json!({
                "issuer": format!("https://{user}@i{n}.example"),
                "jwks": format!("https://{user}@keys.example/k"),
                "audience": "munus",
                "prefix": format!("p{n}"),
            })
        })
        .collect();

    let mut said: Vec<_> = (users.iter())
        .map(|user| {
            let server = format!("http://{user}@127.0.0.1:1");
            leaf(
                &place,
                "ana",
                &["describe", "grant"],
                &[("MUNUS_SERVER", &server)],
            )
        })
        .collect();
    let issuers = Value::from(issuers).to_string();
    let variables = [("MUNUS_IDENTITY_ISSUERS", issuers.as_str())];
    let shown = leaf(&place, "ana", &["config", "show"], &variables);

    for refused in &said {
        let value = &refused.line["error"]["details"]["value"];
        assert_eq!(value, "http://(hidden)", "{}", refused.line);
    }
    let addresses: Vec<[&Value; 2]> = (shown.line["result"]["config"]["identity.issuers"]["value"])
        .as_array()
        .map_or_else(Vec::new, |issuers| {
            (issuers.iter())
                .map(|issuer| [&issuer["issuer"], &issuer["jwks"]])
                .collect()
        });
    let hidden = json!("https://(hidden)");
    assert_eq!(addresses, [[&hidden; 2]; 7], "{}", shown.line);
    said.push(shown);
    let printed: Vec<&str> = said.iter().map(|line| line.streams.as_str()).collect();
    holds_none(&printed, &[&planted]);
}

/// The address of an issuer's key set is read as it was set, its query included, though the
/// start's line hides the query: a call that the issuer's credential carries is let in.
///
/// Scenario: an issuer of the test's own whose key set is served at `/auth/jwks.json?t=` and a
/// text the run makes, alone, a request for any other address closed unanswered; `munus serve` in
/// production trusting it; a profile naming the server, and as `credential` a command that prints
/// a credential the issuer signed for `operator:7`, the space's owner; then, as `setup`, `munus
/// rule agent --eligible any --scope key`.
///
/// Expected behavior:
/// - the start's line gives the `jwks` with `?(hidden)` in place of its query;
/// - the rule prints `ok: true`: the server read the keys at the address as it was set.
#[test]
fn a_key_set_whose_address_holds_a_query_is_read_there() {
    let place = Place::made("unprinted-query");
    let planted = format!("planted{}", std::process::id());
    let issuer = Issuer::at(&format!("/auth/jwks.json?t={planted}"));
    let (running, url) = served(&place, &issuer);
    place.profile(Some(&url));
    place.issues("setup", &[&issuer.signed("operator:7", "munus-dev", now())]);

    let ready = running.ready().unwrap();
    let words = ["rule", "agent", "--eligible", "any", "--scope", "key"];
    let ruled = leaf(&place, "setup", &words, &[]);

    let jwks = issuer.jwks().replace(&format!("?t={planted}"), "?(hidden)");
    assert_eq!(ready["issuers"][0]["jwks"], jwks.as_str(), "{ready}");
    assert_eq!(ruled.line["ok"], true, "{}", ruled.line);
}
