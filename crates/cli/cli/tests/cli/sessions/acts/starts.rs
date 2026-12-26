// SPDX-License-Identifier: Apache-2.0
//! What a session's acts say they are made under across its starts: what it left unsure goes on
//! under its own new start, a start anew ends what another session left, and while a start's
//! answer is lost, the hold its acts say.

use munus_cli::session::SESSION;
use serde_json::{Value, json};

use super::given;
use crate::sessions::{Failed, KEY, Place, answered};

/// A session that starts anew goes on with what it left unsure, sent again under the new start,
/// so that munus never refuses it for the start its own session replaced; while the answer of a
/// start anew is lost, which may have replaced it, its acts say no hold; and while that of a start
/// presenting an incarnation is, which changes neither, they say the one they did.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose answer the plane loses;
/// `munus register --role agent --data data`, then `munus again <id>`; `munus register --data data
/// --role once --incarnation 1`, whose answer it loses, and `munus send agent/bo --text status`;
/// then `munus register --data data --role once`, whose answer it loses, and the same send.
///
/// Expected behavior:
/// - the first send was made under `hold-0` at 1, and is sent again, its id the same, under
///   `hold-1`, which the start was answered with, at 1 too;
/// - the second send says `hold-1` at 1, and the last no hold.
#[test]
fn an_act_left_unsure_goes_on_under_its_session_s_new_start() -> Result<(), Failed> {
    let place = Place::new("goes-on")?;
    let tree = place.tree(&[])?;

    let sent = answered(&tree, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&tree, &["register", "--role", "agent", "--data", "data"])?;
    let again = answered(&tree, &["again", id])?;
    let status = ["send", "agent/bo", "--text", "status"];
    let rejoin = [
        "register",
        "--data",
        "data",
        "--role",
        "once",
        "--incarnation",
        "1",
    ];
    answered(&tree, &rejoin)?;
    answered(&tree, &status)?;
    answered(&tree, &["register", "--data", "data", "--role", "once"])?;
    answered(&tree, &status)?;

    let under = |hold: &str| json!({ "hold": hold, "incarnation": "1" });
    let given = given(&place)?;
    assert_eq!(given[0]["under"], under("hold-0"));
    let retried: Value = serde_json::from_str(&place.plane.again()[0])?;
    let ids = (&retried["id"], &again["result"]["id"]);
    assert_eq!(ids, (&json!(id), &json!(id)));
    assert_eq!(retried["under"], under("hold-1"));
    let sends: Vec<&Value> = (given.iter()).filter(|act| act["act"] == "send").collect();
    assert_eq!(sends[1]["under"], under("hold-1"));
    assert_eq!(sends.last().ok_or("a send")?.get("under"), None);
    Ok(())
}

/// A start anew ends what another session at its key, named by `MUNUS_SESSION`, left unsure: it
/// keeps none of it, since what landed is recorded and the rest, made under the start this one
/// replaced, would be refused.
///
/// Scenario: at the key `ana`, a session named `a` starts, and its `munus send agent/once --text
/// status` loses its answer; a session named `b` starts anew at the same key, then runs `munus
/// again <id>`.
///
/// Expected behavior:
/// - the file keeps no act;
/// - `again` is refused `nothing_to_send_again`, and sends nothing.
#[test]
fn a_start_anew_ends_what_another_session_left_unsure() -> Result<(), Failed> {
    let place = Place::new("another-s")?;
    let (a, b) = (
        place.tree(&[(SESSION, Some("a"))])?,
        place.tree(&[(SESSION, Some("b"))])?,
    );

    answered(&a, &["register", "--role", "agent", "--data", "data"])?;
    let sent = answered(&a, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&b, &["register", "--role", "agent", "--data", "data"])?;
    let again = answered(&b, &["again", id])?;

    let kept = place.kept(KEY)?.ok_or("a session")?;
    assert!(kept.unsure.is_empty(), "{:?}", kept.unsure);
    assert_eq!(again["error"]["reason"], "nothing_to_send_again", "{again}");
    assert_eq!(place.plane.again(), Vec::<String>::new());
    Ok(())
}
