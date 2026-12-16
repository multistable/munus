// SPDX-License-Identifier: Apache-2.0
//! The loopback shim of the design's §3.9: it stands between the kit and munus on 127.0.0.1, one
//! request to a connection, and changes two things, each written in the result's file:
//!
//! - it adds the development token, as `authorization: Bearer`, which the kit never sends;
//! - it gives each message the kit sends a `messageId` of its own, the kit's with `~shim<n>` after
//!   it, so the prefix the agent acts on is kept, since the kit sends one id with many texts; and
//!   it takes that suffix out of every answer, so that the kit reads its own ids back;
//! - it holds a message whose text the kit sent to the same agent within munus's repeats guard's
//!   window, the run's least, [`PACE`], until that window has passed, and changes no byte of it.
//!
//! Every other byte passes as it came. It answers only callers on 127.0.0.1.

use std::collections::HashMap;
use std::fmt::Write as _;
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

    /// Serves `listener` until the process ends, a thread for each connection.
    pub fn serve(self: Arc<Self>, listener: &TcpListener) {
        for stream in listener.incoming().flatten() {
            let shim = Arc::clone(&self);
            std::thread::spawn(move || {
                let _ = shim.one(stream);
            });
        }
    }

    /// Forwards one request on `stream` and writes its answer back.
    fn one(&self, mut stream: TcpStream) -> std::io::Result<()> {
        if !stream.peer_addr()?.ip().is_loopback() {
            return Ok(());
        }
        let mut reader = BufReader::new(stream.try_clone()?);
        let Some((head, body)) = message(&mut reader)? else {
            return Ok(());
        };
        let mut lines = head.lines();
        let start = lines.next().unwrap_or_default().to_owned();
        self.paced(&start, &body);
        let body = self.renamed(&body);
        let mut out = format!("{start}\r\n");
        for line in lines {
            let name = line
                .split(':')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if [
                "content-length",
                "connection",
                "authorization",
                "host",
                "transfer-encoding",
            ]
            .contains(&name.as_str())
            {
                continue;
            }
            out.push_str(line);
            out.push_str("\r\n");
        }
        let _ = write!(
            out,
            "host: {}\r\nauthorization: Bearer {}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
            self.to,
            self.token,
            body.len()
        );
        let mut upstream = TcpStream::connect(self.to)?;
        upstream.write_all(out.as_bytes())?;
        upstream.write_all(&body)?;
        let mut answered = BufReader::new(upstream);
        let Some(answer_head) = read_head(&mut answered)? else {
            return Ok(());
        };
        if header(&answer_head, "content-type")
            .is_some_and(|kind| kind.starts_with("text/event-stream"))
        {
            return streamed(&answer_head, &mut answered, &mut stream);
        }
        let body = whole(&answer_head, &mut answered)?;
        let body = restored(&body);
        let mut lines = answer_head.lines();
        let status = lines.next().unwrap_or_default().to_owned();
        let mut back = format!("{status}\r\n");
        for line in lines {
            let name = line
                .split(':')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if ["content-length", "connection", "transfer-encoding"].contains(&name.as_str()) {
                continue;
            }
            back.push_str(line);
            back.push_str("\r\n");
        }
        let _ = write!(
            back,
            "connection: close\r\ncontent-length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(back.as_bytes())?;
        stream.write_all(&body)?;
        stream.flush()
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

    /// Returns `body` with each message's id made the shim's own, where it is JSON that holds one.
    fn renamed(&self, body: &[u8]) -> Vec<u8> {
        renamed(body, || self.count.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

/// Returns `body` with its message's id made the shim's own, the kit's with `~shim` and the
/// number `next` gives after it, where it is JSON that holds one.
fn renamed(body: &[u8], next: impl FnOnce() -> u64) -> Vec<u8> {
    let Ok(mut value) = serde_json::from_slice::<Value>(body) else {
        return body.to_vec();
    };
    let message = if value.get("jsonrpc").is_some() {
        value.pointer_mut("/params/message")
    } else {
        value.get_mut("message")
    };
    let Some(id) = message.and_then(|message| message.get_mut("messageId")) else {
        return body.to_vec();
    };
    let Some(given) = id.as_str() else {
        return body.to_vec();
    };
    let n = next();
    *id = Value::from(format!("{given}{SUFFIX}{n}"));
    serde_json::to_vec(&value).unwrap_or_else(|_| body.to_vec())
}

/// Writes a stream's answer back as it comes, its head then each line of its events once it ends,
/// each with the shim's suffixes taken out, until munus ends it; the kit reads each event when it
/// is sent, never at the stream's end.
fn streamed(head: &str, answered: &mut impl BufRead, back: &mut TcpStream) -> std::io::Result<()> {
    let mut lines = head.lines();
    let mut written = format!("{}\r\n", lines.next().unwrap_or_default());
    for line in lines {
        let name = line
            .split(':')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        if !["content-length", "connection", "transfer-encoding"].contains(&name.as_str()) {
            written.push_str(line);
            written.push_str("\r\n");
        }
    }
    written.push_str("connection: close\r\n\r\n");
    back.write_all(written.as_bytes())?;
    back.flush()?;
    let mut pending: Vec<u8> = Vec::new();
    let chunks = chunked(head);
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
        while let Some(end) = pending.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = pending.drain(..=end).collect();
            back.write_all(&restored(&line))?;
            back.flush()?;
        }
    }
    back.write_all(&restored(&pending))?;
    back.flush()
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

/// Returns `body` with each `~shim<n>` the shim added taken out.
#[must_use]
pub fn restored(body: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(body);
    let mut out = String::with_capacity(text.len());
    let mut rest: &str = &text;
    while let Some((before, after)) = rest.split_once(SUFFIX) {
        out.push_str(before);
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            out.push_str(SUFFIX);
        }
        rest = after.get(digits..).unwrap_or_default();
    }
    out.push_str(rest);
    out.into_bytes()
}

/// Reads one HTTP/1.1 message from `reader`: its head, and its body by its length, or its chunks,
/// or to the end; none where the connection closed first.
fn message(reader: &mut impl BufRead) -> std::io::Result<Option<(String, Vec<u8>)>> {
    let Some(head) = read_head(reader)? else {
        return Ok(None);
    };
    let mut body = Vec::new();
    if let Some(length) =
        header(&head, "content-length").and_then(|length| length.parse::<usize>().ok())
    {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
    } else if chunked(&head) {
        while let Some(chunk) = chunk(reader)? {
            body.extend_from_slice(&chunk);
        }
    } else if !head.starts_with("GET") && !head.starts_with("POST") && !head.starts_with("DELETE") {
        reader.read_to_end(&mut body)?;
    }
    Ok(Some((head, body)))
}

/// Reads the body of the message of `head` from `reader`: by its length, or its chunks, or to the
/// end.
fn whole(head: &str, reader: &mut impl BufRead) -> std::io::Result<Vec<u8>> {
    let mut body = Vec::new();
    if let Some(length) =
        header(head, "content-length").and_then(|length| length.parse::<usize>().ok())
    {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
    } else if chunked(head) {
        while let Some(chunk) = chunk(reader)? {
            body.extend_from_slice(&chunk);
        }
    } else {
        reader.read_to_end(&mut body)?;
    }
    Ok(body)
}

/// Reads the head of an HTTP/1.1 message from `reader`, its lines apart by `\n`; none where the
/// connection closed first, or the head is past [`HEAD`].
fn read_head(reader: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut head = String::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        head.push_str(line.trim_end_matches(['\r', '\n']));
        head.push('\n');
        if head.len() > HEAD {
            return Ok(None);
        }
    }
    Ok(Some(head.trim_end().to_owned()))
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
    use serde_json::{Value, json};

    use super::{renamed, restored};

    /// The kit's id, sent twice with two texts, becomes two ids that keep its prefix, over both
    /// bindings, and each answer gives the kit's own id back.
    ///
    /// Scenario: a JSON-RPC send and an HTTP+JSON send of the message `tck-complete-task-1`, each
    /// renamed; then an answer that holds both renamed ids.
    ///
    /// Expected behavior:
    /// - the two ids differ and each begins with the kit's;
    /// - the answer holds the kit's id twice, and no `~shim`.
    #[test]
    fn the_kit_s_ids_are_made_the_shim_s_and_given_back() {
        let rpc = json!({ "jsonrpc": "2.0", "params": { "message": { "messageId": "tck-complete-task-1" } } });
        let rest = json!({ "message": { "messageId": "tck-complete-task-1" } });
        let one: Value =
            serde_json::from_slice(&renamed(rpc.to_string().as_bytes(), || 1)).unwrap();
        let two: Value =
            serde_json::from_slice(&renamed(rest.to_string().as_bytes(), || 2)).unwrap();
        let first = one["params"]["message"]["messageId"]
            .as_str()
            .unwrap()
            .to_owned();
        let second = two["message"]["messageId"].as_str().unwrap().to_owned();

        assert_ne!(first, second);
        assert!(
            first.starts_with("tck-complete-task-1") && second.starts_with("tck-complete-task-1")
        );
        let answer = format!(r#"{{"a":"{first}","b":"{second}"}}"#);
        assert_eq!(
            String::from_utf8(restored(answer.as_bytes())).unwrap(),
            r#"{"a":"tck-complete-task-1","b":"tck-complete-task-1"}"#
        );
    }
}
