// SPDX-License-Identifier: Apache-2.0
//! What a carry comes to beyond the journey: two senders of one act id each answered their own, a
//! munus that goes away lived through, and a take it never answered carried once.

use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually};
use super::proxy::Proxy;

/// Two senders who use one act id are two messages to the agent, each its own answer, even at
/// an agent that keeps message ids: the id the agent is sent says whose act it is.
///
/// Scenario: an agent that keeps message ids; ana sends `bonjour` and cy sends `hola`, each under
/// the act id `same`.
///
/// Expected behavior:
/// - the agent opened two tasks;
/// - ana's task ends answered `done: bonjour`, cy's `done: hola`.
#[test]
fn two_senders_of_one_act_id_are_each_answered_their_own() {
    let place = Place::made("same-id");
    let agent = Agent::start(Ids::Kept);
    let front = place.front(&agent, &[]);
    front.ready();

    let ana = place.send("ana", "same", &json!("bonjour"), &[]);
    let (_, ana_answer) = place.ended("ana", &ana);
    let cy = place.send("cy", "same", &json!("hola"), &[]);
    let (_, cy_answer) = place.ended("cy", &cy);

    assert_eq!(agent.tasks(), 2, "{}", front.written());
    assert_eq!(ana_answer, Some(json!("done: bonjour")));
    assert_eq!(cy_answer, Some(json!("done: hola")));
}

/// A munus that goes away for longer than one call tries is lived through: the front keeps its
/// state, says once that munus is out of reach, tries again with a pause that has a ceiling, and
/// picks up its waits, on its seat and on the open question's task, where it left them.
///
/// Scenario: ana sends `ask`, and the agent's question reaches her; munus is killed, and started
/// again on its port and data 600 ms later, longer than a call of the front tries a refused
/// connection; then ana replies to the question and sends `bonjour`, before either ends.
///
/// Expected behavior:
/// - the question's task ends answered `done: ask warm`, the new task `done: bonjour`;
/// - the front said munus was out of reach exactly once, and is still running.
#[test]
fn a_munus_away_for_longer_than_a_call_tries_is_lived_through() {
    let mut place = Place::made("away");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let asked = place.send("ana", "w1", &json!("ask"), &[]);
    let question = eventually(CARRIED, || {
        place.task("ana", &asked)["position"] == "input_required"
    });

    place.restarted(Duration::from_millis(600));
    place.send(
        "ana",
        "w2",
        &json!("warm"),
        &[json!(["about", ["task", asked]])],
    );
    let fresh = place.send("ana", "w3", &json!("bonjour"), &[]);
    let (_, replied) = place.ended("ana", &asked);
    let (_, answered) = place.ended("ana", &fresh);

    let written = front.written();
    assert!(question, "{written}");
    assert_eq!(replied, Some(json!("done: ask warm")), "{written}");
    assert_eq!(answered, Some(json!("done: bonjour")), "{written}");
    assert_eq!(written.matches("out of reach").count(), 1, "{written}");
    assert!(front.child.try_wait().unwrap().is_none(), "{written}");
}

/// An end on what no wait mends gives back every task the front holds, those it sent on to the
/// agent among them, not only those it never sent.
///
/// Scenario: ana sends `slow`; once the front's state file names it, sent on, the agent starts
/// taking another credential than its file holds, so that its next read of the task is refused
/// twice.
///
/// Expected behavior:
/// - the front ends, its last line `agent_unfit` with `why` `credential`;
/// - ana's task is `waiting` again at munus.
#[test]
fn an_end_gives_back_a_task_it_sent_on() {
    let place = Place::made("ends-sent");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "e1", &json!("slow"), &[]);
    let sent = eventually(CARRIED, || {
        std::fs::read_to_string(place.at("front.state")).is_ok_and(|text| text.contains(&task))
    });

    agent.takes("another-secret");
    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let _status = front.exited(Duration::from_secs(5));
    let written = front.written();

    assert!(sent && ended, "{written}");
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(last["error"]["details"]["why"], "credential", "{written}");
    let given = place.task("ana", &task);
    assert_eq!(given["position"], "waiting", "{given} {written}");
}

/// A take munus made and could not answer is asked again under its id, and the task is carried,
/// once: munus answers the take as the one it made, never leaving the task with nobody on it.
///
/// Scenario: a proxy between the front and munus passes the front's first take on, so that munus
/// commits it, then closes the front's connection with no answer and refuses connections for
/// 600 ms, longer than a call of the front tries; ana sends `bonjour`.
///
/// Expected behavior:
/// - the proxy withheld the take's answer, and every take it passed on was under that one id;
/// - the task ends answered `done: bonjour`, and the agent was sent one message.
#[test]
fn a_take_munus_made_and_never_answered_is_carried_once() {
    let place = Place::made("take-unanswered");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::start(place.running.address().port(), Duration::from_millis(600));
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();

    let task = place.send("ana", "t1", &json!("bonjour"), &[]);
    let (_, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(
        proxy.withheld.load(std::sync::atomic::Ordering::SeqCst),
        "{written}"
    );
    let takes = proxy.ids("take");
    assert!(
        takes.len() >= 2 && takes.iter().all(|id| *id == takes[0]),
        "{takes:?} {written}"
    );
    assert_eq!(answer, Some(json!("done: bonjour")), "{written}");
    assert_eq!(agent.sends().len(), 1);
}
