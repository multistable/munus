// SPDX-License-Identifier: Apache-2.0
//! The loopback shim of the design's §3.9: it stands between the kit and munus on the loopback
//! of munus's container, which the kit's container shares, serving each connection in turn, and changes two things, each written in the result's file:
//!
//! - it adds the development token, as `authorization: Bearer`, which the kit never sends;
//! - it gives each message the kit sends a `messageId` of its own, the kit's with `~shim<n>` after
//!   it, so the prefix the agent acts on is kept, since the kit sends one id with many texts; and
//!   it takes that suffix out of every answer, so that the kit reads its own ids back;
//! - it holds a message whose text the kit sent to the same agent within munus's repeats guard's
//!   window, the run's least, [`PACE`], until that window has passed, and changes no byte of it.
//!
//! Every other byte passes as it came: the kit's head and body are forwarded as they were sent,
//! the token's line added; where an id is renamed or restored, that value alone changes, and the
//! body's length or chunks with it. A credential of the kit's own, which it never sends, stops
//! the run: the shim says so and ends munus's container.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::ending::{Ending, OPENS};

mod http;

use http::{Message, chunk, chunked, closes, header, read_head, with_length};

/// What the shim adds to each message's id, before its number.
pub const SUFFIX: &str = "~shim";

/// How long the shim holds a message whose text the kit sent to the same agent just before: past
/// the run's repeats window, `1s`, the least an owner's line takes.
pub const PACE: Duration = Duration::from_millis(1_100);

/// The longest munus may be silent within one call's answer: past it the call is cut, and the
/// kit's case fails, where it would wait for ever.
pub const CALL: Duration = Duration::from_mins(1);

/// What the line of a call that [`CALL`] cut says after the call.
const CUT: &str = " had no answer from munus for";

/// The shim: where it forwards, the token it adds, and its count of messages.
pub struct Shim {
    to: SocketAddr,
    token: String,
    /// The extensions it names on every call, where the run names them (`EXTENSIONS`).
    extensions: Option<String>,
    count: AtomicU64,
    /// When each text was last sent to each agent: by the agent's path and the parts' JSON.
    sent: Mutex<HashMap<(String, String), Instant>>,
}

impl Shim {
    /// Returns the shim to `to`, munus's A2A address, adding `token`, and naming `extensions` in an
    /// `A2A-Extensions` of every call where it is given.
    #[must_use]
    pub fn new(to: SocketAddr, token: &str, extensions: Option<String>) -> Arc<Self> {
        Arc::new(Self {
            to,
            token: token.to_owned(),
            extensions,
            count: AtomicU64::new(0),
            sent: Mutex::new(HashMap::new()),
        })
    }

    /// Serves `listener` until the process ends, a thread for each connection. A request that
    /// carries a credential of the kit's own ends the process, saying so.
    pub fn serve(self: Arc<Self>, listener: &TcpListener) {
        for stream in listener.incoming().flatten() {
            let shim = Arc::clone(&self);
            std::thread::spawn(move || {
                if let Err(Stop::Credential(name)) = shim.connection(stream) {
                    stopped(&name);
                }
            });
        }
    }

    /// Forwards each request on `stream`, in turn, each to a connection of its own to munus, and
    /// writes its answer back, until either side closes.
    fn connection(&self, mut stream: TcpStream) -> Result<(), Stop> {
        let mut reader = BufReader::new(stream.try_clone()?);
        while let Some(request) = Message::read(&mut reader)? {
            if let Some(name) = credential(&request.head) {
                return Err(Stop::Credential(name));
            }
            let start = request.start();
            self.paced(&start, &request.body);
            let renamed = self.renamed(&request.body);
            let mut upstream = TcpStream::connect(self.to)?;
            // A call that waits on what never comes fails in a minute, and says which it was.
            upstream.set_read_timeout(Some(CALL))?;
            upstream.write_all(&request.forwarded(
                &self.token,
                self.extensions.as_deref(),
                renamed.as_deref(),
            ))?;
            let mut answered = BufReader::new(upstream);
            let Some(head) = read_head(&mut answered).inspect_err(|error| cut(&start, error))?
            else {
                return Ok(());
            };
            // An error here may be the kit's side, which hung up: the time alone is munus's.
            let open = answer(&head, &mut answered, &mut stream).inspect_err(|error| {
                if late(error) {
                    cut(&start, error);
                }
            })?;
            if !open || request.closes() {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Holds a message, until [`PACE`] has passed, whose parts the kit sent to the same agent, the
    /// path of the request's line `start`, within it.
    #[expect(
        clippy::disallowed_methods,
        reason = "the shim's third change is a pause, measured from when it last sent the same text"
    )]
    fn paced(&self, start: &str, body: &[u8]) {
        let Some(parts) = parts(body) else {
            return;
        };
        let path = start.split(' ').nth(1).unwrap_or_default();
        let agent = path
            .split("/message:")
            .next()
            .unwrap_or(path)
            .trim_end_matches('/');
        let key = (agent.to_owned(), parts);
        let last = self
            .sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .copied();
        if let Some(wait) = last.and_then(|last| PACE.checked_sub(last.elapsed())) {
            std::thread::sleep(wait);
        }
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Instant::now());
    }

    /// Returns `body` with its message's id made the shim's own, where it is JSON that holds one.
    fn renamed(&self, body: &[u8]) -> Option<Vec<u8>> {
        renamed(body, || self.count.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

/// Returns `body` with its message's id made the shim's own, the kit's with `~shim` and the
/// number `next` gives after it, where it is JSON that holds one: the id's text alone changes,
/// in place, and every other byte is the kit's. None where nothing changes.
fn renamed(body: &[u8], next: impl FnOnce() -> u64) -> Option<Vec<u8>> {
    let value = serde_json::from_slice::<Value>(body).ok()?;
    let message = if value.get("jsonrpc").is_some() {
        value.pointer("/params/message")
    } else {
        value.get("message")
    };
    let given = message?.get("messageId")?.as_str()?;
    let end = id_end(body, given)?;
    let mut out = Vec::with_capacity(body.len() + 16);
    out.extend_from_slice(body.get(..end)?);
    out.extend_from_slice(format!("{SUFFIX}{}", next()).as_bytes());
    out.extend_from_slice(body.get(end..)?);
    Some(out)
}

/// Returns where, in `body`, the text of the one key `"messageId"` whose value is `given` ends:
/// the offset of its closing quote.
fn id_end(body: &[u8], given: &str) -> Option<usize> {
    const KEY: &[u8] = b"\"messageId\"";
    let mut found = None;
    let mut from = 0;
    while let Some(at) = body
        .get(from..)?
        .windows(KEY.len())
        .position(|window| window == KEY)
    {
        let mut cursor = from + at + KEY.len();
        let skip = |cursor: &mut usize| {
            while body.get(*cursor).is_some_and(u8::is_ascii_whitespace) {
                *cursor += 1;
            }
        };
        from = cursor;
        skip(&mut cursor);
        if body.get(cursor) != Some(&b':') {
            continue;
        }
        cursor += 1;
        skip(&mut cursor);
        if body.get(cursor) != Some(&b'"') {
            continue;
        }
        let open = cursor;
        cursor += 1;
        while let Some(byte) = body.get(cursor) {
            match byte {
                b'\\' => cursor += 2,
                b'"' => break,
                _ => cursor += 1,
            }
        }
        let text: Option<String> = serde_json::from_slice(body.get(open..=cursor)?).ok();
        if text.as_deref() == Some(given) {
            if found.is_some() {
                return None;
            }
            found = Some(cursor);
        }
    }
    found
}

/// Writes an answer of `head` back from `answered`, as it comes, its ids restored; returns whether
/// the kit's connection stays open after it.
fn answer(head: &[u8], answered: &mut impl BufRead, back: &mut TcpStream) -> std::io::Result<bool> {
    let text = String::from_utf8_lossy(head).into_owned();
    if let Some(length) =
        header(&text, "content-length").and_then(|length| length.parse::<usize>().ok())
    {
        let mut body = vec![0; length];
        answered.read_exact(&mut body)?;
        let restored = restored(&body);
        if restored == body {
            back.write_all(head)?;
        } else {
            back.write_all(&with_length(head, restored.len()))?;
        }
        back.write_all(b"\r\n")?;
        back.write_all(&restored)?;
        back.flush()?;
        return Ok(!closes(&text));
    }
    back.write_all(head)?;
    back.write_all(b"\r\n")?;
    back.flush()?;
    let chunks = chunked(&text);
    let mut pending: Vec<u8> = Vec::new();
    let send = |bytes: &[u8], back: &mut TcpStream| -> std::io::Result<()> {
        if bytes.is_empty() {
            return Ok(());
        }
        if chunks {
            back.write_all(format!("{:x}\r\n", bytes.len()).as_bytes())?;
            back.write_all(bytes)?;
            back.write_all(b"\r\n")?;
        } else {
            back.write_all(bytes)?;
        }
        back.flush()
    };
    loop {
        let came = if chunks {
            chunk(answered)?
        } else {
            let mut line = Vec::new();
            (answered.read_until(b'\n', &mut line)? > 0).then_some(line)
        };
        let Some(came) = came else {
            break;
        };
        pending.extend_from_slice(&came);
        // An event is read when it is sent; a line is held only until its end, where a suffix ends.
        if let Some(end) = pending.iter().rposition(|byte| *byte == b'\n') {
            let lines: Vec<u8> = pending.drain(..=end).collect();
            send(&restored(&lines), back)?;
        }
    }
    send(&restored(&pending), back)?;
    if chunks {
        back.write_all(b"0\r\n\r\n")?;
        back.flush()?;
        return Ok(!closes(&text));
    }
    Ok(false)
}

/// The names of the headers that carry a credential.
const CREDENTIALS: [&str; 4] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "x-api-key",
];

/// Returns the header of a credential that the request's `head` carries, where it carries one.
fn credential(head: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(head);
    CREDENTIALS
        .iter()
        .find(|name| header(&text, name).is_some())
        .map(|name| (*name).to_owned())
}

/// Returns whether `error` is that a call passed its deadline, [`CALL`].
fn late(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
    )
}

/// Says that a call, of the request line `start`, had no whole answer, for `error`.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the word of a call the shim cuts, which the run's log keeps"
)]
fn cut(start: &str, error: &std::io::Error) {
    let _ = writeln!(std::io::stderr(), "{OPENS}{}", unanswered(start, error));
}

/// Returns the words of a call, of the request line `start`, whose answer ended in `error`: the
/// time, where that ran out, and else what the error was.
fn unanswered(start: &str, error: &std::io::Error) -> String {
    if late(error) {
        format!("`{start}`{CUT} {} s, and was cut", CALL.as_secs())
    } else {
        format!("`{start}` lost munus's answer: {error}")
    }
}

/// Returns the line of each call in `log` that the shim cut because its time ran out.
pub fn cuts(log: &str) -> Vec<&str> {
    (log.lines().filter_map(|line| line.strip_prefix(OPENS)))
        .filter(|line| line.contains(CUT))
        .collect()
}

/// Says the run stops, as the kit sent a credential of its own, and ends the process.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the one word of a run the shim stops, which the run shows from the container's log"
)]
fn stopped(name: &str) {
    let ending = Ending::Credential(name.to_owned());
    let _ = writeln!(std::io::stderr(), "{ending}");
    std::process::exit(i32::from(ending.exit()));
}

/// Why the shim stops serving a connection.
enum Stop {
    /// The kit sent a credential of its own, in the header named.
    Credential(String),
    /// The connection failed.
    Io,
}

impl From<std::io::Error> for Stop {
    fn from(_: std::io::Error) -> Self {
        Self::Io
    }
}

/// Returns the JSON of the parts of the message `body` sends, where it sends one.
fn parts(body: &[u8]) -> Option<String> {
    let value: Value = serde_json::from_slice(body).ok()?;
    let message = if value.get("jsonrpc").is_some() {
        value.pointer("/params/message")?
    } else {
        value.get("message")?
    };
    Some(message.get("parts")?.to_string())
}

/// Returns `body` with each `~shim<n>` the shim added taken out, every other byte kept.
#[must_use]
pub fn restored(body: &[u8]) -> Vec<u8> {
    let suffix = SUFFIX.as_bytes();
    let mut out = Vec::with_capacity(body.len());
    let mut at = 0;
    while at < body.len() {
        let rest = body.get(at..).unwrap_or_default();
        if rest.starts_with(suffix) {
            let digits = rest
                .get(suffix.len()..)
                .unwrap_or_default()
                .iter()
                .take_while(|byte| byte.is_ascii_digit())
                .count();
            if digits > 0 {
                at += suffix.len() + digits;
                continue;
            }
        }
        out.push(body.get(at).copied().unwrap_or_default());
        at += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use std::io::{Error, ErrorKind};

    use super::{OPENS, credential, cuts, renamed, restored, unanswered, with_length};

    /// The kit's id, sent twice with two texts, becomes two ids that keep its prefix, over both
    /// bindings, every other byte of each body the kit's; and each answer gives the kit's own id
    /// back, every other byte munus's.
    ///
    /// Scenario: a JSON-RPC send and an HTTP+JSON send of the message `tck-complete-task-1`, in
    /// the kit's own spacing and key order, each renamed; a body with no message; then an answer
    /// that holds both renamed ids and a byte that is no UTF-8.
    ///
    /// Expected behavior:
    /// - each renamed body is the kit's with `~shim<n>` after the id, and nothing else changed;
    /// - the body with no message is not renamed;
    /// - the answer holds the kit's id twice, its other bytes as they were.
    #[test]
    fn the_kit_s_ids_are_made_the_shim_s_and_given_back_byte_for_byte() {
        let rpc = br#"{"jsonrpc": "2.0", "id": 7, "params": {"message": {"role": "ROLE_USER", "messageId" : "tck-complete-task-1", "parts": [{"text": "a \"messageId\" b"}]}}}"#;
        let rest = br#"{ "message":{"messageId":"tck-complete-task-1","parts":[]} }"#;

        let one = renamed(rpc, || 1).unwrap();
        let two = renamed(rest, || 2).unwrap();

        assert_eq!(
            one,
            br#"{"jsonrpc": "2.0", "id": 7, "params": {"message": {"role": "ROLE_USER", "messageId" : "tck-complete-task-1~shim1", "parts": [{"text": "a \"messageId\" b"}]}}}"#
        );
        assert_eq!(
            two,
            br#"{ "message":{"messageId":"tck-complete-task-1~shim2","parts":[]} }"#
        );
        assert_eq!(
            renamed(br#"{"jsonrpc":"2.0","params":{"id":"t"}}"#, || 3),
            None
        );
        let mut answer =
            br#"{"a":"tck-complete-task-1~shim1", "b":"tck-complete-task-1~shim2", "c":"~shimx"}"#
                .to_vec();
        answer.push(0xff);
        let mut back =
            br#"{"a":"tck-complete-task-1", "b":"tck-complete-task-1", "c":"~shimx"}"#.to_vec();
        back.push(0xff);
        assert_eq!(restored(&answer), back);
    }

    /// A call that had no whole answer is said to have run out of time only where it did.
    ///
    /// Scenario: a call whose deadline passed, by each error a system gives for that, and one whose
    /// connection munus's end reset; then the log that holds a line of each.
    ///
    /// Expected behavior:
    /// - the first says the 60 seconds, for either error;
    /// - the second says what the error was, and no time;
    /// - the log's calls that were cut are the first alone.
    #[test]
    fn a_call_is_said_to_be_cut_only_where_its_time_ran_out() {
        let said = |kind: ErrorKind| unanswered("POST /", &Error::new(kind, "reset by peer"));
        let cut = "`POST /` had no answer from munus for 60 s, and was cut";

        assert_eq!(said(ErrorKind::WouldBlock), cut);
        assert_eq!(said(ErrorKind::TimedOut), cut);
        let reset = said(ErrorKind::ConnectionReset);
        assert_eq!(reset, "`POST /` lost munus's answer: reset by peer");
        assert_eq!(
            cuts(&format!("munus: up\n{OPENS}{reset}\n{OPENS}{cut}\n")),
            [cut]
        );
    }

    /// A head's length is changed in place, and a credential of the kit's own is found.
    ///
    /// Scenario: a head with a `Content-Length` among other headers; heads with and with no
    /// credential.
    ///
    /// Expected behavior:
    /// - the length alone changes, every other line kept;
    /// - `Authorization` and `Cookie` are found, by name in any case, and a head with neither is not.
    #[test]
    fn a_length_changes_alone_and_a_credential_is_found() {
        let head = b"POST / HTTP/1.1\r\nHost: munus:8080\r\nContent-Length: 10\r\nX-Kit: 1\r\n";

        assert_eq!(
            with_length(head, 12),
            b"POST / HTTP/1.1\r\nHost: munus:8080\r\nContent-Length: 12\r\nX-Kit: 1\r\n"
        );
        assert_eq!(
            credential(b"GET / HTTP/1.1\r\nAuthorization: Bearer x\r\n").as_deref(),
            Some("authorization")
        );
        assert_eq!(
            credential(b"GET / HTTP/1.1\r\ncookie: a=b\r\n").as_deref(),
            Some("cookie")
        );
        assert_eq!(credential(b"GET / HTTP/1.1\r\nhost: munus\r\n"), None);
    }
}
