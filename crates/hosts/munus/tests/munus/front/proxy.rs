// SPDX-License-Identifier: Apache-2.0
//! A proxy between the front and munus on the loopback address, which passes every call on, but
//! for the front's first take of a task: it passes that one on, so that munus commits it, closes the
//! front's connection with no answer, and refuses connections for a while, as a munus that
//! restarts just after it committed would. Started to misname cards, it names in each card it
//! passes on a registration that is not there, so that munus refuses the card. Started to go at
//! the card, it drops the first card it hears and is gone until the test brings it back.

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The proxy, until the test ends.
pub struct Proxy {
    /// The port the front calls.
    pub port: u16,
    /// Whether the first take was passed on and its answer withheld.
    pub withheld: Arc<AtomicBool>,
    /// The id of each take it passed on, in order.
    pub takes: Arc<Mutex<Vec<String>>>,
    /// What ends the time it refuses connections, before its time.
    back: Sender<()>,
}

/// What the proxy changes of the calls it passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passes {
    /// Nothing.
    AsTheyCame,
    /// A card's registration, named as one that is not there.
    CardsMisnamed,
    /// The same, and munus's reason for refusing it said as one nobody knows yet.
    CardsRefusedAnew,
    /// Not the first card: its connection is closed, and the proxy refuses connections.
    GoneAtTheCard,
}

impl Proxy {
    /// Starts the proxy in front of munus at `upstream`, dark for `dark` after the take it withholds.
    pub fn start(upstream: u16, dark: Duration) -> Self {
        Self::started(upstream, dark, Passes::AsTheyCame)
    }

    /// Starts the proxy in front of munus at `upstream`, naming in each card it passes on a
    /// registration that is not there.
    pub fn misnaming_cards(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::CardsMisnamed)
    }

    /// Starts the proxy in front of munus at `upstream`, as [`Proxy::misnaming_cards`] does, with
    /// munus's reason for refusing the card, `not_holder`, said as `not_minted`, which no build
    /// knows, as a later munus could.
    pub fn refusing_cards_anew(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::CardsRefusedAnew)
    }

    /// Starts the proxy in front of munus at `upstream`, which drops the first card it hears
    /// unpassed and then refuses connections until [`Proxy::back`].
    pub fn gone_at_the_card(upstream: u16) -> Self {
        Self::started(upstream, Duration::from_secs(60), Passes::GoneAtTheCard)
    }

    /// Has the proxy listen again, where it refuses connections.
    pub fn back(&self) {
        self.back.send(()).unwrap();
    }

    /// Starts the proxy in front of munus at `upstream`, dark for `dark` after the take it
    /// withholds, changing what `passes` says.
    fn started(upstream: u16, dark: Duration, passes: Passes) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        listener.set_nonblocking(true).unwrap();
        let withheld = Arc::new(AtomicBool::new(false));
        let going_dark = Arc::new(AtomicBool::new(false));
        let takes = Arc::new(Mutex::new(Vec::new()));
        let (back, until) = channel::<()>();
        let (seen, dark_now, heard) = (
            Arc::clone(&withheld),
            Arc::clone(&going_dark),
            Arc::clone(&takes),
        );
        std::thread::spawn(move || {
            let mut listener = listener;
            let (_pace, paced) = channel::<()>();
            loop {
                if dark_now.swap(false, Ordering::SeqCst) {
                    drop(listener);
                    let _dark = until.recv_timeout(dark);
                    let Ok(again) = TcpListener::bind(("127.0.0.1", port)) else {
                        return;
                    };
                    again.set_nonblocking(true).unwrap();
                    listener = again;
                }
                match listener.accept() {
                    Ok((stream, _)) => {
                        stream.set_nonblocking(false).unwrap();
                        let (seen, dark_now) = (Arc::clone(&seen), Arc::clone(&dark_now));
                        let heard = Arc::clone(&heard);
                        std::thread::spawn(move || {
                            handled(stream, (upstream, passes), (&seen, &dark_now), &heard);
                        });
                    }
                    Err(_) => {
                        let _paused = paced.recv_timeout(Duration::from_millis(5));
                    }
                }
            }
        });
        Self {
            port,
            withheld,
            takes,
            back,
        }
    }
}

/// Passes the call on `stream` to munus at `upstream` and its answer back; the first take it
/// hears, `seen` not yet set, each take's id told to `heard`, it passes on and answers nothing, closing the connection, and sets
/// `dark_now` so that the proxy refuses connections for a while.
fn handled(
    stream: TcpStream,
    (upstream, passes): (u16, Passes),
    (seen, dark_now): (&AtomicBool, &AtomicBool),
    heard: &Mutex<Vec<String>>,
) {
    let Some(request) = read_request(&stream) else {
        return;
    };
    let request = match passes {
        Passes::AsTheyCame | Passes::GoneAtTheCard => request,
        Passes::CardsMisnamed | Passes::CardsRefusedAnew => misnamed(&request),
    };
    let card = passes == Passes::GoneAtTheCard && request.contains(r#"{"card":{"#);
    if card && !seen.swap(true, Ordering::SeqCst) {
        gone(stream, dark_now);
        return;
    }
    // The front's takes alone, by their ids: its start's registration is a take too.
    let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
    let id = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|act| act["id"].as_str().map(str::to_owned))
        .filter(|id| id.starts_with("front-"));
    let take = request.contains(r#""act":"take""#) && id.is_some();
    if take {
        heard.lock().unwrap().extend(id);
    }
    let answer = forwarded(upstream, &request).map(|answer| match passes {
        // As long as the reason it stands for, so that the answer's length still holds.
        Passes::CardsRefusedAnew => String::from_utf8_lossy(&answer)
            .replace("not_holder", "not_minted")
            .into_bytes(),
        Passes::AsTheyCame | Passes::CardsMisnamed | Passes::GoneAtTheCard => answer,
    });
    if take && !seen.swap(true, Ordering::SeqCst) {
        gone(stream, dark_now);
        return;
    }
    let mut stream = stream;
    if let Some(answer) = answer {
        drop(stream.write_all(&answer));
    }
}

/// Has the proxy refuse connections, then closes `stream`, so that the front's next try meets a
/// refused connection, never an answer.
fn gone(stream: TcpStream, dark_now: &AtomicBool) {
    dark_now.store(true, Ordering::SeqCst);
    let (_pace, paced) = channel::<()>();
    while dark_now.load(Ordering::SeqCst) {
        let _paused = paced.recv_timeout(Duration::from_millis(1));
    }
    drop(stream);
}

/// Reads one request from `stream`, whole, as text, with `connection: close` set.
fn read_request(stream: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut head = String::new();
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        if line == "\r\n" || line.is_empty() {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("content-length:") {
            length = value.trim().parse().ok()?;
        }
        if lower.starts_with("connection:") {
            continue;
        }
        head.push_str(&line);
    }
    let mut body = vec![0_u8; length];
    reader.read_exact(&mut body).ok()?;
    Some(format!(
        "{head}connection: close\r\n\r\n{}",
        String::from_utf8_lossy(&body)
    ))
}

/// Returns `request` with the registration a card names, where it names one, replaced by one
/// that is not there, and its length said again.
fn misnamed(request: &str) -> String {
    let (head, body) = request.split_once("\r\n\r\n").unwrap_or((request, ""));
    let Ok(mut signal) = serde_json::from_str::<serde_json::Value>(body) else {
        return request.to_owned();
    };
    let Some(registration) = signal.pointer_mut("/card/registration") else {
        return request.to_owned();
    };
    *registration = serde_json::json!("nobody-registered");
    let body = signal.to_string();
    let head: Vec<&str> = (head.split("\r\n"))
        .filter(|line| !line.to_ascii_lowercase().starts_with("content-length:"))
        .collect();
    format!(
        "{}\r\ncontent-length: {}\r\n\r\n{body}",
        head.join("\r\n"),
        body.len()
    )
}

/// Sends `request` to munus at `upstream` and returns its answer, every byte until it closes.
fn forwarded(upstream: u16, request: &str) -> Option<Vec<u8>> {
    let mut stream = TcpStream::connect(("127.0.0.1", upstream)).ok()?;
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).ok()?;
    Some(answer)
}
