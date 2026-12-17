// SPDX-License-Identifier: Apache-2.0
//! What a front's start needs of its line: the agent's credential's file only where the agent's
//! card asks for a credential, and a start that needs one and names none refused before it serves.

use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::Place;

/// An agent whose card asks for no credential is fronted with no `--agent-token`, and is sent
/// none.
///
/// Scenario: an agent whose card declares no security scheme; `munus front` for it with no
/// `--agent-token`; ana sends `bonjour`.
///
/// Expected behavior:
/// - `front.ready` names `Translator`;
/// - the task ends answered `done: bonjour`;
/// - no call the agent read carried an `authorization` header.
#[test]
fn a_card_that_asks_no_credential_is_fronted_without_one() {
    let place = Place::made("open");
    let agent = Agent::start(Ids::Forgotten);
    agent.asks_nothing();
    let front = place.front_without_token(&agent);

    let ready = front.ready();
    let task = place.send("ana", "o1", &json!("bonjour"), &[]);
    let (ended, answer) = place.ended("ana", &task);

    assert_eq!(
        (&ready["event"], &ready["card"]),
        (&json!("front.ready"), &json!("Translator")),
        "{}",
        front.written()
    );
    assert_eq!(ended["ending"], "completed", "{ended}");
    assert_eq!(answer, Some(json!("done: bonjour")));
    let presented = (agent.heard().iter())
        .flat_map(|heard| heard.headers.iter())
        .any(|(name, _)| name == "authorization");
    assert!(!presented);
}

/// An agent whose card asks for a credential, started with no `--agent-token`, is refused at
/// start, naming the option, before the front serves anything.
///
/// Scenario: an agent whose card asks for a bearer credential; `munus front` for it with no
/// `--agent-token`.
///
/// Expected behavior:
/// - it exits 1, having printed one line: `agent_unfit`, `why` `credential`, `named`
///   `--agent-token`, and no `front.ready`;
/// - the agent was asked for its card alone, and sent nothing.
#[test]
fn a_card_that_asks_a_credential_is_refused_without_one_naming_the_option() {
    let place = Place::made("closed");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front_without_token(&agent);

    let status = front.exited(Duration::from_secs(20));
    let written = front.out.text();
    let line: Value = serde_json::from_str(written.trim()).unwrap_or_default();

    assert_eq!(
        status.and_then(|status| status.code()),
        Some(1),
        "{written}"
    );
    assert_eq!(line["error"]["reason"], "agent_unfit", "{written}");
    assert_eq!(
        (
            &line["error"]["details"]["why"],
            &line["error"]["details"]["named"]
        ),
        (&json!("credential"), &json!("--agent-token"))
    );
    assert!(!written.contains("front.ready"));
    assert!(
        agent
            .heard()
            .iter()
            .all(|heard| heard.line.starts_with("GET"))
    );
}
