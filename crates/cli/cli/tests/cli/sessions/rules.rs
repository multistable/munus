// SPDX-License-Identifier: Apache-2.0
//! The owner's `rule`: the act of the wire's form, made as `owner` and called as the space's owner;
//! its retry kept first in a file of the owner's own, which lives while its answer is lost and
//! which `munus again <id> --key owner` settles; and an agent's session at the owner's key, which
//! is never written.

use munus_cli::session::{STATE_DIR, Sessions};
use munus_cli::{SystemPlane, SystemRandom, Tree, World};
use serde_json::{Value, json};

use super::acts::scripted;
use super::{Failed, KEY, Place, answered};

/// The tree of `place`, its state directory set and `MUNUS_KEY` naming `ana`, calling the server
/// once a call through the client of munus over HTTP.
fn tree(place: &Place) -> Result<Tree, Failed> {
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

/// The owner's `rule` is the act of the wire's form, made as `owner` and called as the space's
/// owner, and its file is gone once the receipt decides it.
///
/// Scenario: the client's scripted server, which answers an act with its receipt; `munus rule
/// agent --data data --port <its port> --eligible any --scope key` in a place whose `MUNUS_KEY`
/// names `ana`.
///
/// Expected behavior:
/// - it prints the receipt;
/// - the server hears a `rule` made as `"owner"`, declaring `agent`, then `["eligible","any"]`
///   and `["scope","key"]`, from the principal `owner`;
/// - no file is kept at the key `owner`, and `ana`'s session holds no act.
#[test]
fn the_owner_s_rule_is_the_wire_s_form_made_as_the_owner() -> Result<(), Failed> {
    let place = Place::new("rule")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let words = [
        "rule",
        "agent",
        "--data",
        "data",
        "--port",
        &port,
        "--eligible",
        "any",
        "--scope",
        "key",
    ];

    let line = answered(&tree(&place)?, &words)?;

    assert_eq!(line["ok"], true, "{line}");
    let (principal, act) = heard(&server, "munus-principal")?;
    assert_eq!(principal, "owner");
    assert_eq!(
        (&act["act"], &act["as"], &act["declared"]),
        (
            &json!("rule"),
            &json!("owner"),
            &json!(["agent", ["eligible", "any"], ["scope", "key"]])
        )
    );
    assert_eq!(line["result"]["id"], act["id"], "{line}");
    assert!(place.kept("owner")?.is_none());
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// The owner's `rule` whose answer was lost is kept in a file of the owner's own, never an
/// agent's, and `munus again <id> --key owner` lands it.
///
/// Scenario: the client's scripted server, which drops the first act and answers the next with its
/// receipt; `munus rule agent --data data --port <its port>` in a place whose `MUNUS_KEY` names
/// `ana`; then the next action it names.
///
/// Expected behavior:
/// - the rule is refused `unsure`, and its one next action is `munus again <id> --key owner`;
/// - the file at the key `owner` keeps the act under that id, as the space's owner, with no seat
///   of an agent; `ana`'s session holds no act;
/// - `munus again <id> --key owner` prints the receipt of that id, and the owner's file is gone.
#[test]
fn a_rule_whose_answer_was_lost_is_kept_in_the_owner_s_own_file() -> Result<(), Failed> {
    let place = Place::new("rule-lost")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;

    let lost = answered(&tree, &["rule", "agent", "--data", "data", "--port", &port])?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the rule's id")?
        .to_owned();
    let next = lost["next_actions"][0]["command"].clone();
    let owner = place.kept("owner")?.ok_or("the owner's file")?;
    let again = answered(&tree, &["again", &id, "--key", "owner"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(next, json!(format!("munus again {id} --key owner")));
    assert_eq!(
        (
            owner.principal.as_str(),
            owner.seat.as_str(),
            owner.hold.is_none()
        ),
        ("owner", "owner", true)
    );
    assert_eq!(
        owner
            .unsure
            .iter()
            .map(|kept| kept.id.as_str())
            .collect::<Vec<_>>(),
        [id.as_str()]
    );
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    assert!(place.kept("owner")?.is_none());
    Ok(())
}

/// An agent's session kept at the owner's key is never written by the owner's `rule`, and nothing
/// is sent.
///
/// Scenario: `ana`'s session written at the key `owner` as well; `munus rule agent --data data`.
///
/// Expected behavior:
/// - it stops with a fault of the session's file, printing no receipt;
/// - the session at `owner` is as it was, holding no act.
#[test]
fn an_agent_s_session_at_the_owner_s_key_is_never_written() -> Result<(), Failed> {
    let place = Place::new("rule-agent")?;
    let mut agent = place.session(KEY);
    agent.key = "owner".to_owned();
    Sessions::at(&place.state())?.write(&agent, &SystemRandom)?;

    let line = answered(&tree(&place)?, &["rule", "agent", "--data", "data"]);

    assert!(line.is_err(), "{line:?}");
    let kept = place.kept("owner")?.ok_or("the agent's session")?;
    assert_eq!((kept.seat.as_str(), kept.unsure.len()), ("agent/ana", 0));
    Ok(())
}

/// A second rule, while the owner's file keeps another whose answer was lost, is sent to its own
/// line's server, never the one the kept act names.
///
/// Scenario: `munus rule desk --data data --port <a port where nothing listens>`, which keeps its
/// act; then `munus rule agent --data data --port <the scripted server's>`, whose server answers
/// with a receipt.
///
/// Expected behavior:
/// - the first is refused `not_running`, and the owner's file keeps its act;
/// - the second prints the receipt, and its server hears the `rule` of `agent`;
/// - the owner's file still keeps the first act alone.
#[test]
fn a_rule_is_sent_to_its_own_line_s_server_whatever_the_owner_s_file_keeps() -> Result<(), Failed> {
    let place = Place::new("rule-two")?;
    let nobody = scripted::nobody().port().to_string();
    let server = scripted::Scripted::start(vec![scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;

    let first = answered(
        &tree,
        &["rule", "desk", "--data", "data", "--port", &nobody],
    )?;
    let second = answered(&tree, &["rule", "agent", "--data", "data", "--port", &port])?;

    assert_eq!(first["error"]["reason"], "not_running", "{first}");
    assert_eq!(second["ok"], true, "{second}");
    let (_, act) = heard(&server, "munus-principal")?;
    assert_eq!(act["declared"], json!(["agent"]));
    let owner = place.kept("owner")?.ok_or("the owner's file")?;
    assert_eq!(owner.unsure.len(), 1);
    assert!(
        owner.unsure[0].says.contains("desk"),
        "{}",
        owner.unsure[0].says
    );
    Ok(())
}
