// SPDX-License-Identifier: Apache-2.0
//! A door on the loopback address that answers each bell as its test scripts, and keeps what each
//! bell carried.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::TcpListener;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

/// A bell as the door read it: its request line, its headers by their names in lower case, and
/// its body.
#[derive(Clone, Debug, Default)]
pub struct Bell {
    /// The request's line.
    pub line: String,
    /// The headers.
    pub headers: BTreeMap<String, String>,
    /// The body.
    pub body: String,
}

/// A scripted door, until it is dropped.
pub struct Scripted {
    /// Its URL.
    pub url: String,
    /// Each bell it read.
    bells: Arc<Mutex<Vec<Bell>>>,
    /// Dropped with the door, which lets a door that holds its answer go.
    _release: Sender<()>,
}

impl Scripted {
    /// Returns a door that answers each bell with `status`, `headers` and `body`, or holds it
    /// unanswered where `status` is none.
    pub fn answering(status: Option<u16>, headers: &str, body: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/bell", listener.local_addr().unwrap());
        let bells = Arc::new(Mutex::new(Vec::new()));
        let (release, released) = channel::<()>();
        let released = Arc::new(Mutex::new(released));
        let kept = Arc::clone(&bells);
        let (headers, body) = (headers.to_owned(), body.to_owned());
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let bell = heard(&stream);
                kept.lock().unwrap().push(bell);
                if let Some(status) = status {
                    let answer = format!(
                        "HTTP/1.1 {status} Door\r\n{headers}content-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    let _sent = stream.write_all(answer.as_bytes());
                } else {
                    let _released = released.lock().unwrap().recv();
                }
            }
        });
        Self {
            url,
            bells,
            _release: release,
        }
    }

    /// Returns each bell it read.
    pub fn bells(&self) -> Vec<Bell> {
        self.bells.lock().unwrap().clone()
    }
}

/// Reads a bell off `stream`: its head, then as much body as it declares.
fn heard(stream: &std::net::TcpStream) -> Bell {
    let mut reader = BufReader::new(stream);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) <= 2 {
            break;
        }
        lines.push(line.trim_end().to_owned());
    }
    let mut bell = Bell {
        line: lines.first().cloned().unwrap_or_default(),
        ..Bell::default()
    };
    for header in lines.iter().skip(1) {
        if let Some((name, value)) = header.split_once(':') {
            bell.headers
                .insert(name.to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let declared: usize = (bell.headers.get("content-length"))
        .and_then(|length| length.parse().ok())
        .unwrap_or(0);
    let mut body = vec![0; declared];
    let _read = reader.read_exact(&mut body);
    bell.body = String::from_utf8_lossy(&body).into_owned();
    bell
}
