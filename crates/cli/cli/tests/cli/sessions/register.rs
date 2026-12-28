// SPDX-License-Identifier: Apache-2.0
//! A start of a session: where it keeps its file, a second start at its key, keys that differ in
//! case alone, a key no session can be kept at, an act's id, and the session it offers next, by
//! its key; and the server that a line reaches by its port alone (`bare`).

mod bare;

use serde_json::{Value, json};

#[cfg(unix)]
use super::mode;
use super::{Failed, KEY, Place, TOKEN, answered};
use crate::census::words_of;
use munus_cli::SystemRandom;

/// Runs `line` in `place`, then the first next action it offers, as it is printed, and returns
/// what each prints.
fn refused_then_shown(place: &Place, line: &str) -> Result<(Value, Value), Failed> {
    let tree = place.tree(&[])?;
    let refused = answered(&tree, &line.split(' ').collect::<Vec<_>>())?;
    let next = refused.pointer("/next_actions/0/command");
    let words = words_of(next.and_then(Value::as_str).ok_or("a next action")?)
        .ok_or("a line a shell reads")?;
    let shown = answered(&tree, &words.iter().map(String::as_str).collect::<Vec<_>>())?;
    Ok((refused, shown))
}

/// Returns what `shown`, a command's help, prints of the argument `role`: whether the template
/// holds it as one that must be given, and its entry among the arguments.
fn role_of(shown: &Value) -> Option<(bool, &Value)> {
    let leaf = shown.pointer("/result/leaf")?;
    let template = leaf.get("template")?.as_str()?;
    let given = template.contains(" --role <role> ");
    let mut arguments = leaf.get("arguments")?.as_array()?.iter();
    Some((
        given,
        arguments.find(|one| one.get("name").is_some_and(|name| name == "role"))?,
    ))
}

/// `register` with no `--role` is refused before it reads its server or calls anything, whatever
/// else its line gives, and offers its own help, which says that the role is asked for.
///
/// Scenario: in a place whose `MUNUS_KEY` names `ana`, `munus register` alone; with `--data`; with
/// a key and an incarnation too; with `--data` naming a folder that is not there; and with
/// `--server`; then the next action each offers, run as printed.
///
/// Expected behavior:
/// - each is refused `missing_option`, of the code `usage`, which its caller answers, and its
///   details, asserted whole, name the option `--role`;
/// - each offers `munus register --help` alone, whose template holds `--role <role>` as given and
///   whose argument `role` is required and has no default;
/// - the plane is given no act.
#[test]
fn a_start_with_no_role_is_refused_and_offers_the_form_that_names_one() -> Result<(), Failed> {
    let place = Place::new("roleless")?;
    for line in [
        "register",
        "register --data data",
        "register --data data --key bo --incarnation 1",
        "register --data nowhere",
        "register --server http://127.0.0.1:1",
    ] {
        let (refused, shown) = refused_then_shown(&place, line)?;

        let error = &refused["error"];
        let named = [&error["reason"], &error["code"], &error["answers"]];
        assert_eq!(named, ["missing_option", "usage", "caller"], "{refused}");
        assert_eq!(error["details"], json!({ "option": "--role" }), "{line}");
        let next = refused["next_actions"].as_array().ok_or("a list")?;
        assert_eq!(next.len(), 1, "{refused}");
        assert_eq!(next[0]["command"], "munus register --help", "{line}");
        assert_eq!(shown["result"]["leaf"]["path"], "register", "{shown}");
        let (given, role) = role_of(&shown).ok_or("the argument `role`")?;
        assert!(given && role["required"] == true, "{shown}");
        assert_eq!(role.get("default"), None, "{shown}");
    }
    assert_eq!(place.plane.given(), Vec::<String>::new());
    Ok(())
}

/// `front` with no `--role` is refused as `register` is, before it reads the agent's credential or
/// calls anything, and offers its own help.
///
/// Scenario: in a place whose `MUNUS_KEY` names `ana`, `munus front` for a card with every option
/// it needs but `--role`; with neither `--role` nor `--state`; and with `--agent-token` naming a
/// file that is not there; then the next action each offers, run as printed.
///
/// Expected behavior:
/// - each is refused `missing_option`, of the code `usage`, which its caller answers, and its
///   details, asserted whole, name the option `--role`;
/// - each offers `munus front --help` alone, whose template holds `--role <role>` as given and
///   whose argument `role` is required and has no default;
/// - the plane is given no act.
#[test]
fn a_front_with_no_role_is_refused_and_offers_the_form_that_names_one() -> Result<(), Failed> {
    let place = Place::new("roleless-front")?;
    let card = "front https://agents.example/card --data data";
    for more in [
        "--state s --agent-token agent.token",
        "--agent-token agent.token",
        "--state s --agent-token nowhere",
    ] {
        let line = format!("{card} {more}");
        let (refused, shown) = refused_then_shown(&place, &line)?;

        let error = &refused["error"];
        let named = [&error["reason"], &error["code"], &error["answers"]];
        assert_eq!(named, ["missing_option", "usage", "caller"], "{refused}");
        assert_eq!(error["details"], json!({ "option": "--role" }), "{line}");
        let next = refused["next_actions"].as_array().ok_or("a list")?;
        assert_eq!(next.len(), 1, "{refused}");
        assert_eq!(next[0]["command"], "munus front --help", "{line}");
        assert_eq!(shown["result"]["leaf"]["path"], "front", "{shown}");
        let (given, role) = role_of(&shown).ok_or("the argument `role`")?;
        assert!(given && role["required"] == true, "{shown}");
        assert_eq!(role.get("default"), None, "{shown}");
    }
    assert_eq!(place.plane.given(), Vec::<String>::new());
    Ok(())
}

/// A start keeps its session where only its user reads it, and never the token.
///
/// Scenario: a place whose `MUNUS_KEY` names `cy`, which no session is kept at; `munus register
/// --role agent --data data` run there, its plane answering the take with `hold-1`.
///
/// Expected behavior:
/// - the line says the session started: the key `cy`, the seat `agent/cy`, the principal `cy`,
///   `hold-1`, the server `http://127.0.0.1:7117` and the space `dev`;
/// - the state directory and its `sessions` are `0700`, the file `cy.json` and its lock `0600`,
///   and no draft is left beside it;
/// - the file holds the session with no turn named and no unsure act, its nonce 16 hexadecimal
///   digits, and neither the line nor the file holds the token.
#[test]
fn a_start_keeps_its_session_owner_only_and_never_the_token() -> Result<(), Failed> {
    let place = Place::new("start")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("cy"))])?;

    let line = answered(&tree, &["register", "--role", "agent", "--data", "data"])?;

    assert_eq!(
        line["result"]["register"],
        serde_json::json!({
            "key": "cy", "seat": "agent/cy", "principal": "cy", "hold": "hold-1", "incarnation": "1",
            "server": "http://127.0.0.1:7117", "space": "dev"
        })
    );
    let sessions = place.state().join("sessions");
    #[cfg(unix)]
    assert_eq!(
        [
            mode(&place.state())?,
            mode(&sessions)?,
            mode(&sessions.join("cy.json"))?,
            mode(&sessions.join("cy.lock"))?
        ],
        [0o700, 0o700, 0o600, 0o600]
    );
    let names: Vec<String> = std::fs::read_dir(&sessions)?
        .map(|entry| entry.map(|entry| entry.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, _>>()?;
    assert!(
        names.iter().all(|name| !name.contains("draft")),
        "{names:?}"
    );
    let kept = place.kept("cy")?.ok_or("a session at `cy`")?;
    assert_eq!(
        (
            kept.hold.as_deref(),
            kept.count,
            kept.unsure.len(),
            kept.nonce.len()
        ),
        (Some("hold-1"), 0, 0, 16)
    );
    assert!(kept.nonce.chars().all(|digit| digit.is_ascii_hexdigit()));
    let file = std::fs::read_to_string(sessions.join("cy.json"))?;
    assert!(!file.contains(TOKEN) && !line.to_string().contains(TOKEN));
    Ok(())
}

/// A second start at a key takes the seat anew, which fences the first, and repoints the session
/// to the hold it began.
///
/// Scenario: in a place, `munus register --role agent --data data` run twice at the key `ana`, the
/// plane answering the first take with `hold-1` and the second with `hold-2`.
///
/// Expected behavior:
/// - the plane was given two takes, each of the seat `agent/ana` made as that seat and naming no
///   incarnation, each under an id of its own;
/// - the session's file holds `hold-2`, and a new nonce.
#[test]
fn a_second_start_at_a_key_repoints_its_seat() -> Result<(), Failed> {
    let place = Place::new("again")?;
    let tree = place.tree(&[])?;

    answered(&tree, &["register", "--role", "agent", "--data", "data"])?;
    let first = place.kept(KEY)?.ok_or("a session at `ana`")?;
    answered(&tree, &["register", "--role", "agent", "--data", "data"])?;

    let given: Vec<Value> = (place.plane.given().iter())
        .map(|act| serde_json::from_str(act))
        .collect::<Result<_, _>>()?;
    assert_eq!(given.len(), 2);
    for act in &given {
        assert_eq!(
            (&act["act"], &act["as"], &act["declared"]),
            (
                &Value::from("take"),
                &serde_json::json!({ "seat": "agent/ana" }),
                &serde_json::json!(["agent/ana"])
            )
        );
    }
    assert_ne!(given[0]["id"], given[1]["id"]);
    let second = place.kept(KEY)?.ok_or("a session at `ana`")?;
    assert_eq!(
        (first.hold.as_deref(), second.hold.as_deref()),
        (Some("hold-1"), Some("hold-2"))
    );
    assert_ne!(first.nonce, second.nonce);
    Ok(())
}

/// An act's id is 128 random bits, as 32 lower-case hexadecimal digits, from the source the token
/// is drawn from.
///
/// Scenario: two ids drawn from the system's source.
///
/// Expected behavior:
/// - each is 32 lower-case hexadecimal digits;
/// - the two differ.
#[test]
fn an_act_s_id_is_128_random_bits_as_32_hexadecimal_digits() -> Result<(), Failed> {
    let ids = [
        munus_cli::act_id(&SystemRandom)?,
        munus_cli::act_id(&SystemRandom)?,
    ];

    for id in &ids {
        assert_eq!(id.as_str().len(), 32);
        assert!(
            id.as_str()
                .chars()
                .all(|digit| digit.is_ascii_digit() || ('a'..='f').contains(&digit))
        );
    }
    assert_ne!(ids[0], ids[1]);
    Ok(())
}

/// Two keys that differ in case alone keep a file each, on a file system that ignores case too,
/// and each session reads as its own.
///
/// Scenario: in a place, whose directory is the test's own (on macOS, a file system that ignores
/// case), `munus register --role agent --data data --key Cy`, then `--key cy`; then `munus session`
/// at `Cy`, at `cy`, and at `CY`, where nothing was started.
///
/// Expected behavior:
/// - `sessions` holds four files, `ana`'s, `bo`'s and one for each of the two keys, each
///   recording its own key;
/// - `Cy` reads the seat `agent/Cy`, `cy` the seat `agent/cy`;
/// - `CY` answers `no_session` with the key `CY`.
#[test]
fn two_keys_that_differ_in_case_keep_a_file_each() -> Result<(), Failed> {
    let place = Place::new("case")?;
    let tree = place.tree(&[])?;

    answered(
        &tree,
        &[
            "register", "--role", "agent", "--data", "data", "--key", "Cy",
        ],
    )?;
    answered(
        &tree,
        &[
            "register", "--role", "agent", "--data", "data", "--key", "cy",
        ],
    )?;
    let read = |key: &str| answered(&tree, &["session", "--key", key]);
    let (capital, lower, unstarted) = (read("Cy")?, read("cy")?, read("CY")?);

    let files = std::fs::read_dir(place.state().join("sessions"))?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".json"))
        .count();
    let recorded = |key: &str| -> Result<String, Failed> {
        Ok(place.kept(key)?.ok_or("a session's file")?.key)
    };
    assert_eq!(
        (files, recorded("Cy")?, recorded("cy")?),
        (4, "Cy".to_owned(), "cy".to_owned())
    );
    assert_eq!(
        (
            &capital["result"]["session"]["seat"],
            &lower["result"]["session"]["seat"]
        ),
        (&Value::from("agent/Cy"), &Value::from("agent/cy"))
    );
    assert_eq!(
        (
            &unstarted["error"]["reason"],
            &unstarted["error"]["details"]["key"]
        ),
        (&Value::from("no_session"), &Value::from("CY"))
    );
    Ok(())
}

/// A key that no session can be kept at is refused before the start calls anything, and the
/// longest keys that can be kept are, on the file system itself.
///
/// Scenario: in a place, `munus register --role agent --data data` and `munus session` with
/// `MUNUS_KEY` set to 26 `€`, whose name is 234 characters, past the 227 a name may hold so that
/// its draft's fits in 255; then `register` with 25 `€` (225 characters), with `--key` of 18 `𝄞`,
/// four bytes each (216 characters), and with `--key` of 19 letters.
///
/// Expected behavior:
/// - the plane is given no act, and both leaves refuse 26 `€` as `invalid_setting` naming
///   `MUNUS_KEY`, its value `a text of 26 characters`, never the key;
/// - 25 `€` and 18 `𝄞` start sessions, whose files are there;
/// - 19 letters are refused by the reader as `invalid_value` for `--key`.
#[test]
fn a_key_no_session_can_be_kept_at_is_refused_before_the_take() -> Result<(), Failed> {
    let place = Place::new("long")?;
    let (past, longest) = ("€".repeat(26), "€".repeat(25));
    let refusing = place.tree(&[("MUNUS_KEY", Some(past.as_str()))])?;

    let refused = [
        answered(
            &refusing,
            &["register", "--role", "agent", "--data", "data"],
        )?,
        answered(&refusing, &["session"])?,
    ];
    let given = place.plane.given().len();
    let fits = answered(
        &place.tree(&[("MUNUS_KEY", Some(longest.as_str()))])?,
        &["register", "--role", "agent", "--data", "data"],
    )?;
    let tree = place.tree(&[])?;
    let widest = answered(
        &tree,
        &[
            "register",
            "--role",
            "agent",
            "--data",
            "data",
            "--key",
            &"𝄞".repeat(18),
        ],
    )?;
    let over = answered(
        &tree,
        &[
            "register",
            "--role",
            "agent",
            "--data",
            "data",
            "--key",
            "nineteen-characters",
        ],
    )?;

    assert_eq!(given, 0);
    for refusal in &refused {
        assert_eq!(
            (
                &refusal["error"]["reason"],
                &refusal["error"]["details"]["setting"],
                &refusal["error"]["details"]["value"]
            ),
            (
                &Value::from("invalid_setting"),
                &Value::from("MUNUS_KEY"),
                &Value::from("a text of 26 characters")
            )
        );
    }
    for (started, key) in [(&fits, longest), (&widest, "𝄞".repeat(18))] {
        assert_eq!(
            started["result"]["register"]["key"],
            Value::from(key.as_str())
        );
        assert!(place.kept(&key)?.is_some());
    }
    assert_eq!(
        (
            &over["error"]["reason"],
            &over["error"]["details"]["option"]
        ),
        (&Value::from("invalid_value"), &Value::from("--key"))
    );
    Ok(())
}

/// A start at a key that a command with no `--key` would not find in its shell offers the session
/// by its key, and says where the commands that act find it.
///
/// Scenario: a place whose `MUNUS_KEY` names `walk`; `munus register --role agent --data data --key
/// bo` run there, its plane answering the take; its next action, read as a shell reads it, then run
/// as it stands there, and again under `MUNUS_KEY` set to `ana`.
///
/// Expected behavior:
/// - the start offers, asserted whole, `munus session --key bo`, described "Show the session at
///   `bo`; the commands that act find it only where `MUNUS_KEY` is `bo`";
/// - run as printed, under either `MUNUS_KEY`, it shows the session `bo`, at `agent/bo`.
#[test]
fn a_start_the_shell_s_key_misses_offers_its_session_by_its_key() -> Result<(), Failed> {
    let place = Place::new("key-given")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("walk"))])?;

    let started = answered(
        &tree,
        &[
            "register", "--role", "agent", "--data", "data", "--key", "bo",
        ],
    )?;

    assert_eq!(
        started["next_actions"],
        serde_json::json!([{
            "command": "munus session --key bo",
            "description": "Show the session at `bo`; the commands that act find it only where `MUNUS_KEY` is `bo`",
        }]),
        "{started}"
    );
    let command = started["next_actions"][0]["command"]
        .as_str()
        .ok_or("a line")?;
    let words = crate::census::words_of(command).ok_or("a line")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    for shell in [tree, place.tree(&[])?] {
        let shown = answered(&shell, &words)?;
        assert_eq!(
            (
                &shown["result"]["session"]["key"],
                &shown["result"]["session"]["seat"]
            ),
            (&Value::from("bo"), &Value::from("agent/bo")),
            "{shown}"
        );
    }
    Ok(())
}

/// A start at the key that a command with no `--key` finds in its shell offers the session by its
/// key too, and says no more.
///
/// Scenario: a place whose `MUNUS_KEY` names `cy`; `munus register --role agent --data data`, whose
/// key is `MUNUS_KEY`'s, then `munus register --role agent --data data --key cy`, the same key
/// given on the line.
///
/// Expected behavior:
/// - each start offers, asserted whole, `munus session --key cy`, described "Show the session at
///   `cy`".
#[test]
fn a_start_at_the_shell_s_key_offers_its_session_by_its_key_and_no_more() -> Result<(), Failed> {
    let place = Place::new("key-found")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("cy"))])?;

    let starts = [
        answered(&tree, &["register", "--role", "agent", "--data", "data"])?,
        answered(
            &tree,
            &[
                "register", "--role", "agent", "--data", "data", "--key", "cy",
            ],
        )?,
    ];

    for started in starts {
        assert_eq!(
            started["next_actions"],
            serde_json::json!([{
                "command": "munus session --key cy",
                "description": "Show the session at `cy`",
            }]),
            "{started}"
        );
    }
    Ok(())
}

/// A start at a key that begins with `-` offers its session with the key joined to its option, so
/// that the next action runs as printed and is not read as an option of its own.
///
/// Scenario: a place whose `MUNUS_KEY` names `walk`; `munus register --role agent --data data
/// --key=-k`; its next action, read as a shell reads it, then run as it stands in the same place.
///
/// Expected behavior:
/// - the start offers, asserted whole, `munus session '--key=-k'`, described "Show the session at
///   `-k`; the commands that act find it only where `MUNUS_KEY` is `-k`";
/// - run as printed, it shows the session `-k`.
#[test]
fn a_start_at_a_key_that_begins_with_a_dash_offers_a_session_that_runs_as_printed()
-> Result<(), Failed> {
    let place = Place::new("key-dash")?;
    let tree = place.tree(&[("MUNUS_KEY", Some("walk"))])?;

    let started = answered(
        &tree,
        &["register", "--role", "agent", "--data", "data", "--key=-k"],
    )?;
    let command = "munus session '--key=-k'";
    assert_eq!(
        started["next_actions"],
        serde_json::json!([{
            "command": command,
            "description": "Show the session at `-k`; the commands that act find it only where `MUNUS_KEY` is `-k`",
        }]),
        "{started}"
    );
    let words = crate::census::words_of(command).ok_or("a line")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let shown = answered(&tree, &words)?;

    assert_eq!(shown["result"]["session"]["key"], "-k", "{shown}");
    Ok(())
}
