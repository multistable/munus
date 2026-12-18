// SPDX-License-Identifier: Apache-2.0
//! A listener on a port of the loopback address, whose calls a script answers by their path; and
//! calls written byte for byte on a connection of their own, with each answer read whole.

use std::convert::Infallible;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::task::{Context, Poll, ready};
use std::thread::JoinHandle;
use std::time::Duration;

use hyper::body::{Body, Bytes, Frame, Incoming, SizeHint};
use hyper::{Request, Response, StatusCode};
use munus_listen::{Answers, Bounds, Came, Cut, Phases, Stop, read_off, run, whole};
use socket2::{Domain, Socket, Type};
use tokio::runtime::Runtime;
use tokio::sync::{Notify, oneshot};

/// How long a test waits for a whole answer, or for a run to return, before it fails.
const ANSWERED: Duration = Duration::from_secs(3);

/// The bounds a test holds its listener to: a body of 1 KiB, a quarter of a second to send a head
/// or a body, or for an answer to wait to be read, eight connections, and a second for a drain's
/// calls in flight to end.
pub const QUICK: Bounds = Bounds {
    body: 1_024,
    head: 16_384,
    headers: 32,
    head_time: Duration::from_millis(250),
    body_time: Duration::from_millis(250),
    stall_time: Duration::from_millis(250),
    connections: 8,
    drain_time: Duration::from_secs(1),
};

/// How many bytes a caller asks its system to hold for it unread: few, whatever the system would
/// give a connection, so that [`LONG`] is past what any holds.
const UNREAD: usize = 128 * 1_024;

/// How many bytes the script's long answer says: more than the system holds of an answer nobody
/// reads, at both ends of a connection of the loopback address: [`UNREAD`] at the caller's, and at
/// the listener's 4 MiB at most on Linux, less on macOS.
pub const LONG: usize = 16 * 1_024 * 1_024;

/// What an answer says: a text; and `two` after it, once the test lets it go, where it streams.
pub struct Said {
    /// The text, until it is said.
    first: Option<String>,
    /// What lets `two` go, until it is said, where the answer streams.
    second: Option<Pin<Box<dyn Future<Output = ()> + Send>>>,
}

impl Said {
    /// Returns an answer of `text`, and of `two` once `let_go` is told, where it is given.
    fn new(text: String, let_go: Option<Arc<Notify>>) -> Self {
        let second = let_go.map(|let_go| {
            Box::pin(async move { let_go.notified().await })
                as Pin<Box<dyn Future<Output = ()> + Send>>
        });
        Self {
            first: Some(text),
            second,
        }
    }
}

impl Body for Said {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        if let Some(text) = self.first.take() {
            return Poll::Ready(Some(Ok(Frame::data(text.into()))));
        }
        let Some(second) = &mut self.second else {
            return Poll::Ready(None);
        };
        ready!(second.as_mut().poll(context));
        self.second = None;
        Poll::Ready(Some(Ok(Frame::data("two".into()))))
    }

    fn size_hint(&self) -> SizeHint {
        match (&self.first, &self.second) {
            (Some(text), None) => SizeHint::with_exact(text.len() as u64),
            (None, None) => SizeHint::with_exact(0),
            (_, Some(_)) => SizeHint::default(),
        }
    }
}

/// The script: a call to `/whole` is answered how many bytes its body is, or 413 where it is over
/// its bound; one to `/off`, 400, its body read off; one to `/phase`, the listener's phase; one to
/// `/held`, once the test lets it go; one to `/long`, [`LONG`] bytes; and one to `/stream`, `one` at
/// once, and `two` once the test lets it go.
struct Script {
    /// The bounds it reads a body within.
    bounds: Bounds,
    /// The listener's phase.
    phases: Phases,
    /// What tells the test that a call is held.
    held: Arc<Notify>,
    /// What lets a held call go.
    let_go: Arc<Notify>,
}

impl Answers for Script {
    type Body = Said;

    async fn answer(&self, request: Request<Incoming>) -> Result<Response<Said>, Cut> {
        let (head, body) = request.into_parts();
        let (status, said) = match head.uri.path() {
            "/whole" => match whole(&head, body, &self.bounds).await? {
                Came::Whole(bytes) => (StatusCode::OK, bytes.len().to_string()),
                Came::Over => (StatusCode::PAYLOAD_TOO_LARGE, "over".to_owned()),
            },
            "/off" => {
                read_off(&head, body, &self.bounds).await?;
                (StatusCode::BAD_REQUEST, "refused".to_owned())
            }
            "/held" => {
                self.held.notify_one();
                self.let_go.notified().await;
                (StatusCode::OK, "let go".to_owned())
            }
            "/long" => (StatusCode::OK, "a".repeat(LONG)),
            "/stream" => (StatusCode::OK, "one".to_owned()),
            _ => (StatusCode::OK, format!("{:?}", self.phases.now())),
        };
        let more = (head.uri.path() == "/stream").then(|| Arc::clone(&self.let_go));
        let mut answer = Response::new(Said::new(said, more));
        *answer.status_mut() = status;
        Ok(answer)
    }
}

/// A listener running on a thread of its own, on a runtime of one thread of its own, until it is
/// stopped; its runtime stands until the test ends, so that a connection the run left behind is
/// still held, and not closed with the runtime.
pub struct Listening {
    /// The address it listens on.
    pub address: SocketAddr,
    /// Its phase.
    pub phases: Phases,
    /// What tells the test that a call is held.
    held: Arc<Notify>,
    /// What lets a held call go.
    let_go: Arc<Notify>,
    /// What stops it, and how.
    stop: Option<oneshot::Sender<Stop>>,
    /// Told once its run returned.
    ran: Receiver<()>,
    /// What lets its runtime end.
    end: Sender<()>,
    /// Its thread.
    thread: Option<JoinHandle<()>>,
}

impl Listening {
    /// Starts a listener on a port of `127.0.0.1`, within `bounds`.
    pub fn start(bounds: Bounds) -> Self {
        let listening = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listening.local_addr().unwrap();
        listening.set_nonblocking(true).unwrap();
        let (phases, held, let_go) = (
            Phases::new(),
            Arc::new(Notify::new()),
            Arc::new(Notify::new()),
        );
        let script = Script {
            bounds,
            phases: phases.clone(),
            held: Arc::clone(&held),
            let_go: Arc::clone(&let_go),
        };
        let (stop, stopped) = oneshot::channel::<Stop>();
        let (tell, ran) = channel();
        let (end, ending) = channel::<()>();
        let telling = phases.clone();
        let thread = std::thread::spawn(move || {
            let runtime = standing();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listening).unwrap();
                let stop = async { stopped.await.unwrap_or(Stop::Now) };
                run(listener, Arc::new(script), bounds, telling, stop).await;
            });
            let _told = tell.send(());
            let _ended = ending.recv();
        });
        Self {
            address,
            phases,
            held,
            let_go,
            stop: Some(stop),
            ran,
            end,
            thread: Some(thread),
        }
    }

    /// Stops the listener as `stop` says, and returns at once, its run going on.
    pub fn stop(&mut self, stop: Stop) {
        if let Some(stopping) = self.stop.take() {
            let _sent = stopping.send(stop);
        }
    }

    /// Says whether its run returned in time.
    pub fn ran(&self) -> bool {
        self.ran.recv_timeout(ANSWERED).is_ok()
    }

    /// Returns once a call is held.
    pub fn holds(&self) {
        waited(self.held.notified());
    }

    /// Lets the call it holds go.
    pub fn let_go(&self) {
        self.let_go.notify_one();
    }

    /// Returns a connection on which `bytes` are written, and nothing read yet.
    pub fn opened(&self, bytes: &[u8]) -> TcpStream {
        let socket = Socket::new(Domain::IPV4, Type::STREAM, None).unwrap();
        socket.set_recv_buffer_size(UNREAD).unwrap();
        socket.connect(&self.address.into()).unwrap();
        let mut stream = TcpStream::from(socket);
        stream.set_read_timeout(Some(ANSWERED)).unwrap();
        stream.write_all(bytes).unwrap();
        stream
    }

    /// Returns the answer to a call of `path` that carries `body`, sent whole before it is read.
    pub fn call(&self, path: &str, body: &[u8]) -> String {
        read(&mut self.opened(&bytes(path, body)))
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.stop(Stop::Now);
        let _ended = self.end.send(());
        if let Some(thread) = self.thread.take() {
            let _joined = thread.join();
        }
    }
}

/// Returns a call of `path` that carries `body`, as it is written on its connection.
pub fn bytes(path: &str, body: &[u8]) -> Vec<u8> {
    let length = body.len();
    let head = format!("POST {path} HTTP/1.1\r\nhost: here\r\ncontent-length: {length}\r\n\r\n");
    [head.as_bytes(), body].concat()
}

/// Returns what `stream` is answered, its line's status and its body, until the connection closes:
/// empty where it closes with no answer.
///
/// # Panics
///
/// Where the connection is reset, or is neither answered nor closed in time.
pub fn read(stream: &mut TcpStream) -> String {
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let Some((head, body)) = raw.split_once("\r\n\r\n") else {
        return raw;
    };
    let status = head.split(' ').nth(1).unwrap_or_default();
    format!("{status} {body}").trim_end().to_owned()
}

/// Returns what `future` gives, on a runtime of one thread of its own.
pub fn waited<F: Future>(future: F) -> F::Output {
    standing().block_on(future)
}

/// Returns a runtime of one thread of its own.
fn standing() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}
