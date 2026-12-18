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
///   first word names no program and must be one;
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

    let mut printed = Vec::new();
    for word in &written {
        let text = format!("server = \"http://127.0.0.1:1\"\ncredential = [\"{word}\"]\n");
        std::fs::write(place.path().join("profile/munus/profile.toml"), text).unwrap();
        let refused = leaf(&place, "ana", &["register"], &[]);
        let shown = leaf(&place, "ana", &["config", "show"], &[]);

        let error = &refused.line["error"];
        assert_eq!(error["reason"], "credential_unusable", "{}", refused.line);
        assert_eq!(error["details"]["source"], "credential");
        assert_eq!(
            error["details"]["why"],
            "its first word names no program: it must be one, by its path or its name on `PATH`, and never the credential itself"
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

/// A secret written where the file that holds it goes, or as the password of a server's address, is
/// in nothing the program prints; a path that names a file is shown as it is.
///
/// Scenario: a text the run makes, given as `MUNUS_DOORS_TOKEN` and `MUNUS_STORE_PASSWORD_FILE` to
/// `munus config show`; as the password in `MUNUS_SERVER` to `munus describe grant`; and as
/// `--agent-token` to `munus front`. Then `munus config show` with `MUNUS_DOORS_TOKEN` naming a
/// file that is there.
///
/// Expected behavior:
/// - the two settings are shown `(hidden)`, each from `environment`;
/// - the address is refused `invalid_setting`, its value `http://(hidden)@127.0.0.1`;
/// - the front is refused `agent_unfit`, naming `--agent-token`;
/// - the text is in neither of the first two outputs, nor in the front's refusal, whose line
///   repeats its own arguments beside it;
/// - the path that names a file is shown.
#[test]
fn a_secret_written_where_its_file_or_a_server_s_address_goes_is_never_printed() {
    let place = Place::made("unprinted-files");
    let planted = format!("planted{}", std::process::id());
    let kept = place.path().join("token");
    std::fs::write(&kept, "held\n").unwrap();
    let kept = kept.to_string_lossy().into_owned();
    let address = format!("http://me:{planted}@127.0.0.1");
    let show = ["config", "show"];
    let front = [
        "front",
        "http://127.0.0.1:1/card",
        "--state",
        "front.state",
        "--agent-token",
        &planted,
    ];

    let shown = leaf(
        &place,
        "ana",
        &show,
        &[
            ("MUNUS_DOORS_TOKEN", &planted),
            ("MUNUS_STORE_PASSWORD_FILE", &planted),
        ],
    );
    let addressed = leaf(
        &place,
        "ana",
        &["describe", "grant"],
        &[("MUNUS_SERVER", &address)],
    );
    let fronted = leaf(&place, "ana", &front, &[]);
    let there = leaf(&place, "ana", &show, &[("MUNUS_DOORS_TOKEN", &kept)]);

    for setting in ["doors.token", "store.password_file"] {
        assert_eq!(
            shown.line["result"]["config"][setting],
            serde_json::json!({ "value": "(hidden)", "source": "environment" }),
            "{}",
            shown.line
        );
    }
    let error = &addressed.line["error"];
    assert_eq!(error["reason"], "invalid_setting", "{}", addressed.line);
    assert_eq!(error["details"]["value"], "http://(hidden)@127.0.0.1");
    let error = &fronted.line["error"];
    assert_eq!(error["reason"], "agent_unfit", "{}", fronted.line);
    assert_eq!(error["details"]["named"], "--agent-token");
    let refusal = error.to_string();
    holds_none(&[&shown.streams, &addressed.streams, &refusal], &[&planted]);
    assert_eq!(
        there.line["result"]["config"]["doors.token"]["value"],
        kept.as_str()
    );
}
