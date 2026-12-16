// SPDX-License-Identifier: Apache-2.0
//! A2A's streams through the built program, over its own ledger: on tasks walked at random, every
//! stream tells exactly the statuses `GetTask` shows after each step, in order, once, over both
//! bindings and whichever stream; a hold's end, told on each task it gives back, to its own caller;
//! a question whose time runs out; and a reader that stops attending its seat, whose stream ends.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

use serde_json::{Value, json};

use super::sends::{at, posted};
use super::{BO, GUESTS};
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// How long one read of a stream waits for bytes.
const PATIENCE: Duration = Duration::from_millis(40);

/// A call that A2A's port answers with a stream, and every byte read of it.
pub struct Listening {
    /// Its connection.
    connection: TcpStream,
    /// Every byte read so far.
    raw: Vec<u8>,
}

impl Listening {
    /// Posts `body` to `path` on A2A's port at `address`, as `who`, beside development's `token`,
    /// and keeps the connection to read what comes.
    pub fn open(
        (address, token): &(SocketAddr, String),
        who: &str,
        (path, body): (&str, &Value),
    ) -> Self {
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        let mut connection = TcpStream::connect(address).unwrap();
        connection.write_all(request.as_bytes()).unwrap();
        connection.set_read_timeout(Some(PATIENCE)).unwrap();
        Self {
            connection,
            raw: Vec::new(),
        }
    }

    /// Takes in what has come, until `done` holds or [`WITHIN`] passes.
    fn take_in(&mut self, done: impl Fn(&Self) -> bool) {
        let mut left = WITHIN.as_millis() / PATIENCE.as_millis();
        let mut chunk = vec![0; 8192];
        while left > 0 && !done(self) {
            left -= 1;
            if let Ok(count @ 1..) = self.connection.read(&mut chunk) {
                self.raw.extend(chunk.iter().take(count));
            }
        }
    }

    /// Whether the stream has ended: its last chunk, which holds no byte, came.
    fn over(&self) -> bool {
        self.raw.ends_with(b"\r\n0\r\n\r\n")
    }

    /// Each event that came whole, read as JSON, its JSON-RPC answer's result where it is one.
    fn events(&self) -> Vec<Value> {
        let text = String::from_utf8_lossy(&self.raw);
        let body = text.split_once("\r\n\r\n").map_or("", |(_, body)| body);
        (body.split("\r\n"))
            .filter_map(|piece| piece.strip_prefix("data: "))
            .filter_map(|data| serde_json::from_str::<Value>(data.trim_end()).ok())
            .map(|event| match event.get("result") {
                Some(result) => result.clone(),
                None => event,
            })
            .collect()
    }

    /// Takes in until it holds `count` events, and returns them.
    pub fn first(&mut self, count: usize) -> Vec<Value> {
        self.take_in(|listening| listening.events().len() >= count);
        self.events()
    }

    /// Takes in until it ends, and returns every event.
    pub fn all(&mut self) -> Vec<Value> {
        self.take_in(Self::over);
        self.events()
    }
}

/// The statuses among `events`, after the first, in order.
pub fn statuses(events: &[Value]) -> Vec<Value> {
    (events.iter().skip(1))
        .filter_map(|event| event.get("statusUpdate"))
        .map(|update| update["status"].clone())
        .collect()
}

/// `statuses`, with each that is the one before it left out.
fn changes(statuses: &[Value]) -> Vec<Value> {
    let mut changed: Vec<Value> = Vec::new();
    for status in statuses {
        if changed.last() != Some(status) {
            changed.push(status.clone());
        }
    }
    changed
}

/// What `GetTask` shows `who` of `task` at bo, over HTTP+JSON: the task.
fn got(running: &Running, who: &str, task: &str) -> Value {
    let (address, token) = at(running);
    let mut connection = TcpStream::connect(address).unwrap();
    let request = format!(
        "GET {BO}/tasks/{task} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: {who}\r\na2a-version: 1.0\r\nconnection: close\r\n\r\n"
    );
    connection.write_all(request.as_bytes()).unwrap();
    connection.set_read_timeout(Some(WITHIN)).unwrap();
    super::answer(&mut connection).1
}

/// `who`'s message `id` to bo, saying `text`, about `task` where it names one.
pub fn message(id: &str, text: &str, task: Option<&str>) -> Value {
    let mut message = json!({ "messageId": id, "role": "ROLE_USER", "parts": [{ "text": text }] });
    if let Some(task) = task {
        message["taskId"] = json!(task);
    }
    json!({ "message": message, "configuration": { "returnImmediately": true } })
}

/// Makes `line`, an act as the wire writes it, as `who` over `/v1`; whether it was admitted.
pub fn made(running: &Running, who: &str, line: &Value) -> bool {
    running
        .client(who)
        .act(&dev(), &act(&line.to_string()))
        .is_ok()
}

/// bo's act `word` on `task`, under `id`, with `more` declared after it and `content` where given.
pub fn bo_s(id: &str, word: &str, task: &str, more: &[Value], content: Option<&str>) -> Value {
    let declared: Vec<Value> = (more.iter().cloned())
        .chain(std::iter::once(json!(["task", task])))
        .collect();
    let mut line =
        json!({ "id": id, "act": word, "as": { "seat": "agent/bo" }, "declared": declared });
    if let Some(content) = content {
        line["content"] = json!(content);
    }
    line
}

/// bo's message to the guest `to` about `task`, under `id`, a question where it is to be replied
/// to by `reply_by`.
fn bo_says(id: &str, to: &str, task: &str, reply_by: Option<u64>) -> Value {
    let mut declared = vec![json!(format!("a2a/{to}")), json!(["about", ["task", task]])];
    declared.extend(reply_by.map(|by| json!(["reply_by", by.to_string()])));
    json!({
        "id": id, "act": "send", "as": { "seat": "agent/bo" }, "declared": declared,
        "content": "which one?"
    })
}

/// A program in development where the owner declared `agent` and `a2a`, and bo registered;
/// returned with the hold of bo's registration.
fn served() -> (Running, String) {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    let seat = running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let hold = seat.opened[0].fact.as_str().to_owned();
    (running, hold)
}

/// A generator of numbers from a seed, the same numbers for the same seed.
struct Drawn(u64);

impl Drawn {
    /// Returns a number below `bound`.
    fn below(&mut self, bound: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (mixed ^ (mixed >> 31)) % bound
    }
}

/// Makes one step drawn from `drawn` on `task`, which `who` sent: bo takes it, reports on it, asks
/// `who` a question, says something plain, gives it back, or answers it; or `who` says something
/// about it.
/// Whether it ended the task.
fn step(running: &Running, (who, task): (&str, &str), (drawn, n): (&mut Drawn, usize)) -> bool {
    let id = |word: &str| format!("{word}-{task}-{n}");
    let line = match drawn.below(10) {
        0 | 1 => bo_s(&id("take"), "take", task, &[], None),
        2 | 3 => bo_s(&id("report"), "report", task, &[], None),
        4 => bo_says(&id("ask"), who, task, Some(4_102_444_800)),
        5 => bo_says(&id("say"), who, task, None),
        6 | 7 => bo_s(&id("release"), "release", task, &[], None),
        8 => {
            let said = message(&id("reply"), "ten", Some(task));
            posted(&at(running), who, (BO, &rpc("SendMessage", &said)));
            return false;
        }
        _ => {
            let answer = bo_s(&id("answer"), "answer", task, &[], Some("eleven"));
            return made(running, "bo", &answer);
        }
    };
    made(running, "bo", &line);
    false
}

/// A call of JSON-RPC, under the id 1.
pub fn rpc(method: &str, params: &Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

/// On tasks walked at random, a stream tells exactly the statuses `GetTask` shows after each step,
/// in order, each once: after every prefix of its events, the client holds what `GetTask` gave at
/// the step that event tells. Two streams of each task, a send's over JSON-RPC and a subscription
/// over HTTP+JSON, tell the same; each ends after the terminal status, the task whole last.
///
/// Scenario: `munus serve` in development; for each of six seeds, a caller of its own, `ana<seed>`,
/// sends bo a message as a stream over JSON-RPC, opening a task, and subscribes to it over
/// HTTP+JSON; then ten steps drawn from the seed: bo takes it, reports on it, asks the caller a
/// question, says something plain, gives it back, or answers it, or the caller replies about it;
/// `GetTask` read after each; and bo answers it last where it is still open. An act a line refuses,
/// as bo's burst of messages, is a step that changes nothing.
///
/// Expected behavior:
/// - each stream's statuses after its first event are the statuses `GetTask` gave, from the one it
///   gave as the stream began, each that is the one before it left out;
/// - the two streams of a task tell the same statuses;
/// - each stream ends, its last event the task as `GetTask` then gives it, completed, its artifact
///   told just before its terminal status;
/// - the walks tell input required, working, submitted again after another state, and completed.
#[test]
fn on_tasks_walked_at_random_a_stream_tells_each_status_get_task_shows_once() {
    let (running, _) = served();
    let address = at(&running);
    let mut reached = Vec::new();
    for seed in 1..=6_u64 {
        let who = format!("ana{seed}");
        let mut drawn = Drawn(seed);
        let opening = message(&format!("m-{seed}"), "what is 10+1?", None);
        let mut sent =
            Listening::open(&address, &who, (BO, &rpc("SendStreamingMessage", &opening)));
        let first = sent.first(1);
        assert!(
            !first.is_empty(),
            "seed {seed}: {}",
            String::from_utf8_lossy(&sent.raw)
        );
        let task = first[0]["task"]["id"].as_str().unwrap().to_owned();
        let path = format!("{BO}/tasks/{task}:subscribe");
        let mut subscribed = Listening::open(&address, &who, (&path, &json!({})));
        subscribed.first(1);
        let mut shown = vec![first[0]["task"]["status"].clone()];

        let mut ended = false;
        for n in 0..10 {
            ended = step(&running, (&who, &task), (&mut drawn, n));
            shown.push(got(&running, &who, &task)["status"].clone());
            if ended {
                break;
            }
        }
        if !ended {
            made(
                &running,
                "bo",
                &bo_s(&format!("end-{task}"), "answer", &task, &[], Some("eleven")),
            );
            shown.push(got(&running, &who, &task)["status"].clone());
        }
        let (sent, subscribed) = (sent.all(), subscribed.all());
        let last = got(&running, &who, &task);

        let told = changes(&shown).split_off(1);
        reached.extend(told.iter().map(|status| status["state"].clone()));
        assert_eq!(statuses(&sent), told, "seed {seed}");
        assert_eq!(statuses(&subscribed), told, "seed {seed}");
        assert_eq!(sent.last(), Some(&json!({ "task": last })), "seed {seed}");
        assert_eq!(
            last["status"]["state"], "TASK_STATE_COMPLETED",
            "seed {seed}"
        );
        let before_end = &sent[sent.len() - 3];
        assert!(
            before_end.get("artifactUpdate").is_some(),
            "seed {seed}: {before_end}"
        );
    }
    for state in ["INPUT_REQUIRED", "WORKING", "SUBMITTED", "COMPLETED"] {
        let state = json!(format!("TASK_STATE_{state}"));
        assert!(
            reached.contains(&state),
            "{state} is not reached: {reached:?}"
        );
    }
}

/// The end of a hold that gives back two tasks is told on each, to its own caller: each stream
/// tells its task submitted again, at once.
///
/// Scenario: `munus serve` in development; ana and cy each send bo a message, opening a task each;
/// bo takes both and reports on both; ana subscribes to hers and cy to theirs; bo releases the hold
/// of his seat (§3.3, rule 5).
///
/// Expected behavior:
/// - each stream tells its own task working, then submitted, and nothing of the other's.
#[test]
fn a_hold_s_end_is_told_on_each_task_it_gives_back_to_its_own_caller() {
    let (running, hold) = served();
    let address = at(&running);
    let mut streams = Vec::new();
    for who in ["ana", "cy"] {
        let said = message(&format!("m-{who}"), "what is 10+1?", None);
        let (_, sent) = posted(&address, who, (BO, &rpc("SendMessage", &said)));
        let task = sent["result"]["task"]["id"].as_str().unwrap().to_owned();
        for word in ["take", "report"] {
            made(
                &running,
                "bo",
                &bo_s(&format!("{word}-{task}"), word, &task, &[], None),
            );
        }
        let path = format!("{BO}/tasks/{task}:subscribe");
        let mut subscribed = Listening::open(&address, who, (&path, &json!({})));
        subscribed.first(1);
        streams.push((task, subscribed));
    }

    let release = json!({
        "id": "leave", "act": "release", "as": { "seat": "agent/bo" },
        "declared": [["hold", hold]]
    });
    let released = made(&running, "bo", &release);
    let told: Vec<(Value, Vec<Value>)> = (streams.iter_mut())
        .map(|(task, stream)| (json!(task), stream.first(2)))
        .collect();

    assert!(released);
    for (task, events) in told {
        assert_eq!(events[0]["task"]["id"], task);
        assert_eq!(events[0]["task"]["status"]["state"], "TASK_STATE_WORKING");
        assert_eq!(events.len(), 2, "{events:?}");
        let update = &events[1]["statusUpdate"];
        assert_eq!(update["taskId"], task);
        assert_eq!(update["status"]["state"], "TASK_STATE_SUBMITTED");
    }
}

/// A question whose time to reply runs out is told: input required, then working again, once the
/// plane records it unanswered.
///
/// Scenario: `munus serve` in development; ana sends bo a message; bo takes it and reports on it;
/// ana subscribes to it; bo asks her a question, to be replied to a second after the task opened;
/// nobody replies.
///
/// Expected behavior:
/// - the stream tells the task working, then input required, saying bo's question, then working.
#[test]
fn a_question_whose_time_runs_out_is_told_asked_then_working() {
    let (running, _) = served();
    let address = at(&running);
    let said = message("m-q", "what is 10+1?", None);
    let (_, sent) = posted(&address, "ana", (BO, &rpc("SendMessage", &said)));
    let id = sent["result"]["task"]["id"].as_str().unwrap().to_owned();
    for word in ["take", "report"] {
        made(
            &running,
            "bo",
            &bo_s(&format!("{word}-q"), word, &id, &[], None),
        );
    }
    let path = format!("{BO}/tasks/{id}:subscribe");
    let mut subscribed = Listening::open(&address, "ana", (&path, &json!({})));
    subscribed.first(1);
    let opened = running.client("ana");
    let read = serde_json::from_value(json!({ "as": { "seat": "a2a/ana" }, "of": { "task": id } }));
    let seen = serde_json::to_value(opened.read(&dev(), &read.unwrap()).unwrap()).unwrap();
    let opened_at: u64 = seen["task"]["opened_at"].as_str().unwrap().parse().unwrap();

    let asked = made(
        &running,
        "bo",
        &bo_says("ask-q", "ana", &id, Some(opened_at + 1)),
    );
    let events = subscribed.first(3);

    assert!(asked);
    let states: Vec<&Value> = (events.iter().skip(1))
        .map(|event| &event["statusUpdate"]["status"]["state"])
        .collect();
    assert_eq!(states, ["TASK_STATE_INPUT_REQUIRED", "TASK_STATE_WORKING"]);
    let question = &events[1]["statusUpdate"]["status"]["message"];
    assert_eq!(question["parts"], json!([{ "text": "which one?" }]));
}

/// A reader that stops attending the seat it reads as sees its stream end, as a read would then be
/// refused, with no terminal event.
///
/// Scenario: `munus serve` in development; ana sends bo a message, which takes her seat `a2a/ana`;
/// she subscribes to its task; she then takes `a2a/ana` herself over `/v1`, a new start of the
/// registration the edge took, and releases it.
///
/// Expected behavior:
/// - the release lands, and the stream ends, having told the task alone.
#[test]
fn a_reader_that_stops_attending_its_seat_sees_its_stream_end() {
    let (running, _) = served();
    let address = at(&running);
    let said = message("m-r", "what is 10+1?", None);
    let (_, sent) = posted(&address, "ana", (BO, &rpc("SendMessage", &said)));
    let task = sent["result"]["task"]["id"].as_str().unwrap().to_owned();
    let path = format!("{BO}/tasks/{task}:subscribe");
    let mut subscribed = Listening::open(&address, "ana", (&path, &json!({})));
    subscribed.first(1);

    let taken = r#"{"id":"r1","act":"take","as":{"seat":"a2a/ana"},"declared":["a2a/ana"]}"#;
    let ana = running.client("ana");
    let hold = ana.act(&dev(), &act(taken)).unwrap().opened[0].fact.clone();
    let release = json!({
        "id": "r2", "act": "release", "as": { "seat": "a2a/ana" },
        "declared": [["hold", hold.as_str()]]
    });
    let released = made(&running, "ana", &release);
    let events = subscribed.all();

    assert!(released);
    assert!(subscribed.over());
    assert_eq!(events.len(), 1, "{events:?}");
}
