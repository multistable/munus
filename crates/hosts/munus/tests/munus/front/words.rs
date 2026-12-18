// SPDX-License-Identifier: Apache-2.0
//! What the agent waits for reaches the sender, in its words or in the front's: a question the task
//! waits on, put again where the reply was none or the agent said more in a message, held back by a
//! limit and told once, and an authorization, which no reply gives.

use serde_json::json;

use super::agent::{Agent, CHATS, Ids};
use super::place::{CARRIED, Place, eventually, on_both};
use super::proxy::{Proxy, Switched};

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

/// What an agent says in a message, in answer to a reply, reaches the sender where the agent's task
/// still asks: the question is put again with those words as what it asks.
///
/// Scenario: over each binding, ana sends `ask`, and the agent's question reaches her; she replies
/// `chat`, which the agent answers with a message, its task asking still; she replies `warm`.
///
/// Expected behavior:
/// - the messages that joined the task are the question, `chat`, the agent's message, `warm` and the
///   answer, the task reading `input_required` before the last reply;
/// - the task ends answered `done: ask warm`.
#[test]
fn a_message_in_answer_to_a_reply_is_what_the_question_asks_next() {
    on_both("chats", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let task = place.send("ana", "c1", &json!("ask"), &[]);
        let asked = place.reads("ana", &task, "input_required");

        let about = [json!(["about", ["task", task]])];
        place.send("ana", "c2", &json!("chat"), &about);
        let again = eventually(CARRIED, || place.joined("ana", &task).len() == 3);
        let position = place.task("ana", &task)["position"].clone();
        place.send("ana", "c3", &json!("warm"), &about);
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert!(asked && again, "{ended} {written}");
        assert_eq!(position, "input_required", "{written}");
        assert_eq!(answer, Some(json!("done: ask warm")), "{ended} {written}");
        let joined = place.joined("ana", &task);
        assert_eq!(
            joined,
            ["which tone?", "chat", CHATS, "warm", "done: ask warm"]
        );
    });
}

/// What an agent says in a message while its task asks for nothing is no part of the task: the log
/// says that a message came, never its words, and the task goes on.
///
/// Scenario: over each binding, ana sends `slow`, and once it reads `working` says `chat` about it,
/// which the agent answers with a message, its task at work still; the agent is told to finish.
///
/// Expected behavior:
/// - the log names the task and says that no task holds the message, and holds none of its words;
/// - the task ends answered `done: slow`, ana's message and the answer all that joined it.
#[test]
fn a_message_no_task_holds_is_said_in_the_log() {
    on_both("aside", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let task = place.send("ana", "s1", &json!("slow"), &[]);
        let working = place.reads("ana", &task, "working");

        let about = [json!(["about", ["task", task]])];
        place.send("ana", "s2", &json!("chat"), &about);
        let said = eventually(CARRIED, || front.written().contains("no task holds"));
        agent.finish();
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert!(working && said, "{ended} {written}");
        assert!(
            written.contains(&task) && !written.contains(CHATS),
            "{written}"
        );
        assert_eq!(answer, Some(json!("done: slow")), "{ended} {written}");
        assert_eq!(place.joined("ana", &task), ["chat", "done: slow"]);
    });
}

/// A question one of munus's limits holds back is told to the log once as it is first held, however
/// often it is put again, and once as it goes through.
///
/// Scenario: behind a proxy that refuses the front's first two sends `burst`, ana sends `ask`, then
/// `note` about the task, so that the front puts the question again at once; she replies `warm`
/// once it reaches her.
///
/// Expected behavior:
/// - the front made the send three times, and the question joined the task once;
/// - the log says that munus did not take the question once, as a failure, then that it did, once,
///   as `front.through`, and no more;
/// - the task ends answered `done: ask warm`.
#[test]
fn a_question_held_back_is_told_once_and_once_as_it_goes_through() {
    let place = Place::made("held-back");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::holding_back(place.running.address().port(), "send");
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let task = place.send("ana", "h1", &json!("ask"), &[]);
    let held = eventually(CARRIED, || proxy.ids("send").len() == 1);
    let about = [json!(["about", ["task", task]])];
    place.send("ana", "h2", &json!("note"), &about);
    let asked = place.reads("ana", &task, "input_required");
    place.send("ana", "h3", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(held && asked, "{ended} {written}");
    assert_eq!(proxy.ids("send").len(), 3, "{written}");
    assert_eq!(written.matches("burst").count(), 1, "{written}");
    assert_eq!(written.matches("front.failed").count(), 1, "{written}");
    assert_eq!(written.matches("front.through").count(), 1, "{written}");
    assert_eq!(answer, Some(json!("done: ask warm")), "{ended} {written}");
    let joined = place.joined("ana", &task);
    assert_eq!(joined, ["note", "which tone?", "warm", "done: ask warm"]);
}

/// A task released at munus as a limit holds its question back is reported again before the front
/// waits on it: no wait is held on a task that only the front's own report would move.
///
/// Scenario: behind a proxy that refuses the front's first two sends `burst`, and holds the first
/// until `bo` has released the task by hand, ana sends `ask`; once the front waited on the task
/// again, she sends `note` about it, then replies `warm` once the question reaches her.
///
/// Expected behavior:
/// - no wait of the front's on the task named it `taken`;
/// - the task ends answered `done: ask warm`.
#[test]
fn a_task_released_as_its_question_is_held_back_is_reported_again_before_any_wait() {
    let place = Place::made("held-released");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::holding_back(place.running.address().port(), "send");
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    proxy.switch("send", Some(Switched::Held));
    let task = place.send("ana", "r1", &json!("ask"), &[]);
    let held = eventually(CARRIED, || proxy.ids("send").len() == 1);

    place.acted("bo", ("release", "r2"), &json!(["task", task]));
    let before = proxy.ids("wait").len();
    proxy.switch("send", None);
    let waited = eventually(CARRIED, || proxy.ids("wait").len() > before);
    let about = [json!(["about", ["task", task]])];
    place.send("ana", "r3", &json!("note"), &about);
    let asked = place.reads("ana", &task, "input_required");
    place.send("ana", "r4", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &task);

    let written = front.written();
    assert!(held && waited && asked, "{ended} {written}");
    let waits = proxy.ids("wait");
    assert!(
        !waits.iter().any(|named| named == "taken"),
        "{waits:?} {written}"
    );
    assert_eq!(answer, Some(json!("done: ask warm")), "{ended} {written}");
}
