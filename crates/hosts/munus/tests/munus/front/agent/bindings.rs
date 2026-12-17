// SPDX-License-Identifier: Apache-2.0
//! The two bindings the tests' agent speaks, as the specification writes them: each request read
//! as the call it is, and each answer or error written as the binding writes it (A2A 1.0, §9, §11
//! and §5.4).

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpStream;

use serde_json::{Value, json};

use super::Heard;
use super::works::{Error, Said};

/// A binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    /// JSON-RPC 2.0.
    JsonRpc,
    /// HTTP+JSON.
    Rest,
}

impl Binding {
    /// Both.
    pub const BOTH: [Self; 2] = [Self::JsonRpc, Self::Rest];

    /// Its name on a card.
    pub const fn name(self) -> &'static str {
        match self {
            Self::JsonRpc => "JSONRPC",
            Self::Rest => "HTTP+JSON",
        }
    }

    /// The path of its interface, which names a folder too.
    pub const fn path(self) -> &'static str {
        match self {
            Self::JsonRpc => "/rpc",
            Self::Rest => "/rest",
        }
    }

    /// `said` as it writes it, to the call `id`: the status and the body.
    pub fn said(self, id: &Value, said: Said) -> (u16, Value) {
        match (self, said) {
            (Self::Rest, Ok(result)) => (200, result),
            (Self::JsonRpc, Ok(result)) => {
                (200, json!({ "jsonrpc": "2.0", "id": id, "result": result }))
            }
            (Self::Rest, Err(error)) => {
                let Error {
                    reason,
                    status,
                    says,
                    ..
                } = error;
                let info = json!({ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": reason, "domain": "a2a-protocol.org" });
                let error = json!({ "code": status, "message": says, "details": [info] });
                (status, json!({ "error": error }))
            }
            (Self::JsonRpc, Err(Error { code, says, .. })) => (
                200,
                json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": says } }),
            ),
        }
    }
}

/// The call `heard` is in `binding`: its method, as JSON-RPC names it, and its params; none for a
/// read of the card.
pub fn call(binding: Binding, heard: &Heard) -> Option<(String, Value)> {
    let path = heard.line.split(' ').nth(1).unwrap_or_default();
    let rest = path.strip_prefix(binding.path())?;
    if binding == Binding::JsonRpc {
        let method = heard.body["method"].as_str().unwrap_or_default();
        return Some((method.to_owned(), heard.body["params"].clone()));
    }
    if rest == "/message:send" {
        return Some(("SendMessage".to_owned(), heard.body.clone()));
    }
    let id = rest.strip_prefix("/tasks/")?;
    let id = id.split('?').next().unwrap_or_default();
    Some(id.strip_suffix(":cancel").map_or_else(
        || ("GetTask".to_owned(), json!({ "id": id })),
        |id| ("CancelTask".to_owned(), json!({ "id": id })),
    ))
}

/// Answers `stream` with `status` and `body`, none where it is `null`.
pub fn answered(mut stream: TcpStream, status: u16, body: &Value) {
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let answer = format!(
        "HTTP/1.1 {status} Said\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    drop(stream.write_all(answer.as_bytes()));
}

/// One request from `stream`.
pub fn read(stream: &TcpStream) -> Option<Heard> {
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
        body: serde_json::from_slice(&body).unwrap_or(Value::Null),
    })
}
