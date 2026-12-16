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

/// What the shim adds to each message's id, before its number.
pub const SUFFIX: &str = "~shim";

/// How long the shim holds a message whose text the kit sent to the same agent just before: past
/// the run's repeats window, `1s`, the least an owner's line takes.
pub const PACE: Duration = Duration::from_millis(1_100);

/// The longest munus may be silent within one call's answer: past it the call is cut, and the
/// kit's case fails, where it would wait for ever.
pub const CALL: Duration = Duration::from_mins(1);

/// The most bytes of a request's or an answer's head the shim reads.
const HEAD: usize = 64 * 1024;

/// The shim: where it forwards, the token it adds, and its count of messages.
pub struct Shim {
    to: SocketAddr,
    token: String,
    count: AtomicU64,
    /// When each text was last sent to each agent: by the agent's path and the parts' JSON.
    sent: Mutex<HashMap<(String, String), Instant>>,
}

impl Shim {
    /// Returns the shim to `to`, munus's A2A address, adding `token`.
    #[must_use]
    pub fn new(to: SocketAddr, token: &str) -> Arc<Self> {
        Arc::new(Self {
            to,
            token: token.to_owned(),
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
            upstream.write_all(&request.forwarded(&self.token, renamed.as_deref()))?;
            let mut answered = BufReader::new(upstream);
            let Some(head) = read_head(&mut answered).inspect_err(|_| late(&start))? else {
                return Ok(());
            };
            let open = answer(&head, &mut answered, &mut stream).inspect_err(|error| {
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) {
                    late(&start);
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

/// Returns the head `head` with its `content-length` made `length`, every other byte kept.
fn with_length(head: &[u8], length: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(head.len());
    for line in head.split_inclusive(|byte| *byte == b'\n') {
        let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
        if name.eq_ignore_ascii_case(b"content-length") {
            let ending: &[u8] = if line.ends_with(b"\r\n") {
                b"\r\n"
            } else {
                b"\n"
            };
            out.extend_from_slice(name);
            out.extend_from_slice(format!(": {length}").as_bytes());
            out.extend_from_slice(ending);
        } else {
            out.extend_from_slice(line);
        }
    }
    out
}

/// Whether the message of `head` ends its connection.
fn closes(head: &str) -> bool {
    head.starts_with("HTTP/1.0")
        || head
            .lines()
            .next()
            .is_some_and(|line| line.ends_with("HTTP/1.0"))
        || header(head, "connection").is_some_and(|value| value.eq_ignore_ascii_case("close"))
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

/// Says a call, of the request line `start`, passed its deadline, [`CALL`], and was cut.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the word of a call the shim cuts, which the run's log keeps"
)]
fn late(start: &str) {
    let _ = writeln!(
        std::io::stderr(),
        "a2a-kit: `{start}` had no answer from munus for {} s, and was cut",
        CALL.as_secs()
    );
}

/// Says the run stops, as the kit sent a credential of its own, and ends the process.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the one word of a run the shim stops, which the run shows from the container's log"
)]
fn stopped(name: &str) {
    let _ = writeln!(
        std::io::stderr(),
        "a2a-kit: the kit sent a credential of its own, `{name}`, which the shim never forwards: the run stops"
    );
    std::process::exit(3);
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

/// A request as the kit sent it: its head's bytes, to the blank line, and its body's.
struct Message {
    /// The head's bytes, each line with its ending, the blank line left out.
    head: Vec<u8>,
    /// The body, its chunks joined where it came in chunks.
    body: Vec<u8>,
    /// The body's bytes as they came, framing and all.
    sent: Vec<u8>,
}

impl Message {
    /// Reads one request from `reader`; none where the connection closed first.
    fn read(reader: &mut impl BufRead) -> std::io::Result<Option<Self>> {
        let Some(head) = read_head(reader)? else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(&head).into_owned();
        let (mut body, mut sent) = (Vec::new(), Vec::new());
        if let Some(length) =
            header(&text, "content-length").and_then(|length| length.parse::<usize>().ok())
        {
            body.resize(length, 0);
            reader.read_exact(&mut body)?;
            sent.clone_from(&body);
        } else if chunked(&text) {
            while let Some(chunk) = chunk(reader)? {
                sent.extend_from_slice(format!("{:x}\r\n", chunk.len()).as_bytes());
                sent.extend_from_slice(&chunk);
                sent.extend_from_slice(b"\r\n");
                body.extend_from_slice(&chunk);
            }
            sent.extend_from_slice(b"0\r\n\r\n");
        }
        Ok(Some(Self { head, body, sent }))
    }

    /// The request's first line.
    fn start(&self) -> String {
        String::from_utf8_lossy(&self.head)
            .lines()
            .next()
            .unwrap_or_default()
            .to_owned()
    }

    /// Whether the request ends its connection.
    fn closes(&self) -> bool {
        closes(&String::from_utf8_lossy(&self.head))
    }

    /// Returns the request as munus is sent it: the kit's head with the token's line after it, and
    /// the kit's body, or `renamed` in its place, its length or chunks with it.
    fn forwarded(&self, token: &str, renamed: Option<&[u8]>) -> Vec<u8> {
        let text = String::from_utf8_lossy(&self.head).into_owned();
        let mut out = match renamed {
            Some(body) if header(&text, "content-length").is_some() => {
                with_length(&self.head, body.len())
            }
            _ => self.head.clone(),
        };
        out.extend_from_slice(format!("authorization: Bearer {token}\r\n\r\n").as_bytes());
        match renamed {
            None => out.extend_from_slice(&self.sent),
            Some(body) if chunked(&text) => {
                out.extend_from_slice(format!("{:x}\r\n", body.len()).as_bytes());
                out.extend_from_slice(body);
                out.extend_from_slice(b"\r\n0\r\n\r\n");
            }
            Some(body) => out.extend_from_slice(body),
        }
        out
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

/// Reads the head of an HTTP/1.1 message from `reader`: its bytes, each line with its ending, the
/// blank line that ends it left out; none where the connection closed first, or the head is past
/// [`HEAD`].
fn read_head(reader: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut head = Vec::new();
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        if line == b"\r\n" || line == b"\n" {
            break;
        }
        head.extend_from_slice(&line);
        if head.len() > HEAD {
            return Ok(None);
        }
    }
    Ok(Some(head))
}

/// Returns the value of the header `name` that `head` holds, where it holds one.
fn header(head: &str, name: &str) -> Option<String> {
    head.lines().skip(1).find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.trim()
            .eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

/// Whether the message of `head` comes in chunks.
fn chunked(head: &str) -> bool {
    header(head, "transfer-encoding").is_some_and(|coding| coding.eq_ignore_ascii_case("chunked"))
}

/// Reads the next chunk of a body that comes in chunks; none at its last.
fn chunk(reader: &mut impl BufRead) -> std::io::Result<Option<Vec<u8>>> {
    let mut size = String::new();
    reader.read_line(&mut size)?;
    let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16).unwrap_or(0);
    let mut end = String::new();
    if size == 0 {
        reader.read_line(&mut end)?;
        return Ok(None);
    }
    let mut chunk = vec![0; size];
    reader.read_exact(&mut chunk)?;
    reader.read_line(&mut end)?;
    Ok(Some(chunk))
}

#[cfg(test)]
mod tests {
    use super::{credential, renamed, restored, with_length};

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
