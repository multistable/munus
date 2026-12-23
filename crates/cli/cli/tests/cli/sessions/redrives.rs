// SPDX-License-Identifier: Apache-2.0
//! `redrive`: an `assign` of a task set aside, the pair `task` alone; from the session, made as its
//! seat under its hold, the read of the task following its receipt; as the space's owner, with no
//! session, made as `owner`, nothing following its receipt and `munus again <id> --owner <owner>`
//! following a lost answer, the owner's word quoted so that the line runs back as printed; the
//! owner's options without `--owner` refused before anything is sent; the plane's refusals relayed,
//! the leaf's help following, never a line made of the task the caller named; and `again` of a
//! redrive offering what the leaf offers.

use munus_cli::session::{STATE_DIR, Sessions};
use munus_cli::{SystemPlane, SystemRandom, Tree, World};
use serde_json::{Value, json};

use super::acts::scripted;
use super::{Failed, KEY, Place, answered};
use crate::census::words_of;

/// The tree of `place` at `ana`'s key, calling the server once a call through the client of munus
/// over HTTP.
fn served(place: &Place) -> Result<Tree, Failed> {
    let state = place.state();
    Ok(munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(KEY.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    ))?)
}

/// The value of the header `name` of a request `server` heard, and its body as JSON.
fn heard(server: &scripted::Scripted, name: &str) -> Result<(String, Value), Failed> {
    let heard = server.heard();
    let value = (heard.headers.iter())
        .find(|(header, _)| header == name)
        .map_or_else(String::new, |(_, value)| value.clone());
    Ok((value, serde_json::from_str(&heard.body)?))
}

/// The commands of the next actions `line` offers.
fn next(line: &Value) -> Vec<Value> {
    (line["next_actions"].as_array().into_iter().flatten())
        .map(|next| next["command"].clone())
        .collect()
}

/// A redrive from the session is an `assign` of its task made as the session's seat under its
/// hold, and the read of the task follows its receipt.
///
/// Scenario: a place whose session `ana` holds `hold-0` at incarnation 1; `munus redrive task-1`.
///
/// Expected behavior:
/// - the plane is given one act, `assign`, made as `agent/ana` under `hold-0` at 1, stating the
///   pair `task` alone and carrying no content;
/// - the line prints a receipt, and its one next action is `munus read task task-1`.
#[test]
fn a_redrive_from_the_session_is_an_assign_made_as_its_seat_under_its_hold() -> Result<(), Failed> {
    let place = Place::new("redrive")?;

    let line = answered(&place.tree(&[])?, &["redrive", "task-1"])?;

    let given: Vec<Value> = (place.plane.given().iter())
        .map(|act| serde_json::from_str(act))
        .collect::<Result<_, _>>()?;
    let [act] = &given[..] else {
        return Err(format!("one act given, not {given:?}").into());
    };
    assert_eq!(
        (&act["act"], &act["as"], &act["under"], &act["declared"]),
        (
            &json!("assign"),
            &json!({ "seat": "agent/ana" }),
            &json!({ "hold": "hold-0", "incarnation": "1" }),
            &json!([["task", "task-1"]])
        )
    );
    assert!(act.get("content").is_none(), "{act}");
    assert_eq!(line["ok"], true, "{line}");
    assert_eq!(next(&line), [json!("munus read task task-1")]);
    Ok(())
}

/// A redrive as the space's owner is an `assign` made as `owner`, with no session and no hold,
/// and nothing follows its receipt.
///
/// Scenario: the client's scripted server, which answers an act with its receipt; `munus redrive
/// task-1 --owner owner --data data --port <its port>` in a place whose `MUNUS_KEY` names `ana`.
///
/// Expected behavior:
/// - the server hears an `assign` made as `"owner"` from the principal `owner`, stating the pair
///   `task` alone, under no hold;
/// - the line prints that act's receipt, and offers no next action;
/// - `ana`'s session holds no act.
#[test]
fn a_redrive_as_the_owner_is_an_assign_made_as_the_owner() -> Result<(), Failed> {
    let place = Place::new("redrive-owner")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let words = [
        "redrive", "task-1", "--owner", "owner", "--data", "data", "--port", &port,
    ];

    let line = answered(&served(&place)?, &words)?;

    let (principal, act) = heard(&server, "munus-principal")?;
    assert_eq!(principal, "owner");
    assert_eq!(
        (&act["act"], &act["as"], &act["declared"], act.get("under")),
        (
            &json!("assign"),
            &json!("owner"),
            &json!([["task", "task-1"]]),
            None
        )
    );
    assert_eq!(line["result"]["id"], act["id"], "{line}");
    assert_eq!(next(&line), Vec::<Value>::new());
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// An owner's option given without `--owner` is refused for usage before anything is sent.
///
/// Scenario: a place whose session is `ana`; `munus redrive task-1` with, in turn, `--data data`,
/// `--server http://127.0.0.1:7117`, `--port 7117` and `--space dev`. What varies is the option.
///
/// Expected behavior:
/// - each is refused `invalid_usage`, naming the template that nests the owner's options under
///   `--owner`;
/// - the plane is given nothing, and `ana`'s session holds no act.
#[test]
fn an_owner_s_option_without_owner_is_refused_for_usage() -> Result<(), Failed> {
    let place = Place::new("redrive-usage")?;
    let tree = place.tree(&[])?;
    let options: [&[&str]; 4] = [
        &["--data", "data"],
        &["--server", "http://127.0.0.1:7117"],
        &["--port", "7117"],
        &["--space", "dev"],
    ];

    let mut reasons = Vec::new();
    for option in options {
        let words: Vec<&str> = ["redrive", "task-1"]
            .into_iter()
            .chain(option.iter().copied())
            .collect();
        let line = answered(&tree, &words)?;
        reasons.push((
            line["error"]["reason"].clone(),
            line["error"]["details"]["usage"].clone(),
        ));
    }

    let usage = json!(
        "munus redrive <task> [--owner <owner> [--data <data>] [--server <server>] [--port <port>] [--space <space>]]"
    );
    assert_eq!(reasons, vec![(json!("invalid_usage"), usage); 4]);
    assert_eq!(place.plane.given().len(), 0);
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// A redrive as an owner whose name holds a space and a quote, its answer lost, names `munus again
/// <id> --owner <owner>` with the owner's word quoted, and that line, run back as printed, lands it.
///
/// Scenario: the client's scripted server, which drops the first act and answers the next with its
/// receipt; `munus redrive task-1 --owner "ana o'neil" --data data --port <its port>`; then its
/// next action, split as a shell splits it.
///
/// Expected behavior:
/// - the redrive is refused `unsure`, and its one next action is `munus again <id> --owner 'ana
///   o'\''neil'`;
/// - split as a shell splits it, the line is `again`, the id, `--owner` and the owner's word whole;
/// - run back, it prints the receipt of that id; the server heard the same bytes twice.
#[test]
fn a_lost_redrive_as_an_owner_names_again_with_the_owner_s_word_quoted() -> Result<(), Failed> {
    let place = Place::new("redrive-lost")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = served(&place)?;
    let owner = "ana o'neil";

    let lost = answered(
        &tree,
        &[
            "redrive", "task-1", "--owner", owner, "--data", "data", "--port", &port,
        ],
    )?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the act's id")?
        .to_owned();
    let offered = next(&lost);
    let line = offered
        .first()
        .and_then(Value::as_str)
        .ok_or("a next action")?;
    let words = words_of(line).ok_or("a line of munus")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let again = answered(&tree, &words)?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(
        offered,
        [json!(format!(r"munus again {id} --owner 'ana o'\''neil'"))]
    );
    assert_eq!(words, ["again", id.as_str(), "--owner", owner]);
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    let calls = [server.heard(), server.heard()];
    assert_eq!(calls[0].body, calls[1].body);
    Ok(())
}

/// The plane's refusals of a redrive are relayed, each followed by the leaf's help, and none by a
/// line made of the task the caller named, which the plane did not find.
///
/// Scenario: the client's scripted server, which answers 409 with the problems `no_such_fact`,
/// `no_power` and `not_set_aside` in turn; `munus redrive task-1 --owner owner --data data --port
/// <its port>`, three times. What varies is the problem.
///
/// Expected behavior:
/// - each line is refused with the problem's reason;
/// - each one next action is `munus redrive --help`.
#[test]
fn a_refused_redrive_offers_the_help_and_no_line_of_the_task() -> Result<(), Failed> {
    let place = Place::new("redrive-refused")?;
    let refusals = [
        wire::Refusal::no_such_fact(),
        wire::Refusal::no_power(),
        wire::Refusal::not_set_aside(),
    ];
    let mut script = Vec::new();
    for refusal in &refusals {
        let problem = wire::Problem::new(refusal.clone(), 409, None)?;
        script.push(scripted::Step::Answer(
            409,
            serde_json::to_string(&problem)?,
        ));
    }
    let server = scripted::Scripted::start(script);
    let port = server.address().port().to_string();
    let tree = served(&place)?;
    let words = [
        "redrive", "task-1", "--owner", "owner", "--data", "data", "--port", &port,
    ];

    let mut said = Vec::new();
    for _ in &refusals {
        let line = answered(&tree, &words)?;
        said.push((line["error"]["reason"].clone(), next(&line)));
    }

    let help = vec![json!("munus redrive --help")];
    assert_eq!(
        said,
        [
            (json!("no_such_fact"), help.clone()),
            (json!("no_power"), help.clone()),
            (json!("not_set_aside"), help),
        ]
    );
    Ok(())
}

/// `again` of a redrive whose answer was lost offers what the leaf offers: the read of its task.
///
/// Scenario: the client's scripted server, which drops the first act and answers the next with its
/// receipt; a session `ana` at its address; `munus redrive task-lost`, then `munus again <id>`.
///
/// Expected behavior:
/// - the redrive is refused `unsure`, its next action `munus again <id>`;
/// - `again` prints that act's receipt, its one next action `munus read task task-lost`.
#[test]
fn again_of_a_redrive_offers_the_read_of_its_task() -> Result<(), Failed> {
    let place = Place::new("redrive-again")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let mut session = place.session(KEY);
    session.server = format!("http://{}", server.address());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    let tree = served(&place)?;

    let lost = answered(&tree, &["redrive", "task-lost"])?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the act's id")?
        .to_owned();
    let again = answered(&tree, &["again", &id])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(next(&lost), [json!(format!("munus again {id}"))]);
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    assert_eq!(next(&again), [json!("munus read task task-lost")]);
    Ok(())
}
