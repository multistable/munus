// SPDX-License-Identifier: Apache-2.0
//! The loopback shim of the design's §3.9: it stands between the kit and munus on 127.0.0.1, one
//! request to a connection, and changes two things, each written in the result's file:
//!
//! - it adds the development token, as `authorization: Bearer`, which the kit never sends;
//! - it gives each message the kit sends a `messageId` of its own, the kit's with `~shim<n>` after
//!   it, so the prefix the agent acts on is kept, since the kit sends one id with many texts; and
//!   it takes that suffix out of every answer, so that the kit reads its own ids back.
//!
//! Every other byte passes as it came. It answers only callers on 127.0.0.1.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

/// What the shim adds to each message's id, before its number.
pub const SUFFIX: &str = "~shim";

/// The most bytes of a request's or an answer's head the shim reads.
const HEAD: usize = 64 * 1024;

/// The shim: where it forwards, the token it adds, and its count of messages.
pub struct Shim {
    to: SocketAddr,
    token: String,
    count: AtomicU64,
}

impl Shim {
    /// Returns the shim to `to`, munus's A2A address, adding `token`.
    #[must_use]
    pub fn new(to: SocketAddr, token: &str) -> Arc<Self> {
        Arc::new(Self {
            to,
            token: token.to_owned(),
            count: AtomicU64::new(0),
        })
    }

    /// Serves `listener` until the process ends, a thread for each connection.
    pub fn serve(self: Arc<Self>, listener: TcpListener) {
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
        let body = self.renamed(&body);
        let mut lines = head.lines();
        let start = lines.next().unwrap_or_default().to_owned();
        let mut out = format!("{start}\r\n");
        for line in lines {
            let name = line.split(':').next().unwrap_or_default().to_ascii_lowercase();
            if ["content-length", "connection", "authorization", "host", "transfer-encoding"]
                .contains(&name.as_str())
            {
                continue;
            }
            out.push_str(line);
            out.push_str("\r\n");
        }
        out.push_str(&format!(
            "host: {}\r\nauthorization: Bearer {}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
            self.to,
            self.token,
            body.len()
        ));
        let mut upstream = TcpStream::connect(self.to)?;
        upstream.write_all(out.as_bytes())?;
        upstream.write_all(&body)?;
        let mut answered = BufReader::new(upstream);
        let Some((head, body)) = message(&mut answered)? else {
            return Ok(());
        };
        let body = restored(&body);
        let mut lines = head.lines();
        let status = lines.next().unwrap_or_default().to_owned();
        let mut back = format!("{status}\r\n");
        for line in lines {
            let name = line.split(':').next().unwrap_or_default().to_ascii_lowercase();
            if ["content-length", "connection", "transfer-encoding"].contains(&name.as_str()) {
                continue;
            }
            back.push_str(line);
            back.push_str("\r\n");
        }
        back.push_str(&format!("connection: close\r\ncontent-length: {}\r\n\r\n", body.len()));
        stream.write_all(back.as_bytes())?;
        stream.write_all(&body)?;
        stream.flush()
    }

    /// Returns `body` with each message's id made the shim's own, where it is JSON that holds one.
    fn renamed(&self, body: &[u8]) -> Vec<u8> {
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
        let n = self.count.fetch_add(1, Ordering::SeqCst) + 1;
        *id = Value::from(format!("{given}{SUFFIX}{n}"));
        serde_json::to_vec(&value).unwrap_or_else(|_| body.to_vec())
    }
}

/// Returns `body` with each `~shim<n>` the shim added taken out.
#[must_use]
pub fn restored(body: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(body);
    let mut out = String::with_capacity(text.len());
    let mut rest: &str = &text;
    while let Some(at) = rest.find(SUFFIX) {
        out.push_str(&rest[..at]);
        let after = &rest[at + SUFFIX.len()..];
        let digits = after.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            out.push_str(SUFFIX);
        }
        rest = &after[digits..];
    }
    out.push_str(rest);
    out.into_bytes()
}

/// Reads one HTTP/1.1 message from `reader`: its head, and its body by its length, or its chunks,
/// or to the end; none where the connection closed first.
fn message(reader: &mut impl BufRead) -> std::io::Result<Option<(String, Vec<u8>)>> {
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
    let header = |name: &str| {
        head.lines().skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_owned())
        })
    };
    let mut body = Vec::new();
    if let Some(length) = header("content-length").and_then(|length| length.parse::<usize>().ok()) {
        body.resize(length, 0);
        reader.read_exact(&mut body)?;
    } else if header("transfer-encoding").is_some_and(|coding| coding.eq_ignore_ascii_case("chunked")) {
        loop {
            let mut size = String::new();
            reader.read_line(&mut size)?;
            let size = usize::from_str_radix(size.trim().split(';').next().unwrap_or("0"), 16)
                .unwrap_or(0);
            if size == 0 {
                let mut end = String::new();
                reader.read_line(&mut end)?;
                break;
            }
            let mut chunk = vec![0; size];
            reader.read_exact(&mut chunk)?;
            body.extend_from_slice(&chunk);
            let mut end = String::new();
            reader.read_line(&mut end)?;
        }
    } else if !head.starts_with("GET") && !head.starts_with("POST") && !head.starts_with("DELETE") {
        reader.read_to_end(&mut body)?;
    }
    Ok(Some((head.trim_end().to_owned(), body)))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use serde_json::{Value, json};

    use super::{Shim, restored};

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
        let shim = Shim::new(SocketAddr::from(([127, 0, 0, 1], 1)), "dev_0");
        let rpc = json!({ "jsonrpc": "2.0", "params": { "message": { "messageId": "tck-complete-task-1" } } });
        let rest = json!({ "message": { "messageId": "tck-complete-task-1" } });
        let one: Value = serde_json::from_slice(&shim.renamed(rpc.to_string().as_bytes())).unwrap();
        let two: Value = serde_json::from_slice(&shim.renamed(rest.to_string().as_bytes())).unwrap();
        let first = one["params"]["message"]["messageId"].as_str().unwrap().to_owned();
        let second = two["message"]["messageId"].as_str().unwrap().to_owned();

        assert_ne!(first, second);
        assert!(first.starts_with("tck-complete-task-1") && second.starts_with("tck-complete-task-1"));
        let answer = format!(r#"{{"a":"{first}","b":"{second}"}}"#);
        assert_eq!(
            String::from_utf8(restored(answer.as_bytes())).unwrap(),
            r#"{"a":"tck-complete-task-1","b":"tck-complete-task-1"}"#
        );
    }
}
