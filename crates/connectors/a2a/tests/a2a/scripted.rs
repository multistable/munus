// SPDX-License-Identifier: Apache-2.0
//! An agent the tests script, on a port of the loopback address: it answers each call with the next
//! answer of its script, the last standing, and keeps every request it read, byte for byte.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egress::{Caps, Egress, Policy};
use munus_a2a::{Agent, Interface};

/// A request the agent read: its line, its headers in lower case, in order, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// The request's line.
    pub line: String,
    /// Its headers, each name in lower case.
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: String,
}

impl Heard {
    /// The value of its header `name`, none where it has none.
    pub fn header(&self, name: &str) -> Option<&str> {
        (self.headers.iter())
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }

    /// Its body, read as JSON.
    pub fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).unwrap()
    }
}

/// An agent on the loopback address, until it is dropped.
pub struct Scripted {
    /// Where it listens.
    pub at: SocketAddr,
    /// What it read, in order.
    heard: Arc<Mutex<Vec<Heard>>>,
}

impl Scripted {
    /// Starts an agent that answers each call in turn with one of `answers`, a status and a body
    /// in JSON, the last standing.
    pub fn answering(answers: Vec<(u16, String)>) -> Self {
        Self::answering_at(0, Duration::ZERO, answers)
    }

    /// Starts an agent as [`Scripted::answering`] does, which answers each call `pause` after it
    /// read it.
    pub fn pausing(pause: Duration, answers: Vec<(u16, String)>) -> Self {
        Self::answering_at(0, pause, answers)
    }

    /// Starts the agent of [`Scripted::pausing`] on `port`, the system's choice for 0.
    fn answering_at(port: u16, pause: Duration, answers: Vec<(u16, String)>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", port)).unwrap();
        let at = listener.local_addr().unwrap();
        let heard = Arc::new(Mutex::new(Vec::new()));
        let keeping = Arc::clone(&heard);
        std::thread::spawn(move || {
            for (made, stream) in listener.incoming().enumerate() {
                let Ok(mut stream) = stream else { return };
                let Some(request) = read(&stream) else {
                    continue;
                };
                keeping.lock().unwrap().push(request);
                let (_pace, paced) = std::sync::mpsc::channel::<()>();
                let _paused = paced.recv_timeout(pause);
                let (status, body) = answers.get(made).or(answers.last()).cloned().unwrap();
                let answer = format!(
                    "HTTP/1.1 {status} Scripted\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                drop(stream.write_all(answer.as_bytes()));
            }
        });
        Self { at, heard }
    }

    /// Starts an agent as [`Scripted::answering`] does, its answers made from the URLs of its
    /// own paths, which `answers` is given.
    pub fn serving(answers: impl FnOnce(&dyn Fn(&str) -> String) -> Vec<(u16, String)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        let url = move |path: &str| format!("http://127.0.0.1:{port}{path}");
        let answers = answers(&url);
        Self::answering_at(port, Duration::ZERO, answers)
    }

    /// The agent at `at`'s `path`, in JSON-RPC, with no credential, through an egress that the
    /// policy lets reach 127.0.0.1.
    pub fn agent_at(at: SocketAddr, path: &str) -> Agent {
        let egress = Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), Caps::STANDARD);
        let interface = Interface {
            url: format!("http://127.0.0.1:{}{path}", at.port()),
            binding: munus_a2a::Binding::JsonRpc,
            tenant: None,
        };
        let within = Duration::from_secs(3);
        Agent::new(Arc::new(egress), interface, Vec::new(), within)
    }

    /// The URL of `path` at it.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.at.port())
    }

    /// Every request it read so far.
    pub fn heard(&self) -> Vec<Heard> {
        self.heard.lock().unwrap().clone()
    }

    /// The agent at its `path`, in `binding`, with `credential`, through an egress that the policy
    /// lets reach 127.0.0.1.
    pub fn agent(
        &self,
        path: &str,
        binding: munus_a2a::Binding,
        credential: Option<(&str, &str)>,
    ) -> Agent {
        let interface = self.interface(path, binding, None);
        Self::called(interface, credential, Duration::from_secs(3))
    }

    /// The agent at its `path`, in `binding`, with no credential, a read of a task given `within`.
    pub fn agent_within(&self, path: &str, binding: munus_a2a::Binding, within: Duration) -> Agent {
        Self::called(self.interface(path, binding, None), None, within)
    }

    /// The agent of the tenant `tenant` at its `path`, in `binding`, with no credential.
    pub fn agent_of(&self, tenant: &str, path: &str, binding: munus_a2a::Binding) -> Agent {
        let interface = self.interface(path, binding, Some(tenant));
        Self::called(interface, None, Duration::from_secs(3))
    }

    /// Its interface at `path`, in `binding`, for `tenant`.
    fn interface(
        &self,
        path: &str,
        binding: munus_a2a::Binding,
        tenant: Option<&str>,
    ) -> Interface {
        Interface {
            url: self.url(path),
            binding,
            tenant: tenant.map(str::to_owned),
        }
    }

    /// The agent at `interface`, with `credential`, a read of a task given `within`.
    fn called(interface: Interface, credential: Option<(&str, &str)>, within: Duration) -> Agent {
        let egress = Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), Caps::STANDARD);
        let credential = (credential.into_iter())
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        Agent::new(Arc::new(egress), interface, credential, within)
    }
}

/// One request from `stream`: its line, its headers, and the body its length gives.
fn read(stream: &std::net::TcpStream) -> Option<Heard> {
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
        body: String::from_utf8(body).ok()?,
    })
}

/// Returns what `future` gives, run on a runtime of one thread.
pub fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
