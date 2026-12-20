// SPDX-License-Identifier: Apache-2.0
//! A scripted server: a loopback listener that answers the requests it hears, in the order their
//! connections come, each with the next step of its script, and tells the test what it heard. It
//! holds no machine: every answer is a fixed value of the wire, written as JSON, or the receipt the
//! plane makes of the act it heard.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use socket2::{Domain, Socket, Type};

/// How long a test waits to hear a request before it fails.
const HEARING: Duration = Duration::from_secs(3);

/// What the server does with one request it heard.
#[derive(Clone, Debug)]
pub enum Step {
    /// Answers with the status and the body.
    Answer(u16, String),
    /// Closes the connection without answering.
    Drop,
    /// Answers with the status and the body once the test releases it.
    Held(u16, String),
    /// Answers with the status and the body, asking for a pause of these seconds by `Retry-After`.
    Paused(u16, String, u64),
    /// Never answers, and keeps the connection until the client closes it.
    Silent,
    /// Answers 200 with the receipt the plane makes of the act it heard: the body read as the
    /// wire's act, and that act's receipt.
    Receipt,
}

/// One request as the server heard it: its first line, its headers with their names in lower case, and its body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    /// The request's line, as `POST /v1/spaces/dev/acts HTTP/1.1`.
    pub line: String,
    /// Each header, its name in lower case, in the order it came.
    pub headers: Vec<(String, String)>,
    /// The body, whole.
    pub body: String,
}

/// A scripted server on a port of the loopback address.
pub struct Scripted {
    address: SocketAddr,
    heard: Receiver<Heard>,
    release: Sender<()>,
}

impl Scripted {
    /// Starts a server that answers its requests with `script`'s steps in order, the last for every request past the script's end.
    pub fn start(script: Vec<Step>) -> Self {
        Self::start_at("127.0.0.1:0".parse().unwrap(), script)
    }

    /// Starts a server that answers as [`Scripted::start`]'s, listening on `address`.
    pub fn start_at(address: SocketAddr, script: Vec<Step>) -> Self {
        let listener = TcpListener::bind(address).unwrap();
        let address = listener.local_addr().unwrap();
        let (tell, heard) = channel();
        let (release, released) = channel();
        let released = Arc::new(Mutex::new(released));
        std::thread::spawn(move || {
            for (at, stream) in listener.incoming().enumerate() {
                let step = script.get(at).or(script.last()).unwrap().clone();
                let (tell, released) = (tell.clone(), Arc::clone(&released));
                std::thread::spawn(move || serve(stream.unwrap(), &step, &tell, &released));
            }
        });
        Self {
            address,
            heard,
            release,
        }
    }

    /// The address it listens on.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// The next request it heard, waiting for it.
    pub fn heard(&self) -> Heard {
        self.heard.recv_timeout(HEARING).unwrap()
    }

    /// Every request it heard and the test has not taken yet.
    pub fn rest(&self) -> Vec<Heard> {
        self.heard.try_iter().collect()
    }

    /// Lets one held answer go.
    pub fn release(&self) {
        self.release.send(()).unwrap();
    }
}

/// An address on the loopback at which nothing listens, held: while the value lives, a connection
/// there is refused and its port is given to no socket that asks the system for one, so that a
/// test counting on a refusal never reaches a server that a test beside it started.
///
/// The port is a stream's, bound by the system before the stream connected to a listener of its
/// own that never accepts it. A port taken and let go is the system's again, to give the next
/// socket that asks for one. A socket bound there and never listening would hold it too, but macOS
/// drops a connection to such a socket unanswered, where Linux refuses it; a connected stream's
/// port is refused on both. The port is bound before the stream connects, never left to the
/// connection to choose: on Linux a port that a connection chose is given again to another whose
/// far end differs, so a client calling the address could be given it and connect to itself.
pub struct Nobody {
    /// The address at which nothing listens: the stream's own.
    address: SocketAddr,
    /// The listener and the stream connected to it, held for the port. Dropping them lets the
    /// port go at once: the listener, which never accepted the stream, resets it, so it waits out
    /// no close on the port.
    #[expect(
        dead_code,
        reason = "held only for its port, which dropping it lets go"
    )]
    held: (TcpListener, TcpStream),
}

impl Nobody {
    /// The address at which nothing listens.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

/// Holds an address on the loopback at which nothing listens, until the value is dropped.
pub fn nobody() -> Nobody {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    socket
        .bind(&SocketAddr::from(([127, 0, 0, 1], 0)).into())
        .unwrap();
    socket
        .connect(&listener.local_addr().unwrap().into())
        .unwrap();
    let stream = TcpStream::from(socket);
    Nobody {
        address: stream.local_addr().unwrap(),
        held: (listener, stream),
    }
}

/// An address on the loopback that answers no attempt to connect, held: a listener that never
/// accepts, its queue full of connections made to it, so that the system drops what a next one
/// sends, as an address that swallows packets does. A connection that the queue takes is made
/// within 200 ms; the first that is not marks it full.
pub struct Swallowing {
    /// The listener's address.
    address: SocketAddr,
    /// The listener and the connections that fill its queue, held so that it stays full.
    #[expect(dead_code, reason = "held only so that the queue stays full")]
    held: (Socket, Vec<Socket>),
}

impl Swallowing {
    /// The address that answers no attempt to connect.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }
}

/// Holds an address on the loopback that answers no attempt to connect, until the value is dropped.
pub fn swallowing() -> Swallowing {
    let listener = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
    listener
        .bind(&SocketAddr::from(([127, 0, 0, 1], 0)).into())
        .unwrap();
    listener.listen(1).unwrap();
    let address = listener.local_addr().unwrap().as_socket().unwrap();
    let mut queued = Vec::new();
    while queued.len() < 64 {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
        if socket
            .connect_timeout(&address.into(), Duration::from_millis(200))
            .is_err()
        {
            return Swallowing {
                address,
                held: (listener, queued),
            };
        }
        queued.push(socket);
    }
    panic!("the listener's queue took 64 connections and was never full");
}

/// Reads one request from `stream`, tells it, and does what `step` says.
fn serve(stream: TcpStream, step: &Step, tell: &Sender<Heard>, released: &Mutex<Receiver<()>>) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let heard = read(&mut reader);
    let body = heard.body.clone();
    tell.send(heard).unwrap();
    let mut stream = stream;
    match step {
        Step::Answer(status, body) => answer(&mut stream, *status, body),
        Step::Paused(status, body, seconds) => {
            let asked = format!("retry-after: {seconds}\r\n");
            answered(&mut stream, *status, body, &asked);
        }
        Step::Drop => stream.shutdown(Shutdown::Both).unwrap(),
        Step::Held(status, body) => {
            released.lock().unwrap().recv().unwrap();
            answer(&mut stream, *status, body);
        }
        Step::Silent => {
            let mut rest = Vec::new();
            let _closed = reader.read_to_end(&mut rest);
        }
        Step::Receipt => {
            let act: wire::Act = serde_json::from_str(&body).unwrap();
            let receipt = wire::Receipt::new(&act).unwrap();
            answer(&mut stream, 200, &serde_json::to_string(&receipt).unwrap());
        }
    }
}

/// Reads one request: its line, its headers, and the body its `content-length` gives.
fn read(reader: &mut BufReader<TcpStream>) -> Heard {
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).unwrap();
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (name, value) = header.split_once(':').unwrap();
        headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
    }
    let length = headers
        .iter()
        .find(|(name, _)| name == "content-length")
        .map_or(0, |(_, value)| value.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    Heard {
        line: line.trim_end().to_owned(),
        headers,
        body: String::from_utf8(body).unwrap(),
    }
}

/// Writes an answer of `status` carrying `body`, and closes the connection.
fn answer(stream: &mut TcpStream, status: u16, body: &str) {
    answered(stream, status, body, "");
}

/// Writes the answer of `status` carrying `body`, with the header lines `more` beside its own.
fn answered(stream: &mut TcpStream, status: u16, body: &str, more: &str) {
    let kind = if (400..600).contains(&status) {
        "application/problem+json"
    } else {
        "application/json"
    };
    let head = format!(
        "HTTP/1.1 {status} Scripted\r\ncontent-type: {kind}\r\ncontent-length: {}\r\nmunus-mode: development\r\n{more}connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body.as_bytes()).unwrap();
    stream.flush().unwrap();
}
