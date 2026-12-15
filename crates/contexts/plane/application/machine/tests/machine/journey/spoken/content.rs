// SPDX-License-Identifier: Apache-2.0
//! What a message says, in the wire's words, as a pull shows it and as a read of it answers: the
//! content its act carried, which the store keeps as the bytes the JSON library wrote, read back as
//! JSON; nothing, where the act carried no content; and a stop, where the bytes are no JSON text.
//! And which message a task's read names as its answer, for each way a task ends.

use kernel::acts::Stated;
use kernel::saying::send::Topic;
use kernel::shape::ledger::Id;
use munus_machine::{Admission, Failed};

use super::moved::{acting, lands};
use super::reads::viewed;

use super::signals::{kept, pulling, signalled, taken};
use super::spoken;
use crate::showing::landed;
use crate::space::{World, agent, answered, made, principal, register, send};

/// Ana's send to `agent/bo` whose content is an object, which opens `task-5`.
const AN_OBJECT: &str = r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":{"q":"which branch?","n":3}}"#;

/// Bo's take of the task `task`, under the id `id`, as the wire writes it.
fn taking(id: &str, task: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"agent/bo"}},"declared":[["task","{task}"]]}}"#
    )
}

/// A shown message's text is the content its act carried, read back as JSON, and none where the
/// act carried none; a pull that would show bytes that are no JSON text stops as not built and
/// keeps nothing.
///
/// Scenario: a space where bo took `task-1` and `task-2`, each sent through the wire. Then ana
/// sends bo, as the kernel's act, `task-3` with no bytes of content, and `task-4` with the bytes
/// `content`, which are no JSON text; and through the wire `task-5`, whose content is the object
/// `{"q":"which branch?","n":3}`. Bo takes the three through the wire, then pulls through the
/// wire `task-3` and `task-5` into `u`, and `task-4` into `v`.
///
/// Expected behavior:
/// - the first pull shows `task-3` with no text and `task-5` with the object, in its order, as its
///   text, written as the wire writes it;
/// - the second stops as not built, saying that the content kept with `task-4`'s message,
///   `message-4`, is no JSON text the wire carries;
/// - no turn fetched `task-4`.
#[test]
fn a_shown_message_s_text_is_its_act_s_content_read_back_as_json() {
    let mut world = taken("content-text");
    let nothing = made(
        "ana",
        Some(agent("ana")),
        "e1",
        send(agent("bo"), "nothing"),
    );
    let landed = answered(world.machine.admit(&principal("ana"), &nothing, b""));
    assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    let raw = world.act("ana", Some(agent("ana")), send(agent("bo"), "raw"));
    assert!(matches!(raw, Ok(Admission::Landed { .. })), "{raw:?}");
    assert!(spoken(&world, "ana", AN_OBJECT).is_ok());
    for (id, task) in [("b4", "task-3"), ("b5", "task-4"), ("b6", "task-5")] {
        assert!(spoken(&world, "bo", &taking(id, task)).is_ok(), "{task}");
    }

    let shown = kept(signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u","tasks":["task-3","task-5"]}}"#,
    ));
    let stopped = signalled(
        &world,
        "bo",
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"v","tasks":["task-4"]}}"#,
    );

    assert_eq!(
        shown,
        r#"{"pull":{"turn":"u","shown":[{"task":"task-3","message":{"author":"agent/ana","id":"message-3","act":"e1","principal":"ana","to":"agent/bo","thread":"message-3","at":"0"}},{"task":"task-5","message":{"author":"agent/ana","text":{"q":"which branch?","n":3},"id":"message-5","act":"a3","principal":"ana","to":"agent/bo","thread":"message-5","at":"0"}}]}}"#
    );
    let Err(Failed::NotBuilt(words)) = &stopped else {
        panic!("the pull of `task-4` came to {stopped:?}");
    };
    assert!(
        words.starts_with(
            "the content kept with the message `message-4` is no JSON text the wire carries: "
        ),
        "{words}"
    );
    assert_eq!(world.shown("task-4"), Vec::new());
}

/// What `who`, as its own seat, reads the message `message` as through the wire; none for nothing.
fn message(world: &World, who: &str, message: &str) -> Option<String> {
    let read = format!(r#"{{"as":{{"seat":"agent/{who}"}},"of":{{"message":"{message}"}}}}"#);
    viewed(world, who, &read).unwrap()
}

/// A message is read by the two seats it is between, each with what it says and who said it, and by
/// nobody else.
///
/// Scenario: a space where bo took `task-1`, whose message says `status?`, and answers it at 30 with
/// the object `{"state":"ready"}`; cy holds `agent/cy` (§4.1, §4.3, §8.3). Through the wire, each as
/// its own seat, ana, bo and cy each read `message-1`, which ana said, and `message-3`, the answer;
/// and ana reads `message-9`, which names nothing.
///
/// Expected behavior:
/// - ana and bo each read `message-1`, said by ana's act at 0, in a thread of its own, with its text;
/// - and the answer: of the kind `answer`, its text the object, said by bo's act at 30, to ana's
///   seat, about `task-1` and in its thread;
/// - cy reads of each what ana reads of `message-9`: nothing.
#[test]
fn a_message_is_read_by_the_two_seats_it_is_between_and_by_nobody_else() {
    let mut world = taken("content-read");
    landed(world.act("cy", None, register("cy")));
    world.at(30);
    let answer = r#"{"id":"b4","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":{"state":"ready"}}"#;
    lands(&world, "bo", answer);

    let asked = ["ana", "bo", "cy"].map(|who| message(&world, who, "message-1"));
    let answered = ["ana", "bo", "cy"].map(|who| message(&world, who, "message-3"));
    let nothing = message(&world, "ana", "message-9");

    let question = r#"{"message":{"author":"agent/ana","text":"status?","id":"message-1","act":"a1","principal":"ana","to":"agent/bo","thread":"message-1","at":"0"}}"#;
    let reply = r#"{"message":{"author":"agent/bo","kind":"answer","text":{"state":"ready"},"id":"message-3","act":"b4","principal":"bo","to":"agent/ana","about":"task-1","thread":"task-1","at":"30"}}"#;
    let parties = |line: &str| [Some(line.to_owned()), Some(line.to_owned()), None];
    assert_eq!(asked, parties(question));
    assert_eq!(answered, parties(reply));
    assert_eq!(nothing, None);
}

/// A task names an answer only where an answer ended it, whatever joined it before.
///
/// Scenario: six spaces in each of which bo took `task-1` and `task-2`, both sent by ana; then bo
/// said about `task-1` to ana and ana about it to bo, so that two messages joined it (§4.3). `task-1`
/// is then ended in each way a task ends (§4.5): bo answers it; reports it complete; refuses it, its
/// reason `failed`; ana cancels it; its deadline passes; and, with nothing said about it, since a
/// word on a task takes it on, bo pulls it, shows it and attends the turn. What varies is the way.
///
/// Expected behavior:
/// - answered, its answer is the third message that joined it;
/// - ended in any other way it names no answer, whatever joined it, and its `ending` and `detail`
///   say how it ended: completed by a report or by attention, refused as `failed`, canceled or
///   expired.
#[test]
fn a_task_names_an_answer_only_where_an_answer_ended_it() {
    let about = |to: &str| {
        let mut said = send(agent(to), "a word on it");
        if let Stated::Send(send) = &mut said {
            send.about = Some(Topic::Fact(Id("task-1".to_owned())));
        }
        said
    };
    let ended = |way: &str, talked: bool, end: &dyn Fn(&World)| -> serde_json::Value {
        let mut world = taken(&format!("content-ended-{way}"));
        if talked {
            landed(world.act("bo", Some(agent("bo")), about("ana")));
            landed(world.act("ana", Some(agent("ana")), about("bo")));
        }
        end(&world);
        let read = r#"{"as":{"seat":"agent/ana"},"of":{"task":"task-1"}}"#;
        let seen = viewed(&world, "ana", read).unwrap().unwrap();
        let seen: serde_json::Value = serde_json::from_str(&seen).unwrap();
        let task = &seen["task"];
        serde_json::json!([
            task["ending"],
            task["detail"],
            task["joined_messages"],
            task["answer"]
        ])
    };
    let ways = [
        ended("answer", true, &|world| {
            let ready = r#","content":"ready""#;
            lands(world, "bo", &acting("bo", "b9", "answer", "task-1", ready));
        }),
        ended("report", true, &|world| {
            let complete = r#"{"id":"b9","act":"report","as":{"seat":"agent/bo"},"declared":["completion",["task","task-1"]]}"#;
            lands(world, "bo", complete);
        }),
        ended("refuse", true, &|world| {
            let failed = r#"{"id":"b9","act":"refuse","as":{"seat":"agent/bo"},"declared":[["reason","failed"],["task","task-1"]]}"#;
            lands(world, "bo", failed);
        }),
        ended("cancel", true, &|world| {
            lands(world, "ana", &acting("ana", "a9", "cancel", "task-1", ""));
        }),
        ended("expire", true, &|world| {
            world.at(14 * crate::space::DAY);
            world.react().unwrap();
        }),
        ended("attend", false, &|world| {
            kept(signalled(world, "bo", &pulling("u", &["task-1"])));
            kept(signalled(
                world,
                "bo",
                &super::signals::reporting("agent/bo", "task-1"),
            ));
            let attend = r#"{"id":"b9","act":"attend","as":{"seat":"agent/bo"},"declared":["u"]}"#;
            lands(world, "bo", attend);
        }),
    ];

    assert_eq!(
        ways,
        [
            serde_json::json!([
                "completed",
                "answer",
                ["message-3", "message-4", "message-5"],
                "message-5"
            ]),
            serde_json::json!(["completed", "report", ["message-3", "message-4"], null]),
            serde_json::json!(["refused", "failed", ["message-3", "message-4"], null]),
            serde_json::json!(["canceled", null, ["message-3", "message-4"], null]),
            serde_json::json!(["expired", null, ["message-3", "message-4"], null]),
            serde_json::json!(["completed", "attention", null, null]),
        ]
    );
}
