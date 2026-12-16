// SPDX-License-Identifier: Apache-2.0
//! What is said on a task after it was sent, through the wire alone: a question its holder asks and
//! the reply, or none; a message sent again; a send that may only join; a new task in the thread of
//! an earlier message; and the name a sender gives its conversation, told to nobody else.

use munus_machine::{Acted, Pass};
use serde_json::{Value, json};

use super::attending;
use crate::journey::spoken::moved::acting;
use crate::journey::spoken::reads::viewed;
use crate::journey::spoken::signals::{kept, pulling, signalled};
use crate::journey::spoken::spoken;
use crate::space::{World, answered, lines};

/// A space in which ana, bo and cy registered, and ana sent bo `task-1` at 0 with a deadline of
/// 100, which bo took.
fn taken(name: &str) -> World {
    let world = World::new(name, lines());
    let rule = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;
    opened(&world, "owner", rule);
    for who in ["ana", "bo", "cy"] {
        let take = json!({"id": "r1", "act": "take", "as": {"seat": format!("agent/{who}")}, "declared": [format!("agent/{who}")]});
        opened(&world, who, &take.to_string());
    }
    opened(
        &world,
        "ana",
        &says(
            "ana",
            "bo",
            "a1",
            &json!([["deadline", "100"]]),
            "what is 10+1?",
        ),
    );
    opened(&world, "bo", &acting("bo", "b1", "take", "task-1", ""));
    world
}

/// `who`'s send to `to` of `text` under `id`, stating `pairs`, as the wire writes it.
fn says(who: &str, to: &str, id: &str, pairs: &Value, text: &str) -> String {
    let mut declared = vec![json!(format!("agent/{to}"))];
    declared.extend(pairs.as_array().unwrap().iter().cloned());
    let seat = json!({"seat": format!("agent/{who}")});
    let act = json!({"id": id, "act": "send", "as": seat, "declared": declared, "content": text});
    let act: wire::Act = serde_json::from_value(act).unwrap();
    serde_json::to_string(&act).unwrap()
}

/// What `line`, made by `who`, comes to: the facts its receipt names, each by its kind and its id,
/// or the reason it was refused for.
fn came(world: &World, who: &str, line: &str) -> Result<Vec<(String, String)>, String> {
    match spoken(world, who, line) {
        Ok(Acted::Receipt(receipt)) => {
            let receipt = serde_json::to_value(&receipt).unwrap();
            let named = |fact: &Value, key: &str| fact[key].as_str().unwrap().to_owned();
            Ok((receipt["opened"].as_array().unwrap().iter())
                .map(|fact| (named(fact, "kind"), named(fact, "fact")))
                .collect())
        }
        Ok(Acted::Refused { refusal, .. }) => {
            let refusal = serde_json::to_value(refusal.reason()).unwrap();
            Err(refusal.as_str().unwrap().to_owned())
        }
        other => panic!("{line} came to {other:?}"),
    }
}

/// The first fact `line`, made by `who`, opened or said: its kind and its id.
fn opened(world: &World, who: &str, line: &str) -> Option<(String, String)> {
    came(world, who, line).unwrap().first().cloned()
}

/// What `who` reads of `thing`, a kind and an id, as the wire writes it; none where nothing is seen.
fn read(world: &World, who: &str, kind: &str, id: &str) -> Option<Value> {
    let line = format!(r#"{{"as":{{"seat":"agent/{who}"}},"of":{{"{kind}":"{id}"}}}}"#);
    let seen: Value = serde_json::from_str(&viewed(world, who, &line).unwrap()?).unwrap();
    let named = if kind == "seat" { "seat" } else { kind };
    seen.get(named).cloned()
}

/// `task-1` as ana reads it.
fn task(world: &World) -> Value {
    read(world, "ana", "task", "task-1").unwrap()
}

/// The words `who`'s seat was served, each with its fact.
fn head(world: &World, who: &str) -> Vec<(String, String)> {
    let head = read(world, who, "head", &format!("agent/{who}")).unwrap();
    let text = |item: &Value, key: &str| item[key].as_str().unwrap().to_owned();
    (head["items"].as_array().unwrap().iter())
        .map(|item| (text(item, "word"), text(item, "fact")))
        .collect()
}

/// What bo's pull of `task-1` into `turn` shows of it.
fn shown(world: &World, turn: &str) -> Value {
    let kept = kept(signalled(world, "bo", &pulling(turn, &["task-1"])));
    let kept: Value = serde_json::from_str(&kept).unwrap();
    kept["pull"]["shown"][0].clone()
}

/// The pair a fact is named by.
fn named(kind: &str, id: &str) -> (String, String) {
    (kind.to_owned(), id.to_owned())
}

/// A question a task's holder asks stops the task's clock until its sender replies, and each of the
/// two learns what the other said, by its seat's head, by a read of the task and by a pull.
///
/// Scenario: ana sent bo `task-1` at 0 with a deadline of 100; bo took it and pulls it into `u1`. At
/// 10 bo asks about it, to be replied to by 60, and attends `u1`. At 30 ana says `ten` about it, and
/// bo pulls the task into `u2`, reads what she said, and answers (§4.3, §4.6, §5).
///
/// Expected behavior:
/// - bo's question is answered as `message-2`; ana reads the task `input_required`, to be replied to
///   by 60, with `message-2` joined, and her head is served `joined` for it;
/// - the attend ends the turn and leaves the task open;
/// - ana's reply is `message-3`; the task reads `working`, with nothing to reply by, and a deadline
///   of 120, 20 later, as long as its clock stood;
/// - bo's head is served `joined` for `message-3`; his pull shows the task with its first message and
///   the two that joined it, and his read of `message-3` says `ten`;
/// - his answer completes the one task.
#[test]
fn a_question_stops_the_clock_until_its_reply_and_each_party_learns_what_the_other_said() {
    let world = taken("asked-replied");
    let first = shown(&world, "u1");
    world.at(10);
    let pairs = json!([["about", ["task", "task-1"]], ["reply_by", "60"]]);
    let question = opened(
        &world,
        "bo",
        &says("bo", "ana", "b2", &pairs, "in which base?"),
    );
    let asked = task(&world);
    opened(&world, "bo", &attending("b3", "u1"));
    let attended = task(&world);

    world.at(30);
    let pairs = json!([["about", ["task", "task-1"]]]);
    let reply = opened(&world, "ana", &says("ana", "bo", "a2", &pairs, "ten"));
    let replied = task(&world);
    let again = shown(&world, "u2");
    let said = read(&world, "bo", "message", "message-3").unwrap();
    let answer = acting("bo", "b4", "answer", "task-1", r#","content":"11""#);
    opened(&world, "bo", &answer);

    assert_eq!(first["joined_messages"], Value::Null);
    assert_eq!(question, Some(named("message", "message-2")));
    assert_eq!(asked["position"], "input_required");
    assert_eq!(
        (&asked["reply_by"], &asked["deadline"]),
        (&json!("60"), &json!("100"))
    );
    assert_eq!(asked["joined_messages"], json!(["message-2"]));
    assert_eq!(head(&world, "ana")[0], named("joined", "message-2"));
    assert_eq!(attended["position"], "input_required");
    assert_eq!(reply, Some(named("message", "message-3")));
    assert_eq!(replied["position"], "working");
    assert_eq!(
        (&replied["reply_by"], &replied["deadline"]),
        (&Value::Null, &json!("120"))
    );
    assert!(head(&world, "bo").contains(&named("joined", "message-3")));
    assert_eq!(again["message"]["text"], "what is 10+1?");
    assert_eq!(again["joined_messages"], json!(["message-2", "message-3"]));
    assert_eq!(
        (&said["text"], &said["about"]),
        (&json!("ten"), &json!("task-1"))
    );
    let ended = task(&world);
    assert_eq!(
        (&ended["position"], &ended["detail"]),
        (&json!("closed"), &json!("answer"))
    );
}

/// A question nobody replies to holds its task's deadline off until its time, and then goes
/// unanswered: its asker is told, the task is at work again, and its deadline moves on by the time
/// its clock stood.
///
/// Scenario: ana sent bo `task-1` at 0 with a deadline of 100, which bo took. At 90 bo asks, to be
/// replied to by 150; the courier passes at 120, past the deadline, and at 150; at 155 bo answers
/// (§4.3, §5; §8.2, step 3).
///
/// Expected behavior:
/// - the pass at 120 records nothing, and the task reads `input_required` after it;
/// - after the pass at 150 it reads `working` with nothing to reply by, and a deadline of 160;
/// - bo's head ends with `unanswered` for the task, and ana's is told only of the question;
/// - bo's answer completes it.
#[test]
fn a_question_nobody_replied_to_tells_its_asker_and_the_task_is_at_work_again() {
    let world = taken("asked-unanswered");
    world.at(90);
    let pairs = json!([["about", ["task", "task-1"]], ["reply_by", "150"]]);
    opened(
        &world,
        "bo",
        &says("bo", "ana", "b2", &pairs, "in which base?"),
    );

    world.at(120);
    let quiet = answered(world.machine.react()).unwrap();
    let waits = task(&world);
    world.at(150);
    let pass = answered(world.machine.react()).unwrap();
    let after = task(&world);
    let (bo, ana) = (head(&world, "bo"), head(&world, "ana"));
    world.at(155);
    let answer = acting("bo", "b4", "answer", "task-1", r#","content":"11""#);
    opened(&world, "bo", &answer);

    assert!(matches!(quiet, Pass::Quiet), "{quiet:?}");
    assert_eq!(waits["position"], "input_required");
    assert!(matches!(pass, Pass::Landed { .. }), "{pass:?}");
    assert_eq!(
        (&after["position"], &after["reply_by"]),
        (&json!("working"), &Value::Null)
    );
    assert_eq!(after["deadline"], "160");
    assert_eq!(bo.last(), Some(&named("unanswered", "task-1")));
    assert_eq!(ana, [named("joined", "message-2")]);
    assert_eq!(task(&world)["detail"], "answer");
}

/// A task that ended with its question open waits for no reply.
///
/// Scenario: ana sent bo `task-1`, which bo took; at 10 bo asks, to be replied to by 60, and at 20
/// ana cancels the task (§4.3, §4.5).
///
/// Expected behavior:
/// - the task reads `closed`, canceled at 20, with nothing to reply by.
#[test]
fn a_task_that_ended_with_its_question_open_waits_for_no_reply() {
    let world = taken("asked-canceled");
    world.at(10);
    let pairs = json!([["about", ["task", "task-1"]], ["reply_by", "60"]]);
    opened(
        &world,
        "bo",
        &says("bo", "ana", "b2", &pairs, "in which base?"),
    );
    world.at(20);

    opened(&world, "ana", &acting("ana", "a2", "cancel", "task-1", ""));

    let ended = task(&world);
    assert_eq!(
        (&ended["position"], &ended["ended_at"]),
        (&json!("closed"), &json!("20"))
    );
    assert_eq!(ended["reply_by"], Value::Null);
}

/// A message that joined a task is one message however often it is sent, across a restart of the
/// server, and another act under its id is told which message has it.
///
/// Scenario: bo asks about `task-1` under `b2`, and sends the same again, through the same machine
/// and through another started on the same store; then says other words under `b2` (§8.1, step 2).
///
/// Expected behavior:
/// - each is answered with `message-2`, and one message has joined the task;
/// - the other words are refused `id_conflict`, naming `message-2`.
#[test]
fn a_message_said_on_a_task_is_one_message_however_often_it_is_sent() {
    let world = taken("asked-again");
    let pairs = json!([["about", ["task", "task-1"]], ["reply_by", "60"]]);
    let question = says("bo", "ana", "b2", &pairs, "in which base?");
    let reworded = says("bo", "ana", "b2", &pairs, "which one?");

    let first = came(&world, "bo", &question);
    let again = came(&world, "bo", &question);
    let restarted = answered((world.restarted()).act(
        &crate::journey::spoken::who("bo"),
        &std::collections::BTreeMap::new(),
        &crate::journey::spoken::act(&question),
    ));
    let other = spoken(&world, "bo", &reworded);

    assert_eq!(first, Ok(vec![named("message", "message-2")]));
    assert_eq!(again, first);
    let Ok(Acted::Receipt(restarted)) = restarted else {
        panic!("the retry came to {restarted:?}");
    };
    assert_eq!(restarted.opened[0].fact.as_str(), "message-2");
    assert_eq!(task(&world)["joined_messages"], json!(["message-2"]));
    let Ok(Acted::Refused { refusal, .. }) = other else {
        panic!("the other words came to {other:?}");
    };
    let first = wire::Text::new("message-2").unwrap();
    assert_eq!(refusal, wire::Refusal::id_conflict(Some(&first)));
}

/// A send that may only join opens nothing, whatever has become of its task by the time it lands.
///
/// Scenario: ana sent bo `task-1`, which bo took. cy, who does not see it, says about it, held to
/// joining it; bo says so to cy; then bo answers the task, and ana says about it, held to joining
/// it; and, not held, about it once more (§4.3).
///
/// Expected behavior:
/// - cy is refused `no_such_fact`, bo `not_custodian`, and ana `closed`;
/// - ana's last opens `task-2`, the one task more.
#[test]
fn a_send_that_may_only_join_is_refused_where_it_would_open_a_task() {
    let world = taken("joins");
    let joins = json!([["about", ["task", "task-1"]], ["joins", true]]);

    let unseen = came(&world, "cy", &says("cy", "bo", "c1", &joins, "and me?"));
    let third = came(&world, "bo", &says("bo", "cy", "b2", &joins, "help?"));
    let answer = acting("bo", "b4", "answer", "task-1", r#","content":"11""#);
    opened(&world, "bo", &answer);
    let ended = came(&world, "ana", &says("ana", "bo", "a2", &joins, "and 10+2?"));
    let about = json!([["about", ["task", "task-1"]]]);
    let opens = came(&world, "ana", &says("ana", "bo", "a3", &about, "and 10+2?"));

    assert_eq!(unseen, Err("no_such_fact".to_owned()));
    assert_eq!(third, Err("not_custodian".to_owned()));
    assert_eq!(ended, Err("closed".to_owned()));
    assert_eq!(opens, Ok(vec![named("task", "task-2")]));
}

/// A send about a conversation's first message opens a new task in that conversation's thread, once
/// the first task has ended; a message said on a task is in that task's thread; and to whoever may
/// not see the message it is no fact.
///
/// Scenario: ana's `message-1` opened `task-1`; bo asks ana on it, then answers it. ana says to bo
/// about `message-1`; cy, who was shown none of it, says to bo about `message-1`; and ana about
/// `task-1` named as a message (§4.1, §4.3, §8.3).
///
/// Expected behavior:
/// - bo's question and his answer, each said on `task-1`, are in the thread `task-1`;
/// - ana's opens a task of its own, `task-3`, the question having used up a task's number, whose
///   message is in the thread `message-1`, as `message-1` is;
/// - cy's and the misnamed are refused `no_such_fact`, and open nothing.
#[test]
fn a_send_about_a_thread_s_first_message_opens_a_new_task_in_that_thread() {
    let world = taken("thread");
    let on_it = json!([["about", ["task", "task-1"]]]);
    let asked = opened(
        &world,
        "bo",
        &says("bo", "ana", "b3", &on_it, "in which base?"),
    );
    let answer = acting("bo", "b4", "answer", "task-1", r#","content":"11""#);
    opened(&world, "bo", &answer);
    let thread = json!([["about", ["message", "message-1"]]]);

    let next = came(
        &world,
        "ana",
        &says("ana", "bo", "a2", &thread, "and 10+2?"),
    );
    let stranger = came(&world, "cy", &says("cy", "bo", "c1", &thread, "and me?"));
    let misnamed = json!([["about", ["message", "task-1"]]]);
    let misnamed = came(
        &world,
        "ana",
        &says("ana", "bo", "a3", &misnamed, "and 10+3?"),
    );

    assert_eq!(next, Ok(vec![named("task", "task-3")]));
    let message = read(&world, "ana", "task", "task-3").unwrap()["message"].clone();
    let of = |id: &str| read(&world, "ana", "message", id).unwrap();
    let (_, question) = asked.unwrap();
    let answered = read(&world, "ana", "task", "task-1").unwrap()["answer"].clone();
    let on_task = [of(&question), of(answered.as_str().unwrap())];
    assert_eq!(
        on_task.map(|said| said["thread"].clone()),
        [json!("task-1"), json!("task-1")]
    );
    let second = of(message.as_str().unwrap());
    assert_eq!(
        (&second["about"], &second["thread"]),
        (&json!("message-1"), &json!("message-1"))
    );
    assert_eq!(of("message-1")["thread"], "message-1");
    assert_eq!(stranger, Err("no_such_fact".to_owned()));
    assert_eq!(misnamed, Err("no_such_fact".to_owned()));
    assert_eq!(read(&world, "ana", "task", "task-4"), None);
}

/// Two senders may give their conversations one name, and neither learns of the other by it: each
/// name is told with its own message, to whoever is told what the message says.
///
/// Scenario: ana and cy each send bo a message naming the conversation `trip`; bo takes both tasks and
/// reads both messages; ana reads hers and cy's, and cy ana's (§8.3).
///
/// Expected behavior:
/// - each opens a task of its own, in a thread of its own;
/// - bo reads `trip` on both, each with who said it, and ana on hers;
/// - ana's read of cy's message, and cy's of ana's, see nothing.
#[test]
fn two_senders_may_name_their_conversations_alike_and_neither_learns_of_the_other() {
    let world = taken("context");
    let trip = json!([["context", "trip"]]);
    for (who, id) in [("ana", "a2"), ("cy", "c1")] {
        opened(
            &world,
            who,
            &says(who, "bo", id, &trip, &format!("two seats for {who}")),
        );
    }
    let (hers, his) = ("message-2", "message-3");
    let of = |who: &str, id: &str| read(&world, who, "message", id);

    for (id, who) in [(hers, "ana"), (his, "cy")] {
        let said = of("bo", id).unwrap();
        assert_eq!(
            (&said["context"], &said["principal"]),
            (&json!("trip"), &json!(who))
        );
        assert_eq!(said["thread"], json!(id));
        assert_eq!(of(who, id), Some(said));
    }
    assert_eq!(of("ana", his), None);
    assert_eq!(of("cy", hers), None);
    let unnamed = of("bo", "message-1").unwrap();
    assert_eq!(unnamed["context"], Value::Null);
}
