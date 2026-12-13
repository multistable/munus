// SPDX-License-Identifier: Apache-2.0
//! A server on a port of the loopback address, over a scripted machine that answers each call
//! with a fixed value of the wire and tells the test what it was asked; and calls written byte for
//! byte on a connection of their own, with each answer read whole.

use std::future::{Future, ready};
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener as Listening, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use machine::{Acted, Development, Failed, Heard, Identity, Speak};
use munus_api_http::{Bounds, Clock, Mode, Server, Unserved};
use tokio::sync::{Notify, oneshot};
use wire::{Act, Problem, Read, Seen, Signal, Text, Waited};

/// The token the server lets a call in by.
pub const TOKEN: &str = "dev_00112233445566778899aabbccddee";

/// The space the scripted machine serves.
pub const SPACE: &str = "dev";

/// The principal a call states, unless a test says otherwise.
pub const ANA: &str = "ana";

/// How long a test waits for a whole answer before it fails.
const ANSWERED: Duration = Duration::from_secs(3);

/// The bounds a test holds its server to: a body of 1 KiB, a quarter of a second to send a head
/// or a body, eight connections, six of them for waits, and a second for a pass of the clock.
pub const QUICK: Bounds = Bounds {
    body: 1_024,
    head: 16_384,
    headers: 32,
    head_time: Duration::from_millis(250),
    body_time: Duration::from_millis(250),
    connections: 8,
    waits: 6,
    pass_time: Duration::from_secs(1),
};

/// One call the scripted machine was asked: what it was, by whom, and its value as JSON.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// `act`, `heard`, `viewed` or `waited`.
    pub call: &'static str,
    /// The principal the call was made by.
    pub principal: String,
    /// The act, signal or read, written as JSON; for a wait, then ` for ` and its seconds, or
    /// ` for none`.
    pub value: String,
}

/// The waits a scripted machine holds: how many it holds now, how many were let go before they
/// were answered, and what answers those it holds.
#[derive(Debug, Default)]
pub struct Waits {
    /// How many it holds now.
    pub held: AtomicUsize,
    /// How many were let go, dropped before they were answered.
    pub let_go: AtomicUsize,
    /// What answers every wait held, once notified.
    pub answer: Notify,
}

/// One wait the scripted machine holds, until it is answered or dropped.
struct Holding<'a> {
    /// The waits it is among.
    waits: &'a Waits,
    /// Whether it was answered.
    answered: bool,
}

impl<'a> Holding<'a> {
    /// Holds one more wait among `waits`.
    fn new(waits: &'a Waits) -> Self {
        waits.held.fetch_add(1, Ordering::SeqCst);
        Self {
            waits,
            answered: false,
        }
    }
}

impl Drop for Holding<'_> {
    fn drop(&mut self) {
        self.waits.held.fetch_sub(1, Ordering::SeqCst);
        if !self.answered {
            self.waits.let_go.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// A machine that answers each call with a fixed value, and keeps what it was asked.
#[derive(Debug)]
pub struct Scripted {
    /// What an act is answered.
    pub acted: Result<Acted, Failed>,
    /// What a signal is answered.
    pub heard: Result<Heard, Failed>,
    /// What a read is answered.
    pub viewed: Result<Seen, Failed>,
    /// What a wait is answered: at once, or once [`Waits::answer`] is notified, where it holds.
    pub waited: Result<Waited, Failed>,
    /// Whether a wait is held until [`Waits::answer`] is notified, or answered at once.
    pub holds: bool,
    /// The waits it holds.
    pub waits: Waits,
    /// Each call asked, in order.
    pub asked: Mutex<Vec<Asked>>,
}

impl Scripted {
    /// A machine that answers every call `failed`, a wait among them.
    pub fn failing(failed: &Failed) -> Self {
        Self::answering(
            Err(failed.clone()),
            Err(failed.clone()),
            Err(failed.clone()),
        )
        .waiting(Err(failed.clone()), Holds::AtOnce)
    }

    /// A machine that answers an act `acted`, a signal `heard` and a read `viewed`.
    pub fn answering(
        acted: Result<Acted, Failed>,
        heard: Result<Heard, Failed>,
        viewed: Result<Seen, Failed>,
    ) -> Self {
        Self {
            acted,
            heard,
            viewed,
            waited: Ok(Waited::Nothing),
            holds: false,
            waits: Waits::default(),
            asked: Mutex::new(Vec::new()),
        }
    }

    /// The same machine, answering a wait `waited`, at once or, where it `holds`, once notified.
    pub fn waiting(self, waited: Result<Waited, Failed>, holds: Holds) -> Self {
        Self {
            waited,
            holds: holds == Holds::Held,
            ..self
        }
    }

    /// Each call asked so far.
    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    /// Keeps that it was asked `call` by `principal`, of `value`.
    fn ask(&self, call: &'static str, principal: &Text, value: String) {
        self.asked.lock().unwrap().push(Asked {
            call,
            principal: principal.as_str().to_owned(),
            value,
        });
    }
}

impl Speak for Scripted {
    fn serves_named(&self, space: &Text) -> bool {
        space.as_str() == SPACE
    }

    fn act(
        &self,
        principal: &Text,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        self.ask("act", principal, serde_json::to_string(act).unwrap());
        ready(self.acted.clone())
    }

    fn heard(
        &self,
        principal: &Text,
        signal: &Signal,
    ) -> impl Future<Output = Result<Heard, Failed>> + Send {
        self.ask("heard", principal, serde_json::to_string(signal).unwrap());
        ready(self.heard.clone())
    }

    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send {
        self.ask("viewed", principal, serde_json::to_string(read).unwrap());
        ready(self.viewed.clone())
    }

    fn waited(
        &self,
        principal: &Text,
        read: &Read,
        seconds: Option<u64>,
    ) -> impl Future<Output = Result<Waited, Failed>> + Send {
        let length = seconds.map_or_else(|| "none".to_owned(), |seconds| seconds.to_string());
        let value = format!("{} for {length}", serde_json::to_string(read).unwrap());
        self.ask("waited", principal, value);
        let holding = Holding::new(&self.waits);
        async move {
            let mut holding = holding;
            if self.holds {
                self.waits.answer.notified().await;
            }
            holding.answered = true;
            self.waited.clone()
        }
    }
}

/// Whether a scripted machine holds a wait until it is told to answer it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Holds {
    /// It answers at once.
    AtOnce,
    /// It holds the wait until [`Waits::answer`] is notified.
    Held,
}

/// The seam a server lets a call in by, and the mode it serves in.
pub type Seam = (Arc<dyn Identity>, Mode);

/// A server running on a thread of its own, on a runtime of one thread of its own, until it is
/// stopped; its runtime stands until the test ends, so that a task the run left behind would
/// still hold what it held.
pub struct Served {
    /// The address it listens on.
    pub address: SocketAddr,
    /// The machine it asks.
    pub machine: Arc<Scripted>,
    /// What stops it.
    stop: Option<oneshot::Sender<()>>,
    /// What its run returned, once it has.
    ran: Receiver<Result<(), Unserved>>,
    /// What lets its runtime end.
    end: Sender<()>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl Served {
    /// Starts a server over `machine` on a port of `127.0.0.1`, within `bounds`, on the system's
    /// clock.
    pub fn start(machine: Scripted, bounds: Bounds) -> Self {
        Self::clocked(machine, bounds, Clock::System)
    }

    /// Starts a server over `machine` on a port of `127.0.0.1`, within `bounds`, on `clock`.
    pub fn clocked(machine: Scripted, bounds: Bounds, clock: Clock) -> Self {
        let development = Arc::new(Development::new(TOKEN));
        Self::over(machine, bounds, clock, (development, Mode::Development))
    }

    /// Starts a server as [`Served::clocked`] does, letting a call in by `identity`, in `mode`.
    pub fn over(machine: Scripted, bounds: Bounds, clock: Clock, (identity, mode): Seam) -> Self {
        let listening = Listening::bind("127.0.0.1:0").unwrap();
        let address = listening.local_addr().unwrap();
        listening.set_nonblocking(true).unwrap();
        let machine = Arc::new(machine);
        let (stop, stopped) = oneshot::channel::<()>();
        let (tell, ran) = channel();
        let (end, ending) = channel::<()>();
        let serving = Arc::clone(&machine);
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let run = runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listening).unwrap();
                Server::new(listener, serving, identity, mode, clock)
                    .bounded(bounds)
                    .run(async {
                        let _stopped = stopped.await;
                    })
                    .await
            });
            let _told = tell.send(run);
            let _ended = ending.recv();
        });
        Self {
            address,
            machine,
            stop: Some(stop),
            ran,
            end,
            thread: Some(thread),
        }
    }

    /// Stops the server, and returns what its run returned; its runtime stands until the server
    /// is dropped.
    pub fn stop(&mut self) -> Result<(), Unserved> {
        if let Some(stop) = self.stop.take() {
            let _sent = stop.send(());
        }
        self.ran.recv_timeout(ANSWERED).unwrap()
    }

    /// The `Host` that names the server, with its port.
    pub fn host(&self) -> String {
        format!("127.0.0.1:{}", self.address.port())
    }

    /// A call of `method` on `path`, carrying `body`, with every header a call of the API states.
    pub fn call(&self, method: &str, path: &str, body: &str) -> Call {
        Call {
            line: format!("{method} {path} HTTP/1.1"),
            headers: vec![
                ("host".to_owned(), self.host()),
                ("authorization".to_owned(), format!("Bearer {TOKEN}")),
                ("munus-principal".to_owned(), ANA.to_owned()),
                ("content-type".to_owned(), "application/json".to_owned()),
                ("content-length".to_owned(), body.len().to_string()),
            ],
            body: body.as_bytes().to_vec(),
            to: self.address,
        }
    }

    /// A `POST` of `body` to the route `name` of the scripted machine's space.
    pub fn post(&self, name: &str, body: &str) -> Call {
        self.call("POST", &format!("/v1/spaces/{SPACE}/{name}"), body)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _sent = stop.send(());
        }
        let _sent = self.end.send(());
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

/// A call, as it is written on its connection.
#[derive(Clone, Debug)]
pub struct Call {
    /// Its request's line.
    pub line: String,
    /// Each header, in order.
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: Vec<u8>,
    /// The server's address.
    to: SocketAddr,
}

impl Call {
    /// The same call without any header named `name`.
    pub fn without(mut self, name: &str) -> Self {
        self.headers.retain(|(named, _)| named != name);
        self
    }

    /// The same call with the header `name` set to `value` alone, in place of any it had.
    pub fn with(self, name: &str, value: &str) -> Self {
        self.without(name).also(name, value)
    }

    /// The same call with one more header `name`, of `value`.
    pub fn also(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// The call as the bytes written on its connection.
    pub fn bytes(&self) -> Vec<u8> {
        let mut bytes = format!("{}\r\n", self.line).into_bytes();
        for (name, value) in &self.headers {
            bytes.extend_from_slice(format!("{name}: {value}\r\n").as_bytes());
        }
        bytes.extend_from_slice(b"\r\n");
        bytes.extend_from_slice(&self.body);
        bytes
    }

    /// Sends the call on a connection of its own, and reads its answer whole.
    pub fn send(&self) -> Answer {
        sent(self.to, &self.bytes())
    }
}

/// An answer as it came: its status, its headers with their names in lower case, its body, every
/// byte of it, and whether the server closed the connection after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// Whether the server closed the connection within the time a test waits: false where it
    /// still held it open.
    pub closed: bool,
    /// The status of its line; 0 where no answer came.
    pub status: u16,
    /// Each header, its name in lower case, in order.
    pub headers: Vec<(String, String)>,
    /// Its body.
    pub body: String,
    /// Every byte of it.
    pub raw: Vec<u8>,
}

impl Answer {
    /// The value of its header `name`, where it has one.
    pub fn header(&self, name: &str) -> Option<&str> {
        (self.headers.iter())
            .find(|(named, _)| named == name)
            .map(|(_, value)| value.as_str())
    }

    /// The problem it carries, which says the status of its line: it is read as one, as
    /// `application/problem+json` stating the mode, and the status it says is checked against the
    /// line's.
    pub fn problem(&self) -> Problem {
        assert_eq!(
            (self.header("content-type"), self.header("munus-mode")),
            (Some(Problem::MEDIA_TYPE), Some("development")),
            "{self:?}"
        );
        let problem: Problem = serde_json::from_str(&self.body).unwrap();
        assert_eq!(problem.status(), self.status, "{self:?}");
        problem
    }
}

/// Writes `bytes` on a connection of its own to `to`, and reads the answer until the server
/// closes the connection.
pub fn sent(to: SocketAddr, bytes: &[u8]) -> Answer {
    let mut stream = TcpStream::connect(to).unwrap();
    stream.set_read_timeout(Some(ANSWERED)).unwrap();
    let _written = stream.write_all(bytes);
    read(&mut stream)
}

/// Reads an answer from `stream` until the server closes it; an empty one where it closed with no
/// answer, and one not closed where the server held the connection past the time a test waits.
pub fn read(stream: &mut TcpStream) -> Answer {
    let mut raw = Vec::new();
    let closed = stream.read_to_end(&mut raw).is_ok();
    Answer {
        closed,
        ..parsed(raw)
    }
}

/// The answer that `raw` holds, its connection closed after it.
fn parsed(raw: Vec<u8>) -> Answer {
    let text = String::from_utf8_lossy(&raw).into_owned();
    let Some((head, body)) = text.split_once("\r\n\r\n") else {
        return Answer {
            closed: true,
            status: 0,
            headers: Vec::new(),
            body: String::new(),
            raw,
        };
    };
    let mut lines = head.split("\r\n");
    let status = (lines.next().unwrap().split(' ').nth(1).unwrap())
        .parse()
        .unwrap();
    let headers = lines
        .map(|line| {
            let (name, value) = line.split_once(':').unwrap();
            (name.to_ascii_lowercase(), value.trim().to_owned())
        })
        .collect();
    Answer {
        closed: true,
        status,
        headers,
        body: body.to_owned(),
        raw,
    }
}

/// Says whether `holds` comes to hold within the time a test waits, looked at every few
/// milliseconds; it never sleeps the thread, but waits on a channel that nothing answers.
pub fn eventually(holds: impl Fn() -> bool) -> bool {
    let (_kept, pause) = channel::<()>();
    for _ in 0..300 {
        if holds() {
            return true;
        }
        let _paused = pause.recv_timeout(Duration::from_millis(10));
    }
    holds()
}
