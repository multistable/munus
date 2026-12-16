// SPDX-License-Identifier: Apache-2.0
//! A stream read as its client reads it: the bytes of its connection, its chunks taken apart, and
//! each frame of server-sent events in them.

use std::io::Read as _;
use std::net::TcpStream;
use std::time::Duration;

use serde_json::Value;

/// The longest a test waits for a frame.
const WITHIN: Duration = Duration::from_secs(3);

/// How long one read of a stream waits.
const TRY: Duration = Duration::from_millis(50);

/// A stream's connection, and every byte read from it so far.
pub struct Streamed {
    /// The connection.
    connection: TcpStream,
    /// What was read.
    raw: Vec<u8>,
    /// Whether the edge closed it.
    pub closed: bool,
}

impl Streamed {
    /// The stream that `connection`, a call just sent, carries.
    pub fn of(connection: TcpStream) -> Self {
        connection.set_read_timeout(Some(TRY)).unwrap();
        Self {
            connection,
            raw: Vec::new(),
            closed: false,
        }
    }

    /// Reads until `enough` says it has what it waits for, the edge closes it, or [`WITHIN`] passes,
    /// in reads of [`TRY`] each.
    pub fn until(&mut self, enough: impl Fn(&Self) -> bool) {
        let tries = WITHIN.as_millis() / TRY.as_millis();
        for _ in 0..tries {
            if enough(self) || self.closed {
                return;
            }
            let mut buffer = [0; 4096];
            match self.connection.read(&mut buffer) {
                Ok(0) => self.closed = true,
                Ok(read) => self.raw.extend_from_slice(&buffer[..read]),
                Err(_) => {}
            }
        }
    }

    /// Reads until it holds `count` events, and returns them.
    pub fn events(&mut self, count: usize) -> Vec<Value> {
        self.until(|read| read.frames().iter().filter(|frame| is_event(frame)).count() >= count);
        self.data()
    }

    /// Reads until its body ends, or the edge closes it, and returns every event it held.
    pub fn ended(&mut self) -> Vec<Value> {
        self.until(Self::finished);
        self.data()
    }

    /// Whether its body has ended: its last chunk, of no bytes, was read.
    pub fn finished(&self) -> bool {
        String::from_utf8_lossy(&self.raw).ends_with("\r\n0\r\n\r\n")
    }

    /// The head of the answer.
    pub fn head(&self) -> String {
        let raw = String::from_utf8_lossy(&self.raw);
        raw.split_once("\r\n\r\n")
            .map_or_else(String::new, |(head, _)| head.to_owned())
    }

    /// Each frame of server-sent events read whole so far, out of the chunks of the body.
    pub fn frames(&self) -> Vec<String> {
        let Some(start) = (self.raw.windows(4)).position(|four| four == b"\r\n\r\n") else {
            return Vec::new();
        };
        let mut body = self.raw.get(start + 4..).unwrap_or_default();
        let mut joined = Vec::new();
        while let Some(end) = body.windows(2).position(|two| two == b"\r\n") {
            let size = String::from_utf8_lossy(body.get(..end).unwrap_or_default());
            let Ok(size) = usize::from_str_radix(size.trim(), 16) else {
                break;
            };
            let Some(chunk) = body.get(end + 2..end + 2 + size) else {
                break;
            };
            if size == 0 {
                break;
            }
            joined.extend_from_slice(chunk);
            body = body.get(end + 4 + size..).unwrap_or_default();
        }
        let joined = String::from_utf8_lossy(&joined).into_owned();
        let whole = joined.rsplit_once("\n\n").map_or("", |(whole, _)| whole);
        whole.split("\n\n").map(str::to_owned).collect()
    }

    /// The data of each event read whole so far, as JSON.
    pub fn data(&self) -> Vec<Value> {
        (self.frames().iter())
            .filter_map(|frame| frame.strip_prefix("data: "))
            .map(|data| serde_json::from_str(data).unwrap())
            .collect()
    }
}

/// Returns whether `frame` carries an event, not a comment.
pub fn is_event(frame: &str) -> bool {
    frame.starts_with("data: ")
}
