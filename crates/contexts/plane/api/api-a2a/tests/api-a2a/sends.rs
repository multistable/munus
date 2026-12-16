// SPDX-License-Identifier: Apache-2.0
//! A message sent over A2A: the act it is, by what it names; held until its task ends or asks; its
//! parts, their media types and its references, kept as they came; the caller's seat, taken where it
//! attends none; and what is refused, and how.

use std::sync::Arc;

use machine::{Acted, Development};
use serde_json::{Value, json};
use wire::{Refusal, Waited};

use crate::edge::{Answer, BO, Edge, TOKEN, development};
use crate::scripted::{Scripted, receipt, refused};
use crate::tasks::machine;

/// The seat of the caller, who states nobody.
const GUEST: &str = "a2a/guest";

/// A message the guest sends, `m1`, with `more` beside its fields.
fn sending(parts: &Value, more: &Value) -> Value {
    let mut message = json!({ "messageId": "m1", "role": "ROLE_USER", "parts": parts });
    message
        .as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    json!({ "message": message })
}

/// The message `what is 2+2?`, one part of text, with `more` beside its fields.
fn asking(more: &Value) -> Value {
    sending(&json!([{ "text": "what is 2+2?" }]), more)
}

/// A machine that shows the guest `task-1`, asking a question of it, and answers the send `m1`
/// opening it, and each wait on it, ended or asked, after the waits `held` that are not.
fn asked(held: usize) -> Scripted {
    let mut waits = vec![Waited::NotEnded(Vec::new()); held];
    waits.push(Waited::Asked(Vec::new()));
    machine(
        &json!({ "position": "input_required" }),
        &[("m2", "agent/bo", 130, "in which base?")],
    )
    .acting(
        "m1",
        vec![receipt("m1", &[("message", "m1"), ("task", "task-1")])],
    )
    .waiting("task-1", waits)
}

/// Each act the machine was asked, as the wire writes it.
fn acts(edge: &Edge) -> Vec<Value> {
    (edge.machine.asked().into_iter())
        .filter_map(|(_, asked)| serde_json::from_str::<Value>(&asked).ok())
        .filter(|asked| asked.get("act").is_some())
        .collect()
}

/// Each wait the machine was asked.
fn waits(edge: &Edge) -> Vec<String> {
    (edge.machine.asked().into_iter())
        .map(|(_, asked)| asked)
        .filter(|asked| asked.starts_with("wait "))
        .collect()
}

/// The error of `answer`, over JSON-RPC: its code, and the field or the name its details give.
fn error(answer: &Answer) -> (i64, Value) {
    let error = &answer.json()["error"];
    let detail = &error["data"][0];
    let named = (detail.get("fieldViolations")).map_or_else(
        || detail["reason"].clone(),
        |field| field[0]["field"].clone(),
    );
    (error["code"].as_i64().unwrap(), named)
}

/// A send that names neither a task nor a conversation opens a task, as the guest's seat to the
/// agent at the URL, under the message's id; it is held until its task asks or ends, and answered
/// with the task, the same over both bindings; and one asked to answer at once is not held.
///
/// Scenario: a machine that opens `task-1` for the send `m1` and answers its first wait not ended
/// and its second that the task asks; the guest sends `what is 2+2?` to bo over JSON-RPC, then over
/// HTTP+JSON; then over JSON-RPC with `returnImmediately`, over a machine of its own.
///
/// Expected behavior:
/// - each is answered the task, `TASK_STATE_INPUT_REQUIRED`, its conversation `m1`, the question
///   its status's message;
/// - the act is the send of `m1`, made as `a2a/guest`, to `agent/bo` alone, its content the text;
/// - each held send waited twice, until asked, for the machine's longest, 300 seconds;
/// - the one answered at once waited none.
#[test]
fn a_send_opens_a_task_and_is_held_until_it_asks_or_ends() {
    let edge = Edge::start(asked(1), development());
    let rest = Edge::start(asked(1), development());
    let at_once = Edge::start(asked(1), development());

    let rpc = edge.rpc(BO, "SendMessage", &asking(&json!({}))).send();
    let http = (rest.call("POST", &format!("{BO}/message:send")))
        .carrying(&asking(&json!({})).to_string())
        .send();
    let immediately = json!({ "configuration": { "returnImmediately": true } });
    let mut given = asking(&json!({}));
    given
        .as_object_mut()
        .unwrap()
        .extend(immediately.as_object().unwrap().clone());
    let answered = at_once.rpc(BO, "SendMessage", &given).send();

    let task = rpc.json()["result"]["task"].clone();
    assert_eq!(
        (
            task["id"].clone(),
            task["contextId"].clone(),
            task["status"]["state"].clone()
        ),
        (
            json!("task-1"),
            json!("m1"),
            json!("TASK_STATE_INPUT_REQUIRED")
        )
    );
    assert_eq!(
        task["status"]["message"]["parts"],
        json!([{ "text": "in which base?" }])
    );
    assert_eq!((http.status(), http.json()), (200, json!({ "task": task })));
    assert_eq!(answered.json()["result"]["task"], task);
    let sent = json!({
        "id": "m1", "act": "send", "as": { "seat": GUEST }, "declared": ["agent/bo"],
        "content": "what is 2+2?"
    });
    for edge in [&edge, &rest, &at_once] {
        assert_eq!(acts(edge), std::slice::from_ref(&sent));
    }
    let held = format!(
        r#"wait {{"as":{{"seat":"{GUEST}"}},"of":{{"task":"task-1"}}}} for 300 until asked"#
    );
    assert_eq!(waits(&edge), [held.clone(), held.clone()]);
    assert_eq!(waits(&rest), [held.clone(), held]);
    assert_eq!(waits(&at_once), Vec::<String>::new());
}

/// What a message says is kept as it came: one part of text alone as its text, and any other as its
/// parts, its references beside them; and a task's history gives each back as it was kept.
///
/// Scenario: sends of one text; of a text with a media type; of a text, a file's bytes with a name,
/// a file's URL and data; and of one text that refers to two tasks. Then a task whose history
/// holds a message kept as parts beside two references, read with `GetTask`.
///
/// Expected behavior:
/// - each send's content is its text, then its parts, then its parts, then its parts beside
///   `referenceTaskIds`;
/// - the history gives the message its parts and its `referenceTaskIds` as they were kept.
#[test]
fn what_a_message_says_is_kept_as_it_came_and_given_back() {
    let several = json!([
        { "text": "Add these." },
        { "raw": "aGk=", "filename": "hi.txt", "mediaType": "text/plain" },
        { "url": "https://files.example/a.png", "mediaType": "image/png" },
        { "data": { "sum": 4 } }
    ]);
    let cases = [
        (json!([{ "text": "4" }]), json!({}), json!("4")),
        (
            json!([{ "text": "4", "mediaType": "text/plain" }]),
            json!({}),
            json!({ "parts": [{ "text": "4", "mediaType": "text/plain" }] }),
        ),
        (several.clone(), json!({}), json!({ "parts": several })),
        (
            json!([{ "text": "as before" }]),
            json!({ "referenceTaskIds": ["task-7", "task-8"] }),
            json!({ "parts": [{ "text": "as before" }], "referenceTaskIds": ["task-7", "task-8"] }),
        ),
    ];
    let reading = json!({ "parts": [{ "text": "as before" }], "referenceTaskIds": ["task-7"] });
    let read = machine(&json!({}), &[]).showing(
        GUEST,
        r#"{"message":"m1"}"#,
        &json!({ "message": {
            "author": GUEST, "text": reading, "id": "m1", "act": "act-m1",
            "principal": "guest", "thread": "m1", "at": "100"
        }})
        .to_string(),
    );

    let kept: Vec<Value> = (cases.iter())
        .map(|(parts, more, _)| {
            let card = json!({ "accepts": ["*/*"] }).to_string();
            let edge = Edge::start(asked(0).carding("agent/bo", &card), development());
            edge.rpc(BO, "SendMessage", &sending(parts, more)).send();
            acts(&edge)[0]["content"].clone()
        })
        .collect();
    let edge = Edge::start(read, development());
    let history = edge
        .rpc(BO, "GetTask", &json!({ "id": "task-1" }))
        .send()
        .json();

    let due: Vec<Value> = cases.iter().map(|(_, _, kept)| kept.clone()).collect();
    assert_eq!(kept, due);
    let first = &history["result"]["history"][0];
    assert_eq!(
        (first["parts"].clone(), first["referenceTaskIds"].clone()),
        (json!([{ "text": "as before" }]), json!(["task-7"]))
    );
}

/// A part A2A's types would read otherwise is refused, naming the parts, and nothing is sent: so
/// that nothing a client said is changed in silence.
///
/// Scenario: sends of no part; of a part with no content; with two; whose text is a number; whose
/// bytes are base64 of the URL's alphabet, then unpadded; and with a field A2A's parts lack.
///
/// Expected behavior:
/// - each is refused `-32602`, its field `message.parts`;
/// - the machine is asked no act.
#[test]
fn a_part_a2a_s_types_would_change_is_refused() {
    let edge = Edge::start(asked(0), development());
    let parts = [
        json!([]),
        json!([{ "filename": "a.txt" }]),
        json!([{ "text": "a", "url": "https://files.example/a" }]),
        json!([{ "text": 4 }]),
        json!([{ "raw": "a_-w" }]),
        json!([{ "raw": "aGk" }]),
        json!([{ "text": "a", "later": 1 }]),
    ];

    let refused = parts.map(|parts| {
        error(
            &edge
                .rpc(BO, "SendMessage", &sending(&parts, &json!({})))
                .send(),
        )
    });

    for refused in refused {
        assert_eq!(refused, (-32602, json!("message.parts")));
    }
    assert_eq!(acts(&edge), Vec::<Value>::new());
}

/// A part of a media type the agent's card does not say it reads is refused
/// `ContentTypeNotSupportedError`, as A2A's conformance kit matches one, and nothing is sent; one
/// it reads is sent.
///
/// Scenario: bo's card names `text/plain` and `image/*`; the guest sends a part of the kit's own
/// probe, `application/x-unsupported-tck-type`, over JSON-RPC and over HTTP+JSON; then one of
/// `TEXT/plain; charset=utf-8`, and one of `image/png`.
///
/// Expected behavior:
/// - the probe is refused `-32005` over JSON-RPC, and 400 over HTTP+JSON, each
///   `CONTENT_TYPE_NOT_SUPPORTED`;
/// - the other two are sent, the only two acts.
#[test]
fn a_media_type_the_card_does_not_name_is_refused() {
    let card = json!({ "accepts": ["text/plain", "image/*"] }).to_string();
    let edge = Edge::start(asked(0).carding("agent/bo", &card), development());
    let part = |media: &str| json!([{ "raw": "dGNr", "mediaType": media }]);
    let probe = sending(&part("application/x-unsupported-tck-type"), &json!({}));

    let rpc = edge.rpc(BO, "SendMessage", &probe).send();
    let http = (edge.call("POST", &format!("{BO}/message:send")))
        .carrying(&probe.to_string())
        .send();
    let read = ["TEXT/plain; charset=utf-8", "image/png"].map(|media| {
        edge.rpc(BO, "SendMessage", &sending(&part(media), &json!({})))
            .send()
    });

    assert_eq!(error(&rpc), (-32005, json!("CONTENT_TYPE_NOT_SUPPORTED")));
    let details = &http.json()["error"]["details"][0];
    assert_eq!(
        (http.status(), details["reason"].clone()),
        (400, json!("CONTENT_TYPE_NOT_SUPPORTED"))
    );
    assert!(
        read.iter()
            .all(|answer| answer.json()["result"]["task"]["id"] == "task-1")
    );
    assert_eq!(acts(&edge).len(), 2);
}

/// A send that names a task joins it, and may only join it: one the plane finds ended takes no
/// message and opens no task, and one the caller is not shown is not found; and a conversation
/// named beside the task must be the one its answers name.
///
/// Scenario: the guest sends `m1` with `taskId` `task-1`, which the machine joins; then, over
/// machines of their own, the same send refused `closed`, and refused `no_such_fact`; then one
/// that names the conversation `m9` beside `task-1`, whose answers name `m1`.
///
/// Expected behavior:
/// - the first is the send of `m1` to `agent/bo` about `task-1`, joining it alone, and is
///   answered the task;
/// - the second is refused `-32004` `UNSUPPORTED_OPERATION`, the third `-32001` `TASK_NOT_FOUND`;
/// - the last is refused `-32602`, its field `message.contextId`, and sends nothing.
#[test]
fn a_send_on_a_task_joins_it_and_an_ended_task_takes_none() {
    let on = asking(&json!({ "taskId": "task-1" }));
    let joining = |answer: Acted| {
        machine(&json!({ "position": "working" }), &[])
            .acting("m1", vec![answer])
            .waiting("task-1", vec![Waited::Ended(Vec::new())])
    };
    let joined = Edge::start(joining(receipt("m1", &[("message", "m1")])), development());
    let ended = Edge::start(joining(refused(Refusal::closed())), development());
    let unknown = Edge::start(joining(refused(Refusal::no_such_fact())), development());
    let elsewhere = Edge::start(joining(receipt("m1", &[("message", "m1")])), development());

    let answer = joined.rpc(BO, "SendMessage", &on).send();
    let refusals = [&ended, &unknown].map(|edge| error(&edge.rpc(BO, "SendMessage", &on).send()));
    let named = asking(&json!({ "taskId": "task-1", "contextId": "m9" }));
    let mismatched = error(&elsewhere.rpc(BO, "SendMessage", &named).send());

    let sent = json!({
        "id": "m1", "act": "send", "as": { "seat": GUEST },
        "declared": ["agent/bo", ["about", ["task", "task-1"]], ["joins", true]],
        "content": "what is 2+2?"
    });
    assert_eq!(acts(&joined), [sent]);
    assert_eq!(answer.json()["result"]["task"]["id"], "task-1");
    assert_eq!(
        refusals,
        [
            (-32004, json!("UNSUPPORTED_OPERATION")),
            (-32001, json!("TASK_NOT_FOUND"))
        ]
    );
    assert_eq!(mismatched, (-32602, json!("message.contextId")));
    assert_eq!(acts(&elsewhere), Vec::<Value>::new());
}

/// A conversation a client names is a message it is shown, in whose conversation the send opens a
/// task; or else the client's own name for one, which the send gives the plane, at most 256
/// characters; and a task opened under a name gives it back as its conversation.
///
/// Scenario: the guest sends `m1` with `contextId` `m0`, a message it is shown; then, over a
/// machine of its own whose task's opening message names the context `trip`, with `contextId`
/// `trip`; then with a name of 257 characters.
///
/// Expected behavior:
/// - the first is a send about the message `m0`;
/// - the second states the context `trip`, and its task's conversation is `trip`;
/// - the last is refused `-32602`, its field `message.contextId`.
#[test]
fn a_conversation_a_client_names_is_a_message_or_its_own_name() {
    let thread = asked(0).showing(
        GUEST,
        r#"{"message":"m0"}"#,
        &crate::tasks::message("m0", GUEST, (90, "m0"), "hi"),
    );
    let opening = json!({ "message": {
        "author": GUEST, "text": "what is 2+2?", "id": "m1", "act": "act-m1", "principal": "guest",
        "thread": "m1", "context": "trip", "at": "100"
    }});
    let named = asked(0).showing(GUEST, r#"{"message":"m1"}"#, &opening.to_string());
    let (in_thread, in_named) = (
        Edge::start(thread, development()),
        Edge::start(named, development()),
    );

    in_thread
        .rpc(BO, "SendMessage", &asking(&json!({ "contextId": "m0" })))
        .send();
    let answer = in_named
        .rpc(BO, "SendMessage", &asking(&json!({ "contextId": "trip" })))
        .send();
    let long = "a".repeat(257);
    let refused = error(
        &in_named
            .rpc(BO, "SendMessage", &asking(&json!({ "contextId": long })))
            .send(),
    );

    assert_eq!(
        acts(&in_thread)[0]["declared"],
        json!(["agent/bo", ["about", ["message", "m0"]]])
    );
    assert_eq!(
        acts(&in_named)[0]["declared"],
        json!(["agent/bo", ["context", "trip"]])
    );
    assert_eq!(answer.json()["result"]["task"]["contextId"], "trip");
    assert_eq!(refused, (-32602, json!("message.contextId")));
}

/// A send whose request is not in its form is refused before anything is sent, naming the field;
/// and one that asks for push notifications is told none are sent.
///
/// Scenario: sends with no message; with the role of an agent; with no `messageId`; with a
/// `historyLength` of -1; with `returnImmediately` a text; and asking for push notifications.
///
/// Expected behavior:
/// - each of the first five is refused `-32602`, its fields `message`, `message.role`,
///   `message.messageId`, `configuration.historyLength` and `configuration.returnImmediately`;
/// - the last is refused `-32003` `PUSH_NOTIFICATION_NOT_SUPPORTED`;
/// - the machine is asked no act.
#[test]
fn a_send_not_in_its_form_is_refused_before_anything_is_sent() {
    let edge = Edge::start(asked(0), development());
    let configured = |configuration: Value| {
        let mut given = asking(&json!({}));
        given["configuration"] = configuration;
        given
    };
    let mut agent = asking(&json!({}));
    agent["message"]["role"] = json!("ROLE_AGENT");
    let mut unnamed = asking(&json!({}));
    unnamed["message"]
        .as_object_mut()
        .unwrap()
        .remove("messageId");
    let requests = [
        json!({}),
        agent,
        unnamed,
        configured(json!({ "historyLength": -1 })),
        configured(json!({ "returnImmediately": "yes" })),
        configured(json!({ "taskPushNotificationConfig": { "url": "https://hooks.example" } })),
    ];

    let refused = requests.map(|request| error(&edge.rpc(BO, "SendMessage", &request).send()));

    assert_eq!(
        refused,
        [
            (-32602, json!("message")),
            (-32602, json!("message.role")),
            (-32602, json!("message.messageId")),
            (-32602, json!("configuration.historyLength")),
            (-32602, json!("configuration.returnImmediately")),
            (-32003, json!("PUSH_NOTIFICATION_NOT_SUPPORTED")),
        ]
    );
    assert_eq!(acts(&edge), Vec::<Value>::new());
}

/// A caller that attends no seat has its seat taken at its first act, once, and the act made again;
/// a seat that shows anything is never taken; and one request sent to two edges takes under one id.
///
/// Scenario: a machine that refuses the send `m1` `not_holder` once, then lands it, and shows the
/// guest nothing of its seat; the guest sends `m1` to two edges over that one machine. Then a
/// machine that shows the guest its seat and refuses `m1` `not_holder` each time.
///
/// Expected behavior:
/// - each edge reads the seat, takes `a2a/guest` as that seat, and sends `m1` again: the acts are
///   the send, the take and the send, twice, and both takes are under one id, `take:` and 64
///   hexadecimal digits;
/// - the guest's sends are answered the task;
/// - over the second machine, the send is refused 403's class, `NOT_HOLDER`, and nothing is taken.
#[test]
fn a_caller_s_seat_is_taken_once_where_it_attends_none() {
    let not_holder = refused(Refusal::not_holder());
    let landed = receipt("m1", &[("message", "m1"), ("task", "task-1")]);
    let machine = Arc::new(
        asked(0)
            .acting(
                "m1",
                vec![
                    not_holder.clone(),
                    landed,
                    not_holder.clone(),
                    receipt("m1", &[("message", "m1"), ("task", "task-1")]),
                ],
            )
            .acting("take", vec![receipt("take", &[("hold", "hold-1")])]),
    );
    let identity =
        || Arc::new(Development::new(TOKEN).unstated("guest")) as Arc<dyn machine::Identity>;
    let edges = [0, 1].map(|_| Edge::over(Arc::clone(&machine), development(), identity()));
    let seated = asked(0)
        .showing(
            GUEST,
            &json!({ "seat": GUEST }).to_string(),
            r#"{"seat":{"unattended":"0","gated":"0","waiting":[]}}"#,
        )
        .acting("m1", vec![not_holder]);
    let attended = Edge::start(seated, development());

    let answers = edges
        .each_ref()
        .map(|edge| edge.rpc(BO, "SendMessage", &asking(&json!({}))).send());
    let kept = error(&attended.rpc(BO, "SendMessage", &asking(&json!({}))).send());

    let words: Vec<Value> = acts(&edges[0])
        .iter()
        .map(|act| act["act"].clone())
        .collect();
    assert_eq!(
        words,
        ["send", "take", "send", "send", "take", "send"].map(|word| json!(word))
    );
    let takes: Vec<Value> = (acts(&edges[0]).into_iter())
        .filter(|act| act["act"] == "take")
        .collect();
    assert_eq!(takes[0], takes[1]);
    let id = takes[0]["id"].as_str().unwrap();
    let digits = id.strip_prefix("take:").unwrap();
    assert!(
        digits.len() == 64 && digits.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "{id}"
    );
    assert_eq!(
        (takes[0]["as"].clone(), takes[0]["declared"].clone()),
        (json!({ "seat": GUEST }), json!([GUEST]))
    );
    for answer in answers {
        assert_eq!(answer.json()["result"]["task"]["id"], "task-1");
    }
    assert_eq!(kept, (-32603, json!("NOT_HOLDER")));
    assert!(acts(&attended).iter().all(|act| act["act"] == "send"));
}

/// A caller whose seat's role is not declared, or does not admit it, is refused with what declares
/// it: in development, `charter.roles` or the line of `munus rule`; in production, `charter.roles`
/// alone; and its host is told.
///
/// Scenario: a machine that refuses the send `not_holder` and the take `undeclared`, and another
/// that refuses the take `not_eligible`, each in development; then the first in production's words.
///
/// Expected behavior:
/// - each is refused as one the caller may not do, `UNDECLARED`, `NOT_ELIGIBLE`, `UNDECLARED`;
/// - development's messages name `charter.roles` and `munus rule a2a --data <dir> --eligible any
///   --scope key`; production's names `charter.roles` and no `munus rule`;
/// - the host is told who could not take which seat, and why.
#[test]
fn a_caller_whose_role_is_not_declared_is_told_what_declares_it() {
    let untaken = |why: Refusal| {
        asked(0)
            .acting("m1", vec![refused(Refusal::not_holder())])
            .acting("take", vec![refused(why)])
    };
    let mut production = development();
    production.declares = munus_api_a2a::Declares::Charter;
    let edges = [
        Edge::start(untaken(Refusal::undeclared(&[])), development()),
        Edge::start(untaken(Refusal::not_eligible()), development()),
        Edge::start(untaken(Refusal::undeclared(&[])), production),
    ];

    let answers = edges
        .each_ref()
        .map(|edge| edge.rpc(BO, "SendMessage", &asking(&json!({}))).send());

    let reasons = answers.each_ref().map(|answer| error(answer).1);
    assert_eq!(
        reasons,
        [
            json!("UNDECLARED"),
            json!("NOT_ELIGIBLE"),
            json!("UNDECLARED")
        ]
    );
    let messages = answers.each_ref().map(|answer| {
        answer.json()["error"]["message"]
            .as_str()
            .unwrap()
            .to_owned()
    });
    let rule = "`munus rule a2a --data <dir> --eligible any --scope key`";
    assert!(
        messages[0].contains("`charter.roles`") && messages[0].contains(rule),
        "{}",
        messages[0]
    );
    assert!(
        messages[1].contains("`eligible`") && messages[1].contains(rule),
        "{}",
        messages[1]
    );
    assert!(
        messages[2].contains("`charter.roles`") && !messages[2].contains("munus rule"),
        "{}",
        messages[2]
    );
    assert_eq!(edges[0].told(), ["untaken guest a2a/guest undeclared"]);
}
