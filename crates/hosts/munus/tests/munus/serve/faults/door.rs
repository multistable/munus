// SPDX-License-Identifier: Apache-2.0
//! A scripted door on `127.0.0.1`: each call on a thread of its own, answered as the journey's
//! plan says for the bell's task and how many bells for it the door has seen, and told to the
//! test, as it comes and once it is answered. It goes away, its port refusing every call, and
//! comes back at the same address, the registration's stable one: while it is away, its port is
//! booked beside its listener, so that no other socket is given it.

use std::collections::BTreeMap;
use std::io::{BufRead as _, BufReader, ErrorKind, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::Value;

use super::plan::{Outcome, Plan, Report};
use crate::booked::{Booked, booked_beside, connection, sharing};

/// The longest a held call, or one for a task not yet known, waits.
const HELD: Duration = Duration::from_secs(25);

/// What the door tells the test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A bell came.
    Rung(Bell),
    /// The bell of this hand was answered.
    Answered(String),
}

/// A bell the door saw, and what it does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bell {
    /// The hand.
    pub hand: String,
    /// The task.
    pub task: String,
    /// The task's place in the plan.
    pub index: usize,
    /// The seat the task waits at.
    pub address: String,
    /// The attempt at its key.
    pub attempt: u64,
    /// The time by which a reply counts.
    pub counts_until: u64,
    /// What the door does.
    pub outcome: Outcome,
}

/// What reports a task, by its id and its place in the plan, complete, as its runtime.
type Reporter = Box<dyn Fn(&str, usize) + Send + Sync>;

/// What the door's calls share.
struct Shared {
    /// The plan.
    plan: Plan,
    /// The tasks known, by id, with their place in the plan; the bells seen for each place; and
    /// the hands whose held calls may be answered.
    known: Mutex<Known>,
    /// Woken when what is known changes.
    changed: Condvar,
    /// What the door tells the test.
    tell: Mutex<Sender<Event>>,
    /// Reports a task, by id and place, complete, as its runtime.
    report: Reporter,
}

/// What the door knows of the journey.
#[derive(Default)]
struct Known {
    /// Each task's place in the plan, by id.
    places: BTreeMap<String, usize>,
    /// The bells seen for each place.
    seen: BTreeMap<usize, usize>,
    /// The hands whose held calls may be answered.
    released: Vec<String>,
    /// Set as the door is dropped, which lets every waiting call go.
    closing: bool,
}

/// The door.
pub struct Door {
    /// Where it listens.
    address: SocketAddr,
    /// What its calls share.
    shared: Arc<Shared>,
    /// What it tells.
    events: Receiver<Event>,
    /// Its listener's thread and its stop, while it listens.
    listening: Option<(JoinHandle<()>, Arc<AtomicBool>)>,
    /// Its port's booking, while it is away.
    booking: Option<Booked>,
}

impl Door {
    /// Opens the door for `plan` on a port the system chooses, reporting a task as `report` does
    /// where the plan says the runtime reports at once.
    pub fn open(plan: Plan, report: impl Fn(&str, usize) + Send + Sync + 'static) -> Self {
        let listener = sharing(0);
        let address = listener.local_addr().unwrap();
        let (tell, events) = channel();
        let shared = Arc::new(Shared {
            plan,
            known: Mutex::new(Known::default()),
            changed: Condvar::new(),
            tell: Mutex::new(tell),
            report: Box::new(report),
        });
        let mut door = Self {
            address,
            shared,
            events,
            listening: None,
            booking: None,
        };
        door.listen(listener);
        door
    }

    /// Its URL.
    pub fn url(&self) -> String {
        format!("http://{}/bell", self.address)
    }

    /// Knows the task `id` as the plan's `place`.
    pub fn known(&self, id: &str, place: usize) {
        lock(&self.shared.known).places.insert(id.to_owned(), place);
        self.shared.changed.notify_all();
    }

    /// Lets the held call of `hand` be answered.
    pub fn release(&self, hand: &str) {
        lock(&self.shared.known).released.push(hand.to_owned());
        self.shared.changed.notify_all();
    }

    /// What it tells next, waiting at most `within`.
    pub fn next(&self, within: Duration) -> Option<Event> {
        self.events.recv_timeout(within).ok()
    }

    /// Goes away: its port refuses every call from now on, while a call it holds is still held,
    /// and is booked, so that it is no other socket's until the door comes back.
    pub fn away(&mut self) {
        self.booking = Some(booked_beside(self.address.port()));
        self.stop();
    }

    /// Comes back at its address, beside its booking, then lets the booking go.
    pub fn back(&mut self) {
        let listener = sharing(self.address.port());
        self.listen(listener);
        self.booking = None;
    }

    /// Stops its listener, which lets the port go but for a booking beside it.
    fn stop(&mut self) {
        if let Some((thread, stop)) = self.listening.take() {
            stop.store(true, Ordering::SeqCst);
            drop(TcpStream::connect(self.address));
            thread.join().unwrap();
        }
    }

    /// Answers every call `listener` takes, each on a thread of its own, until stopped.
    fn listen(&mut self, listener: TcpListener) {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = Arc::clone(&stop);
        let shared = Arc::clone(&self.shared);
        let thread = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stopping.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(stream) = stream else {
                    continue;
                };
                let shared = Arc::clone(&shared);
                drop(std::thread::spawn(move || answer(&shared, &stream)));
            }
        });
        self.listening = Some((thread, stop));
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.stop();
        lock(&self.shared.known).closing = true;
        self.shared.changed.notify_all();
    }
}

/// Locks `mutex`, whatever a thread that panicked left in it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Reads one bell from `stream`, tells it, answers it as the plan says, and tells that.
fn answer(shared: &Shared, stream: &TcpStream) {
    let Some(body) = read(stream) else {
        return;
    };
    let text = |key: &str| body[key].as_str().unwrap_or_default().to_owned();
    let number = |key: &str| text(key).parse().unwrap_or_default();
    let (hand, task) = (text("hand"), text("task"));
    let index = {
        let known = lock(&shared.known);
        let (mut known, _) = shared
            .changed
            .wait_timeout_while(known, HELD, |known| {
                !known.closing && !known.places.contains_key(&task)
            })
            .unwrap_or_else(PoisonError::into_inner);
        let index = known.places.get(&task).copied().unwrap_or(usize::MAX);
        let seen = known.seen.entry(index).or_default();
        let at = *seen;
        *seen += 1;
        (index, at)
    };
    let Some(planned) = shared.plan.tasks.get(index.0) else {
        return;
    };
    let outcome = planned.at(index.1);
    let bell = Bell {
        hand: hand.clone(),
        task: task.clone(),
        index: index.0,
        address: text("address"),
        attempt: number("attempt"),
        counts_until: number("counts_until"),
        outcome,
    };
    drop(lock(&shared.tell).send(Event::Rung(bell)));
    let reply = |word: &str| (200, format!(r#"{{"reply":"{word}"}}"#));
    let (status, body) = match outcome {
        Outcome::Silent => {
            let known = lock(&shared.known);
            drop(shared.changed.wait_timeout_while(known, HELD, |known| {
                !known.closing && !known.released.contains(&hand)
            }));
            reply("taken")
        }
        Outcome::Status => (500, r#"{"error":"the door's own"}"#.to_owned()),
        Outcome::Garbled => (200, "not a reply".to_owned()),
        Outcome::Oversized => (
            200,
            format!(r#"{{"reply":"taken","pad":"{}"}}"#, "x".repeat(70 * 1_024)),
        ),
        Outcome::Slow => {
            let (_tell, pace) = channel::<()>();
            let _paced = pace.recv_timeout(Duration::from_millis(25));
            reply("taken")
        }
        Outcome::Taken(Report::AtOnce) => {
            (shared.report)(&task, index.0);
            reply("taken")
        }
        Outcome::Taken(Report::After(_)) => reply("taken"),
        Outcome::Refused => reply("refused"),
        Outcome::Gone => reply("gone"),
    };
    let answer = format!(
        "HTTP/1.1 {status} {}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        if status == 200 {
            "OK"
        } else {
            "Internal Server Error"
        },
        body.len()
    );
    let mut writer = stream;
    drop(writer.write_all(answer.as_bytes()));
    drop(lock(&shared.tell).send(Event::Answered(hand)));
}

/// Reads one call from `stream`, and returns its body as JSON.
fn read(stream: &TcpStream) -> Option<Value> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    serde_json::from_slice(&body).ok()
}

/// A door that is away holds its port's booking and refuses each call there, and comes back at it.
///
/// Scenario: a door opened on the plan of the seed 1; it goes away, and a connection to its port;
/// then it comes back, and a connection.
///
/// Expected behavior:
/// - while it is away, it holds a booking of its port, and the connection is refused;
/// - once it is back, it holds no booking, and the connection is taken.
#[test]
fn a_door_that_is_away_holds_its_port_s_booking_and_comes_back_at_it() {
    let mut door = Door::open(Plan::new(1), |_, _| ());
    let port = door.address.port();

    door.away();
    let away = (door.booking.as_ref().map(Booked::port), connection(port));
    door.back();
    let back = (door.booking.as_ref().map(Booked::port), connection(port));

    assert_eq!(away, (Some(port), Some(ErrorKind::ConnectionRefused)));
    assert_eq!(back, (None, None));
}
