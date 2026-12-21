// SPDX-License-Identifier: Apache-2.0
//! What `again` says of an id under which the session keeps no act whose answer was lost.

use serde_json::json;

use crate::sessions::{Failed, Place, answered};

/// An `again` of an act whose answer came, or of an id that names no act, is refused
/// `nothing_to_send_again`, naming the id, and offers the list of the session's unsure acts; it
/// sends nothing.
///
/// Scenario: in a place, `munus send agent/once --text status`, whose answer the plane loses;
/// `munus again <id>`, which lands; then `munus again <id>` once more, `munus again message-1`, a
/// message's id, and the line the refusal offers.
///
/// Expected behavior:
/// - the first `again` prints the receipt of that id;
/// - the second and the third are refused `nothing_to_send_again`, of the code `not_found`, each
///   naming the id it was given, and offer `munus session`;
/// - that line lists no unsure act;
/// - the plane was sent the act again once.
#[test]
fn an_again_of_an_act_whose_answer_came_is_refused_nothing_to_send_again() -> Result<(), Failed> {
    let place = Place::new("sent-again")?;
    let tree = place.tree(&[])?;

    let sent = answered(&tree, &["send", "agent/once", "--text", "status"])?;
    let id = (sent["error"]["details"]["id"].as_str()).ok_or("an id")?;
    let landed = answered(&tree, &["again", id])?;
    let refused = [
        answered(&tree, &["again", id])?,
        answered(&tree, &["again", "message-1"])?,
    ];
    let offered = refused[0]["next_actions"][0]["command"].as_str();
    let line = crate::census::words_of(offered.ok_or("a next action")?).ok_or("a line of munus")?;
    let shown = answered(&tree, &line.iter().map(String::as_str).collect::<Vec<_>>())?;

    assert_eq!(landed["result"]["id"], id);
    let said = refused.each_ref().map(|answer| {
        let error = &answer["error"];
        let next = &answer["next_actions"][0]["command"];
        (
            error["reason"].clone(),
            error["code"].clone(),
            error["details"].clone(),
            next.clone(),
        )
    });
    let nothing = |id: &str| {
        let details = json!({ "id": id });
        (
            json!("nothing_to_send_again"),
            json!("not_found"),
            details,
            json!("munus session"),
        )
    };
    assert_eq!(said, [nothing(id), nothing("message-1")]);
    assert_eq!(shown["result"]["session"]["unsure"], json!([]));
    assert_eq!(place.plane.again().len(), 1);
    Ok(())
}
