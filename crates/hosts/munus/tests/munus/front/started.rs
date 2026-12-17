// SPDX-License-Identifier: Apache-2.0
//! What a front's start needs of its line, and what it states at munus: the agent's credential's
//! file only where the agent's card asks for a credential, and a start that needs one and names
//! none refused before it serves; the agent's card as the address's, read at start, and a card
//! munus refuses ending the start before it serves; and a munus gone before that card is stated.

use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{Place, eventually, on_both};
use super::proxy::Proxy;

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

/// The fronted address's card, as an A2A client reads it, is what the agent's card says of the
/// agent, read at start: a change to the agent's card after start shows at the next start.
///
/// Scenario: an agent `Translator`, whose card has a description, a version, a skill and media
/// types of its own; `munus front` for it at `agent/bo`; the card of `/a2a/dev/agent/bo` read
/// over A2A; the agent renamed `Someone else`; ana's message answered; the card read again.
///
/// Expected behavior:
/// - both reads give the agent's name, description, version, skill (its id, name, description,
///   tag and example) and media types, not the address's own;
/// - the second still names `Translator`.
#[test]
fn the_fronted_address_s_card_is_the_agent_s_as_read_at_start() {
    let place = Place::made("stated");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let path = "/a2a/dev/agent/bo/.well-known/agent-card.json";

    let (status, first) = crate::a2a::got(&place.running, path);
    agent.rename("Someone else");
    let task = place.send("ana", "s1", &json!("bonjour"), &[]);
    let (_, answer) = place.ended("ana", &task);
    let (_, second) = crate::a2a::got(&place.running, path);

    assert_eq!(status, 200, "{first}");
    let said = |card: &Value| {
        json!({
            "name": card["name"], "description": card["description"],
            "version": card["version"], "skills": card["skills"],
            "in": card["defaultInputModes"], "out": card["defaultOutputModes"]
        })
    };
    let agent_s = json!({
        "name": "Translator", "description": "Translates.", "version": "1.0.0",
        "skills": [{
            "id": "translate", "name": "Translate", "description": "Translates a text into English.",
            "tags": ["language"], "examples": ["translate 'bonjour'"]
        }],
        "in": ["text/plain", "text/markdown"], "out": ["text/markdown"]
    });
    assert_eq!(said(&first), agent_s);
    assert_eq!(answer, Some(json!("done: bonjour")));
    assert_eq!(said(&second), agent_s);
}

/// An address whose key holds a `/` is fronted as any other: the front attends it, and an A2A
/// client reads the agent's card at its URL, where the key is one segment, its `/` written `%2F`.
///
/// Scenario: over each binding, `munus front` with `--key cases/7`; the card of
/// `/a2a/dev/agent/cases%2F7` read over A2A; ana sends `agent/cases/7` `ask`, and replies `warm` to
/// its question.
///
/// Expected behavior:
/// - `front.ready` names the seat `agent/cases/7`;
/// - the card is `Translator`'s, its interfaces at `/a2a/dev/agent/cases%2F7`;
/// - the task ends answered `done: ask warm`.
#[test]
fn an_address_whose_key_holds_a_slash_is_fronted() {
    on_both("slashed", |place, agent| {
        let front = place.front_keyed(agent, "cases/7");
        let ready = front.ready();
        let path = "/a2a/dev/agent/cases%2F7";

        let (status, card) = crate::a2a::got(
            &place.running,
            &format!("{path}/.well-known/agent-card.json"),
        );
        let to = |id: &str, says: &str, more: &[Value]| {
            place.send_to("agent/cases/7", ("ana", id), &json!(says), more)
        };
        let task = to("p1", "ask", &[]);
        let asked = place.reads("ana", &task, "input_required");
        to("p2", "warm", &[json!(["about", ["task", task]])]);
        let (_, answer) = place.ended("ana", &task);

        let written = front.written();
        assert_eq!(ready["seat"], "agent/cases/7", "{written}");
        assert_eq!(
            (status, &card["name"]),
            (200, &json!("Translator")),
            "{card}"
        );
        let urls: Vec<&str> = (card["supportedInterfaces"].as_array().into_iter().flatten())
            .filter_map(|interface| interface["url"].as_str())
            .collect();
        assert_eq!(urls.len(), 2, "{card}");
        assert!(urls.iter().all(|url| url.ends_with(path)), "{card}");
        assert!(asked, "{written}");
        assert_eq!(answer, Some(json!("done: ask warm")), "{written}");
    });
}

/// A card munus refuses ends the start before it serves: the front prints munus's refusal, its
/// code, reason and fix with it, as its one line, and exits as its class says.
///
/// Scenario: `munus front` calling munus through a proxy that names, in the card it passes on, a
/// registration that is not there, so that munus refuses the card.
///
/// Expected behavior:
/// - it exits with a class other than 0;
/// - its one line is munus's refusal, with a code, a reason and a fix;
/// - no `front.ready` is written, and the agent is sent nothing but the card's `GET`.
#[test]
fn a_card_munus_refuses_ends_the_start_before_it_serves() {
    let place = Place::made("refused-card");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::misnaming_cards(place.running.address().port());
    let mut front = place.front_at(&agent, &[], proxy.port.to_string());

    let status = front.exited(Duration::from_secs(20));
    let written = front.out.text();
    let line: Value = serde_json::from_str(written.trim()).unwrap_or_default();

    let code = status.and_then(|status| status.code());
    assert!(code.is_some_and(|code| code != 0), "{code:?} {written}");
    assert_eq!(line["ok"], false, "{written}");
    for field in [
        &line["error"]["code"],
        &line["error"]["reason"],
        &line["fix"],
    ] {
        assert!(
            field.as_str().is_some_and(|said| !said.is_empty()),
            "{written}"
        );
    }
    assert!(!written.contains("front.ready"), "{written}");
    assert!(
        agent
            .heard()
            .iter()
            .all(|heard| heard.line.starts_with("GET"))
    );
}

/// A card munus refuses for a reason this build does not know ends the start too: the front does
/// not take it for a munus to wait for.
///
/// Scenario: as above, munus's reason said on its way back as `not_minted`, which no build knows.
///
/// Expected behavior:
/// - the front exits with a class other than 0, its one line a refusal of that reason;
/// - no `front.ready` is written.
#[test]
fn a_card_refused_for_a_reason_not_known_ends_the_start_too() {
    let place = Place::made("refused-anew");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::refusing_cards_anew(place.running.address().port());
    let mut front = place.front_at(&agent, &[], proxy.port.to_string());

    let status = front.exited(Duration::from_secs(20));
    let written = front.out.text();
    let line: Value = serde_json::from_str(written.trim()).unwrap_or_default();

    let code = status.and_then(|status| status.code());
    assert!(code.is_some_and(|code| code != 0), "{code:?} {written}");
    assert_eq!(line["error"]["reason"], "not_minted", "{written}");
    assert!(!written.contains("front.ready"), "{written}");
}

/// A munus that goes before the front stated the agent's card is said once, on standard error, as
/// the CLI says it of any command's server; the front keeps trying, and starts once munus is back.
///
/// Scenario: `munus front` calling munus through a proxy that drops the card and refuses every
/// connection after, until the front said so; then the proxy listens again.
///
/// Expected behavior:
/// - within 10 seconds, one note that no server answers at the proxy's address, and that the front
///   tries again until one does, with nothing yet on standard output;
/// - once munus is back, `front.ready`, and the agent's card at the address;
/// - still that one note, and nothing more in the log.
#[test]
fn a_munus_gone_before_the_card_is_stated_is_said_once_and_waited_for() {
    let place = Place::made("gone-at-the-card");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::gone_at_the_card(place.running.address().port());
    let note = format!(
        "note: No server answers at `http://127.0.0.1:{}`; trying again until one does.\n",
        proxy.port
    );

    let front = place.front_at(&agent, &[], proxy.port.to_string());
    let said = eventually(Duration::from_secs(10), || front.err.text().contains('\n'));
    let before = (front.err.text(), front.out.text());
    proxy.back();
    let ready = front.ready();
    let path = "/a2a/dev/agent/bo/.well-known/agent-card.json";
    let (_, card) = crate::a2a::got(&place.running, path);

    assert!(said, "{before:?}");
    assert_eq!(before, (note.clone(), String::new()));
    assert_eq!(ready["event"], "front.ready", "{ready}");
    assert_eq!(card["name"], "Translator", "{card}");
    assert_eq!(front.err.text(), note);
    assert_eq!(front.out.text().lines().count(), 1, "{}", front.out.text());
}

/// A state file that cannot be kept ends the start before it serves, the refusal naming `--state`:
/// found once a task is at the agent, it would leave the next start to send the task again.
///
/// Scenario: `munus front` with `--state` in a folder that is not there; then with `--state` naming
/// the file of the agent's credential, which no front wrote.
///
/// Expected behavior:
/// - each exits with a class other than 0, its one line a refusal of the value of `state`, its note
///   saying that the front was refused, and writes no `front.ready`;
/// - the file named is as it was.
#[test]
fn a_state_file_that_cannot_be_kept_ends_the_start_before_it_serves() {
    let place = Place::made("unkept");
    let agent = Agent::start(Ids::Forgotten);
    let kept = std::fs::read_to_string(place.at("agent.token")).unwrap();

    let ended = ["nowhere/front.state", "agent.token"].map(|state| {
        let mut front = place.front_keeping(&agent, state);
        let status = front.exited(Duration::from_secs(20));
        let code = status.and_then(|status| status.code());
        (code, front.out.text(), front.err.text())
    });

    let note = "note: `munus front` was refused: An option's value is not of the type that the \
                option takes.\n";
    for (code, written, noted) in ended {
        let line: Value = serde_json::from_str(written.trim()).unwrap_or_default();
        assert!(code.is_some_and(|code| code != 0), "{code:?} {written}");
        assert_eq!(line["error"]["reason"], "invalid_value", "{written}");
        assert_eq!(line["error"]["details"]["option"], "state", "{written}");
        assert_eq!(noted, note);
    }
    let now = std::fs::read_to_string(place.at("agent.token")).unwrap();
    assert_eq!(now, kept);
}
