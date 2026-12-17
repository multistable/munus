// SPDX-License-Identifier: Apache-2.0
//! An A2A agent of the tests' own on a port of the loopback address, over JSON-RPC, that knows
//! nothing of munus: its card, then `SendMessage`, `GetTask` and `CancelTask`, each read as the
//! specification writes it, every request kept with its headers. What it does with a message is
//! what the message's text says: `ask`, a question, then an answer of the reply, a message on the
//! task that begins `note` taken as said and leaving the question open; `reject`, `fail`
//! and `slow`, or any text it begins, which works until it is canceled; any other text, answered `done: <text>`. Where it
//! keeps ids, a message id it has seen gives back the task it opened.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

/// Whether the agent keeps the ids of the messages it was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ids {
    /// It does: a message id it has seen gives back the task it opened.
    Kept,
    /// It does not: each message opens a task.
    Forgotten,
}

/// A request the agent read: its line, its headers in lower case, and its body.
#[derive(Clone, Debug)]
pub struct Heard {
    /// The request's line.
    pub line: String,
    /// Its headers.
    pub headers: Vec<(String, String)>,
    /// Its body, read as JSON, `null` where it is none.
    pub body: Value,
}

/// One of the agent's tasks.
#[derive(Clone, Debug)]
struct Kept {
    /// Its context.
    context: String,
    /// What it was asked, first.
    said: String,
    /// Its state.
    state: &'static str,
    /// The reply to its question, where one came.
    reply: Option<String>,
    /// How many times it was read: `slow` and `ask` answer on the second read and after;
    /// `vanish` is forgotten at its first read, as by an agent that restarted in between.
    reads: usize,
}

/// What the agent holds.
#[derive(Default)]
struct Held {
    /// Every request, in order.
    heard: Vec<Heard>,
    /// Its tasks, by id.
    tasks: BTreeMap<String, Kept>,
    /// The task each message id opened.
    ids: BTreeMap<String, String>,
    /// The name the card says.
    name: String,
    /// The credential it takes from now on, where it checks one: a call with another is
    /// answered 401.
    takes: Option<String>,
    /// What its card asks of a caller.
    asks: Asks,
}

/// What the agent's card asks of a caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Asks {
    /// A bearer credential.
    #[default]
    Bearer,
    /// No credential.
    Nothing,
}

/// The agent, until it is dropped.
pub struct Agent {
    /// Its port.
    pub port: u16,
    /// What it holds.
    held: Arc<Mutex<Held>>,
    /// Whether it answers nothing, as an agent out of reach, closing each connection.
    pub down: Arc<AtomicBool>,
}

impl Agent {
    /// Starts the agent, named `Translator`, keeping message ids where `keeps` says.
    pub fn start(keeps: Ids) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let held = Arc::new(Mutex::new(Held {
            name: "Translator".to_owned(),
            ..Held::default()
        }));
        let down = Arc::new(AtomicBool::new(false));
        let (holding, falling) = (Arc::clone(&held), Arc::clone(&down));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                if falling.load(Ordering::SeqCst) {
                    continue;
                }
                let (holding, port) = (Arc::clone(&holding), port);
                std::thread::spawn(move || served(stream, &holding, port, keeps));
            }
        });
        Self { port, held, down }
    }

    /// The URL of its card.
    pub fn card(&self) -> String {
        format!("http://127.0.0.1:{}/.well-known/agent-card.json", self.port)
    }

    /// Every request it read so far.
    pub fn heard(&self) -> Vec<Heard> {
        self.held.lock().unwrap().heard.clone()
    }

    /// Every JSON-RPC call it read so far: each method, with its params.
    pub fn calls(&self) -> Vec<(String, Value)> {
        (self.heard().into_iter())
            .filter(|heard| heard.line.starts_with("POST"))
            .map(|heard| {
                let method = heard.body["method"].as_str().unwrap_or_default().to_owned();
                (method, heard.body["params"].clone())
            })
            .collect()
    }

    /// How many tasks it opened.
    pub fn tasks(&self) -> usize {
        self.held.lock().unwrap().tasks.len()
    }

    /// The contexts of its tasks, each once.
    pub fn contexts(&self) -> Vec<String> {
        let mut contexts: Vec<String> = (self.held.lock().unwrap().tasks.values())
            .map(|kept| kept.context.clone())
            .collect();
        contexts.dedup();
        contexts
    }

    /// Takes `credential` alone from now on: a call with another is answered 401.
    pub fn takes(&self, credential: &str) {
        self.held.lock().unwrap().takes = Some(credential.to_owned());
    }

    /// Forgets every task and message id, as an agent that keeps them in memory and restarts:
    /// a call on a task it held is answered `TaskNotFoundError`.
    pub fn forget(&self) {
        let mut held = self.held.lock().unwrap();
        held.tasks.clear();
        held.ids.clear();
    }

    /// Renames the agent, as its card says from now on.
    pub fn rename(&self, name: &str) {
        name.clone_into(&mut self.held.lock().unwrap().name);
    }

    /// Makes its card ask for no credential from now on.
    pub fn asks_nothing(&self) {
        self.held.lock().unwrap().asks = Asks::Nothing;
    }
}

/// Answers the one request on `stream`.
fn served(stream: TcpStream, held: &Mutex<Held>, port: u16, keeps: Ids) {
    let Some(heard) = read(&stream) else { return };
    held.lock().unwrap().heard.push(heard.clone());
    let takes = held.lock().unwrap().takes.clone();
    if let Some(takes) = takes.filter(|_| heard.line.starts_with("POST")) {
        let presented = (heard.headers.iter()).find(|(name, _)| name == "authorization");
        if presented.map(|(_, value)| value.as_str()) != Some(format!("Bearer {takes}").as_str()) {
            let mut stream = stream;
            drop(stream.write_all(
                b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
            ));
            return;
        }
    }
    let body = if heard.line.starts_with("GET") {
        let (name, asks) = {
            let held = held.lock().unwrap();
            (held.name.clone(), held.asks)
        };
        card(&name, port, asks)
    } else {
        let mut held = held.lock().unwrap();
        match answer(&mut held, &heard.body, keeps) {
            Some(result) => json!({ "jsonrpc": "2.0", "id": heard.body["id"], "result": result }),
            None => json!({
                "jsonrpc": "2.0",
                "id": heard.body["id"],
                "error": { "code": -32_001, "message": "Task not found" }
            }),
        }
    };
    let body = body.to_string();
    let answer = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let mut stream = stream;
    drop(stream.write_all(answer.as_bytes()));
}

/// The agent's card: JSON-RPC at 1.0 on `/rpc`, one skill, media types of its own, asking what
/// `asks` says.
fn card(name: &str, port: u16, asks: Asks) -> Value {
    let mut card = json!({
        "name": name,
        "description": "Translates.",
        "version": "1.0.0",
        "supportedInterfaces": [
            { "url": format!("http://127.0.0.1:{port}/rpc"), "protocolBinding": "JSONRPC", "protocolVersion": "1.0" }
        ],
        "capabilities": {},
        "defaultInputModes": ["text/plain", "text/markdown"],
        "defaultOutputModes": ["text/markdown"],
        "skills": [{
            "id": "translate", "name": "Translate", "description": "Translates a text into English.",
            "tags": ["language"], "examples": ["translate 'bonjour'"]
        }],
        "securitySchemes": { "bearer": { "httpAuthSecurityScheme": { "scheme": "Bearer" } } },
        "securityRequirements": [{ "schemes": { "bearer": { "list": [] } } }]
    });
    if asks == Asks::Nothing
        && let Some(fields) = card.as_object_mut()
    {
        fields.remove("securitySchemes");
        fields.remove("securityRequirements");
    }
    card
}

/// Returns the result of the call `body` names; none, for `TaskNotFoundError`, where it names a
/// task the agent does not hold.
fn answer(held: &mut Held, body: &Value, keeps: Ids) -> Option<Value> {
    let params = &body["params"];
    let known = |held: &Held, id: &str| held.tasks.contains_key(id);
    match body["method"].as_str().unwrap_or_default() {
        "SendMessage" => {
            let on = params["message"]["taskId"].as_str().map(str::to_owned);
            if on.is_some_and(|task| !known(held, &task)) {
                return None;
            }
            if params["message"]["parts"][0]["text"] == "garble" {
                return Some(json!({ "neither": "a task nor a message" }));
            }
            Some(sent(held, &params["message"], keeps))
        }
        "GetTask" => {
            let id = params["id"].as_str().unwrap_or_default().to_owned();
            if held.tasks.get(&id)?.said == "vanish" {
                held.tasks.remove(&id);
                return None;
            }
            let kept = held.tasks.get_mut(&id)?;
            kept.reads += 1;
            moved(kept);
            Some(task(held, &id))
        }
        "CancelTask" => {
            let id = params["id"].as_str().unwrap_or_default().to_owned();
            held.tasks.get_mut(&id)?.state = "TASK_STATE_CANCELED";
            Some(task(held, &id))
        }
        _ => Some(json!(null)),
    }
}

/// Returns the task a message opened or joined.
fn sent(held: &mut Held, message: &Value, keeps: Ids) -> Value {
    let text = message["parts"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let id = message["messageId"].as_str().unwrap_or_default().to_owned();
    if let Some(task) = message["taskId"].as_str() {
        if let Some(kept) = held
            .tasks
            .get_mut(task)
            .filter(|_| !text.starts_with("note"))
        {
            kept.reply = Some(text);
            kept.state = "TASK_STATE_WORKING";
        }
        let task = task.to_owned();
        return json!({ "task": task_of(held, &task) });
    }
    if let (Ids::Kept, Some(task)) = (keeps, held.ids.get(&id).cloned()) {
        return json!({ "task": task_of(held, &task) });
    }
    let number = held.tasks.len() + 1;
    let task = format!("agent-task-{number}");
    let context = (message["contextId"].as_str())
        .map_or_else(|| format!("agent-context-{number}"), str::to_owned);
    held.tasks.insert(
        task.clone(),
        Kept {
            context,
            said: text,
            state: "TASK_STATE_WORKING",
            reply: None,
            reads: 0,
        },
    );
    held.ids.insert(id, task.clone());
    json!({ "task": task_of(held, &task) })
}

/// Moves `kept` on, as its first words say, once it was read.
fn moved(kept: &mut Kept) {
    if kept.state != "TASK_STATE_WORKING" {
        return;
    }
    kept.state = match (kept.said.as_str(), &kept.reply) {
        (said, _) if said.starts_with("slow") => "TASK_STATE_WORKING",
        ("ask", None) => "TASK_STATE_INPUT_REQUIRED",
        ("reject", _) => "TASK_STATE_REJECTED",
        ("fail", _) => "TASK_STATE_FAILED",
        _ => "TASK_STATE_COMPLETED",
    };
}

/// Returns the task `id` as A2A writes it, under `task` in a call's result.
fn task(held: &Held, id: &str) -> Value {
    task_of(held, id)
}

/// Returns the task `id` as A2A writes it.
fn task_of(held: &Held, id: &str) -> Value {
    let Some(kept) = held.tasks.get(id) else {
        return json!(null);
    };
    let word = |text: &str| json!({ "messageId": format!("{id}-word"), "role": "ROLE_AGENT", "parts": [{ "text": text }] });
    let mut task =
        json!({ "id": id, "contextId": kept.context, "status": { "state": kept.state } });
    match kept.state {
        "TASK_STATE_INPUT_REQUIRED" => task["status"]["message"] = word("which tone?"),
        "TASK_STATE_REJECTED" => task["status"]["message"] = word("not mine to do"),
        "TASK_STATE_FAILED" => task["status"]["message"] = word("it broke"),
        "TASK_STATE_COMPLETED" => {
            let said = kept.reply.as_ref().map_or_else(
                || kept.said.clone(),
                |reply| format!("{} {reply}", kept.said),
            );
            task["artifacts"] =
                json!([{ "artifactId": "a1", "parts": [{ "text": format!("done: {said}") }] }]);
        }
        _ => {}
    }
    task
}

/// One request from `stream`.
fn read(stream: &TcpStream) -> Option<Heard> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':')?;
        headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
    }
    let length = (headers.iter())
        .find(|(name, _)| name == "content-length")
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or_default();
    let mut body = vec![0_u8; length];
    reader.read_exact(&mut body).ok()?;
    Some(Heard {
        line: line.trim_end().to_owned(),
        headers,
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}
