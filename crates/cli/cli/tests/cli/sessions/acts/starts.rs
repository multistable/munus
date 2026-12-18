// SPDX-License-Identifier: Apache-2.0
//! What a session's acts say they are made under across its starts: what it left unsure goes on
//! under its own new start alone, and while a start's answer is lost, the hold its acts say.

use munus_cli::session::SESSION;
use serde_json::{Value, json};

use super::given;
use crate::sessions::{Failed, Place, answered};

/// A session that starts anew goes on with what it left unsure, sent again under the new start,
/// so that munus never refuses it for the start its own session replaced; while the answer of a
/// start anew is lost, which may have replaced it, its acts say no hold; and while that of a start
/// presenting an incarnation is, which changes neither, they say the one they did.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose answer the plane loses;
/// `munus register --data data`, then `munus again <id>`; `munus register --data data --role once
/// --incarnation 1`, whose answer it loses, and `munus send agent/bo --text status`; then `munus
/// register --data data --role once`, whose answer it loses, and the same send.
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
    answered(&tree, &["register", "--data", "data"])?;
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

/// A start anew goes on only with what its own session left unsure: an act that another session
/// at the key, named by `MUNUS_SESSION`, left unsure stays under that session's start, so that
/// munus refuses it once the new start replaced that one.
///
/// Scenario: at the key `ana`, a session named `a` starts, and its `munus send agent/once --text
/// status` loses its answer; a session named `b` starts at the same key, and sends that act again
/// with `munus again <id>`.
///
/// Expected behavior:
/// - the act is sent again under `a`'s start, `hold-1` at 1.
#[test]
fn a_start_anew_goes_on_with_none_of_another_session_s_unsure_acts() -> Result<(), Failed> {
    let place = Place::new("another-s")?;
    let (a, b) = (
        place.tree(&[(SESSION, Some("a"))])?,
        place.tree(&[(SESSION, Some("b"))])?,
    );

    answered(&a, &["register", "--data", "data"])?;
    let sent = answered(&a, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    answered(&b, &["register", "--data", "data"])?;
    answered(&b, &["again", id])?;

    let retried: Value = serde_json::from_str(&place.plane.again()[0])?;
    assert_eq!(
        retried["under"],
        json!({ "hold": "hold-1", "incarnation": "1" })
    );
    Ok(())
}
