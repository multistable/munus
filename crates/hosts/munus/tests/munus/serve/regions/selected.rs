// SPDX-License-Identifier: Apache-2.0
//! A send to fifty addresses behind one door through the built program (§4.7, §8.4): the runtime's
//! registration of a prefix is handed each key's task once, never more at once than its door
//! states; the sender's wait on the message lists each task in the send's order; and an addressee's
//! turn shows the selection's digest and count, where its read of the message lists every address.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use client::Client;
use serde_json::{Value, json};
use wire::{MadeAs, Open, Position, Read, Seen, Selection, Signal, Signalled, Text, Thing, Waited};

use super::super::drain::eventually;
use super::super::running::{RULE, Running, WITHIN, act, dev, registration};
use super::{REVIEW, called, replied};

/// How many addresses the send names.
const ADDRESSES: usize = 50;

/// How many hands the door states it takes at once.
const AT_ONCE: usize = 3;

/// The owner's lines that let one send name every address: its burst and its rate.
const LIMIT: &str = r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["burst","50/1m"],["rate","100/1h"]]]]}"#;

/// How long the door waits for a bell past those it holds, which must not come.
const QUIET: Duration = Duration::from_millis(300);

/// A door on `127.0.0.1` that holds each bell's reply until it is opened, then answers each
/// `taken`; it tells each bell's body, and counts the most bells it held at once.
struct Held {
    /// Where it listens.
    address: SocketAddr,
    /// Each bell's body, as it comes.
    bells: Receiver<Value>,
    /// Whether it answers yet, and what wakes the bells it holds once it does.
    gate: Arc<(Mutex<bool>, Condvar)>,
    /// The most bells it held at once.
    most: Arc<AtomicUsize>,
}

impl Held {
    /// Opens the door, on a port the system chooses, holding every bell until [`Held::answer`].
    fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (tell, bells) = channel();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let (most, holding) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (shared, highest) = (Arc::clone(&gate), Arc::clone(&most));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tell, gate) = (tell.clone(), Arc::clone(&shared));
                let (holding, most) = (Arc::clone(&holding), Arc::clone(&highest));
                std::thread::spawn(move || {
                    let now = holding.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    held(&stream, &gate, &tell, &holding);
                });
            }
        });
        Self {
            address,
            bells,
            gate,
            most,
        }
    }

    /// Answers every bell it holds and each that comes after, `taken`.
    fn answer(&self) {
        let (open, opened) = &*self.gate;
        *open.lock().unwrap_or_else(PoisonError::into_inner) = true;
        opened.notify_all();
    }

    /// Returns the body of the next bell, waiting at most `within`; none where none came by then.
    fn next(&self, within: Duration) -> Option<Value> {
        self.bells.recv_timeout(within).ok()
    }
}

/// Reads the bell on `stream`, tells its body through `tell`, and answers it `taken` once `gate`
/// is open, counting it out of `holding` just before it answers, which is before munus can ring the
/// door again for what the answer frees.
fn held(
    stream: &TcpStream,
    gate: &(Mutex<bool>, Condvar),
    tell: &Sender<Value>,
    holding: &AtomicUsize,
) {
    let Some(bell) = called(stream) else {
        return;
    };
    if tell.send(bell).is_err() {
        return;
    }
    let (open, opened) = gate;
    let mut answers = open.lock().unwrap_or_else(PoisonError::into_inner);
    while !*answers {
        answers = opened.wait(answers).unwrap_or_else(PoisonError::into_inner);
    }
    drop(answers);
    holding.fetch_sub(1, Ordering::SeqCst);
    let _answered = replied(stream, "taken");
}

/// Returns what a signal the wire's JSON `line` carries came to, made by `by`.
fn signalled(by: &Client, line: &Value) -> Signalled {
    let signal: Signal = serde_json::from_value(line.clone()).unwrap();
    by.signal(&dev(), &signal).unwrap()
}

/// Returns what `by` reads of `of`, as the seat `seat`.
fn read(by: &Client, seat: &str, of: Thing) -> Seen {
    let made_as = MadeAs::Seat(Text::new(seat).unwrap());
    by.read(&dev(), &Read::new(made_as, of)).unwrap()
}

/// Returns what a wait answered it saw.
fn seen_in(waited: Waited) -> Vec<Seen> {
    match waited {
        Waited::Ended(seen)
        | Waited::Asked(seen)
        | Waited::Waiting(seen)
        | Waited::Changed(seen)
        | Waited::NotEnded(seen)
        | Waited::Unknown(_, seen) => seen,
        Waited::Nothing | _ => Vec::new(),
    }
}

/// Starts the built program in memory, where the owner declares `agent` and `review` and raises
/// the burst, ana registers, and the runtime takes `review/cases` and opens `door` there, stating
/// it takes [`AT_ONCE`] hands at once; returns it, ana's client and the runtime's.
fn served(door: &Held) -> (Running, Client, Client) {
    let running = Running::start(&["--port", "0"]);
    let owner = running.client("owner");
    for line in [RULE, REVIEW, LIMIT] {
        owner.act(&dev(), &act(line)).unwrap();
    }
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let runtime = running.client("runtime");
    let take =
        r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;
    let receipt = runtime.act(&dev(), &act(take)).unwrap();
    let url = format!("http://{}/bell", door.address);
    let opening = json!({"door": {"registration": receipt.opened[0].fact, "url": url,
        "at_once": AT_ONCE.to_string()}});
    signalled(&runtime, &opening);
    (running, ana, runtime)
}

/// Returns the bells `door` is rung: the [`AT_ONCE`] it holds first, then, once it answers, the
/// rest up to [`ADDRESSES`]; and a bell past those it held, which came before it answered.
fn rung(door: &Held) -> (Vec<Value>, Option<Value>) {
    let mut bells: Vec<Value> = (0..AT_ONCE).filter_map(|_| door.next(WITHIN)).collect();
    let past = door.next(QUIET);
    door.answer();
    while bells.len() < ADDRESSES {
        let Some(bell) = door.next(WITHIN) else {
            break;
        };
        bells.push(bell);
    }
    (bells, past)
}

/// Returns each pair of a task and its address, sorted.
fn sorted(pairs: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    let mut pairs: Vec<(String, String)> = pairs.collect();
    pairs.sort();
    pairs
}

/// Returns whether ana comes to read `task` taken.
fn taken(ana: &Client, task: &str) -> bool {
    eventually(|| {
        let seen = read(ana, "agent/ana", Thing::Task(Text::new(task).unwrap()));
        matches!(seen, Seen::Task(task) if task.position == Open::Known(Position::Taken))
    })
}

/// Returns the address each task of `seen` is at, in its order; none for what is no task.
fn addresses(seen: &[Seen]) -> Vec<Option<&str>> {
    (seen.iter())
        .map(|seen| {
            if let Seen::Task(task) = seen {
                task.to.as_ref().map(Text::as_str)
            } else {
                None
            }
        })
        .collect()
}

/// One send to fifty keys under a runtime's prefix is handed key by key, each once and never more
/// at once than the door states; its sender's wait lists each task in the send's order; and an
/// addressee's turn shows the selection's digest and count alone, where its read of the message
/// lists every address.
///
/// Scenario: the built program in memory, whose development settings let a bell reach
/// `127.0.0.1`; a door there that holds each bell until the test lets it answer `taken`. The owner
/// declares `agent` and `review`, whose seats match by prefix, and raises the burst to 50 a minute;
/// ana registers; the runtime takes `review/cases` and opens its door, stating it takes 3 hands at
/// once; ana sends `status?` to `review/cases/k00` to `k49`, in that order, in one act. Once three
/// bells are held and no fourth came, the door answers each. Then ana waits on the message for no
/// second, and the runtime, as `review/cases/k07`, pulls its task into the turn `work` and reads
/// the message (§3.4, §4.7, §8.3, §8.4).
///
/// Expected behavior:
/// - the receipt opens fifty tasks; the door is rung each once, at the address it was opened for,
///   and never held more than three at once, three before it answered and no fourth;
/// - the wait lists fifty tasks, each with its `to`, in the send's order;
/// - the turn shows the message with its `selection`, the digest of the fifty addresses in their
///   order and the count 50, and no `to`, and the read lists the fifty addresses in their order.
#[test]
fn fifty_addresses_behind_one_door_are_each_rung_once_and_read_as_one_selection() {
    let door = Held::open();
    let (_running, ana, runtime) = served(&door);
    let keys: Vec<String> = (0..ADDRESSES)
        .map(|key| format!("review/cases/k{key:02}"))
        .collect();
    let send = json!({"id": "a1", "act": "send", "as": {"seat": "agent/ana"},
        "declared": [keys], "content": "status?"});

    let receipt = ana.act(&dev(), &act(&send.to_string())).unwrap();
    let tasks: Vec<String> = (receipt.opened.iter())
        .map(|opened| opened.fact.as_str().to_owned())
        .collect();
    let (bells, past) = rung(&door);
    let pulled_taken = taken(&ana, &tasks[7]);
    let Seen::Task(first) = read(
        &ana,
        "agent/ana",
        Thing::Task(Text::new(&tasks[0]).unwrap()),
    ) else {
        panic!("ana sees no task she sent");
    };
    let message = first.message.unwrap();
    let made_as = MadeAs::Seat(Text::new("agent/ana").unwrap());
    let wait = Read::new(made_as, Thing::Message(message.clone()));
    let waited = seen_in(ana.wait(&dev(), &wait, 0).unwrap());
    let pull = json!({"pull": {"as": {"seat": keys[7]}, "turn": "work", "tasks": [tasks[7]]}});
    let pulled = signalled(&runtime, &pull);
    let seen = read(&runtime, &keys[7], Thing::Message(message));

    let text = |bell: &Value, key: &str| bell[key].as_str().unwrap().to_owned();
    let bells_at = sorted(
        bells
            .iter()
            .map(|bell| (text(bell, "task"), text(bell, "address"))),
    );
    assert_eq!(tasks.len(), ADDRESSES);
    assert_eq!(
        bells_at,
        sorted(tasks.iter().cloned().zip(keys.iter().cloned()))
    );
    assert!(past.is_none(), "a bell past the three held: {past:?}");
    assert_eq!(door.most.load(Ordering::SeqCst), AT_ONCE);
    assert!(pulled_taken, "the pulled task was never read taken");
    let keyed: Vec<Option<&str>> = keys.iter().map(|key| Some(key.as_str())).collect();
    assert_eq!(addresses(&waited), keyed);
    let digest = Selection::new(keys.iter().map(|key| Text::new(key).unwrap()).collect())
        .digest()
        .unwrap();
    let Signalled::Pull(kept) = &pulled else {
        panic!("a pull answered {pulled:?}");
    };
    let shown = &kept.shown[0].message;
    let selection = shown.selection.as_ref().unwrap();
    let in_turn = (shown.to.as_ref(), &selection.digest, selection.count.get());
    assert_eq!(in_turn, (None, &digest, 50));
    assert_eq!(selection.to, None);
    let Seen::Message(seen) = seen else {
        panic!("the addressee read the message as {seen:?}");
    };
    let listed: Option<Vec<&str>> = (seen.selection.as_ref())
        .and_then(|selection| selection.to.as_ref())
        .map(|to| to.iter().map(Text::as_str).collect());
    assert_eq!(listed, Some(keys.iter().map(String::as_str).collect()));
}
