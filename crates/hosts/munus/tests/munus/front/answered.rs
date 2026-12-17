// SPDX-License-Identifier: Apache-2.0
//! What the agent answers settles its task, the same over both bindings: a refusal for good ends it
//! with words that name the refusal, an answer in hand is delivered as it is, and an answer that is
//! slow to come is waited for while its task is open. An answer the front cannot read is said in
//! the log by its shape and place, never by its words.

use serde_json::{Value, json};

use super::agent::{Agent, Ids, MARKED};
use super::place::{CARRIED, Place, eventually, on_both};

/// Whether `words` hold each of `said`.
fn holds(words: &Value, said: &[&str]) -> bool {
    words
        .as_str()
        .is_some_and(|words| said.iter().all(|said| words.contains(said)))
}

/// A message the agent refuses for good ends its task at once, with words that name the refusal:
/// the same message would be refused again, so it is sent once.
///
/// Scenario: over each binding, ana sends `refuse`, which the agent answers with A2A's error
/// `UNSUPPORTED_OPERATION`, saying `not here`.
///
/// Expected behavior:
/// - the task ends refused `failed`, its last word naming the error and what the agent said;
/// - the agent was sent one message;
/// - the log names the error, and not what the agent said.
#[test]
fn a_message_the_agent_refuses_for_good_ends_its_task_naming_the_refusal() {
    on_both("refused-first", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let task = place.send("ana", "a1", &json!("refuse"), &[]);
        let (how, words, _) = place.refused("ana", &task);

        let written = front.written();
        assert_eq!(how, "refused failed", "{written}");
        assert!(
            holds(&words, &["UNSUPPORTED_OPERATION", "not here"]),
            "{words}"
        );
        assert_eq!(agent.sends().len(), 1);
        assert!(written.contains("UNSUPPORTED_OPERATION"), "{written}");
        assert!(!written.contains("not here"), "{written}");
    });
}

/// A message that comes after the agent finished is refused by the agent, as A2A says it must be,
/// and costs the sender nothing: the agent's task is read, and its answer delivered.
///
/// Scenario: over each binding, ana sends `ask`, and the agent's question reaches her; she replies
/// `quickly`, which the agent answers half a second later with its task at work, finished a moment
/// after; and, before that answer, `warm`.
///
/// Expected behavior:
/// - the agent was sent `warm` once, on its task that had ended, and refused it;
/// - the task ends answered `done: ask quickly`;
/// - the log names the message refused by its id.
#[test]
fn a_reply_refused_since_the_agent_finished_leaves_its_answer_delivered() {
    on_both("refused-reply", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let task = place.send("ana", "b1", &json!("ask"), &[]);
        let asked = place.reads("ana", &task, "input_required");

        let about = [json!(["about", ["task", task]])];
        place.send("ana", "b2", &json!("quickly"), &about);
        place.send("ana", "b3", &json!("warm"), &about);
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert!(asked, "{written}");
        assert_eq!(
            answer,
            Some(json!("done: ask quickly")),
            "{ended} {written}"
        );
        let sent: Vec<Value> = (agent.sends().iter())
            .map(|sent| sent["message"]["parts"][0]["text"].clone())
            .collect();
        assert_eq!(sent, ["ask", "quickly", "warm"]);
        let late = ended["joined_messages"][2].as_str().unwrap();
        assert!(
            written.contains(&format!("{late}: refused: UNSUPPORTED_OPERATION")),
            "{late}: {written}"
        );
    });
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
    let said: Vec<Value> = (ended["joined_messages"].as_array().unwrap().iter())
        .map(|id| place.said("ana", id.as_str().unwrap()))
        .collect();
    let asks = "which tone?";
    assert_eq!(said, [asks, "refuse", asks, "warm", "done: ask warm"]);
}

/// An answer larger than munus takes is refused, its sender told the limit, and is not asked for
/// again: the agent would do the same work to say the same.
///
/// Scenario: over each binding, ana sends `huge`, which the agent answers with a text of 1 MiB.
///
/// Expected behavior:
/// - the task ends refused `failed`, its last word naming 1048576 bytes;
/// - the agent was sent one message.
#[test]
fn an_answer_larger_than_munus_takes_is_refused_naming_the_limit() {
    on_both("huge", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let task = place.send("ana", "c1", &json!("huge"), &[]);
        let (how, words, _) = place.refused("ana", &task);

        assert_eq!(how, "refused failed", "{}", front.written());
        assert!(holds(&words, &["1048576 bytes"]), "{words}");
        assert_eq!(agent.sends().len(), 1);
    });
}

/// A task the agent answers as it was sent, whole, is settled by that answer, with no second read:
/// an agent may keep no task it has finished.
///
/// Scenario: over each binding, ana sends `purge`, which the agent answers with its task completed
/// and then forgets.
///
/// Expected behavior:
/// - the task ends answered `done: purge`;
/// - the agent was asked for no task.
#[test]
fn an_answer_in_hand_is_delivered_with_no_second_read() {
    on_both("in-hand", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let task = place.send("ana", "d1", &json!("purge"), &[]);
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert_eq!(answer, Some(json!("done: purge")), "{ended} {written}");
        assert!(agent.called("GetTask").is_empty(), "{:?}", agent.calls());
    });
}

/// An answer in no shape the front reads is no outage that a wait mends: its task is refused
/// `failed` at once, with words its sender can act on; and the log names the shape and the place
/// its reader stopped at, never a word of the agent's.
///
/// Scenario: over each binding, ana sends `garble`, which the agent answers with neither a task nor
/// a message; then `mumble`, answered with marked words where a task should be.
///
/// Expected behavior:
/// - each task ends refused `failed`, its last word saying the answer cannot be read, and not the
///   marked words;
/// - the log says, for the second, `not a task or a message`, with a line and a column;
/// - nothing the front wrote, to either stream or to a file, holds the marked words;
/// - the front is still running.
#[test]
fn an_answer_in_no_shape_is_refused_and_logged_by_its_place_alone() {
    on_both("garbled", |place, agent| {
        let mut front = place.front(agent, &[]);
        front.ready();

        for (id, text) in [("e1", "garble"), ("e2", "mumble")] {
            let task = place.send("ana", id, &json!(text), &[]);
            let (how, words, _) = place.refused("ana", &task);
            assert_eq!(how, "refused failed", "{text}: {}", front.written());
            assert!(holds(&words, &["can read"]), "{text}: {words}");
            assert!(!holds(&words, &[MARKED]), "{text}: {words}");
        }

        let written = front.written();
        let line = (written.lines())
            .rfind(|line| line.contains("front.failed"))
            .unwrap();
        assert!(
            line.contains("not a task or a message: line 1, column"),
            "{line}"
        );
        assert!(!written.contains(MARKED), "{written}");
        assert!(!place.files().contains(MARKED));
        assert!(front.child.try_wait().unwrap().is_none(), "{written}");
    });
}

/// A conversation the agent answers with messages is one conversation there, as one it answers
/// with tasks is: each message of a munus conversation is said in the context the agent gave.
///
/// Scenario: over each binding, ana sends `talk one`, then `talk two` about that message; the agent
/// answers each with a message, in the context it was sent in, or else in one of its own.
///
/// Expected behavior:
/// - the tasks end answered `said: talk one` and `said: talk two`;
/// - the first was sent with no context, the second in the agent's, `agent-context-1`.
#[test]
fn a_conversation_answered_with_messages_stays_one_at_the_agent() {
    on_both("messages", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let one = place.send("ana", "f1", &json!("talk one"), &[]);
        let (ended, first) = place.ended("ana", &one);
        let about = [json!(["about", ["message", ended["message"]]])];
        let two = place.send("ana", "f2", &json!("talk two"), &about);
        let (_, second) = place.ended("ana", &two);

        let written = front.written();
        assert_eq!(first, Some(json!("said: talk one")), "{written}");
        assert_eq!(second, Some(json!("said: talk two")), "{written}");
        let contexts: Vec<Value> = (agent.sends().iter())
            .map(|sent| sent["message"]["contextId"].clone())
            .collect();
        assert_eq!(contexts, [Value::Null, json!("agent-context-1")]);
    });
}

/// An agent that answers with a message once its work is done is waited for as long as its task is
/// open at munus, and its message is sent once; its sender reads that the task is worked on.
///
/// Scenario: over each binding, ana sends `talk late`, which the agent answers once told to; the
/// task reads `working`; then the agent is told to.
///
/// Expected behavior:
/// - the task ends answered `said: talk late`, and the agent was sent one message.
#[test]
fn an_answer_that_comes_once_the_work_is_done_is_waited_for() {
    on_both("late", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let task = place.send("ana", "g1", &json!("talk late"), &[]);
        let working = place.reads("ana", &task, "working");
        agent.finish();
        let (ended, answer) = place.ended("ana", &task);

        let written = front.written();
        assert!(working, "{written}");
        assert_eq!(answer, Some(json!("said: talk late")), "{ended} {written}");
        assert_eq!(agent.sends().len(), 1);
    });
}

/// A message still open at the agent is dropped once its task has ended at munus, and holds no
/// place of the front's after.
///
/// Scenario: `--at-once 1`; ana sends `talk late`, which the agent never answers; once the agent
/// has it, ana cancels the task; cy sends `purge`.
///
/// Expected behavior:
/// - cy's task ends answered `done: purge`;
/// - the agent was sent two messages.
#[test]
fn a_message_still_open_is_dropped_once_its_task_is_canceled() {
    let place = Place::made("dropped");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &["--at-once", "1"]);
    front.ready();

    let open = place.send("ana", "h1", &json!("talk late"), &[]);
    let heard = eventually(CARRIED, || agent.sends().len() == 1);
    place.acted("ana", ("cancel", "h2"), &json!(["task", open]));
    let next = place.send("cy", "h3", &json!("purge"), &[]);
    let (_, answer) = place.ended("cy", &next);

    let written = front.written();
    assert!(heard, "{written}");
    assert_eq!(answer, Some(json!("done: purge")), "{written}");
    assert_eq!(agent.sends().len(), 2);
}

/// A task the agent forgets leaves nobody acting on it, over either binding, whether A2A's error
/// says so by its code or by its reason: the front refuses it `failed`, saying the agent no longer
/// knows it and may have done part of it, sends nothing again, and forgets it in its state file.
///
/// Scenario: over each binding, ana sends `vanish`, a task the agent forgets at its first read, as
/// one that restarted between the message and the read.
///
/// Expected behavior:
/// - the task ends refused `failed`, its last word saying the agent no longer knows it;
/// - the agent was sent one message; the state file no longer names the task.
#[test]
fn a_task_the_agent_forgets_in_flight_is_refused_at_once() {
    on_both("forgot-flight", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();

        let task = place.send("ana", "i1", &json!("vanish"), &[]);
        let (how, words, _) = place.refused("ana", &task);

        assert_eq!(how, "refused failed", "{}", front.written());
        assert!(holds(&words, &["no longer knows", "part of"]), "{words}");
        assert_eq!(agent.sends().len(), 1);
        // The entry goes once the refusal is made, after the sender can read it.
        let forgotten = eventually(CARRIED, || !place.kept().contains(&task));
        assert!(forgotten, "the forgotten task stayed in the state file");
    });
}

/// A reply to a question the agent has forgotten is refused as a task it forgot is: the sender
/// is told at once, never left waiting on `working`.
///
/// Scenario: over each binding, ana sends `ask`, and the agent's question reaches her; the agent
/// forgets every task; ana replies `warm`.
///
/// Expected behavior:
/// - the task ends refused `failed`, its last word saying the agent no longer knows it.
#[test]
fn a_reply_to_a_question_the_agent_forgot_is_refused_at_once() {
    on_both("forgot-question", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let task = place.send("ana", "j1", &json!("ask"), &[]);
        let asked = place.reads("ana", &task, "input_required");

        agent.forget();
        let about = [json!(["about", ["task", task]])];
        place.send("ana", "j2", &json!("warm"), &about);
        let (how, words, _) = place.refused("ana", &task);

        let written = front.written();
        assert!(asked, "{written}");
        assert_eq!(how, "refused failed", "{written}");
        assert!(holds(&words, &["no longer knows"]), "{words}");
    });
}
