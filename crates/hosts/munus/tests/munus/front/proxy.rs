// SPDX-License-Identifier: Apache-2.0
//! A proxy between the front and munus on the loopback address, which passes every call on, but
//! for the front's first take of a task: it passes that one on, so that munus commits it, closes the
//! front's connection with no answer, and refuses connections for a while, as a munus that
//! restarts just after it committed would. Started to misname cards, it names in each card it
//! passes on a registration that is not there, so that munus refuses the card. Started to go at
//! the card, it drops the first card it hears and is gone until the test brings it back. Started to
//! fail at an act, it answers the front's first of that name itself, as a munus that failed does,
//! and does not pass it on; started to refuse takes, it answers each of the front's takes so,
//! and started to have an act not built, each of the front's acts of that name. Started to hold an
//! act back, it answers the front's first two of that name as a limit does; started as a munus
//! older than the front, each wait on a seat as one that has not built it; started to leave an act
//! unanswered, it passes the front's first of that name on and answers nothing, as at the take;
//! started to answer an act late, it passes the front's first of that name on and holds munus's
//! answer until the test lets it go; and started to rename a position, it says a task taken as in
//! one no build knows. Whatever it was started as, the test may switch how it answers the front's
//! acts of a name while the front runs: refused, or held until it is switched back. Each wait of
//! the front's on a task is told by the position it names.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use wire::{Problem, Refusal, Text};

/// The proxy, until the test ends.
pub struct Proxy {
    /// The port the front calls.
    pub port: u16,
    /// Whether the first take, or the act answered late, was passed on and its answer withheld.
    pub withheld: Arc<AtomicBool>,
    /// What it heard of the front.
    acts: Arc<Heard>,
    /// How it answers the front's acts of each name the test switched.
    switched: Arc<Switches>,
    /// What ends the time it refuses connections, before its time, or lets a late answer go.
    back: Sender<()>,
}

/// What the proxy heard of the front, in order: each act, by its name and its id; and each wait on
/// a task, as `wait` and the position it names.
type Heard = Mutex<Vec<(String, String)>>;

/// How the proxy answers the front's acts of each name the test switched.
type Switches = Mutex<BTreeMap<&'static str, Switched>>;

/// What a munus that has not built an act says it stopped at.
pub const STOP: &str = "an act this munus has not built";

/// How the proxy answers the front's acts of a name the test switched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Switched {
    /// Each is answered 409, `not_holder`, as munus answers an act on a task another holds.
    Refused,
    /// Each is held, unpassed, until the test switches the name to another answer, then passed.
    Held,
}

/// What the proxy changes of the calls it passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passes {
    /// Nothing, the first take's answer too.
    Everything,
    /// Nothing.
    AsTheyCame,
    /// A card's registration, named as one that is not there.
    CardsMisnamed,
    /// The same, and munus's reason for refusing it said as one nobody knows yet.
    CardsRefusedAnew,
    /// Not the first card: its connection is closed, and the proxy refuses connections.
    GoneAtTheCard,
    /// Not the first act of this name: it is answered 500, `internal_error`.
    FailingAt(&'static str),
    /// No act of this name: each is answered 501, `not_built`.
    NotBuilt(&'static str),
    /// No take: each is answered 409, `not_holder`.
    NoTakes,
    /// Not the first two acts of this name: each is answered 409, `burst`.
    HoldingBack(&'static str),
    /// No wait on a seat: each is answered 501, `not_built`.
    NoSeatWaits,
    /// Not the answer to the first act of this name: it is passed on, and its connection closed
    /// with no answer, the proxy refusing connections after.
    Unanswered(&'static str),
    /// Not the first act of this name at once: munus's answer to it is held until the test lets it go.
    AnsweringLate(&'static str),
    /// Not the position `taken` in a read's answer: it is said as [`UNKNOWN`].
    TakenRenamed,
}

/// The position the proxy says for `taken`, which no build knows, as long as the word it stands for.
const UNKNOWN: &str = "dozed";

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

    /// Starts the proxy in front of munus at `upstream`, which answers the front's first act named
    /// `act` 500, `internal_error`, as a munus that failed at it does.
    pub fn failing_at(upstream: u16, act: &'static str) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::FailingAt(act))
    }

    /// Starts the proxy in front of munus at `upstream`, which answers each of the front's acts
    /// named `act` 501, `not_built`, saying [`STOP`], as a munus that has not built it does.
    pub fn not_building(upstream: u16, act: &'static str) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::NotBuilt(act))
    }

    /// Starts the proxy in front of munus at `upstream`, which passes every call on.
    pub fn passing(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::Everything)
    }

    /// Starts the proxy in front of munus at `upstream`, which refuses each take of the front's,
    /// `not_holder`, so that the task stays waiting at munus.
    pub fn refusing_takes(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::NoTakes)
    }

    /// Starts the proxy in front of munus at `upstream`, which refuses the front's first two acts
    /// named `act` `burst`, as a munus whose limit passes with time does.
    pub fn holding_back(upstream: u16, act: &'static str) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::HoldingBack(act))
    }

    /// Starts the proxy in front of munus at `upstream`, which answers each wait on a seat 501,
    /// `not_built`, saying [`STOP`], as a munus older than the front does.
    pub fn older(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::NoSeatWaits)
    }

    /// Starts the proxy in front of munus at `upstream`, which passes the front's first act named
    /// `act` on, so that munus takes it, closes the front's connection with no answer, and refuses
    /// connections from then on, as a munus gone just after it took the act: the front is left
    /// trying it again.
    pub fn unanswered(upstream: u16, act: &'static str) -> Self {
        Self::started(upstream, Duration::from_secs(60), Passes::Unanswered(act))
    }

    /// Starts the proxy in front of munus at `upstream`, which passes the front's first act named
    /// `act` on and holds munus's answer to it until [`Proxy::back`], so that munus has the act
    /// while the front waits for its answer.
    pub fn answering_late(upstream: u16, act: &'static str) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::AnsweringLate(act))
    }

    /// Starts the proxy in front of munus at `upstream`, which says a task in the position `taken`
    /// as in [`UNKNOWN`] in each read's answer, as a munus later than the front could name one.
    pub fn renaming_taken(upstream: u16) -> Self {
        Self::started(upstream, Duration::ZERO, Passes::TakenRenamed)
    }

    /// Answers the front's acts named `act` as `switched` says from now on, or as the proxy was
    /// started to where it says none.
    pub fn switch(&self, act: &'static str, switched: Option<Switched>) {
        let mut each = self.switched.lock().unwrap();
        match switched {
            Some(switched) => each.insert(act, switched),
            None => each.remove(act),
        };
    }

    /// The ids of the front's acts named `name` that it heard, in order; with `wait`, the position
    /// each wait of the front's on a task named.
    pub fn ids(&self, name: &str) -> Vec<String> {
        (self.acts.lock().unwrap().iter())
            .filter(|(named, _)| named == name)
            .map(|(_, id)| id.clone())
            .collect()
    }

    /// Has the proxy listen again, where it refuses connections, or give the answer it holds late.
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
        let acts = Arc::new(Mutex::new(Vec::new()));
        let switched = Arc::new(Mutex::new(BTreeMap::new()));
        let (back, until) = channel::<()>();
        let until = Arc::new(Mutex::new(until));
        let (seen, dark_now) = (Arc::clone(&withheld), Arc::clone(&going_dark));
        let heard = (Arc::clone(&acts), Arc::clone(&switched));
        std::thread::spawn(move || {
            let mut listener = listener;
            let (_pace, paced) = channel::<()>();
            loop {
                if dark_now.swap(false, Ordering::SeqCst) {
                    drop(listener);
                    let _dark = until.lock().unwrap().recv_timeout(dark);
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
                        let (acts, switched) = (Arc::clone(&heard.0), Arc::clone(&heard.1));
                        let until = Arc::clone(&until);
                        std::thread::spawn(move || {
                            let told = (&*acts, &*until, &*switched);
                            handled(stream, (upstream, passes), (&seen, &dark_now), told);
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
            acts,
            switched,
            back,
        }
    }
}

/// Passes the call on `stream` to munus at `upstream` and its answer back; the first take it
/// hears, `seen` not yet set, it passes on and answers nothing, closing the connection, and sets
/// `dark_now` so that the proxy refuses connections for a while. Each act of the front's, and each
/// wait on a task, is told to `heard`; each act is answered as `switched` says where the test
/// switched its name, and an answer held late is let go by `until`.
fn handled(
    stream: TcpStream,
    (upstream, passes): (u16, Passes),
    (seen, dark_now): (&AtomicBool, &AtomicBool),
    (heard, until, switched): (&Heard, &Mutex<Receiver<()>>, &Switches),
) {
    let Some(request) = read_request(&stream) else {
        return;
    };
    let request = match passes {
        Passes::Everything
        | Passes::AsTheyCame
        | Passes::GoneAtTheCard
        | Passes::FailingAt(_)
        | Passes::NotBuilt(_)
        | Passes::NoTakes
        | Passes::HoldingBack(_)
        | Passes::NoSeatWaits
        | Passes::Unanswered(_)
        | Passes::AnsweringLate(_)
        | Passes::TakenRenamed => request,
        Passes::CardsMisnamed | Passes::CardsRefusedAnew => misnamed(&request),
    };
    // A wait on a task says until when, and one on a seat does not.
    let line = request.lines().next().unwrap_or_default();
    wait_told(line, heard);
    if passes == Passes::NoSeatWaits && line.contains("/waits?") && !line.contains("until=") {
        answers(stream, 501, Refusal::not_built(&Text::new(STOP).unwrap()));
        return;
    }
    let card = passes == Passes::GoneAtTheCard && request.contains(r#"{"card":{"#);
    if card && !seen.swap(true, Ordering::SeqCst) {
        gone(stream, dark_now);
        return;
    }
    // The front's acts alone, by their ids: its start's registration is a take too.
    let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
    let act: serde_json::Value = serde_json::from_str(body).unwrap_or_default();
    let (name, id) = (act["act"].as_str(), act["id"].as_str());
    let (mut take, mut late) = (false, false);
    if let (Some(name), Some(id)) = (name, id.filter(|id| id.starts_with("front-"))) {
        let made = {
            let mut heard = heard.lock().unwrap();
            heard.push((name.to_owned(), id.to_owned()));
            heard.iter().filter(|(named, _)| named == name).count()
        };
        if let Some((status, refusal)) = refusal(passes, (name, made), switched) {
            answers(stream, status, refusal);
            return;
        }
        take = unanswered(passes, name);
        late = matches!(passes, Passes::AnsweringLate(at) if at == name && made == 1);
    }
    let answer = forwarded(upstream, &request).map(|answer| match passes {
        // As long as the reason it stands for, so that the answer's length still holds.
        Passes::CardsRefusedAnew => String::from_utf8_lossy(&answer)
            .replace("not_holder", "not_minted")
            .into_bytes(),
        Passes::TakenRenamed if line.contains("/reads ") => String::from_utf8_lossy(&answer)
            .replace(
                r#""position":"taken""#,
                &format!(r#""position":"{UNKNOWN}""#),
            )
            .into_bytes(),
        Passes::AsTheyCame
        | Passes::Everything
        | Passes::CardsMisnamed
        | Passes::GoneAtTheCard
        | Passes::FailingAt(_)
        | Passes::NotBuilt(_)
        | Passes::NoTakes
        | Passes::HoldingBack(_)
        | Passes::NoSeatWaits
        | Passes::Unanswered(_)
        | Passes::AnsweringLate(_)
        | Passes::TakenRenamed => answer,
    });
    if take && !seen.swap(true, Ordering::SeqCst) {
        gone(stream, dark_now);
        return;
    }
    if late {
        seen.store(true, Ordering::SeqCst);
        let _let_go = until.lock().unwrap().recv_timeout(Duration::from_secs(60));
    }
    let mut stream = stream;
    if let Some(answer) = answer {
        drop(stream.write_all(&answer));
    }
}

/// Waits while the test holds the front's acts named `name`, then returns the status and the
/// refusal the proxy answers the `made`th of them with itself, as `switched` and `passes` say,
/// where it answers it so.
fn refusal(
    passes: Passes,
    (name, made): (&str, usize),
    switched: &Switches,
) -> Option<(u16, Refusal)> {
    let (_pace, paced) = channel::<()>();
    while switched.lock().unwrap().get(name) == Some(&Switched::Held) {
        let _paused = paced.recv_timeout(Duration::from_millis(5));
    }
    let refused = switched.lock().unwrap().get(name) == Some(&Switched::Refused);
    if refused || (passes == Passes::NoTakes && name == "take") {
        Some((409, Refusal::not_holder()))
    } else if matches!(passes, Passes::NotBuilt(at) if at == name) {
        Some((501, Refusal::not_built(&Text::new(STOP).unwrap())))
    } else if matches!(passes, Passes::HoldingBack(at) if at == name && made <= 2) {
        Some((409, Refusal::burst()))
    } else {
        matches!(passes, Passes::FailingAt(at) if at == name && made == 1)
            .then(|| (500, Refusal::internal_error()))
    }
}

/// Returns whether the proxy, as `passes` says, leaves the front's first act named `name`
/// unanswered once munus has it: a take, or the act it was started to leave so.
fn unanswered(passes: Passes, name: &str) -> bool {
    match passes {
        Passes::AsTheyCame => name == "take",
        Passes::Unanswered(at) => name == at,
        Passes::Everything
        | Passes::CardsMisnamed
        | Passes::CardsRefusedAnew
        | Passes::GoneAtTheCard
        | Passes::FailingAt(_)
        | Passes::NotBuilt(_)
        | Passes::NoTakes
        | Passes::HoldingBack(_)
        | Passes::NoSeatWaits
        | Passes::AnsweringLate(_)
        | Passes::TakenRenamed => false,
    }
}

/// Tells `heard` of the wait on a task that the request line `line` makes, where it makes one:
/// `wait`, and the position it names.
fn wait_told(line: &str, heard: &Heard) {
    let named = line.split_once("position=").map(|(_, rest)| rest);
    if let Some(position) = named.and_then(|rest| rest.split([' ', '&']).next()) {
        let mut heard = heard.lock().unwrap();
        heard.push(("wait".to_owned(), position.to_owned()));
    }
}

/// Answers `stream` as a munus that refuses, `refusal`, with the status `status`.
fn answers(mut stream: TcpStream, status: u16, refusal: Refusal) {
    drop(stream.write_all(refused(status, refusal).as_bytes()));
}

/// The answer of a munus that refuses, `refusal`, with the status `status`.
fn refused(status: u16, refusal: Refusal) -> String {
    let problem = Problem::new(refusal, status, None).unwrap();
    let body = serde_json::to_string(&problem).unwrap();
    format!(
        "HTTP/1.1 {status} Refused\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        Problem::MEDIA_TYPE,
        body.len()
    )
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
