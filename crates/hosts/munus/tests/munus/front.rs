// SPDX-License-Identifier: Apache-2.0
//! `munus front` as a person runs it: the built program beside a running `munus serve --data` and
//! an A2A agent of the tests' own on the loopback address (`agent`), which knows nothing of munus.
//! A sender of munus works with the agent as with any session: its message reaches the agent, the
//! agent's answer is the task's, a question goes through the agent's same task, a refusal and a
//! cancel go each way; a restart answers once; two senders never share a conversation there; an
//! agent out of reach keeps its task; no credential is written anywhere.

mod agent;
mod answered;
mod carried;
mod custody;
mod kept;
mod place;
mod proxy;
mod started;
mod turns;
mod words;

use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{Value, json};

use self::agent::{Agent, Ids};
use self::place::{AGENT_TOKEN, CARRIED, Place, counting, eventually};
use crate::serve::running::{act, dev, registration};

/// A message reaches the agent and its answer the sender; a part's `url` is passed on and never
/// fetched; the front's first line says the agent's name, its binding and its seat.
///
/// Scenario: the agent, `munus front` for it at `agent/bo`; ana sends `bonjour`, then a message of
/// two parts, a text and a `url` naming a server that counts what reaches it.
///
/// Expected behavior:
/// - `front.ready` names `Translator`, `JSONRPC` and `agent/bo`;
/// - the first task ends answered `done: bonjour`, the agent's artifact's text;
/// - the agent was sent the `url` as it came, and the counting server was reached by nothing.
#[test]
fn a_message_reaches_the_agent_and_its_answer_the_sender() {
    let place = Place::made("answers");
    let agent = Agent::start(Ids::Forgotten);
    let (url, reached) = counting();
    let front = place.front(&agent, &[]);

    let ready = front.ready();
    let task = place.send("ana", "a1", &json!("bonjour"), &[]);
    let parts = json!({ "parts": [{ "text": "see" }, { "url": url }] });
    let other = place.send("ana", "a2", &parts, &[]);
    let (ended, answer) = place.ended("ana", &task);
    place.ended("ana", &other);

    assert_eq!(ready["event"], "front.ready", "{ready}");
    assert_eq!(
        (&ready["card"], &ready["binding"], &ready["seat"]),
        (&json!("Translator"), &json!("JSONRPC"), &json!("agent/bo"))
    );
    assert_eq!(ended["ending"], "completed", "{ended}");
    assert_eq!(answer, Some(json!("done: bonjour")));
    let sends = agent.sends();
    let sent = (sends.iter())
        .map(|params| &params["message"]["parts"][1]["url"])
        .find(|url| !url.is_null());
    assert_eq!(sent, Some(&json!(url)), "{sends:?}");
    assert_eq!(reached.load(Ordering::SeqCst), 0);
}

/// The agent's question reaches the sender on munus's task, and the sender's reply the agent's
/// same task, heard by the front's wait on the task, not by a read on a timer.
///
/// Scenario: ana sends `ask`; the agent asks `which tone?`; ana reads the question and replies
/// `warm` on the task.
///
/// Expected behavior:
/// - the task reads `input_required` with the question among its messages;
/// - the agent is sent the reply on its one task, in its own context;
/// - the task ends answered `done: ask warm`, and the agent opened one task.
#[test]
fn a_question_and_its_reply_go_through_the_agent_s_same_task() {
    let place = Place::made("question");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();

    let task = place.send("ana", "q1", &json!("ask in time"), &[]);
    let asked = eventually(CARRIED, || {
        place.task("ana", &task)["position"] == "input_required"
    });
    let seen = place.task("ana", &task);
    let question = seen["joined_messages"][0]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let said = place.said("ana", &question);
    place.send(
        "ana",
        "q2",
        &json!("warm"),
        &[json!(["about", ["task", task]])],
    );
    let (ended, answer) = place.ended("ana", &task);

    assert!(asked, "{seen}");
    assert_eq!(said, json!("which tone?"));
    let reply = agent
        .calls()
        .into_iter()
        .filter(|(method, _)| method == "SendMessage")
        .nth(1)
        .unwrap();
    assert_eq!(reply.1["message"]["taskId"], "agent-task-1");
    assert_eq!(reply.1["message"]["contextId"], "agent-context-1");
    assert_eq!(ended["ending"], "completed", "{ended}");
    assert_eq!(answer, Some(json!("done: ask in time warm")));
    assert_eq!(agent.tasks(), 1);
}

/// A refusal and a cancel go each way: the agent's rejection and failure are munus's refusals with
/// the agent's last word on the task, its cancel munus's refusal, and munus's cancel the agent's.
///
/// Scenario: ana sends `reject`, `fail` and `slow` together, the last of which the agent works on until canceled; ana
/// cancels the third at munus.
///
/// Expected behavior:
/// - the first ends refused `declined`, the second refused `failed`, each with the agent's word
///   among its messages;
/// - the third ends canceled, the agent was asked `CancelTask` of its task, and the state file no
///   longer names it.
#[test]
fn a_refusal_and_a_cancel_each_way() {
    let place = Place::made("refusals");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();

    let [rejected, failing, slow] = [("r1", "reject"), ("r2", "fail"), ("r3", "slow")]
        .map(|(id, text)| place.send("ana", id, &json!(text), &[]));
    let (declined, _) = place.ended("ana", &rejected);
    let (failed, _) = place.ended("ana", &failing);
    let working = eventually(CARRIED, || {
        place.task("ana", &slow)["position"] == "working"
    });
    let cancel = json!({ "id": "r4", "act": "cancel", "as": { "seat": "agent/ana" }, "declared": [["task", slow]] });
    place
        .running
        .client("ana")
        .act(&dev(), &act(&cancel.to_string()))
        .unwrap();
    let canceled = eventually(CARRIED, || {
        agent
            .calls()
            .iter()
            .any(|(method, _)| method == "CancelTask")
    });

    assert_eq!(
        (&declined["ending"], &declined["detail"]),
        (&json!("refused"), &json!("declined")),
        "{declined} {}",
        front.written()
    );
    let word = declined["joined_messages"][0].as_str().unwrap();
    assert_eq!(place.said("ana", word), json!("not mine to do"));
    assert_eq!(
        (&failed["ending"], &failed["detail"]),
        (&json!("refused"), &json!("failed")),
        "{failed} {}",
        front.written()
    );
    assert!(working, "{}", place.task("ana", &slow));
    assert!(canceled, "{:?}", agent.calls());
    assert_eq!(place.task("ana", &slow)["ending"], "canceled");
    let forgotten = eventually(CARRIED, || {
        !std::fs::read_to_string(place.at("front.state"))
            .unwrap_or_default()
            .contains(&slow)
    });
    assert!(forgotten, "the canceled task stayed in the state file");
}

/// A front killed while the agent works, and started again with its state file, answers once:
/// it follows the agent's task it kept, and sends the message no second time.
///
/// Scenario: ana sends `slow`; once the state file names it, the front is killed; then started
/// again with the same file, and the agent told to finish once the restart reads its task.
///
/// Expected behavior:
/// - the task ends answered `done: slow`, the answer the one message that joined it;
/// - the agent was sent one message and holds one task.
#[test]
fn a_restart_answers_once() {
    let place = Place::made("restart");
    let agent = Agent::start(Ids::Forgotten);
    let mut first = place.front(&agent, &[]);
    first.ready();
    let task = place.send("ana", "s1", &json!("slow"), &[]);
    let kept = eventually(CARRIED, || place.kept().contains(&task));
    first.killed();
    let read = agent.called("GetTask").len();

    let again = place.front(&agent, &[]);
    again.ready();
    let followed = eventually(CARRIED, || agent.called("GetTask").len() > read);
    agent.finish();
    let (ended, answer) = place.ended("ana", &task);

    let written = again.written();
    assert!(kept && followed, "{:?}", agent.calls());
    assert_eq!(answer, Some(json!("done: slow")), "{ended} {written}");
    assert_eq!(place.joined("ana", &task), ["done: slow"], "{written}");
    assert_eq!((agent.sends().len(), agent.tasks()), (1, 1));
}

/// Two senders who use one `context` have two conversations at the agent: the front never passes
/// a sender's context on, and keeps the agent's own for each munus thread.
///
/// Scenario: ana and cy each send a message with the context `shared`.
///
/// Expected behavior:
/// - neither message the agent was sent carries `shared`;
/// - the agent holds two tasks, in two contexts.
#[test]
fn two_senders_with_one_context_have_two_conversations_at_the_agent() {
    let place = Place::made("contexts");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();

    let one = place.send("ana", "c1", &json!("now"), &[json!(["context", "shared"])]);
    let two = place.send("cy", "c2", &json!("now"), &[json!(["context", "shared"])]);
    place.ended("ana", &one);
    place.ended("cy", &two);

    let sent: Vec<Value> = agent
        .calls()
        .into_iter()
        .filter(|(method, _)| method == "SendMessage")
        .map(|(_, params)| params)
        .collect();
    assert!(
        sent.iter()
            .all(|params| params["message"]["contextId"] != "shared"),
        "{sent:?}"
    );
    assert_eq!(agent.contexts().len(), 2, "{:?}", agent.contexts());
}

/// An agent out of reach keeps its task: the front tries again with backoff and gives nothing
/// back to munus, and once the agent is up the task is answered.
///
/// Scenario: the agent goes down; ana sends `now`; for half a second the task is read as ana;
/// then the agent comes up.
///
/// Expected behavior:
/// - the task never reads `waiting` again once taken;
/// - it ends answered `done: now`.
#[test]
fn an_agent_out_of_reach_keeps_its_task_until_its_deadline() {
    let place = Place::made("reach");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    agent.down.store(true, Ordering::SeqCst);

    let task = place.send("ana", "o1", &json!("now"), &[]);
    let taken = eventually(CARRIED, || {
        place.task("ana", &task)["position"] != "waiting"
    });
    let released = eventually(Duration::from_millis(500), || {
        place.task("ana", &task)["position"] == "waiting"
    });
    agent.down.store(false, Ordering::SeqCst);
    let (_, answer) = place.ended("ana", &task);

    assert!(taken && !released, "{}", place.task("ana", &task));
    assert_eq!(answer, Some(json!("done: now")));
}

/// No credential is written anywhere: neither munus's token nor the agent's is in any line the
/// front wrote, or in its state file or its session's; and munus's token never reaches the agent,
/// which is sent its own in each call.
///
/// Scenario: a message answered, then the front stopped by `SIGTERM`.
///
/// Expected behavior:
/// - nothing the front wrote, nor any file but the token's own and the store's, holds either;
/// - every call to the agent carries `Bearer <agent token>`, and none munus's token;
/// - the front's last line is `front.stopped`, `terminated`.
#[test]
fn no_credential_is_written_anywhere() {
    let place = Place::made("credentials");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let task = place.send("ana", "n1", &json!("now"), &[]);
    place.ended("ana", &task);
    let written = front.stopped();
    let munus = place.running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();

    for (what, text) in [("written", written.clone()), ("files", place.files())] {
        assert!(
            !text.contains(AGENT_TOKEN) && !text.contains(&munus),
            "{what}: {text}"
        );
    }
    let posts: Vec<_> = agent
        .heard()
        .into_iter()
        .filter(|heard| heard.line.starts_with("POST"))
        .collect();
    for heard in &posts {
        let carried = format!("{:?}", heard.headers);
        assert!(
            carried.contains(&format!("Bearer {AGENT_TOKEN}")) && !carried.contains(&munus),
            "{carried}"
        );
        assert!(
            heard
                .headers
                .iter()
                .any(|(name, value)| name == "a2a-version" && value == "1.0")
        );
    }
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(
        (&last["event"], &last["why"]),
        (&json!("front.stopped"), &json!("terminated"))
    );
}

/// A card that changes after start is not read again: the front read it once, at start.
///
/// Scenario: the front started; the agent renames itself; ana sends a message.
///
/// Expected behavior:
/// - the card was fetched once;
/// - the message is answered at the interface read at start.
#[test]
fn a_card_that_changes_after_start_is_read_once() {
    let place = Place::made("card");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    agent.rename("Someone else");

    let task = place.send("ana", "k1", &json!("now"), &[]);
    let (_, answer) = place.ended("ana", &task);

    let cards = agent
        .heard()
        .iter()
        .filter(|heard| heard.line.starts_with("GET"))
        .count();
    assert_eq!(cards, 1);
    assert_eq!(answer, Some(json!("done: now")));
}

/// A start whose agent's credential file is missing is refused `agent_unfit`, `credential`,
/// before its seat is taken, naming the file and never a secret.
///
/// Scenario: `munus front` with `--agent-token` naming a file that is not there.
///
/// Expected behavior:
/// - it prints one refusal, `agent_unfit`, `why` `credential`, and exits 1.
#[test]
fn a_start_without_the_agent_s_credential_is_refused() {
    let place = Place::made("unfit");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &["--agent-token", "nowhere"]);
    let _status = front.exited(Duration::from_secs(20));
    let line: Value = serde_json::from_str(front.out.text().trim()).unwrap();

    assert_eq!(line["error"]["reason"], "agent_unfit", "{line}");
    assert_eq!(line["error"]["details"]["why"], "credential");
}

/// A lost state file sends the message again under the same id: an agent that keeps ids gives
/// the same task, and holds one.
///
/// Scenario: an agent that keeps message ids; ana sends `slow`; once the front's state file names
/// it, the front is killed and the file removed; the front is started again, and ana cancels the
/// task once the agent was sent the message a second time.
///
/// Expected behavior:
/// - the agent was sent the message twice, under one id, and holds one task;
/// - munus's cancel reaches that task.
#[test]
fn a_lost_state_file_sends_again_under_the_same_id() {
    let place = Place::made("lost");
    let agent = Agent::start(Ids::Kept);
    let mut first = place.front(&agent, &[]);
    first.ready();
    let task = place.send("ana", "l1", &json!("slow"), &[]);
    let kept = eventually(CARRIED, || {
        std::fs::read_to_string(place.at("front.state")).is_ok_and(|text| text.contains(&task))
    });
    first.killed();
    std::fs::remove_file(place.at("front.state")).unwrap();
    let again = place.front(&agent, &[]);
    again.ready();
    let sends = || -> Vec<Value> {
        agent
            .calls()
            .into_iter()
            .filter(|(method, _)| method == "SendMessage")
            .map(|(_, params)| params)
            .collect()
    };
    let resent = eventually(CARRIED, || sends().len() == 2);
    let cancel = json!({ "id": "l2", "act": "cancel", "as": { "seat": "agent/ana" }, "declared": [["task", task]] });
    place
        .running
        .client("ana")
        .act(&dev(), &act(&cancel.to_string()))
        .unwrap();
    let canceled = eventually(CARRIED, || {
        agent
            .calls()
            .iter()
            .any(|(method, params)| method == "CancelTask" && params["id"] == "agent-task-1")
    });

    assert!(
        kept && resent && canceled,
        "{:?} {}",
        agent.calls(),
        again.written()
    );
    let sent = sends();
    assert_eq!(
        sent[0]["message"]["messageId"],
        sent[1]["message"]["messageId"]
    );
    assert_eq!(agent.tasks(), 1);
}

/// The front holds no more tasks at the agent than `--at-once`: munus hands a seat its next task
/// while the one before waits for a reply to its question, and at the bound the front leaves it
/// waiting at munus until one ends.
///
/// Scenario: `--at-once 1`; ana sends `ask`, and the agent's question reaches her; cy sends
/// `slow`; a second on, ana replies.
///
/// Expected behavior:
/// - while the question is open, cy's task stays `waiting` at munus, and the agent holds one task;
/// - once ana's task is answered, cy's is taken and reaches the agent.
#[test]
fn at_its_bound_the_front_leaves_the_next_task_waiting_at_munus() {
    let place = Place::made("bound");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &["--at-once", "1"]);
    front.ready();
    let asked = place.send("ana", "b1", &json!("ask"), &[]);
    let question = eventually(CARRIED, || {
        place.task("ana", &asked)["position"] == "input_required"
    });
    let next = place.send("cy", "b2", &json!("slow"), &[]);
    let handed = eventually(Duration::from_secs(1), || agent.tasks() == 2);
    let waiting = place.task("cy", &next)["position"] == "waiting";
    place.send(
        "ana",
        "b3",
        &json!("warm"),
        &[json!(["about", ["task", asked]])],
    );
    let (_, answer) = place.ended("ana", &asked);
    let taken = eventually(CARRIED, || agent.tasks() == 2);

    assert!(question && !handed && waiting, "{}", front.written());
    assert_eq!(answer, Some(json!("done: ask warm")));
    assert!(taken, "{}", front.written());
}

/// A message that joins between the agent's question and its reply is sent on as itself, and the
/// reply as itself: each once, in order, neither taken for the other, and the question asked once.
///
/// Scenario: ana sends `ask`, and the agent's question reaches her; she says `note: formal` on the
/// task, which leaves the question open at the agent, then replies `warm`.
///
/// Expected behavior:
/// - the agent was sent, on its task, `note: formal` then `warm`, each once;
/// - ana saw one question, and the task ends answered `done: ask warm`.
#[test]
fn a_message_between_a_question_and_its_reply_is_each_sent_once_in_order() {
    let place = Place::made("between");
    let agent = Agent::start(Ids::Forgotten);
    let front = place.front(&agent, &[]);
    front.ready();
    let asked = place.send("ana", "m1", &json!("ask"), &[]);
    let question = eventually(CARRIED, || {
        place.task("ana", &asked)["position"] == "input_required"
    });
    let about = [json!(["about", ["task", asked]])];
    place.send("ana", "m2", &json!("note: formal"), &about);
    place.send("ana", "m3", &json!("warm"), &about);
    let (ended, answer) = place.ended("ana", &asked);

    let on_task: Vec<Value> = (agent.calls().into_iter())
        .filter(|(method, params)| {
            method == "SendMessage" && params["message"]["taskId"].is_string()
        })
        .map(|(_, params)| params["message"]["parts"][0]["text"].clone())
        .collect();
    let questions = (ended["joined_messages"].as_array().unwrap().iter())
        .filter(|id| place.said("ana", id.as_str().unwrap()) == json!("which tone?"))
        .count();
    assert!(question, "{}", front.written());
    assert_eq!(on_task, [json!("note: formal"), json!("warm")]);
    assert_eq!(questions, 1);
    assert_eq!(answer, Some(json!("done: ask warm")));
}

/// What no wait mends ends the command: the agent refusing its credential twice, the file read
/// again between, gives back the task the front held and writes one refusal, `agent_unfit`,
/// `credential`, exiting 1.
///
/// Scenario: the front runs; the agent starts taking another credential than its file holds; ana
/// sends `bonjour`.
///
/// Expected behavior:
/// - the front ends, exit 1, its last line the refusal `agent_unfit` with `why` `credential`;
/// - ana's task is given back to munus, `waiting` again.
#[test]
fn an_agent_that_refuses_its_credential_ends_the_front_and_gives_back_its_task() {
    let place = Place::made("refused");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    agent.takes("another-secret");

    let task = place.send("ana", "x1", &json!("bonjour"), &[]);
    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let status = front.exited(Duration::from_secs(5));
    let written = front.written();
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();

    assert!(ended, "{written}");
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(1),
        "{written}"
    );
    assert_eq!(
        (&last["error"]["reason"], &last["error"]["details"]["why"]),
        (&json!("agent_unfit"), &json!("credential")),
        "{written}"
    );
    let given = place.task("ana", &task);
    assert_eq!(given["position"], "waiting", "{given} {written}");
}

/// munus refusing the session's credential ends the command too: one refusal, `unauthenticated`,
/// after the log's line for each task it holds, which munus takes no release of either.
///
/// Scenario: the front runs, and holds the task of `ana`'s `slow`, which the agent works on until
/// told; the token in munus's data directory is replaced by another, written over it in place,
/// same length, so that every read of it is a token and the file stays the one munus's read
/// checks; then `ana` sends the seat a task, so that the front calls munus again, whether its wait
/// was held before the token changed or after.
///
/// Expected behavior:
/// - the front ends, its last line the refusal `unauthenticated`, exit 5, as its class says;
/// - a line before it says that the task it held was not given back.
#[test]
fn munus_refusing_the_front_s_credential_ends_it() {
    use std::io::Write as _;
    let place = Place::made("unauthenticated");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let held = place.send("ana", "u1", &json!("slow"), &[]);
    let working = place.reads("ana", &held, "working");
    let token = place.at("data").join("token");
    let mut kept = std::fs::OpenOptions::new()
        .write(true)
        .open(&token)
        .unwrap();
    kept.write_all(format!("dev_{}", "0".repeat(32)).as_bytes())
        .unwrap();
    drop(kept);
    place.send("ana", "u2", &json!("bonjour"), &[]);

    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let status = front.exited(Duration::from_secs(5));
    let written = front.written();

    assert!(working && ended, "{written}");
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(5),
        "{written}"
    );
    let lines: Vec<Value> = (written.lines())
        .filter(|line| line.starts_with('{'))
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let last = lines.last().unwrap();
    assert_eq!(last["error"]["reason"], "unauthenticated", "{written}");
    let ungiven = format!("{held}: not given back");
    let said = (lines.iter()).any(|line| {
        line["event"] == "front.failed"
            && (line["note"].as_str()).is_some_and(|note| note.starts_with(&ungiven))
    });
    assert!(said, "{written}");
}

/// A newer start at the front's seat ends the command at its next act: one refusal, `superseded`,
/// and it takes no other task, and gives back none of those it held, which are the newer start's.
///
/// Scenario: the front runs, and holds the task of `ana`'s `slow`, which the agent works on until
/// told; `bo` registers the front's seat anew; then `ana` sends the seat `bonjour`.
///
/// Expected behavior:
/// - the front ends, its last line the refusal `superseded`, exit 4, as its class says;
/// - the task it held reads `working` still, and the later one `waiting`.
#[test]
fn a_newer_start_at_the_front_s_seat_ends_it() {
    let place = Place::made("replaced");
    let agent = Agent::start(Ids::Forgotten);
    let mut front = place.front(&agent, &[]);
    front.ready();
    let held = place.send("ana", "n1", &json!("slow"), &[]);
    let working = place.reads("ana", &held, "working");

    (place.running.client("bo"))
        .act(&dev(), &registration("bo"))
        .unwrap();
    let later = place.send("ana", "n2", &json!("bonjour"), &[]);
    let ended = (front.out).until_quiet(|text| text.contains(r#""ok":false"#), CARRIED);
    let status = front.exited(Duration::from_secs(5));
    let written = front.written();

    assert!(working && ended, "{written}");
    assert_eq!(
        status.and_then(|status| status.code()),
        Some(4),
        "{written}"
    );
    let last: Value =
        serde_json::from_str(written.lines().rfind(|line| line.starts_with('{')).unwrap()).unwrap();
    assert_eq!(last["error"]["reason"], "superseded", "{written}");
    let left = [&held, &later].map(|task| place.task("ana", task)["position"].clone());
    assert_eq!(left, ["working", "waiting"], "{written}");
}
