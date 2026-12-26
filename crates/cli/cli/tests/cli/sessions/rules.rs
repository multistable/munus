// SPDX-License-Identifier: Apache-2.0
//! The owner's `rule`: the act of the wire's form, made as `owner` and called as the space's owner;
//! its retry kept first in a file of the owner's own, among the owners' files apart from every
//! agent's session, which lives while its answer is lost and which `munus again <id> --owner owner`
//! settles, and whose miss offers the leaf's help; an agent's session at the owner's name, never
//! touched; and the same line run again after a lost answer, which sends the kept act again under
//! its id, as a start's does.

use munus_cli::session::{STATE_DIR, Session, Sessions};
use munus_cli::{SystemPlane, SystemRandom, Tree, World};
use serde_json::{Value, json};

use super::acts::scripted;
use super::{Failed, KEY, Place, answered};

/// The tree of `place`, its state directory set and `MUNUS_KEY` naming `key`, calling the server
/// once a call through the client of munus over HTTP.
fn tree_at(place: &Place, key: &'static str) -> Result<Tree, Failed> {
    let state = place.state();
    Ok(munus_cli::tree_in(World::new(
        move |name| match name {
            STATE_DIR => Some(state.clone().into_os_string()),
            "MUNUS_KEY" => Some(key.into()),
            _ => None,
        },
        Some(place.root().to_path_buf()),
        SystemRandom,
        SystemPlane::trying(std::num::NonZeroU32::MIN),
    ))?)
}

/// The tree of `place` at `ana`'s key.
fn tree(place: &Place) -> Result<Tree, Failed> {
    tree_at(place, KEY)
}

/// The owner's file of `place` at `owner`, among the owners' files, where one is kept.
fn owners(place: &Place, owner: &str) -> Result<Option<Session>, Failed> {
    Ok(Sessions::owners(&place.state())?.read(owner)?)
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
/// - no owner's file is kept, and `ana`'s session holds no act.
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
    assert!(owners(&place, "owner")?.is_none());
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// The owner's `rule` whose answer was lost is kept in a file of the owner's own, and
/// `munus again <id> --owner owner` lands it, once.
///
/// Scenario: the client's scripted server, which drops the first act and answers the next with its
/// receipt; `munus rule agent --data data --port <its port>` in a place whose `MUNUS_KEY` names
/// `ana`; then the next action it names.
///
/// Expected behavior:
/// - the rule is refused `unsure`, and its one next action is `munus again <id> --owner owner`;
/// - the owner's file keeps the act under that id, as the space's owner; no agent's session is
///   kept at `owner`, and `ana`'s session holds no act;
/// - `munus again <id> --owner owner` prints the receipt of that id; the server heard the same
///   bytes twice and nothing more, and the owner's file is gone.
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
    let owner = owners(&place, "owner")?.ok_or("the owner's file")?;
    let again = answered(&tree, &["again", &id, "--owner", "owner"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(next, json!(format!("munus again {id} --owner owner")));
    assert_eq!(
        (owner.principal(), owner.hold.is_none()),
        (Some("owner"), true)
    );
    assert_eq!(
        owner
            .unsure
            .iter()
            .map(|kept| kept.id.as_str())
            .collect::<Vec<_>>(),
        [id.as_str()]
    );
    assert!(place.kept("owner")?.is_none());
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    let calls = [server.heard(), server.heard()];
    assert_eq!(server.rest().len(), 0);
    assert_eq!(calls[0].body, calls[1].body);
    assert!(owners(&place, "owner")?.is_none());
    Ok(())
}

/// The owner's `rule` whose answer was lost, made as an owner whose name holds a space and a quote,
/// names `munus again <id> --owner <owner>` with the owner's word quoted as the literal retry quotes
/// a word, and that line, run back as printed, lands it.
///
/// Scenario: the client's scripted server, which drops the first act and answers the next with its
/// receipt; `munus rule agent --owner "ana o'neil" --data data --port <its port>`; then its next
/// action, split as a shell splits it.
///
/// Expected behavior:
/// - the rule is refused `unsure`, and its one next action is `munus again <id> --owner 'ana
///   o'\''neil'`;
/// - split as a shell splits it, the line is `again`, the id, `--owner` and the owner's word whole;
/// - run back, it prints the receipt of that id; the server heard the same bytes twice.
#[test]
fn a_lost_rule_names_again_with_the_owner_s_word_quoted() -> Result<(), Failed> {
    let place = Place::new("rule-quoted")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;
    let owner = "ana o'neil";

    let lost = answered(
        &tree,
        &[
            "rule", "agent", "--owner", owner, "--data", "data", "--port", &port,
        ],
    )?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the rule's id")?
        .to_owned();
    let next = lost["next_actions"][0]["command"].clone();
    let words =
        crate::census::words_of(next.as_str().ok_or("a next action")?).ok_or("a line of munus")?;
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let again = answered(&tree, &words)?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!(
        next,
        json!(format!(r"munus again {id} --owner 'ana o'\''neil'"))
    );
    assert_eq!(words, ["again", id.as_str(), "--owner", owner]);
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    let calls = [server.heard(), server.heard()];
    assert_eq!(calls[0].body, calls[1].body);
    Ok(())
}

/// An owner's `again` whose answer is lost again names the same line, `--owner` and the owner's
/// word quoted with it, so that it sends the act again from the owner's file and not the session.
///
/// Scenario: the client's scripted server, which drops the first two acts and answers the next
/// with its receipt; `munus rule agent --owner "ana o'neil" --data data --port <its port>`; then its
/// next action, split as a shell splits it, twice.
///
/// Expected behavior:
/// - the rule and the first `again` are each refused `unsure`, each followed by the one line
///   `munus again <id> --owner 'ana o'\''neil'`;
/// - the second `again` prints the receipt of that id; the server heard the same bytes three times.
#[test]
fn an_owner_s_again_lost_again_names_the_owner_s_line_again() -> Result<(), Failed> {
    let place = Place::new("rule-lost-twice")?;
    let server = scripted::Scripted::start(vec![
        scripted::Step::Drop,
        scripted::Step::Drop,
        scripted::Step::Receipt,
    ]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;
    let words = |line: &Value| -> Result<Vec<String>, Failed> {
        let line = line["next_actions"][0]["command"]
            .as_str()
            .ok_or("a next action")?;
        Ok(crate::census::words_of(line).ok_or("a line of munus")?)
    };
    let answered_words = |words: &[String]| {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        answered(&tree, &words)
    };

    let lost = answered(
        &tree,
        &[
            "rule",
            "agent",
            "--owner",
            "ana o'neil",
            "--data",
            "data",
            "--port",
            &port,
        ],
    )?;
    let again = answered_words(&words(&lost)?)?;
    let landed = answered_words(&words(&again)?)?;

    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the rule's id")?
        .to_owned();
    let line = json!([{
        "command": format!(r"munus again {id} --owner 'ana o'\''neil'"),
        "description": "Send the owner's act again under its id"
    }]);
    assert_eq!(
        (&lost["error"]["reason"], &lost["next_actions"]),
        (&json!("unsure"), &line),
        "{lost}"
    );
    assert_eq!(
        (&again["error"]["reason"], &again["next_actions"]),
        (&json!("unsure"), &line),
        "{again}"
    );
    assert_eq!(landed["result"]["id"], json!(id), "{landed}");
    let calls = [server.heard(), server.heard(), server.heard()];
    assert!(calls.iter().all(|call| call.body == calls[0].body));
    Ok(())
}

/// An agent's session at the owner's name is apart from the owner's file: the owner's `rule`, its
/// answer lost and then settled, lands, and the session is as it was throughout.
///
/// Scenario: an agent registered at the key `owner`, its session written there; the client's
/// scripted server, which drops the first act and answers the next with its receipt; `munus rule
/// agent --data data --port <its port>`, then `munus again <id> --owner owner`.
///
/// Expected behavior:
/// - the rule is refused `unsure`, the owner's file keeping its act, and the agent's session at
///   `owner` is as it was, holding no act;
/// - `again` prints the receipt; the agent's session is still as it was, and no owner's file is
///   left.
#[test]
fn an_agent_s_session_at_the_owner_s_name_is_apart_from_the_owner_s_file() -> Result<(), Failed> {
    let place = Place::new("rule-agent")?;
    let mut agent = place.session(KEY);
    agent.key = "owner".to_owned();
    agent.seat = "agent/owner".to_owned();
    Sessions::at(&place.state())?.write(&agent, &SystemRandom)?;
    let before = place.kept("owner")?.ok_or("the agent's session")?.value();
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;

    let lost = answered(&tree, &["rule", "agent", "--data", "data", "--port", &port])?;
    let between = place.kept("owner")?.ok_or("the agent's session")?.value();
    let owner = owners(&place, "owner")?.ok_or("the owner's file")?;
    let id = lost["error"]["details"]["id"]
        .as_str()
        .ok_or("the rule's id")?
        .to_owned();
    let again = answered(&tree, &["again", &id, "--owner", "owner"])?;

    assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
    assert_eq!((&between, owner.unsure.len()), (&before, 1));
    assert_eq!(again["result"]["id"], json!(id), "{again}");
    let after = place.kept("owner")?.ok_or("the agent's session")?;
    assert_eq!((after.value(), after.unsure.len()), (before, 0));
    assert!(owners(&place, "owner")?.is_none());
    Ok(())
}

/// A second rule, while the owner's file keeps another whose answer was lost, is sent to its own
/// line's server, never the one the kept act names.
///
/// Scenario: `munus rule desk --data data --port <a scripted server's, which drops every call>`,
/// whose answer is lost, so it keeps its act; then `munus rule agent --data data --port <another
/// scripted server's>`, whose server answers with a receipt.
///
/// Expected behavior:
/// - the first is refused `unsure`, and the owner's file keeps its act;
/// - the second prints the receipt, and its server hears the `rule` of `agent`; the first server
///   hears the `rule` of `desk` alone;
/// - the owner's file still keeps the first act alone.
#[test]
fn a_rule_is_sent_to_its_own_line_s_server_whatever_the_owner_s_file_keeps() -> Result<(), Failed> {
    let place = Place::new("rule-two")?;
    let dropping = scripted::Scripted::start(vec![scripted::Step::Drop]);
    let lost = dropping.address().port().to_string();
    let server = scripted::Scripted::start(vec![scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let tree = tree(&place)?;

    let first = answered(&tree, &["rule", "desk", "--data", "data", "--port", &lost])?;
    let second = answered(&tree, &["rule", "agent", "--data", "data", "--port", &port])?;

    assert_eq!(first["error"]["reason"], "unsure", "{first}");
    assert_eq!(second["ok"], true, "{second}");
    let (_, act) = heard(&server, "munus-principal")?;
    assert_eq!(act["declared"], json!(["agent"]));
    let (_, dropped) = heard(&dropping, "munus-principal")?;
    assert_eq!(dropped["declared"], json!(["desk"]));
    assert_eq!(dropping.rest().len(), 0);
    let owner = owners(&place, "owner")?.ok_or("the owner's file")?;
    assert_eq!(owner.unsure.len(), 1);
    assert!(
        owner.unsure[0].says.contains("desk"),
        "{}",
        owner.unsure[0].says
    );
    Ok(())
}

/// The same line run again after a lost answer sends the kept act again under its id, byte for
/// byte, for the owner's `rule` and for a session's start alike: the step they share keeps a
/// retry first and finds it by what the line says.
///
/// Scenario: the client's scripted server, which drops the first call and answers the next with its
/// receipt; `munus rule agent --data data --port <its port>` twice. Then, at the key `once`, where
/// no session is kept, `munus register --role agent --data data` twice, on the place's plane, which
/// loses the answer of an act naming `once` the first time it hears its id.
///
/// Expected behavior:
/// - each first run is refused `unsure`, and each second prints the receipt of the first's id;
/// - the scripted server hears the rule twice, the same bytes, and nothing more; the place's plane
///   is given the start once as never sent, then once again, its same bytes;
/// - no owner's file is left, and `once`'s session holds no act.
#[test]
fn the_same_line_run_again_sends_the_kept_act_again_under_its_id() -> Result<(), Failed> {
    let place = Place::new("resend")?;
    let server = scripted::Scripted::start(vec![scripted::Step::Drop, scripted::Step::Receipt]);
    let port = server.address().port().to_string();
    let rule = ["rule", "agent", "--data", "data", "--port", &port];
    let rules = tree(&place)?;
    let starts = place.tree(&[("MUNUS_KEY", Some("once"))])?;
    let start = ["register", "--role", "agent", "--data", "data"];

    let lost = [answered(&rules, &rule)?, answered(&starts, &start)?];
    let again = [answered(&rules, &rule)?, answered(&starts, &start)?];

    for (lost, again) in lost.iter().zip(&again) {
        assert_eq!(lost["error"]["reason"], "unsure", "{lost}");
        let id = &lost["error"]["details"]["id"];
        assert!(
            again["result"]["id"] == *id || again["result"]["register"]["hold"].is_string(),
            "{again}"
        );
    }
    let calls = [server.heard(), server.heard()];
    assert_eq!(server.rest().len(), 0);
    assert_eq!(calls[0].body, calls[1].body);
    let (given, sent_again) = (place.plane.given(), place.plane.again());
    assert_eq!((given.len(), sent_again.len()), (1, 1));
    assert_eq!(given[0], sent_again[0]);
    assert!(owners(&place, "owner")?.is_none());
    assert_eq!(place.kept("once")?.ok_or("once's session")?.unsure.len(), 0);
    Ok(())
}

/// An attend settles the session's own takes whose answer was lost, and never the owner's act kept
/// apart: `again` reaches the owner's file only by `--owner`.
///
/// Scenario: in a place, `munus rule lost --data data`, whose answer the plane loses, so the
/// owner's file keeps its act; then `munus pull task-1`, `munus take task-once`, whose answer the
/// plane loses the first time, and `munus attend`.
///
/// Expected behavior:
/// - the rule and the take are each refused `unsure`;
/// - the attend prints its receipt, the take sent again before it and the rule never;
/// - the owner's file still keeps the rule's act, and `ana`'s session no act.
#[test]
fn an_attend_settles_the_session_s_own_takes_never_the_owner_s_act() -> Result<(), Failed> {
    let place = Place::new("rule-attend")?;
    let tree = place.tree(&[])?;

    let ruled = answered(&tree, &["rule", "lost", "--data", "data"])?;
    answered(&tree, &["pull", "task-1"])?;
    let took = answered(&tree, &["take", "task-once"])?;
    let attended = answered(&tree, &["attend"])?;

    assert_eq!(ruled["error"]["reason"], "unsure", "{ruled}");
    assert_eq!(took["error"]["reason"], "unsure", "{took}");
    assert!(attended["result"]["id"].is_string(), "{attended}");
    let order = place.plane.order();
    assert!(order.contains(&"again take".to_owned()), "{order:?}");
    assert!(!order.iter().any(|call| call == "again rule"), "{order:?}");
    assert_eq!(
        owners(&place, "owner")?
            .ok_or("the owner's file")?
            .unsure
            .len(),
        1
    );
    assert_eq!(place.kept(KEY)?.ok_or("ana's session")?.unsure.len(), 0);
    Ok(())
}

/// `munus again <id> --owner owner` of an id that the owner's file keeps no act under offers the
/// leaf's help, and never the session's list, which shows another file.
///
/// Scenario: a place whose `MUNUS_KEY` names `ana`, whose session keeps no act under the id, and
/// which keeps no owner's file; `munus again ffffffffffffffffffffffffffffffff --owner owner`.
///
/// Expected behavior:
/// - it is refused `nothing_to_send_again`, carrying the id;
/// - its one next action is, asserted whole, `munus again --help`, described "Show the form and
///   the options that `again` takes".
#[test]
fn an_owner_s_act_not_kept_offers_the_help_and_not_the_session() -> Result<(), Failed> {
    let place = Place::new("rule-none")?;
    let id = "ffffffffffffffffffffffffffffffff";

    let again = answered(&place.tree(&[])?, &["again", id, "--owner", "owner"])?;

    assert_eq!(
        (&again["error"]["reason"], &again["error"]["details"]),
        (&json!("nothing_to_send_again"), &json!({ "id": id })),
        "{again}"
    );
    assert_eq!(
        again["next_actions"],
        json!([{
            "command": "munus again --help",
            "description": "Show the form and the options that `again` takes",
        }])
    );
    Ok(())
}
