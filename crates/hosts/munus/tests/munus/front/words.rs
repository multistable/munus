// SPDX-License-Identifier: Apache-2.0
//! What the agent waits for reaches the sender, in its words or in the front's: a question the task
//! waits on, put again where the reply was none, and an authorization, which no reply gives.

use serde_json::json;

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually, on_both};

/// An agent that waits for an authorization says so to the sender once, with no reply asked for, and
/// is read until it has it: the authorization is made outside, and no credential is asked for.
///
/// Scenario: over each binding, ana sends `sign in`, and the agent's words on where reach her; she
/// sends `note` about the task, which the agent answers with the same task, waiting still; the
/// agent is told to finish, as where the authorization is made.
///
/// Expected behavior:
/// - the task reads `working`, never `input_required`, while the agent waits;
/// - it ends answered `done: sign in`, the messages that joined it the agent's words, once, ana's,
///   and the answer.
#[test]
fn an_authorization_the_agent_waits_for_is_told_once_and_waited_for() {
    on_both("sign-in", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let task = place.send("ana", "a1", &json!("sign in"), &[]);
        let told = eventually(CARRIED, || place.joined("ana", &task).len() == 1);
        let position = place.task("ana", &task)["position"].clone();

        let about = [json!(["about", ["task", task]])];
        place.send("ana", "a2", &json!("note"), &about);
        let noted = eventually(CARRIED, || agent.sends().len() == 2);
        agent.finish();
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert!(told && noted, "{ended} {written}");
        assert_eq!(position, "working", "{written}");
        assert_eq!(answer, Some(json!("done: sign in")), "{ended} {written}");
        let words = "sign in at https://agents.example/in";
        let joined = place.joined("ana", &task);
        assert_eq!(joined, [words, "note", "done: sign in"], "{written}");
    });
}

/// A question with no words still says what is asked of the sender: input, which the agent gave no
/// words for.
///
/// Scenario: ana sends `ask silently`, which the agent answers asking for input with no message; she
/// replies `warm`.
///
/// Expected behavior:
/// - the task reads `input_required`, and the question says that the agent asks for input and gave
///   no words;
/// - the task ends answered `done: ask silently warm`.
#[test]
fn a_question_with_no_words_says_that_input_is_asked_for() {
    let place = Place::made("wordless");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "b1", &json!("ask silently"), &[]);
    let asked = place.reads("ana", &task, "input_required");
    let question = place.joined("ana", &task);

    let about = [json!(["about", ["task", task]])];
    place.send("ana", "b2", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(asked, "{ended} {written}");
    let says = "The agent asks for input, and gave no words.";
    assert_eq!(question, [says], "{written}");
    assert_eq!(answer, Some(json!("done: ask silently warm")), "{written}");
}

/// A reply the agent refuses while it still asks leaves the question open, and the sender is asked
/// it again, so that it knows to say something else.
///
/// Scenario: ana sends `ask`, and the agent's question reaches her; she replies `refuse`, which the
/// agent refuses; its question reaches her again; she replies `warm`.
///
/// Expected behavior:
/// - the messages that joined the task are the question, `refuse`, the question, `warm` and the
///   answer;
/// - the task ends answered `done: ask warm`.
#[test]
fn a_question_is_put_again_after_a_reply_the_agent_refused() {
    let place = Place::made("asked-again");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "k1", &json!("ask"), &[]);
    let joined = |count: usize| {
        eventually(CARRIED, || {
            let joined = place.task("ana", &task)["joined_messages"].clone();
            joined
                .as_array()
                .is_some_and(|joined| joined.len() == count)
        })
    };
    let asked = joined(1);

    let about = [json!(["about", ["task", task]])];
    place.send("ana", "k2", &json!("refuse"), &about);
    let again = joined(3);
    place.send("ana", "k3", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(asked && again, "{ended} {written}");
    assert_eq!(answer, Some(json!("done: ask warm")), "{written}");
    let asks = "which tone?";
    assert_eq!(
        place.joined("ana", &task),
        [asks, "refuse", asks, "warm", "done: ask warm"]
    );
}
