// SPDX-License-Identifier: Apache-2.0
//! A runtime's registration of a prefix through the built program: the owner's role whose seats
//! match by prefix and whose holds have no lease, the runtime's one registration over every key
//! under its seat, its door on this machine ringing a task sent to a key under it before the door
//! opened and one sent after; a replica joining the live incarnation it read; a new start fencing
//! the former; a release of a registration that the wrong principal took, whose tasks wait again and
//! whose seat the right one takes; a wake that a send asks for, called at such a door, which
//! answers it `ok` (`woken`); such a door opened again with other room while its bells are out
//! (`reopened`), and opened while messages land about the tasks that wait at it (`joined`); a task
//! given back at a key where such a door may not be rung now (`given_back`); one send to fifty keys
//! under it (`selected`); and a plan of a send to a hundred and twenty keys under it,
//! applied by its author (`planned`). Its door is the one the runtime's path on Postgres rings too
//! (`postgres/journey.rs`).

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

use client::{Class, Failure};
use serde_json::Value;
use wire::{MadeAs, Open, Position, Read, Reason, Receipt, Seen, Signal, Text, Thing};

use super::drain::eventually;
use super::running::{RULE, Running, START, WITHIN, act, dev, registration};

mod given_back;
mod joined;
pub(super) mod planned;
mod reopened;
mod selected;
mod woken;

/// The owner's rule of `review`: any principal eligible, no lease, matched by prefix, a key's.
pub(super) const REVIEW: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// A door on `127.0.0.1` that answers every call as its test says, a bell `{"reply":"taken"}` by
/// default, and tells each call's body, until it is dropped.
pub(crate) struct Door {
    /// Where it listens.
    address: SocketAddr,
    /// Each bell's body, as it is rung.
    bells: Receiver<Value>,
    /// The bells received so far, in the order rung.
    rung: Vec<String>,
    /// Set when it is dropped, which ends its thread at its next call.
    stopped: Arc<AtomicBool>,
}

impl Door {
    /// Opens the door, on a port the system chooses, answering every bell `taken`.
    pub(crate) fn open() -> Self {
        Self::answering(|_| "taken")
    }

    /// Opens the door, on a port the system chooses, answering each call by `reply`, given its
    /// body: the reply under the key `reply` that a bell's and a call's answers share.
    pub(crate) fn answering(reply: fn(&Value) -> &'static str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (tell, bells) = channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    return;
                }
                if let Some(bell) = stream.ok().as_ref().and_then(|at| answered(at, reply))
                    && tell.send(bell).is_err()
                {
                    return;
                }
            }
        });
        Self {
            address,
            bells,
            rung: Vec::new(),
            stopped,
        }
    }

    /// Returns its URL.
    pub(crate) fn url(&self) -> String {
        format!("http://{}/bell", self.address)
    }

    /// Returns the task of each bell rung so far, once `count` have been: what must be rung, so
    /// that each ends the wait as it comes, and a server that rings fewer is waited on for
    /// [`START`]; those rung by then where fewer have been.
    pub(crate) fn rung(&mut self, count: usize) -> Vec<String> {
        while self.rung.len() < count {
            let Ok(bell) = self.bells.recv_timeout(START) else {
                break;
            };
            self.rung
                .push(bell["task"].as_str().unwrap_or_default().to_owned());
        }
        self.rung.clone()
    }

    /// Returns the body of the next call made at it, waiting at most [`WITHIN`]; none where none
    /// came by then.
    pub(super) fn next(&self) -> Option<Value> {
        self.bells.recv_timeout(WITHIN).ok()
    }
}

impl Drop for Door {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        drop(TcpStream::connect(self.address));
    }
}

/// Reads one call from `stream`, answers it with the reply `reply` gives for its body, and returns
/// its body as JSON.
fn answered(stream: &TcpStream, reply: fn(&Value) -> &'static str) -> Option<Value> {
    let came = called(stream)?;
    replied(stream, reply(&came))?;
    Some(came)
}

/// Reads one call from `stream`, and returns its body as JSON.
fn called(stream: &TcpStream) -> Option<Value> {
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

/// Answers the call read from `stream` with the reply `reply`, under the key `reply`.
fn replied(stream: &TcpStream, reply: &str) -> Option<()> {
    let reply = format!(r#"{{"reply":"{reply}"}}"#);
    let answer = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{reply}",
        reply.len()
    );
    let mut writer = stream;
    writer.write_all(answer.as_bytes()).ok()
}

/// The runtime's take of `review/cases` under the id `id`, presenting `incarnation` where given.
fn take(id: &str, incarnation: Option<&str>) -> wire::Act {
    let presented =
        incarnation.map_or_else(String::new, |at| format!(r#",["incarnation","{at}"]"#));
    act(&format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"review/cases"}},"declared":["review/cases"{presented}]}}"#
    ))
}

/// Ana's send to `review/cases/<key>` under the id `id`, and the task it opened.
fn sent(running: &Running, id: &str, key: &str) -> String {
    let send = format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["review/cases/{key}"],"content":"{key}"}}"#
    );
    let receipt = running.client("ana").act(&dev(), &act(&send)).unwrap();
    receipt.opened[0].fact.as_str().to_owned()
}

/// The incarnation of the hold `hold`, as the runtime reads it at `review/cases`, with whether
/// it covers a prefix.
fn read(running: &Running, hold: &str) -> (u64, bool) {
    let read = Read::new(
        MadeAs::Seat(Text::new("review/cases").unwrap()),
        Thing::Hold(Text::new(hold).unwrap()),
    );
    let seen = running.client("runtime").read(&dev(), &read).unwrap();
    match seen {
        Seen::Hold(hold) => (hold.incarnation.get(), hold.prefix),
        Seen::Task(_)
        | Seen::Seat(_)
        | Seen::Head(_)
        | Seen::Nothing(_)
        | Seen::Unknown(..)
        | _ => {
            panic!("a hold read as {seen:?}")
        }
    }
}

/// Whether ana comes to read `task` at `position`, reading it again until she does: a door's reply
/// moves its task once munus has recorded it, which is after the door was rung.
fn stands(running: &Running, task: &str, position: Position) -> bool {
    let read = Read::new(
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
        Thing::Task(Text::new(task).unwrap()),
    );
    let ana = running.client("ana");
    eventually(|| {
        matches!(
            ana.read(&dev(), &read),
            Ok(Seen::Task(seen)) if seen.position == Open::Known(position)
        )
    })
}

/// The reason a refused call was refused for; none where it was not refused.
fn reason(failure: &Failure) -> Option<Open<Reason>> {
    match failure.class() {
        Class::Refused(problem) => Some(problem.refusal().reason().clone()),
        Class::Unauthenticated
        | Class::Transport(_)
        | Class::NotTheShape { .. }
        | Class::Withheld(_) => None,
        // A class a later client adds fails the test, which does not know it.
        _ => panic!(
            "the client failed with a class this test does not know: {:?}",
            failure.class()
        ),
    }
}

/// One registration of a prefix, through the built program, covers every key under its seat: its
/// door on this machine rings a task sent before it opened, and one sent after; a replica that
/// presents the live incarnation it read joins it; a new start fences the former, whose take is
/// refused `superseded`.
///
/// Scenario: the built program in memory, whose development settings let a bell reach
/// `127.0.0.1`; a door there that answers each bell `taken`. The owner declares `agent` and
/// `review`, whose seats match by prefix and whose holds have no lease; ana registers; the
/// runtime takes `review/cases`; ana sends a task to `review/cases/case-1`; the runtime opens
/// its door at that URL; once the bell comes, ana sends a task to `review/cases/case-2`. Then
/// the runtime reads its hold, and ana reads it too; a replica takes the seat presenting that
/// incarnation; a take
/// presents none; and a take presents the first incarnation (§3.1, §3.3, §3.4, §8.4).
///
/// Expected behavior:
/// - the door is rung the task at `case-1`, then the one at `case-2`;
/// - the hold reads incarnation 1, a prefix, and still 1 once the replica joined; ana's read of
///   it, as `agent/ana`, sees nothing, as a read of an id that names nothing does;
/// - the take that presents none lands on the same hold, which reads incarnation 2, and the take
///   that presents 1 is refused `superseded`.
#[test]
fn a_registration_of_a_prefix_is_rung_at_every_key_under_it_and_its_replicas_join_it() {
    let mut door = Door::open();
    let running = Running::start(&["--port", "0"]);
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running.client("owner").act(&dev(), &act(REVIEW)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    let runtime = running.client("runtime");
    let receipt = runtime.act(&dev(), &take("r1", None)).unwrap();
    let hold = receipt.opened[0].fact.as_str().to_owned();

    let before = sent(&running, "a1", "case-1");
    let opening = format!(
        r#"{{"door":{{"registration":"{hold}","url":"{}"}}}}"#,
        door.url()
    );
    let signal: Signal = serde_json::from_str(&opening).unwrap();
    runtime.signal(&dev(), &signal).unwrap();
    let first = door.rung(1);
    let after = sent(&running, "a2", "case-2");
    let both = door.rung(2);
    let started = read(&running, &hold);
    let stranger = Read::new(
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
        Thing::Hold(Text::new(&hold).unwrap()),
    );
    let strangers = running.client("ana").read(&dev(), &stranger);
    let replica = runtime.act(&dev(), &take("r2", Some("1"))).unwrap();
    let joined = read(&running, &hold);
    let anew = runtime.act(&dev(), &take("r3", None)).unwrap();
    let renewed = read(&running, &hold);
    let former = runtime.act(&dev(), &take("r4", Some("1")));

    assert_eq!(first.as_slice(), std::slice::from_ref(&before));
    assert_eq!(both, [before, after]);
    assert_eq!((started, joined), ((1, true), (1, true)));
    assert!(matches!(strangers, Ok(Seen::Nothing(_))), "{strangers:?}");
    let landed: Vec<&str> = [&replica, &anew]
        .map(|receipt| receipt.opened[0].fact.as_str())
        .to_vec();
    assert_eq!(landed, [hold.as_str(), hold.as_str()]);
    assert_eq!(renewed, (2, true));
    assert_eq!(
        former.as_ref().err().and_then(reason),
        Some(Open::Known(Reason::Superseded))
    );
}

/// A registration of a prefix that the wrong principal took ends at its release, through the built
/// program: every task it had in hand waits again at its own key, its door is rung no more, and the
/// right principal takes the seat, whose door is rung each of them.
///
/// Scenario: the space above; the principal `wrong` takes `review/cases` and opens its door, which
/// answers each bell `taken`; ana sends a task to `case-1` and one to `case-2`; the principal
/// `runtime` takes `review/cases`; `wrong` releases its registration; `runtime` takes the seat and
/// opens a door of its own (§3.3, rules 2, 4 and 5; §4.4; §8.4).
///
/// Expected behavior:
/// - the first door is rung both tasks, and each then reads as taken;
/// - while `wrong` holds the seat, `runtime`'s take is refused `full`;
/// - the release lands, and each task reads as waiting;
/// - `runtime`'s take then lands on a hold of its own, and its door is rung both tasks;
/// - the first door is rung nothing more.
#[test]
fn a_released_registration_of_a_prefix_gives_its_tasks_and_its_seat_back() {
    let (mut wrongs, mut rights) = (Door::open(), Door::open());
    let running = Running::start(&["--port", "0"]);
    for line in [RULE, REVIEW] {
        running.client("owner").act(&dev(), &act(line)).unwrap();
    }
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    let (wrong, runtime) = (running.client("wrong"), running.client("runtime"));
    let opens = |hold: &str, door: &Door| -> Signal {
        let opening = format!(
            r#"{{"door":{{"registration":"{hold}","url":"{}"}}}}"#,
            door.url()
        );
        serde_json::from_str(&opening).unwrap()
    };
    let begun = |receipt: &Receipt| receipt.opened[0].fact.as_str().to_owned();
    let hold = begun(&wrong.act(&dev(), &take("w1", None)).unwrap());
    wrong.signal(&dev(), &opens(&hold, &wrongs)).unwrap();
    let tasks = [("a1", "case-1"), ("a2", "case-2")].map(|(id, key)| sent(&running, id, key));

    let first = wrongs.rung(2);
    let in_hand = tasks
        .each_ref()
        .map(|task| stands(&running, task, Position::Taken));
    let full = runtime.act(&dev(), &take("r1", None));
    let release = format!(
        r#"{{"id":"w2","act":"release","as":{{"seat":"review/cases"}},"declared":[["hold","{hold}"]]}}"#
    );
    let released = wrong.act(&dev(), &act(&release));
    let back = tasks
        .each_ref()
        .map(|task| stands(&running, task, Position::Waiting));
    let anew = begun(&runtime.act(&dev(), &take("r2", None)).unwrap());
    runtime.signal(&dev(), &opens(&anew, &rights)).unwrap();
    let again = rights.rung(2);

    assert_eq!(first, tasks);
    assert_eq!(in_hand, [true; 2]);
    assert_eq!(
        full.as_ref().err().and_then(reason),
        Some(Open::Known(Reason::Full))
    );
    assert!(released.is_ok(), "{released:?}");
    assert_eq!(back, [true; 2]);
    assert_ne!(anew, hold);
    assert_eq!(again, tasks);
    assert!(wrongs.bells.try_recv().is_err());
}
