// SPDX-License-Identifier: Apache-2.0
//! A server on the loopback address that answers as a test scripts it and keeps what it was
//! asked; a resolver that answers as a test scripts it and counts its calls; what connects as a
//! test scripts it, keeping what it was asked; and the runtime the calls are made on.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::future::Future;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use munus_egress::{Connect, Connecting, Resolve, Resolving};

/// How a scripted server answers each call.
#[derive(Clone, Debug)]
pub enum Answering {
    /// The status, the headers and the body, its length declared.
    Whole(u16, Vec<(String, String)>, Vec<u8>),
    /// A body in chunks of 512 bytes, its length never declared.
    Chunked(Vec<u8>),
    /// A head that declares 100 bytes, ten of them, and then nothing until the test ends.
    Stalled,
    /// Nothing at all until the test ends.
    Silent,
}

/// A call a scripted server read: its line, its headers by their names in lower case, and its
/// body.
#[derive(Clone, Debug, Default)]
pub struct Asked {
    /// The request's line.
    pub line: String,
    /// Its headers.
    pub headers: BTreeMap<String, String>,
    /// Its body.
    pub body: Vec<u8>,
}

/// A scripted server on a port of the loopback address, until it is dropped.
pub struct Server {
    /// Where it listens.
    pub at: SocketAddr,
    /// What it read of each call, in order.
    asked: Arc<Mutex<Vec<Asked>>>,
    /// How many connections it accepted.
    connections: Arc<AtomicUsize>,
    /// Dropped with the server, which ends every held connection.
    _ending: Sender<()>,
}

impl Server {
    /// Returns a server that answers every call as `answering` says.
    pub fn answering(answering: Answering) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = listener.local_addr().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(AtomicUsize::new(0));
        let (ending, ended) = channel::<()>();
        let ended = Arc::new(Mutex::new(ended));
        let (kept, counted) = (Arc::clone(&asked), Arc::clone(&connections));
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else { break };
                counted.fetch_add(1, Ordering::SeqCst);
                let (kept, answering, ended) =
                    (Arc::clone(&kept), answering.clone(), Arc::clone(&ended));
                std::thread::spawn(move || {
                    let read = read(&stream);
                    kept.lock().unwrap().push(read);
                    answer(&stream, &answering, &ended);
                });
            }
        });
        Self {
            at,
            asked,
            connections,
            _ending: ending,
        }
    }

    /// Returns its URL at `path`.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.at)
    }

    /// Returns what it read of each call.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    /// Returns how many connections it accepted.
    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

/// Reads a call's head and its body, as long as its `content-length` says.
fn read(stream: &TcpStream) -> Asked {
    let mut reader = BufReader::new(stream);
    let mut asked = Asked::default();
    let mut line = String::new();
    let _read = reader.read_line(&mut line);
    asked.line = line.trim_end().to_owned();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).unwrap_or(0) <= 2 {
            break;
        }
        if let Some((name, value)) = header.trim_end().split_once(':') {
            asked
                .headers
                .insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let length = (asked.headers.get("content-length"))
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; length];
    let _read = reader.read_exact(&mut body);
    asked.body = body;
    asked
}

/// Writes what `answering` says on `stream`, and holds it open until `ended` where it says so.
fn answer(mut stream: &TcpStream, answering: &Answering, ended: &Mutex<Receiver<()>>) {
    let hold = || {
        let _ended = ended.lock().unwrap().recv();
    };
    match answering {
        Answering::Whole(status, headers, body) => {
            let mut head = format!("HTTP/1.1 {status} Scripted\r\n");
            for (name, value) in headers {
                let _written = write!(head, "{name}: {value}\r\n");
            }
            let _written = write!(
                head,
                "content-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            let _written = stream.write_all(head.as_bytes());
            let _written = stream.write_all(body);
        }
        Answering::Chunked(body) => {
            let _written = stream.write_all(
                b"HTTP/1.1 200 Scripted\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n",
            );
            for chunk in body.chunks(512) {
                let _written = write!(stream, "{:x}\r\n", chunk.len());
                let _written = stream.write_all(chunk);
                let _written = stream.write_all(b"\r\n");
            }
            let _written = stream.write_all(b"0\r\n\r\n");
        }
        Answering::Stalled => {
            let _written =
                stream.write_all(b"HTTP/1.1 200 Scripted\r\ncontent-length: 100\r\n\r\n0123456789");
            hold();
        }
        Answering::Silent => hold(),
    }
}

/// A resolver that answers each host as a test scripts it, and counts its calls.
#[derive(Default)]
pub struct Scripted {
    /// The addresses of each host, the answers in turn: each call takes the next, and the last
    /// stands.
    pub answers: BTreeMap<String, Vec<Vec<SocketAddr>>>,
    /// How many times it was called.
    pub calls: AtomicUsize,
}

impl Resolve for Scripted {
    fn resolve<'a>(&'a self, host: &'a str, _port: u16) -> Resolving<'a> {
        let call = self.calls.fetch_add(1, Ordering::SeqCst);
        let found = (self.answers.get(host))
            .and_then(|answers| answers.get(call).or_else(|| answers.last()))
            .cloned();
        Box::pin(async move {
            found.ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such host"))
        })
    }
}

/// What opens a call's connection as a test scripts it: it keeps each address it is asked, and
/// connects to `to` in its place where one is given, else opens nothing. A test of an address off
/// this machine gives it, so that no call can reach that address, whatever the code does.
#[derive(Default)]
pub struct Counting {
    /// Each address it was asked to connect to, in order.
    pub asked: Mutex<Vec<SocketAddr>>,
    /// Where it connects in place of each.
    pub to: Option<SocketAddr>,
}

impl Counting {
    /// Returns one that connects to `to` in place of each address asked.
    pub fn to(to: SocketAddr) -> Arc<Self> {
        Arc::new(Self {
            to: Some(to),
            ..Self::default()
        })
    }

    /// Returns each address it was asked to connect to.
    pub fn asked(&self) -> Vec<SocketAddr> {
        self.asked.lock().unwrap().clone()
    }
}

impl Connect for Counting {
    fn connect(&self, address: SocketAddr) -> Connecting<'_> {
        self.asked.lock().unwrap().push(address);
        let to = self.to;
        Box::pin(async move {
            let to =
                to.ok_or_else(|| std::io::Error::from(std::io::ErrorKind::ConnectionRefused))?;
            tokio::net::TcpStream::connect(to).await
        })
    }
}

/// Returns what `future` gives, run on a runtime of one thread.
pub fn run<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}
