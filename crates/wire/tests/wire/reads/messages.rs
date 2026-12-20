// SPDX-License-Identifier: Apache-2.0
//! What is seen of a message, and what a task's read says of its messages, its seats and its
//! times: each enters the published shapes as an addition that a client written before it reads.

use munus_wire::{MessageSeen, Seen, TaskSeen, Text};
use serde_json::{Value, json};

use super::SEEN_VALID;
use crate::compat::breaks;
use crate::derived;
use crate::fixtures::written_back;

/// The fields of a message seen, each with its type in the schema, as it was first published.
const MESSAGE_BEFORE: [&str; 3] = ["author", "kind", "text"];

/// The fields of a task seen as it was first published.
const TASK_BEFORE: [&str; 4] = ["position", "ending", "detail", "unattended"];

/// Returns the names of the fields of the object `name` among the definitions of `schema`.
fn fields(schema: &Value, name: &str) -> Vec<String> {
    let fields = schema.pointer(&format!("/$defs/{name}/properties"));
    let fields = fields.and_then(Value::as_object);
    fields.map_or_else(Vec::new, |fields| fields.keys().cloned().collect())
}

/// Takes out of the object `name` among the definitions of `schema` each field but `kept`.
fn only(schema: &mut Value, name: &str, kept: &[&str]) {
    let fields = schema.pointer_mut(&format!("/$defs/{name}/properties"));
    if let Some(fields) = fields.and_then(Value::as_object_mut) {
        fields.retain(|field, _| kept.contains(&field.as_str()));
    }
}

/// What a message says and who said it, and a task's messages, seats and times, enter the published
/// shapes as no break, and would break were one required.
///
/// Scenario: the schema that the type of what is seen derives, against that schema as it was before:
/// the member `message` taken out, its key left out of the catch-all, and a task seen with its first
/// four fields alone; the schema of what a signal is answered with, against itself with a message
/// seen's first three fields alone; and the first again with a task's `answer` made required (§8.3,
/// §13).
///
/// Expected behavior:
/// - a message seen's fields are its author, its kind, its text, its context, its id, its act, its
///   principal, whom it is to, the selection it is to, what it is about, its thread and its time,
///   its author alone required;
/// - neither schema before against the derived one breaks;
/// - the version before's catch-all admits the key `message`, so that its client reads a message as
///   a thing it does not know;
/// - `answer` made required breaks once, naming it.
#[test]
fn a_message_and_a_task_s_messages_enter_what_is_seen_as_no_break() {
    let derived = derived::schema("seen").unwrap();
    let mut before = derived.clone();
    only(&mut before, "TaskSeen", &TASK_BEFORE);
    let members = before["anyOf"][0]["oneOf"].as_array_mut().unwrap();
    members.retain(|member| member["required"] != json!(["message"]));
    let known = before["anyOf"][1]["propertyNames"]["not"]["enum"]
        .as_array_mut()
        .unwrap();
    known.retain(|key| key != "message");
    let signalled = derived::schema("signalled").unwrap();
    let mut signalled_before = signalled.clone();
    only(&mut signalled_before, "MessageSeen", &MESSAGE_BEFORE);
    let mut required = derived.clone();
    (required["$defs"]["TaskSeen"]["required"].as_array_mut())
        .unwrap()
        .push(json!("answer"));

    let broken = breaks(&derived, &required);

    assert_eq!(
        fields(&derived, "MessageSeen"),
        [
            "author",
            "kind",
            "text",
            "context",
            "id",
            "act",
            "principal",
            "to",
            "selection",
            "about",
            "thread",
            "at"
        ]
    );
    assert_eq!(
        derived["$defs"]["MessageSeen"]["required"],
        json!(["author"])
    );
    assert_eq!(fields(&before, "TaskSeen"), TASK_BEFORE);
    assert_eq!(breaks(&before, &derived), Vec::<String>::new());
    assert_eq!(breaks(&signalled_before, &signalled), Vec::<String>::new());
    let left = &before["anyOf"][1]["propertyNames"]["not"]["enum"];
    assert!(!left.as_array().unwrap().contains(&json!("message")));
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].contains("`answer`"), "{broken:?}");
}

/// What an answer says is read off its task: the task names the message, and the message says who
/// said it, to whom, about what, and the text.
///
/// Scenario: among what every language reads as valid, the task an answer ended and the message its
/// `answer` names, beside the task its seat took on, which is open, one a question stops, and the
/// message that opened the first, read below the grade of content (§4.3, §4.5, §8.3).
///
/// Expected behavior:
/// - the ended task's `answer` is `m2`, the one message that joined it, and the message `m2` is said
///   by `bo` as `agent/bo`, to `agent/ana`, about `t1`, with the text `4`;
/// - the open task has no answer, none that joined it and no time of ending, and was taken on at 20;
/// - the task a question stops names the question, `m2`, and is to be replied to by 3,600, and
///   neither of the others is;
/// - the message that opened the first says who said it and to whom, is about nothing, and has no
///   text.
#[test]
fn a_task_an_answer_ended_names_the_message_that_says_it() {
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let tasks: Vec<&TaskSeen> = (seen.iter())
        .filter_map(|seen| {
            let Seen::Task(task) = seen else { return None };
            task.message.is_some().then_some(task)
        })
        .collect();
    let message = |id: Option<&Text>| -> &MessageSeen {
        (seen.iter())
            .find_map(|seen| {
                let Seen::Message(message) = seen else {
                    return None;
                };
                (message.id.as_ref() == id && id.is_some()).then_some(message)
            })
            .unwrap()
    };
    let text = |text: &Option<Text>| text.as_ref().map(|text| text.as_str().to_owned());
    let [ended, open, asked] = tasks.as_slice() else {
        panic!("{} tasks name their message", tasks.len());
    };

    let answer = message(ended.answer.as_ref());
    let opened = message(ended.message.as_ref());

    assert_eq!(text(&ended.answer).as_deref(), Some("m2"));
    assert!(ended.joined_messages.iter().map(Text::as_str).eq(["m2"]));
    assert_eq!(answer.author.as_str(), "agent/bo");
    assert_eq!(text(&answer.principal).as_deref(), Some("bo"));
    assert_eq!(text(&answer.to).as_deref(), Some("agent/ana"));
    assert_eq!(text(&answer.about).as_deref(), Some("t1"));
    assert_eq!(
        answer.text.as_ref().map(munus_wire::Content::value),
        Some(&json!("4"))
    );
    assert_eq!((&open.answer, &open.ended_at), (&None, &None));
    assert_eq!(open.joined_messages, Vec::new());
    assert_eq!(
        open.taken_on_at.as_ref().map(munus_wire::Natural::get),
        Some(20)
    );
    let reply_by = |task: &TaskSeen| task.reply_by.as_ref().map(munus_wire::Natural::get);
    assert_eq!(
        [ended, open, asked].map(|task| reply_by(task)),
        [None, None, Some(3_600)]
    );
    assert!(asked.joined_messages.iter().map(Text::as_str).eq(["m2"]));
    assert_eq!(text(&opened.principal).as_deref(), Some("ana"));
    assert_eq!(text(&opened.to).as_deref(), Some("agent/bo"));
    assert_eq!((&opened.about, &opened.text), (&None, &None));
}
