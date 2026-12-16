// SPDX-License-Identifier: Apache-2.0
//! The edge on a port of the loopback address, over a scripted machine; and calls of it, each on a
//! connection of its own, with each answer read whole.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use machine::{Development, Identity};
use munus_api_a2a::{Bounds, Callers, Cards, Declares, Facing, Hosts, Others, Server, Stop, Told};
use serde_json::{Value, json};
use tokio::sync::oneshot;
use wire::Text;

use crate::scripted::Scripted;

/// The token the edge lets a call in by.
pub const TOKEN: &str = "dev_00112233445566778899aabbccddee";

/// The agent every test calls unless it says otherwise.
pub const BO: &str = "/a2a/dev/agent/bo";

/// The text `text`.
pub fn text(text: &str) -> Text {
    Text::new(text).unwrap()
}

/// What stands around an edge in development, its agents' URLs under `https://here.example`: a call
/// names the loopback, anyone reads a card, and a principal nobody named is `a2a/<principal>`.
pub fn development() -> Facing {
    Facing {
        space: text("dev"),
        base: "https://here.example".to_owned(),
        hosts: Hosts::Loopback,
        callers: Callers {
            named: [].into(),
            others: Others::Under(text("a2a")),
        },
        cards: Cards::Anyone,
        root: None,
        issuers: Vec::new(),
        declares: Declares::CharterOrRule,
    }
}

/// An edge running on a thread of its own until it is dropped.
pub struct Edge {
    /// The address it listens on.
    address: SocketAddr,
    /// The machine it asks.
    pub machine: Arc<Scripted>,
    /// What its host was told.
    told: Arc<Mutex<Vec<String>>>,
    /// What stops it.
    stop: Option<oneshot::Sender<Stop>>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl Edge {
    /// Starts an edge over `machine`, standing as `facing` says, by development's identity, a call
    /// that states nobody made by `guest`.
    pub fn start(machine: Scripted, facing: Facing) -> Self {
        Self::by(
            machine,
            facing,
            Arc::new(Development::new(TOKEN).unstated("guest")),
        )
    }

    /// Starts an edge over `machine`, standing as `facing` says, letting calls in by `identity`.
    pub fn by(machine: Scripted, facing: Facing, identity: Arc<dyn Identity>) -> Self {
        Self::over(Arc::new(machine), facing, identity)
    }

    /// Starts an edge over `machine`, which other edges may ask too, standing as `facing` says,
    /// letting calls in by `identity`.
    pub fn over(machine: Arc<Scripted>, facing: Facing, identity: Arc<dyn Identity>) -> Self {
        Self::within(machine, facing, (identity, None))
    }

    /// Starts an edge over `machine`, standing as `facing` says, by development's identity, a call
    /// that states nobody made by `guest`, holding its callers to `bounds`.
    pub fn bounded(machine: Scripted, facing: Facing, bounds: Bounds) -> Self {
        let identity = Arc::new(Development::new(TOKEN).unstated("guest"));
        Self::within(Arc::new(machine), facing, (identity, Some(bounds)))
    }

    /// Starts an edge over `machine`, standing as `facing` says, letting calls in by `identity`,
    /// within `bounds` where it gives any, and else the edge's own.
    fn within(
        machine: Arc<Scripted>,
        facing: Facing,
        (identity, bounds): (Arc<dyn Identity>, Option<Bounds>),
    ) -> Self {
        let bound = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        bound.set_nonblocking(true).unwrap();
        let address = bound.local_addr().unwrap();
        let told = Arc::new(Mutex::new(Vec::new()));
        let (stop, stopped) = oneshot::channel();
        let (asked, telling) = (Arc::clone(&machine), Arc::clone(&told));
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let ran = runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(bound).unwrap();
                let server = Server::new(listener, asked, identity, facing);
                let server = match bounds {
                    Some(bounds) => server.bounded(bounds),
                    None => server,
                };
                server
                    .telling(move |told| {
                        let said = match told {
                            Told::Failed(failed) => format!("failed {failed:?}"),
                            Told::Unseated(principal) => format!("unseated {}", principal.as_str()),
                            Told::Untaken(principal, seat, reason) => {
                                format!("untaken {principal} {seat} {}", reason.name())
                            }
                        };
                        telling.lock().unwrap().push(said);
                    })
                    .run(async { stopped.await.unwrap_or(Stop::Now) })
                    .await
            });
            ran.unwrap();
        });
        Self {
            address,
            machine,
            told,
            stop: Some(stop),
            thread: Some(thread),
        }
    }

    /// Stops it to drain for `given`, as a signal to drain would.
    pub fn drain(&mut self, given: Duration) {
        if let Some(stop) = self.stop.take() {
            let _sent = stop.send(Stop::Draining(given));
        }
    }

    /// What its host was told so far.
    pub fn told(&self) -> Vec<String> {
        self.told.lock().unwrap().clone()
    }

    /// A call of `method` on `path` that names the loopback, carries the token and speaks A2A 1.0.
    pub fn call(&self, method: &str, path: &str) -> Call {
        let headers = [
            ("host", "localhost"),
            ("authorization", &format!("Bearer {TOKEN}")),
            ("a2a-version", "1.0"),
        ];
        Call {
            to: self.address,
            line: format!("{method} {path} HTTP/1.1"),
            headers: headers
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .into(),
            body: String::new(),
        }
    }

    /// A call of JSON-RPC on the agent at `path`: `method` with `params`, under the id 1.
    pub fn rpc(&self, path: &str, method: &str, params: &Value) -> Call {
        let request = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        let call = self
            .call("POST", path)
            .with("content-type", "application/json");
        call.carrying(&request.to_string())
    }
}

impl Drop for Edge {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

/// A call, as it is written on its connection.
#[derive(Clone, Debug)]
pub struct Call {
    /// Where it goes.
    to: SocketAddr,
    /// Its request's line.
    line: String,
    /// Its headers.
    headers: Vec<(String, String)>,
    /// Its body.
    body: String,
}

impl Call {
    /// The same call without its header `name`.
    pub fn without(mut self, name: &str) -> Self {
        self.headers.retain(|(named, _)| named != name);
        self
    }

    /// The same call, its header `name` being `value` alone.
    pub fn with(self, name: &str, value: &str) -> Self {
        let mut call = self.without(name);
        call.headers.push((name.to_owned(), value.to_owned()));
        call
    }

    /// The same call, carrying `body`.
    pub fn carrying(mut self, body: &str) -> Self {
        self.body = body.to_owned();
        self
    }

    /// Sends it, and returns its connection, its answer unread: the call holds the connection
    /// until the edge answers it, or the connection is dropped.
    pub fn held(&self) -> TcpStream {
        let headers: String = (self.headers.iter())
            .flat_map(|(name, value)| [name, ": ", value, "\r\n"])
            .collect();
        let (line, body) = (&self.line, &self.body);
        let length = body.len();
        let bytes = format!("{line}\r\n{headers}content-length: {length}\r\n\r\n{body}");
        let mut stream = TcpStream::connect(self.to).unwrap();
        stream.write_all(bytes.as_bytes()).unwrap();
        stream
    }

    /// Sends it, and returns its answer, whole.
    pub fn send(&self) -> Answer {
        let mut stream = self.held();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut raw = String::new();
        stream.read_to_string(&mut raw).unwrap();
        Answer(raw)
    }
}

/// An answer, every byte of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer(pub String);

impl Answer {
    /// Its status.
    pub fn status(&self) -> u16 {
        self.0.split(' ').nth(1).unwrap().parse().unwrap()
    }

    /// The value of its header `name`, none where it has none.
    pub fn header(&self, name: &str) -> Option<&str> {
        let (head, _) = self.0.split_once("\r\n\r\n").unwrap();
        (head.lines().skip(1))
            .filter_map(|line| line.split_once(": "))
            .find(|(named, _)| named.eq_ignore_ascii_case(name))
            .map(|(_, value)| value)
    }

    /// Its body.
    pub fn body(&self) -> &str {
        self.0.split_once("\r\n\r\n").unwrap().1
    }

    /// Its body, read as JSON.
    pub fn json(&self) -> Value {
        serde_json::from_str(self.body()).unwrap()
    }
}
