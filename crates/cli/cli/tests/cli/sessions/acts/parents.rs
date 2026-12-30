// SPDX-License-Identifier: Apache-2.0
//! `munus send --parent` through the line alone (§10): the pair it adds to each form of a send, in
//! its order; and the reasons a server refuses a parent with, which `munus describe send` lists.

use munus_cli::session::Sessions;
use munus_cli::{SystemRandom, Tree};
use serde_json::{Value, json};

use super::given;
use crate::sessions::{Failed, KEY, Place, answered};

/// Returns the program in `place`, whose session is `ana`'s with the turn `u` open.
fn turning(place: &Place) -> Result<Tree, Failed> {
    let mut session = place.session(KEY);
    session.open = Some("u".to_owned());
    Sessions::at(&place.state())?.write(&session, &SystemRandom)?;
    place.tree(&[])
}

/// What `send` states after its address for each form of it that names a parent, in the order the
/// wire reads: beside the turn the session has open, which it names by itself.
///
/// Scenario: in a place whose session `ana` holds the turn `u` open, `munus send agent/bo --text
/// status --parent task-7`; with that and `--about task-1`; to `agent/bo` and `agent/cy`; and to
/// both with `--plan` (§4.7, §5, §10). What varies is the options.
///
/// Expected behavior:
/// - each act's last pair is its turn's, `u`, and its parent's, named as a task by its id, is before
///   it: after what the send is about, and before that it is a plan.
#[test]
fn a_send_names_its_parent_in_the_wire_s_form_beside_its_session_s_turn() -> Result<(), Failed> {
    let place = Place::new("parents")?;
    let tree = turning(&place)?;
    let (parent, turn) = (json!(["parent", ["task", "task-7"]]), json!(["turn", "u"]));
    let both = json!(["agent/bo", "agent/cy"]);
    let cases: [(&[&str], Value); 4] = [
        (&["agent/bo"], json!(["agent/bo", parent, turn])),
        (
            &["agent/bo", "--about", "task-1"],
            json!(["agent/bo", ["about", ["task", "task-1"]], parent, turn]),
        ),
        (&["agent/bo", "agent/cy"], json!([both, parent, turn])),
        (
            &["agent/bo", "agent/cy", "--plan"],
            json!([both, parent, ["plan", true], turn]),
        ),
    ];

    for (options, _) in &cases {
        let line = [
            &["send"],
            *options,
            &["--text", "status", "--parent", "task-7"],
        ];
        answered(&tree, &line.concat())?;
    }

    // A plan's expiry is reckoned from the machine's clock, so it is left out of what is compared.
    let expiry = |pair: &Value| pair.get(0).is_some_and(|name| name == "expires");
    let stated: Vec<Value> = (given(&place)?.iter())
        .map(|act| {
            let pairs = act["declared"].as_array().into_iter().flatten();
            pairs.filter(|pair| !expiry(pair)).cloned().collect()
        })
        .collect();
    assert_eq!(stated, cases.map(|(_, declared)| declared));
    Ok(())
}

/// `munus describe send` lists each reason a server refuses a send's parent with, so that an agent
/// reads them before it sends.
///
/// Scenario: in a place of its own, `munus describe send`.
///
/// Expected behavior:
/// - its errors hold `parent_unnamed`, `parent_without_turn`, `not_fetched` and `hops`;
/// - its template holds `[--parent <parent>]`, and its arguments the option, described in the text
///   below, which no line has to give.
#[test]
fn describe_lists_what_a_send_s_parent_is_refused_with() -> Result<(), Failed> {
    let place = Place::new("parents-described")?;
    let tree = place.tree(&[])?;

    let described = answered(&tree, &["describe", "send"])?;

    let leaf = &described["result"]["leaf"];
    for reason in [
        "parent_unnamed",
        "parent_without_turn",
        "not_fetched",
        "hops",
    ] {
        let errors = leaf["errors"].as_array().ok_or("a list of errors")?;
        assert!(errors.contains(&json!({ "reason": reason })), "{reason}");
    }
    let template = leaf["template"].as_str().ok_or("a template")?;
    assert!(template.contains("[--parent <parent>]"), "{template}");
    let arguments = leaf["arguments"].as_array().ok_or("a list of arguments")?;
    let parent = arguments.iter().find(|option| option["name"] == "parent");
    assert_eq!(
        parent,
        Some(&json!({
            "name": "parent",
            "description": "The task the message is for, one that its turn fetched: needed where the turn fetched several and the message opens a new task.",
            "required": false,
            "type": "string"
        }))
    );
    Ok(())
}
