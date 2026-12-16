// SPDX-License-Identifier: Apache-2.0
//! A2A's streams over a scripted machine, on both bindings: a task's status after each step that
//! changed it, once, whatever the steps a read of it gathers; nothing for a task's first note of
//! what it reads as; a stream that ends where its reader is no longer shown the task, and at a
//! drain, with no terminal event; a send a rule gates, its one message; a stream's place among the
//! held calls; the refusals before a stream; and the comment that says it is still there.

use std::io::Read as _;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use machine::TaskWithMessages;
use serde_json::{Value, json};
use wire::{MessageSeen, Natural, Position, TaskSeen, Text};

use crate::edge::{BO, Edge, development};
use crate::sends::{GUEST, acts, sending};
use crate::tasks::{machine, message};

/// The longest a test waits for a frame.
const WITHIN: Duration = Duration::from_secs(3);

/// How long one read of a stream waits.
const TRY: Duration = Duration::from_millis(50);

/// A stream's connection, and every byte read from it so far.
struct Streamed {
    /// The connection.
    connection: TcpStream,
    /// What was read.
    raw: Vec<u8>,
    /// Whether the edge closed it.
    closed: bool,
}

impl Streamed {
    /// The stream that `connection`, a call just sent, carries.
    fn of(connection: TcpStream) -> Self {
        connection.set_read_timeout(Some(TRY)).unwrap();
        Self {
            connection,
            raw: Vec::new(),
            closed: false,
        }
    }

    /// Reads until `enough` says it has what it waits for, the edge closes it, or [`WITHIN`] passes,
    /// in reads of [`TRY`] each.
    fn until(&mut self, enough: impl Fn(&Self) -> bool) {
        let tries = WITHIN.as_millis() / TRY.as_millis();
        for _ in 0..tries {
            if enough(self) || self.closed {
                return;
            }
            let mut buffer = [0; 4096];
            match self.connection.read(&mut buffer) {
                Ok(0) => self.closed = true,
                Ok(read) => self.raw.extend_from_slice(&buffer[..read]),
                Err(_) => {}
            }
        }
    }

    /// Reads until it holds `count` events, and returns them.
    fn events(&mut self, count: usize) -> Vec<Value> {
        self.until(|read| read.frames().iter().filter(|frame| is_event(frame)).count() >= count);
        self.data()
    }

    /// Reads until its body ends, or the edge closes it, and returns every event it held.
    fn ended(&mut self) -> Vec<Value> {
        self.until(Self::finished);
        self.data()
    }

    /// Whether its body has ended: its last chunk, of no bytes, was read.
    fn finished(&self) -> bool {
        String::from_utf8_lossy(&self.raw).ends_with("\r\n0\r\n\r\n")
    }

    /// The head of the answer.
    fn head(&self) -> String {
        let raw = String::from_utf8_lossy(&self.raw);
        raw.split_once("\r\n\r\n")
            .map_or_else(String::new, |(head, _)| head.to_owned())
    }

    /// Each frame of server-sent events read whole so far, out of the chunks of the body.
    fn frames(&self) -> Vec<String> {
        let Some(start) = (self.raw.windows(4)).position(|four| four == b"\r\n\r\n") else {
            return Vec::new();
        };
        let mut body = self.raw.get(start + 4..).unwrap_or_default();
        let mut joined = Vec::new();
        while let Some(end) = body.windows(2).position(|two| two == b"\r\n") {
            let size = String::from_utf8_lossy(body.get(..end).unwrap_or_default());
            let Ok(size) = usize::from_str_radix(size.trim(), 16) else {
                break;
            };
            let Some(chunk) = body.get(end + 2..end + 2 + size) else {
                break;
            };
            if size == 0 {
                break;
            }
            joined.extend_from_slice(chunk);
            body = body.get(end + 4 + size..).unwrap_or_default();
        }
        let joined = String::from_utf8_lossy(&joined).into_owned();
        let whole = joined.rsplit_once("\n\n").map_or("", |(whole, _)| whole);
        whole.split("\n\n").map(str::to_owned).collect()
    }

    /// The data of each event read whole so far, as JSON.
    fn data(&self) -> Vec<Value> {
        (self.frames().iter())
            .filter_map(|frame| frame.strip_prefix("data: "))
            .map(|data| serde_json::from_str(data).unwrap())
            .collect()
    }
}

/// Returns whether `frame` carries an event, not a comment.
fn is_event(frame: &str) -> bool {
    frame.starts_with("data: ")
}

/// A task of the wire, `task-1` as `machine` shows it, but for `more`.
fn seen(more: &Value) -> TaskSeen {
    let mut task = json!({
        "position": "waiting", "unattended": true, "message": "m1", "from": GUEST,
        "to": "agent/bo", "opened_at": "100", "deadline": "86500"
    });
    task.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    serde_json::from_value(task).unwrap()
}

/// A message of the wire: `id`, said by `author` at `at` in `task-1`, saying `text`.
fn said(id: &str, author: &str, at: u64, text: &str) -> MessageSeen {
    let line: Value = serde_json::from_str(&message(id, author, (at, "task-1"), text)).unwrap();
    serde_json::from_value(line["message"].clone()).unwrap()
}

/// `task-1` read as it changed, at the revision `at`: `task`, with `messages`, each said at the
/// revision beside it, and what it read as after each step.
fn read_at(
    task: TaskSeen,
    messages: &[(MessageSeen, u64)],
    positions: &[(u64, Position)],
    at: u64,
) -> TaskWithMessages {
    let said_at = (messages.iter())
        .map(|(said, at)| (said.id.clone().unwrap(), Natural::from(*at)))
        .collect();
    TaskWithMessages {
        task,
        messages: messages.iter().map(|(said, _)| said.clone()).collect(),
        at: Natural::from(at),
        positions: (positions.iter())
            .map(|(at, position)| (Natural::from(*at), *position))
            .collect(),
        said_at,
    }
}

/// `task-1` as it reads once bo took it at revision 1, asked the guest `which base?` at 2, and,
/// where `steps` go so far, the guest answered `ten` at 3; read with the messages after the first
/// `placed`.
fn asked_then(steps: Steps, placed: usize) -> TaskWithMessages {
    let replied = steps == Steps::Replied;
    let (asking, reply) = (
        (said("m2", "agent/bo", 110, "which base?"), 2),
        (said("m3", GUEST, 120, "ten"), 3),
    );
    let mut steps = vec![
        (0, Position::Waiting),
        (1, Position::Taken),
        (2, Position::InputRequired),
    ];
    let (joined, position, at) = if replied {
        steps.push((3, Position::Working));
        (json!(["m2", "m3"]), "working", 3)
    } else {
        (json!(["m2"]), "input_required", 2)
    };
    let task = seen(&json!({
        "position": position, "unattended": false, "taken_on_at": "105", "joined_messages": joined
    }));
    let opening = (said("m1", GUEST, 100, "what is 2+2?"), 0);
    let messages: Vec<_> = [opening, asking, reply]
        .into_iter()
        .take(if replied { 3 } else { 2 })
        .enumerate()
        .filter(|(n, _)| *n == 0 || *n > placed)
        .map(|(_, message)| message)
        .collect();
    read_at(task, &messages, &steps, at)
}

/// Which binding a stream is called over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    /// JSON-RPC.
    JsonRpc,
    /// HTTP+JSON.
    Rest,
}

/// How far the steps of `task-1` a read gathers go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Steps {
    /// To bo's question.
    Asked,
    /// To the guest's reply.
    Replied,
}

/// The events an edge's stream of `task-1` gives, by subscribing over `over`, once it has given
/// `count` events beside the task: all of them, and those after the task.
fn statuses(edge: &Edge, over: Over, count: usize) -> (Vec<Value>, Vec<Value>) {
    let rest = over == Over::Rest;
    let call = if rest {
        edge.call("POST", &format!("{BO}/tasks/task-1:subscribe"))
    } else {
        edge.rpc(BO, "SubscribeToTask", &json!({ "id": "task-1" }))
    };
    let mut streamed = Streamed::of(call.held());
    let events = streamed.events(count + 1);
    let unwrapped: Vec<Value> = (events.iter())
        .map(|event| {
            if rest {
                event.clone()
            } else {
                event["result"].clone()
            }
        })
        .collect();
    let updates = unwrapped.iter().skip(1).cloned().collect();
    (unwrapped, updates)
}

/// A question and its reply read in one batch tell what each read alone tells: the task's status
/// after each step, in order, on both bindings; a step that leaves the status as it was, none.
///
/// Scenario: on one edge, `task-1` subscribed to while it waits, read next as it reads after bo took
/// it, asked the guest `which base?` and the guest answered `ten`, three steps in one read; on
/// another, the same steps read as two, the question, then the reply (§3.5.2). Each over JSON-RPC
/// and HTTP+JSON.
///
/// Expected behavior:
/// - each stream's first event is the task, submitted;
/// - then `INPUT_REQUIRED`, saying bo's question, as of its time; then `WORKING`, as of when the task
///   was taken on: the take, which reads as the task waiting did, tells nothing;
/// - the two edges, and the two bindings, tell the same events, each of them one that A2A's own
///   type reads and writes back whole.
#[test]
fn a_question_and_its_reply_read_together_tell_what_each_read_alone_tells() {
    let together = Edge::start(
        machine(&json!({}), &[]).changing("task-1", vec![Some(asked_then(Steps::Replied, 0))]),
        development(),
    );
    let apart = Edge::start(
        machine(&json!({}), &[]).changing(
            "task-1",
            vec![
                Some(asked_then(Steps::Asked, 0)),
                Some(asked_then(Steps::Replied, 1)),
            ],
        ),
        development(),
    );

    let (whole, together_rpc) = statuses(&together, Over::JsonRpc, 2);
    let (_, apart_rpc) = statuses(&apart, Over::JsonRpc, 2);
    let together_rest = Edge::start(
        machine(&json!({}), &[]).changing("task-1", vec![Some(asked_then(Steps::Replied, 0))]),
        development(),
    );
    let (rest_whole, together_rest) = statuses(&together_rest, Over::Rest, 2);

    let states: Vec<&Value> = (together_rpc.iter())
        .map(|update| &update["statusUpdate"]["status"]["state"])
        .collect();
    assert_eq!(whole[0]["task"]["status"]["state"], "TASK_STATE_SUBMITTED");
    assert_eq!(states, ["TASK_STATE_INPUT_REQUIRED", "TASK_STATE_WORKING"]);
    let asked = &together_rpc[0]["statusUpdate"]["status"];
    assert_eq!(asked["message"]["messageId"], "act-m2");
    assert_eq!(
        asked["message"]["parts"],
        json!([{ "text": "which base?" }])
    );
    assert_eq!(asked["timestamp"], "1970-01-01T00:01:50Z");
    assert_eq!(
        together_rpc[1]["statusUpdate"]["status"]["timestamp"],
        "1970-01-01T00:01:45Z"
    );
    assert_eq!(together_rpc, apart_rpc);
    assert_eq!(
        (rest_whole[0].clone(), together_rest),
        (whole[0].clone(), together_rpc.clone())
    );
    for event in whole.iter().chain(&together_rpc) {
        let read: a2a::StreamResponse = serde_json::from_value(event.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), *event);
    }
}

/// A task noted for the first time under this build, kept before tasks noted what they read as,
/// tells no event for that note, which says what it read as already; and the next change, once.
///
/// Scenario: `task-1`, at work, subscribed to; read next with its first note, at work still, and no
/// message; then asking the guest `which base?`.
///
/// Expected behavior:
/// - the stream tells the task, at work, then `INPUT_REQUIRED`: no `WORKING` again between.
#[test]
fn a_task_s_first_note_tells_nothing_it_had_not_told() {
    let at_work = json!({ "position": "working", "unattended": false, "taken_on_at": "105" });
    let noted = read_at(seen(&at_work), &[], &[(4, Position::Working)], 4);
    let mut asking = asked_then(Steps::Asked, 0);
    asking
        .positions
        .push((Natural::from(5), Position::InputRequired));
    asking.positions.retain(|(at, _)| at.get() >= 4);
    asking.at = Natural::from(5);
    let reading = machine(&at_work, &[]).changing("task-1", vec![Some(noted), Some(asking)]);
    let edge = Edge::start(reading, development());

    let (whole, updates) = statuses(&edge, Over::Rest, 1);

    assert_eq!(whole[0]["task"]["status"]["state"], "TASK_STATE_WORKING");
    let states: Vec<&Value> = (updates.iter())
        .map(|update| &update["statusUpdate"]["status"]["state"])
        .collect();
    assert_eq!(states, ["TASK_STATE_INPUT_REQUIRED"]);
}

/// A stream ends where its reader is no longer shown the task, as a read would then be refused, and
/// at the start of a drain, each with no terminal event; while nothing changes, it says it is
/// still there.
///
/// Scenario: `task-1`, waiting, subscribed to over HTTP+JSON on an edge whose next read of it as it
/// changes shows nothing; and on another, whose next read shows it unchanged, then never answers,
/// which is drained for two seconds while the stream is open.
///
/// Expected behavior:
/// - the first stream tells the task, then ends;
/// - the second tells the task and a comment that it is still there, then ends at the start of
///   the drain, well within its two seconds, with no event more; each answer is of
///   `text/event-stream`.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "that the stream ended at the drain's start, and not at its end, is a matter of time"
)]
fn a_stream_ends_when_its_reader_is_shown_nothing_and_at_a_drain() {
    let unshown = Edge::start(
        machine(&json!({}), &[]).changing("task-1", vec![None]),
        development(),
    );
    let unchanged = read_at(seen(&json!({})), &[], &[(0, Position::Waiting)], 0);
    let mut drained = Edge::start(
        machine(&json!({}), &[]).changing("task-1", vec![Some(unchanged)]),
        development(),
    );
    let subscribe = format!("{BO}/tasks/task-1:subscribe");

    let mut first = Streamed::of(unshown.call("POST", &subscribe).held());
    let first_events = first.ended();
    let mut second = Streamed::of(drained.call("POST", &subscribe).held());
    second.until(|read| read.frames().len() >= 2);
    let before = second.frames();
    let drained_at = Instant::now();
    drained.drain(Duration::from_secs(2));
    let after = second.ended();
    let ended_within = drained_at.elapsed();

    assert!(first.finished());
    assert_eq!(first_events.len(), 1);
    assert!(first_events[0].get("task").is_some());
    let head = first.head();
    assert!(head.contains("text/event-stream"), "{head}");
    assert_eq!(before.get(1).map(String::as_str), Some(": still here"));
    assert!(second.finished());
    assert!(ended_within < Duration::from_secs(1), "{ended_within:?}");
    assert_eq!(after.len(), 1, "{after:?}");
}

/// A send a rule of the space's owner gates streams the one message that says so, and ends.
///
/// Scenario: a machine that answers the streaming send `m1` gated; the guest sends it over
/// JSON-RPC and over HTTP+JSON.
///
/// Expected behavior:
/// - each stream holds one event, the agent's message `m1:waiting`, wrapped as JSON-RPC's answer
///   on that binding, and ends.
#[test]
fn a_gated_send_streams_its_one_message() {
    let receipt = json!({
        "id": "m1", "digest": format!("sha256:{}", "0".repeat(64)), "outcome": "gated",
        "opened": [{ "kind": "gated", "fact": "gated-1" }]
    });
    let gated = machine::Acted::Receipt(serde_json::from_value(receipt).unwrap());
    let edge = Edge::start(
        machine(&json!({}), &[]).acting("send", vec![gated]),
        development(),
    );
    let sent = sending(&json!([{ "text": "sum" }]), &json!({}));

    let mut rpc = Streamed::of(edge.rpc(BO, "SendStreamingMessage", &sent).held());
    let rpc = rpc.ended();
    let call = edge.call("POST", &format!("{BO}/message:stream"));
    let mut rest = Streamed::of(call.carrying(&sent.to_string()).held());
    let rest = rest.ended();

    assert_eq!(rpc.len(), 1);
    assert_eq!(rpc[0]["jsonrpc"], "2.0");
    assert_eq!(rpc[0]["result"]["message"]["messageId"], "m1:waiting");
    assert_eq!(rest, [rpc[0]["result"].clone()]);
}

/// A stream takes its place in the share of held calls, as a held send does, and one that finds
/// none is refused busy before anything is made; and a stream of a task that is not shown, or has
/// ended, is refused as a call is, not as a stream.
///
/// Scenario: an edge of four connections, its share of held calls three, over a machine that opens
/// `task-1` for every send and never answers a wait or a read as it changes; the guest subscribes
/// to `task-1` twice and sends `m1` held; then sends `m2` as a stream over each binding. Then, on
/// another edge, subscribes to `task-9`, which nobody is shown, and to a `task-1` that has ended.
///
/// Expected behavior:
/// - `m2` is refused `BUSY`, in a 200 over JSON-RPC and 503 over HTTP+JSON, of `application/json`
///   and `application/a2a+json`, and no act was made for it;
/// - `task-9` is refused `TASK_NOT_FOUND`, and the ended task `UNSUPPORTED_OPERATION`, saying it
///   has no more changes to stream.
#[test]
fn a_stream_takes_a_held_place_and_is_refused_before_it_opens() {
    let busy = machine(&json!({}), &[])
        .acting(
            "send",
            vec![crate::scripted::receipt(
                "send",
                &[("message", "m"), ("task", "task-1")],
            )],
        )
        .holding("task-1");
    let bounds = munus_api_a2a::Bounds {
        connections: 4,
        ..munus_api_a2a::BOUNDS
    };
    let edge = Edge::bounded(busy, development(), bounds);
    let subscribe = format!("{BO}/tasks/task-1:subscribe");
    let mut held: Vec<Streamed> = (0..2)
        .map(|_| Streamed::of(edge.call("POST", &subscribe).held()))
        .collect();
    for stream in &mut held {
        stream.events(1);
    }
    let sent = edge
        .rpc(
            BO,
            "SendMessage",
            &sending(&json!([{ "text": "x" }]), &json!({})),
        )
        .held();
    while acts(&edge).is_empty() {
        std::thread::yield_now();
    }
    let m2 = sending(&json!([{ "text": "y" }]), &json!({ "messageId": "m2" }));
    let rpc = edge.rpc(BO, "SendStreamingMessage", &m2).send();
    let call = edge.call("POST", &format!("{BO}/message:stream"));
    let rest = call.carrying(&m2.to_string()).send();
    let ended = Edge::start(
        machine(&json!({ "position": "closed", "ending": "canceled" }), &[]),
        development(),
    );
    let missing = ended
        .call("POST", &format!("{BO}/tasks/task-9:subscribe"))
        .send();
    let over = ended.call("POST", &subscribe).send();
    drop(sent);

    assert_eq!(
        (
            rpc.status(),
            rpc.header("content-type"),
            &rpc.json()["error"]["data"][0]["reason"]
        ),
        (200, Some("application/json"), &json!("BUSY"))
    );
    assert_eq!(
        (
            rest.status(),
            rest.header("content-type"),
            &rest.json()["error"]["details"][0]["reason"]
        ),
        (503, Some("application/a2a+json"), &json!("BUSY"))
    );
    assert_eq!(acts(&edge).len(), 1);
    assert_eq!(
        missing.json()["error"]["details"][0]["reason"],
        "TASK_NOT_FOUND"
    );
    assert_eq!(
        over.json()["error"]["details"][0]["reason"],
        "UNSUPPORTED_OPERATION"
    );
    let said = over.json()["error"]["message"].clone();
    assert!(
        said.as_str().unwrap().contains("no more changes to stream"),
        "{said}"
    );
    let _texts: Vec<Text> = Vec::new();
}
