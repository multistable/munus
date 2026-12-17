// SPDX-License-Identifier: Apache-2.0
//! An A2A agent of the tests' own on a port of the loopback address, over JSON-RPC or HTTP+JSON
//! (`bindings`), that knows nothing of munus: its card, then `SendMessage`, `GetTask` and
//! `CancelTask`, each read as the specification writes it, every request kept with its headers.
//! What it does with a message is what the message's text says (`works`).

mod bindings;
mod works;

use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};

pub use self::bindings::Binding;
use self::bindings::{answered, call, read};
pub use self::works::{CHATS, MARKED};
use self::works::{Works, after, works};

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

/// What the agent holds.
struct Held {
    /// The binding it speaks.
    binding: Binding,
    /// Every request, in order.
    heard: Vec<Heard>,
    /// What it works on.
    works: Works,
    /// The name the card says.
    name: String,
    /// The credential it takes from now on, where it checks one: a call with another is
    /// answered 401.
    takes: Option<String>,
    /// What its card asks of a caller.
    asks: Asks,
    /// Whether a read of a task is answered 503.
    ails: bool,
}

/// What the agent's card asks of a caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asks {
    /// A bearer credential.
    Bearer,
    /// No credential.
    Nothing,
}

/// The agent, until it is dropped.
pub struct Agent {
    /// Its port.
    pub port: u16,
    /// The binding it speaks.
    pub binding: Binding,
    /// What it holds.
    held: Arc<Mutex<Held>>,
    /// Whether it answers nothing, as an agent out of reach, closing each connection.
    pub down: Arc<AtomicBool>,
}

impl Agent {
    /// Starts the agent, named `Translator`, over JSON-RPC, keeping message ids where `keeps` says.
    pub fn start(keeps: Ids) -> Self {
        Self::speaking(Binding::JsonRpc, keeps)
    }

    /// Starts the agent of [`Agent::start`], speaking `binding`.
    pub fn speaking(binding: Binding, keeps: Ids) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let held = Arc::new(Mutex::new(Held {
            binding,
            heard: Vec::new(),
            works: Works::keeping(keeps),
            name: "Translator".to_owned(),
            takes: None,
            asks: Asks::Bearer,
            ails: false,
        }));
        let down = Arc::new(AtomicBool::new(false));
        let (holding, falling) = (Arc::clone(&held), Arc::clone(&down));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { return };
                if falling.load(Ordering::SeqCst) {
                    continue;
                }
                let holding = Arc::clone(&holding);
                std::thread::spawn(move || served(stream, &holding, port));
            }
        });
        Self {
            port,
            binding,
            held,
            down,
        }
    }

    /// The URL of its card.
    pub fn card(&self) -> String {
        format!("http://127.0.0.1:{}/.well-known/agent-card.json", self.port)
    }

    /// Every request it read so far.
    pub fn heard(&self) -> Vec<Heard> {
        self.held.lock().unwrap().heard.clone()
    }

    /// Every call it read so far, as JSON-RPC names it whatever its binding: each method, with its
    /// params.
    pub fn calls(&self) -> Vec<(String, Value)> {
        (self.heard().iter())
            .filter_map(|heard| call(self.binding, heard))
            .collect()
    }

    /// The params of each `SendMessage` it read so far.
    pub fn sends(&self) -> Vec<Value> {
        self.called("SendMessage")
    }

    /// The params of each call of `method` it read so far.
    pub fn called(&self, method: &str) -> Vec<Value> {
        (self.calls().into_iter())
            .filter(|(called, _)| called == method)
            .map(|(_, params)| params)
            .collect()
    }

    /// How many tasks it opened.
    pub fn tasks(&self) -> usize {
        self.held.lock().unwrap().works.opened()
    }

    /// The contexts of its tasks, each once.
    pub fn contexts(&self) -> Vec<String> {
        self.held.lock().unwrap().works.contexts()
    }

    /// Takes `credential` alone from now on: a call with another is answered 401.
    pub fn takes(&self, credential: &str) {
        self.held.lock().unwrap().takes = Some(credential.to_owned());
    }

    /// Forgets every task and message id, as an agent that keeps them in memory and restarts:
    /// a call on a task it held is answered `TaskNotFoundError`.
    pub fn forget(&self) {
        self.held.lock().unwrap().works.forget();
    }

    /// Finishes what it works on until it is told to: each `slow` task, each that waits for an
    /// authorization, and each `late` answer, from now on.
    pub fn finish(&self) {
        self.held.lock().unwrap().works.finish();
    }

    /// Answers each read of a task 503 from now on, and every other call as before.
    pub fn ails(&self) {
        self.held.lock().unwrap().ails = true;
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
fn served(stream: TcpStream, held: &Mutex<Held>, port: u16) {
    let Some(heard) = read(&stream) else { return };
    let (binding, takes, ails) = {
        let mut held = held.lock().unwrap();
        held.heard.push(heard.clone());
        (held.binding, held.takes.clone(), held.ails)
    };
    let Some((method, params)) = call(binding, &heard) else {
        let card = {
            let held = held.lock().unwrap();
            card(&held.name, port, held.binding, held.asks)
        };
        answered(stream, 200, &card);
        return;
    };
    let presented = (heard.headers.iter()).find(|(name, _)| name == "authorization");
    let presented = presented.map(|(_, value)| value.clone());
    if takes.is_some_and(|takes| presented != Some(format!("Bearer {takes}"))) {
        answered(stream, 401, &Value::Null);
        return;
    }
    if ails && method == "GetTask" {
        answered(stream, 503, &Value::Null);
        return;
    }
    let said = held.lock().unwrap().works.answer(&method, &params);
    // An answer that comes late holds nothing else of the agent's up.
    let (_pace, paced) = channel::<()>();
    let _paused = paced.recv_timeout(after(&params));
    while works(&params).late() && !held.lock().unwrap().works.finishes() {
        let _paused = paced.recv_timeout(Duration::from_millis(20));
    }
    let (status, body) = binding.said(&heard.body["id"], said);
    answered(stream, status, &body);
}

/// The agent's card: `binding` at 1.0, one skill, media types of its own, asking what `asks` says.
fn card(name: &str, port: u16, binding: Binding, asks: Asks) -> Value {
    let mut card = json!({
        "name": name,
        "description": "Translates.",
        "version": "1.0.0",
        "supportedInterfaces": [{
            "url": format!("http://127.0.0.1:{port}{}", binding.path()),
            "protocolBinding": binding.name(),
            "protocolVersion": "1.0"
        }],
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
