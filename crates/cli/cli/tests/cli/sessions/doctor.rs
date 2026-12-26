// SPDX-License-Identifier: Apache-2.0
//! `doctor`: the ten checks of a space, as its owner reads them, against a test world's plane,
//! which answers each space's health as its name says ([`super::plane`]). Every check is held
//! here; the host's own tests hold the server's side.

use serde_json::{Value, json};

use munus_cli::session::STATE_DIR;
use munus_cli::{SystemPlane, SystemRandom, World};

use super::{Failed, Place, RELEASE, answered};

/// The checks, in the order the result gives them.
const IDS: [&str; 10] = [
    "profile",
    "server",
    "version",
    "credential",
    "store",
    "waiting",
    "doors",
    "courier",
    "set_aside",
    "log",
];

/// Returns what `munus doctor` with `words` answers in a place of its own, with `variables` set.
fn doctor(words: &[&str], variables: &[(&str, Option<&str>)]) -> Result<Value, Failed> {
    let place = Place::new("doctor")?;
    let tree = place.tree(variables)?;
    let line: Vec<&str> = std::iter::once("doctor")
        .chain(words.iter().copied())
        .collect();
    answered(&tree, &line)
}

/// Returns a validator of `doctor`'s declared result, its leaf's `result`.
fn declared() -> Result<jsonschema::Validator, Failed> {
    let tree = Place::new("doctor-declared")?.tree(&[])?;
    let leaf = (tree.commands().iter())
        .map(munus_cli::Command::leaf)
        .find(|leaf| leaf.path.as_str() == "doctor")
        .ok_or("the leaf `doctor`")?;
    Ok(jsonschema::validator_for(&json!(leaf.result))?)
}

/// Returns the check `id` of `output`.
fn check<'a>(output: &'a Value, id: &str) -> &'a Value {
    (output
        .pointer("/result/doctor/checks")
        .and_then(Value::as_array))
    .and_then(|checks| checks.iter().find(|check| check["id"] == id))
    .unwrap_or(&Value::Null)
}

/// Returns the state of each check of `output`, in the order it gives them.
fn states(output: &Value) -> Vec<(String, String)> {
    (output
        .pointer("/result/doctor/checks")
        .and_then(Value::as_array))
    .into_iter()
    .flatten()
    .map(|check| {
        let text = |key: &str| check[key].as_str().unwrap_or_default().to_owned();
        (text("id"), text("state"))
    })
    .collect()
}

/// Returns each check's id with `state`, but `state` replaced by `other` for the ids `others`.
fn each(state: &str, others: &[(&str, &str)]) -> Vec<(String, String)> {
    IDS.iter()
        .map(|id| {
            let state = (others.iter())
                .find(|(other, _)| other == id)
                .map_or(state, |(_, other)| other);
            ((*id).to_owned(), state.to_owned())
        })
        .collect()
}

/// A quiet space is healthy: every check `ok`, in order, and nothing follows.
///
/// Scenario: `munus doctor --data data`, at the test world's server, whose space `dev` has nothing
/// waiting, of the world's own release.
///
/// Expected behavior:
/// - `ok` is true and `healthy` true; the ten checks are `ok`, in their order, with no other key;
/// - `untrusted` names a check's `seat` and `message`; no next action follows.
#[test]
fn a_quiet_space_is_healthy() -> Result<(), Failed> {
    let output = doctor(&["--data", "data"], &[])?;

    assert_eq!(output["ok"], true, "{output}");
    assert_eq!(output.pointer("/result/doctor/healthy"), Some(&json!(true)));
    assert_eq!(states(&output), each("ok", &[]));
    assert!(check(&output, "log").get("message").is_none(), "{output}");
    let untrusted = output
        .pointer("/result/doctor/untrusted")
        .and_then(Value::as_str);
    assert!(untrusted.is_some_and(|said| said.contains("`seat`") && said.contains("`message`")));
    assert_eq!(output["next_actions"], json!([]));
    Ok(())
}

/// A log that dropped lines fails `log`, and the command still did its work: `ok`, exit 0.
///
/// Scenario: `munus doctor --data data --space logged`, whose server's log dropped 3 lines; and
/// the same line run through the program's outermost writer.
///
/// Expected behavior:
/// - `log` is failed, the operator's move, saying the count, with a fix that says the count
///   returns to zero only at the server's next start, and no next command;
/// - every other check is `ok`; `healthy` is false and `ok` true;
/// - the program exits 0.
#[test]
fn a_log_that_dropped_lines_fails_log_and_the_command_still_succeeds() -> Result<(), Failed> {
    let words = ["--data", "data", "--space", "logged"];
    let output = doctor(&words, &[])?;

    assert_eq!(
        check(&output, "log"),
        &json!({
            "id": "log",
            "state": "failed",
            "message": "The log dropped 3 lines since the server started.",
            "fix": "Read the server's log faster. The lines lost are gone, and the count returns to zero only when the server next starts.",
            "acts": "operator"
        })
    );
    assert_eq!(states(&output), each("ok", &[("log", "failed")]));
    assert_eq!(output["ok"], true);
    assert_eq!(
        output.pointer("/result/doctor/healthy"),
        Some(&json!(false))
    );

    let place = Place::new("doctor-exit")?;
    let tree = place.tree(&[])?;
    let line: Vec<String> = std::iter::once("doctor")
        .chain(words)
        .map(str::to_owned)
        .collect();
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let mut streams = munus_cli::Streams::new(
        (&mut stdout, munus_cli::Colour::Off),
        (&mut stderr, munus_cli::Colour::Off),
    );
    let settings = munus_cli::Settings::default();
    let status = munus_cli::run(
        Ok(&tree),
        &line,
        &settings,
        &munus_cli::SystemClock,
        &mut streams,
    );
    assert_eq!(status, 0);
    Ok(())
}

/// Each fact the plane shows past its bound is a failed check with its message, fix and mover, and
/// a task set aside is followed by its redrive as the owner, at the line's own server.
///
/// Scenario: `munus doctor --data data --space worn --owner boss`, whose server is of `0.0.9` and
/// shows a task that has waited 10,000 s of the 19,000 to its deadline, two doors unreached, the
/// first of `review/cases`, the courier 120 s behind, `task-4` set aside of 3 and 3 lines dropped.
///
/// Expected behavior:
/// - `version`, `waiting`, `doors`, `courier`, `set_aside` and `log` fail, each with its message,
///   that of `doors` and of `set_aside` saying how many their list holds;
/// - `doors` is the registrant's move, at `review/cases`, and every other the operator's;
/// - `set_aside` is followed by `munus redrive task-4 --owner boss --data data --space worn`,
///   the one next action.
#[test]
fn each_fact_past_its_bound_is_a_failed_check() -> Result<(), Failed> {
    let output = doctor(
        &["--data", "data", "--space", "worn", "--owner", "boss"],
        &[],
    )?;

    let failed = ["version", "waiting", "doors", "courier", "set_aside", "log"];
    let others: Vec<(&str, &str)> = failed.iter().map(|id| (*id, "failed")).collect();
    assert_eq!(states(&output), each("ok", &others));
    let message = |id: &str| check(&output, id)["message"].clone();
    assert_eq!(
        message("version"),
        json!(format!("This program is {RELEASE}; the server is 0.0.9."))
    );
    assert_eq!(
        message("waiting"),
        "Task task-7 has waited 10000 s at \"review/cases\", past half its deadline."
    );
    assert_eq!(
        message("doors"),
        "The door of \"review/cases\" has stopped answering, one of 2 that have."
    );
    assert_eq!(message("courier"), "The courier is 120 s behind.");
    assert_eq!(
        message("set_aside"),
        "Task task-4 was set aside at \"review/cases\", one of 3 set aside."
    );
    assert_eq!(check(&output, "doors")["acts"], "registrant");
    assert_eq!(check(&output, "doors")["seat"], "review/cases");
    for id in ["version", "waiting", "courier", "set_aside", "log"] {
        assert_eq!(check(&output, id)["acts"], "operator", "{id}");
        assert!(check(&output, id).get("seat").is_none(), "{id}");
    }
    let fix = check(&output, "waiting")["fix"]
        .as_str()
        .unwrap_or_default();
    assert!(fix.contains("attended") && fix.contains("`doors`") && fix.contains("log"));
    let redrive = "munus redrive task-4 --owner boss --data data --space worn";
    assert_eq!(check(&output, "set_aside")["next"], redrive);
    assert_eq!(output["next_actions"][0]["command"], redrive);
    assert_eq!(output["next_actions"].as_array().map(Vec::len), Some(1));
    Ok(())
}

/// A fact at its bound passes: a task that has waited half its deadline, and the courier 60 s
/// behind.
///
/// Scenario: `munus doctor --data data --space bounds`.
///
/// Expected behavior:
/// - every check is `ok`.
#[test]
fn a_fact_at_its_bound_passes() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "bounds"], &[])?;

    assert_eq!(states(&output), each("ok", &[]));
    Ok(())
}

/// A task with no deadline passes `waiting` however long it has waited: half of no deadline is
/// never reached.
///
/// Scenario: `munus doctor --data data --space endless`, a task that has waited 10,000 s and has
/// no deadline.
///
/// Expected behavior:
/// - every check is `ok`.
#[test]
fn a_task_with_no_deadline_passes_waiting() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "endless"], &[])?;

    assert_eq!(states(&output), each("ok", &[]));
    Ok(())
}

/// A seat in a message is written as a JSON text, quoted and escaped, so that where it ends is
/// plain whatever the caller put in it.
///
/// Scenario: `munus doctor --data data --space quoted`, one door unreached, of a seat that holds
/// a space and a backtick.
///
/// Expected behavior:
/// - `doors` fails, its message naming the seat in double quotes, its backticks as they are;
/// - its `seat` is the seat itself, unquoted.
#[test]
fn a_seat_in_a_message_is_written_as_a_json_text() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "quoted"], &[])?;

    let doors = check(&output, "doors");
    assert_eq!(
        doors["message"],
        "The door of \"review/a `b` c\" has stopped answering."
    );
    assert_eq!(doors["seat"], "review/a `b` c");
    Ok(())
}

/// A door of a registration that names no seat is named by its registration, the registrant's
/// move, with no seat.
///
/// Scenario: `munus doctor --data data --space ranged`, one door unreached, of `hold-4`, which
/// names no seat.
///
/// Expected behavior:
/// - `doors` fails, saying `hold-4` and no count, `acts` `registrant`, its `registration`
///   `hold-4`, and no `seat`;
/// - the result passes the leaf's declared `result`.
#[test]
fn a_door_of_no_seat_is_named_by_its_registration() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "ranged"], &[])?;

    let doors = check(&output, "doors");
    assert_eq!(
        doors["message"],
        "The door of hold-4 has stopped answering."
    );
    assert_eq!(doors["acts"], "registrant");
    assert_eq!(doors["registration"], "hold-4");
    assert!(doors.get("seat").is_none(), "{doors}");
    assert!(declared()?.is_valid(&output["result"]), "{output}");
    Ok(())
}

/// A failed door names its registration beside the seat that registration names, and no check
/// that is the operator's names one.
///
/// Scenario: `munus doctor --data data --space worn --owner boss`, two doors unreached, the first
/// of `hold-3` at `review/cases`, and five other checks failed, each the operator's move.
///
/// Expected behavior:
/// - `doors` is the registrant's move, its `registration` `hold-3` and its `seat`
///   `review/cases`;
/// - no other check has a `registration`;
/// - the result passes the leaf's declared `result`, and the same result with the `registration`
///   taken out of `doors` does not.
#[test]
fn a_failed_door_names_its_registration_beside_its_seat() -> Result<(), Failed> {
    let output = doctor(
        &["--data", "data", "--space", "worn", "--owner", "boss"],
        &[],
    )?;

    let doors = check(&output, "doors");
    assert_eq!(doors["acts"], "registrant");
    assert_eq!(doors["registration"], "hold-3");
    assert_eq!(doors["seat"], "review/cases");
    for id in ["version", "waiting", "courier", "set_aside", "log"] {
        assert!(check(&output, id).get("registration").is_none(), "{id}");
    }
    let schema = declared()?;
    assert!(schema.is_valid(&output["result"]), "{output}");
    let mut unnamed = output["result"].clone();
    let doors = unnamed
        .pointer_mut("/doctor/checks/6")
        .and_then(Value::as_object_mut);
    let named = doors.and_then(|doors| doors.remove("registration"));
    assert!(named.is_some() && !schema.is_valid(&unnamed), "{unnamed}");
    Ok(())
}

/// A store that does not answer fails `store`, and what the health call would show waits on it.
///
/// Scenario: `munus doctor --data data --space unready`, whose server answers `/readyz` 503 and
/// refuses the health call `unavailable`.
///
/// Expected behavior:
/// - `profile` and `server` are `ok`, `store` failed;
/// - `version`, `credential` and the checks after `store` are unread, each naming `store`; `version`
///   still says this program's release.
#[test]
fn a_store_that_does_not_answer_fails_store() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "unready"], &[])?;

    let mut others = vec![("profile", "ok"), ("server", "ok"), ("store", "failed")];
    others.extend([("version", "unread"), ("credential", "unread")]);
    assert_eq!(states(&output), each("unread", &others));
    assert_eq!(
        check(&output, "store")["message"],
        "The server's store or anchor does not answer."
    );
    assert_eq!(
        check(&output, "log")["message"],
        "Not read: it waits on `store`."
    );
    assert_eq!(
        check(&output, "version")["message"],
        json!(format!(
            "This program is {RELEASE}; the server's release is not read: it waits on `store`."
        ))
    );
    assert_eq!(output["ok"], true);
    Ok(())
}

/// A server that answers the health call though it is not ready fails `store` alone.
///
/// Scenario: `munus doctor --data data --space unanchored`, whose server answers `/readyz` 503,
/// its anchor not answering, and the health of a quiet space.
///
/// Expected behavior:
/// - `store` fails, and every other check is `ok`.
#[test]
fn a_server_not_ready_that_reads_its_health_fails_store_alone() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "unanchored"], &[])?;

    assert_eq!(states(&output), each("ok", &[("store", "failed")]));
    Ok(())
}

/// A credential the server does not take as the owner's fails `credential`, and every check after
/// it waits on it.
///
/// Scenario: `munus doctor --data data` at the space `foreign`, whose health the server refuses
/// `not_holder`; and at `untaken`, where it does not take the token; then `foreign` at a served
/// munus, `--server`, with `MUNUS_TOKEN`.
///
/// Expected behavior:
/// - in each, `credential` fails with the same message;
/// - at `foreign` by `--data`, its fix names `--owner` and the owner the `server.ready` line
///   names; at `untaken`, and at a served munus, the credential of the space's owner;
/// - `version` and every check after `credential` are unread naming it, and `ok` is true.
#[test]
fn a_credential_not_taken_as_the_owner_s_fails_credential() -> Result<(), Failed> {
    let foreign =
        "Run it again with `--owner` and the owner that the server's `server.ready` line names.";
    let untaken = "Run it again with the credential of the space's owner.";
    for (space, fix) in [("foreign", foreign), ("untaken", untaken)] {
        let output = doctor(&["--data", "data", "--space", space], &[])?;

        let others = [
            ("profile", "ok"),
            ("server", "ok"),
            ("credential", "failed"),
        ];
        assert_eq!(states(&output), each("unread", &others), "{space}");
        assert_eq!(
            check(&output, "credential"),
            &json!({
                "id": "credential",
                "state": "failed",
                "message": "The server did not take this credential as its owner's.",
                "fix": fix,
                "acts": "operator"
            })
        );
        assert_eq!(
            check(&output, "doors")["message"],
            "Not read: it waits on `credential`."
        );
        assert_eq!(output["ok"], true);
    }
    let token = [("MUNUS_TOKEN", Some("served-token"))];
    let served = ["--server", "http://127.0.0.1:7117", "--space", "foreign"];
    let output = doctor(&served, &token)?;
    assert_eq!(check(&output, "credential")["fix"], untaken);
    Ok(())
}

/// With `--data` and no server, `server` fails followed by the folder's start, `credential` reads
/// the folder alone, and the rest wait on `server`.
///
/// Scenario: `munus doctor --data data --port 1`, where no server answers, the folder holding its
/// token; and `munus doctor --data nowhere --port 1`, whose folder holds none.
///
/// Expected behavior:
/// - `server` fails, saying `http://127.0.0.1:1`, followed by `munus serve --data data --port 1`;
/// - `version` is unread, saying this program's release and naming `server`;
/// - `credential` is `ok` for the folder that holds the token, and fails for the one that holds
///   none, saying to start the server once with it;
/// - every other check after `server` is unread, naming it.
#[test]
fn with_data_and_no_server_the_folder_alone_is_read() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--port", "1"], &[])?;

    let others = [
        ("profile", "ok"),
        ("server", "failed"),
        ("credential", "ok"),
    ];
    assert_eq!(states(&output), each("unread", &others));
    let server = check(&output, "server");
    assert_eq!(
        server["message"],
        "No server answers at http://127.0.0.1:1."
    );
    assert_eq!(server["next"], "munus serve --data data --port 1");
    assert_eq!(
        output["next_actions"][0]["command"],
        "munus serve --data data --port 1"
    );
    assert_eq!(
        check(&output, "version")["message"],
        json!(format!(
            "This program is {RELEASE}; the server's release is not read: it waits on `server`."
        ))
    );
    assert_eq!(
        check(&output, "store")["message"],
        "Not read: it waits on `server`."
    );

    let output = doctor(&["--data", "nowhere", "--port", "1"], &[])?;
    assert_eq!(check(&output, "credential")["state"], "failed");
    let fix = check(&output, "credential")["fix"]
        .as_str()
        .unwrap_or_default();
    assert!(
        fix.starts_with("Start the server once with this folder"),
        "{fix}"
    );
    Ok(())
}

/// A folder that holds no token, at a server that answers, fails `credential`, and the rest wait
/// on it.
///
/// Scenario: `munus doctor --data nowhere`, at the test world's server.
///
/// Expected behavior:
/// - `server` is `ok`, `credential` failed, and every check after it unread.
#[test]
fn a_folder_with_no_token_at_a_server_fails_credential() -> Result<(), Failed> {
    let output = doctor(&["--data", "nowhere"], &[])?;

    let others = [
        ("profile", "ok"),
        ("server", "ok"),
        ("credential", "failed"),
    ];
    assert_eq!(states(&output), each("unread", &others));
    assert_eq!(output["ok"], true);
    Ok(())
}

/// A profile that does not read fails `profile`, with its refusal's own fix, and every other
/// check waits on it.
///
/// Scenario: `munus doctor --data data` with `MUNUS_SERVER` set to `ftp://example`, no URL a
/// profile takes.
///
/// Expected behavior:
/// - `profile` fails naming `MUNUS_SERVER`, its fix that of `invalid_setting`;
/// - every other check is unread, naming `profile`; `ok` is true.
#[test]
fn a_profile_that_does_not_read_fails_profile() -> Result<(), Failed> {
    let output = doctor(
        &["--data", "data"],
        &[("MUNUS_SERVER", Some("ftp://example"))],
    )?;

    assert_eq!(states(&output), each("unread", &[("profile", "failed")]));
    let profile = check(&output, "profile");
    assert_eq!(
        profile["message"],
        "The profile does not read: MUNUS_SERVER."
    );
    assert_eq!(
        profile["fix"],
        "Set the setting to one of the values that `expected` gives, or unset it."
    );
    assert_eq!(
        check(&output, "server")["message"],
        "Not read: it waits on `profile`."
    );
    assert_eq!(output["ok"], true);
    Ok(())
}

/// A served munus is checked with the profile's credential, as its owner, and a server it names
/// that does not answer offers no start.
///
/// Scenario: `munus doctor --server http://127.0.0.1:7117`, `MUNUS_TOKEN` set; and `munus doctor
/// --server http://127.0.0.1:1`.
///
/// Expected behavior:
/// - the first is healthy;
/// - in the second, `server` fails with no next command and `credential` waits on `server`.
#[test]
fn a_served_munus_is_checked_with_the_profile_s_credential() -> Result<(), Failed> {
    let token = [("MUNUS_TOKEN", Some("served-token"))];
    let output = doctor(&["--server", "http://127.0.0.1:7117"], &token)?;
    assert_eq!(states(&output), each("ok", &[]));

    let output = doctor(&["--server", "http://127.0.0.1:1"], &token)?;
    let others = [("profile", "ok"), ("server", "failed")];
    assert_eq!(states(&output), each("unread", &others));
    assert!(check(&output, "server").get("next").is_none());
    assert_eq!(output["next_actions"], json!([]));
    Ok(())
}

/// A server the client will not call with the token is refused `server_untrusted`, as every leaf
/// that reaches a server refuses it, and no check is written.
///
/// Scenario: `munus doctor --server http://192.0.2.1:7117`, a documentation address on no network
/// of this machine's, written `http`, in a world calling through the client of munus.
///
/// Expected behavior:
/// - it refuses `server_untrusted`, its cause `in_clear`, with the registry's fix;
/// - its output holds no result, so no check.
#[test]
fn a_server_the_client_will_not_trust_is_refused_server_untrusted() -> Result<(), Failed> {
    let place = Place::new("doctor-untrusted")?;
    let state = place.state();
    let world = World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_TOKEN" => Some("served-token".into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    );
    let tree = munus_cli::tree_in(world)?;

    let output = answered(&tree, &["doctor", "--server", "http://192.0.2.1:7117"])?;

    assert_eq!(output["ok"], false, "{output}");
    assert_eq!(output["error"]["reason"], "server_untrusted");
    assert_eq!(output["error"]["details"]["cause"], "in_clear");
    let fix = wire::Refusal::server_untrusted(&wire::Text::new("in_clear")?);
    assert_eq!(output["fix"], fix.fix());
    assert!(output.get("result").is_none(), "{output}");
    Ok(())
}

/// The time `doctor` declares holds its three calls, the ready call, the health call and that call
/// again with a renewed credential, each made once within the client's 10 seconds to connect and
/// 10 to answer.
///
/// Scenario: the leaf `doctor` of a test world's tree.
///
/// Expected behavior:
/// - it declares at least three times 20 seconds.
#[test]
fn the_time_doctor_declares_holds_its_three_calls() -> Result<(), Failed> {
    let place = Place::new("doctor-time")?;
    let tree = place.tree(&[])?;

    let declared = (tree.commands().iter())
        .map(munus_cli::Command::leaf)
        .find(|leaf| leaf.path.as_str() == "doctor")
        .and_then(|leaf| leaf.timeout_seconds)
        .ok_or("the leaf doctor, and its time limit")?
        .get();

    assert!(declared >= 3 * (10 + 10), "{declared}");
    Ok(())
}

/// A server that refuses the ready call for a reason of its own, as a development server reached
/// by another name refuses `foreign_host`, is the command's refusal, relayed with its own fix, and
/// never a server to start.
///
/// Scenario: `munus doctor --data data --space renamed`, whose ready call the server refuses
/// `foreign_host`.
///
/// Expected behavior:
/// - it refuses `foreign_host`, with that reason's fix;
/// - its output holds no result, so no check and no `munus serve` to follow.
#[test]
fn a_ready_call_refused_is_the_command_s_refusal() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "renamed"], &[])?;

    assert_eq!(output["ok"], false, "{output}");
    assert_eq!(output["error"]["reason"], "foreign_host");
    assert_eq!(output["fix"], wire::Refusal::foreign_host().fix());
    assert!(output.get("result").is_none(), "{output}");
    Ok(())
}

/// A list past the ten the health shows is counted with what lies past them.
///
/// Scenario: `munus doctor --data data --space crowded`, ten doors unreached shown, the first of
/// `hold-1`, and 3 more past them.
///
/// Expected behavior:
/// - `doors` fails, naming `hold-1` as one of 13.
#[test]
fn a_list_past_the_ten_shown_counts_the_rest() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "crowded"], &[])?;

    assert_eq!(
        check(&output, "doors")["message"],
        "The door of hold-1 has stopped answering, one of 13 that have."
    );
    Ok(())
}

/// A ready call that gets no whole answer, from a server that holds the port and does not answer,
/// is the command's refusal `unavailable`, as every read leaf answers it, and never a server to
/// start.
///
/// Scenario: `munus doctor --data data --space silent`, whose ready call gets no whole answer.
///
/// Expected behavior:
/// - it refuses `unavailable`, with that reason's fix;
/// - its output holds no result, so no check and no `munus serve` to follow.
#[test]
fn a_ready_call_with_no_answer_is_refused_unavailable() -> Result<(), Failed> {
    let output = doctor(&["--data", "data", "--space", "silent"], &[])?;

    assert_eq!(output["ok"], false, "{output}");
    assert_eq!(output["error"]["reason"], "unavailable");
    assert_eq!(output["fix"], wire::Refusal::unavailable().fix());
    assert!(output.get("result").is_none(), "{output}");
    Ok(())
}
