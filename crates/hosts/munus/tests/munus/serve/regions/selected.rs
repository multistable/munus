// SPDX-License-Identifier: Apache-2.0
//! A send to twenty addresses behind one door through the built program (§4.7, §8.4): the runtime's
//! registration of a prefix is handed each key's task once, never more at once than its door
//! states, and one hand that fails strands no other key; the sender's wait on the message lists
//! each task in the send's order; and an addressee's turn shows the selection's digest and count,
//! where its read of the message lists every address.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use client::Client;
use serde_json::{Value, json};
use wire::{
    FactKind, MadeAs, Open, Position, Read, Seen, Selection, Signal, Signalled, Text, Thing, Waited,
};

use super::super::drain::eventually;
use super::super::running::{RULE, Running, WITHIN, act, dev, registration};
use super::{REVIEW, called, replied};

/// How many addresses the send names.
const ADDRESSES: usize = 20;

/// How many hands the door states it takes at once.
const AT_ONCE: usize = 3;

/// The owner's lines that let one send name every address: its burst and its rate.
const LIMIT: &str = r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["burst","20/1m"],["rate","100/1h"]]]]}"#;

/// How long the door waits for a bell past those it holds, which must not come.
const QUIET: Duration = Duration::from_millis(300);

/// What a held door answers its bells, none until it does; and what wakes those it holds.
type Gate = (Mutex<Option<&'static str>>, Condvar);

/// A door on `127.0.0.1` that holds each bell's reply until it is told what to say, then says that
/// to each, but the bell for the key it fails, whose connection it closes unanswered; it tells each
/// bell's body, and counts the most bells it held at once.
pub(super) struct Held {
    /// Where it listens.
    address: SocketAddr,
    /// Each bell's body, as it comes.
    bells: Receiver<Value>,
    /// What it answers, once it does, and what wakes the bells it holds then.
    gate: Arc<Gate>,
    /// The most bells it held at once.
    most: Arc<AtomicUsize>,
}

impl Held {
    /// Opens the door, on a port the system chooses, holding every bell until [`Held::answer`],
    /// and failing the bell for the address `failing`, where one is given.
    pub(super) fn open(failing: Option<&'static str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (tell, bells) = channel();
        let gate = Arc::new((Mutex::new(None), Condvar::new()));
        let (most, holding) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
        let (shared, highest) = (Arc::clone(&gate), Arc::clone(&most));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (tell, gate) = (tell.clone(), Arc::clone(&shared));
                let (holding, most) = (Arc::clone(&holding), Arc::clone(&highest));
                std::thread::spawn(move || {
                    let now = holding.fetch_add(1, Ordering::SeqCst) + 1;
                    most.fetch_max(now, Ordering::SeqCst);
                    held(&stream, (&gate, failing), &tell, &holding);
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

    /// Returns its URL.
    pub(super) fn url(&self) -> String {
        format!("http://{}/bell", self.address)
    }

    /// Answers every bell it holds and each that comes after with `reply`.
    pub(super) fn answer(&self, reply: &'static str) {
        let (open, opened) = &*self.gate;
        *open.lock().unwrap_or_else(PoisonError::into_inner) = Some(reply);
        opened.notify_all();
    }

    /// Returns the body of the next bell, waiting at most `within`; none where none came by then.
    pub(super) fn next(&self, within: Duration) -> Option<Value> {
        self.bells.recv_timeout(within).ok()
    }
}

/// Reads the bell on `stream`, tells its body through `tell`, and answers it as `gate` says once it
/// says, counting it out of `holding` just before it answers, which is before munus can ring the
/// door again for what the answer frees; a bell for the address `failing` is counted out at once,
/// and its connection closed unanswered.
fn held(
    stream: &TcpStream,
    (gate, failing): (&Gate, Option<&str>),
    tell: &Sender<Value>,
    holding: &AtomicUsize,
) {
    let Some(bell) = called(stream) else {
        return;
    };
    let fails = failing.is_some() && bell["address"].as_str() == failing;
    if tell.send(bell).is_err() || fails {
        holding.fetch_sub(1, Ordering::SeqCst);
        return;
    }
    let (open, opened) = gate;
    let mut answers = open.lock().unwrap_or_else(PoisonError::into_inner);
    let reply = loop {
        match *answers {
            Some(reply) => break reply,
            None => answers = opened.wait(answers).unwrap_or_else(PoisonError::into_inner),
        }
    };
    drop(answers);
    holding.fetch_sub(1, Ordering::SeqCst);
    let _answered = replied(stream, reply);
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
    let opening = json!({"door": {"registration": receipt.opened[0].fact, "url": door.url(),
        "at_once": AT_ONCE.to_string()}});
    signalled(&runtime, &opening);
    (running, ana, runtime)
}

/// Returns the bells `door` is rung: the [`AT_ONCE`] it holds first, then, once it answers, the
/// rest up to [`ADDRESSES`]; and a bell past those it held, which came before it answered.
fn rung(door: &Held) -> (Vec<Value>, Option<Value>) {
    let mut bells: Vec<Value> = (0..AT_ONCE).filter_map(|_| door.next(WITHIN)).collect();
    let past = door.next(QUIET);
    door.answer("taken");
    while bells.len() < ADDRESSES {
        let Some(bell) = door.next(WITHIN) else {
            break;
        };
        bells.push(bell);
    }
    (bells, past)
}

/// Returns the keys the send names, `review/cases/k00` first, in its order.
fn keys() -> Vec<String> {
    (0..ADDRESSES)
        .map(|key| format!("review/cases/k{key:02}"))
        .collect()
}

/// Returns ana's one send of `status?` to each of `keys`: what its receipt opened, by kind and id;
/// and the tasks it opened, one at each key in the send's order, `task-1` first, as the plane numbers
/// them in a space where nothing was opened before.
fn sent(ana: &Client, keys: &[String]) -> (Vec<(Open<FactKind>, String)>, Vec<String>) {
    let send = json!({"id": "a1", "act": "send", "as": {"seat": "agent/ana"},
        "declared": [keys], "content": "status?"});
    let receipt = ana.act(&dev(), &act(&send.to_string())).unwrap();
    let opened = (receipt.opened.iter())
        .map(|opened| (opened.kind.clone(), opened.fact.as_str().to_owned()))
        .collect();
    (
        opened,
        (1..=keys.len()).map(|n| format!("task-{n}")).collect(),
    )
}

/// What a send to several keys opened, as its receipt names it: `message-1`, the root of its
/// copies (§4.7).
fn root() -> Vec<(Open<FactKind>, String)> {
    vec![(Open::Known(FactKind::Message), "message-1".to_owned())]
}

/// Returns each pair of a bell's task and its address, sorted.
fn rung_at(bells: &[Value]) -> Vec<(String, String)> {
    let text = |bell: &Value, key: &str| bell[key].as_str().unwrap().to_owned();
    sorted(
        bells
            .iter()
            .map(|bell| (text(bell, "task"), text(bell, "address"))),
    )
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

/// One send to twenty keys under a runtime's prefix is handed key by key, each once and never more
/// at once than the door states; its sender's wait lists each task in the send's order; and an
/// addressee's turn shows the selection's digest and count alone, where its read of the message
/// lists every address.
///
/// Scenario: the built program in memory, whose development settings let a bell reach
/// `127.0.0.1`; a door there that holds each bell until the test lets it answer `taken`. The owner
/// declares `agent` and `review`, whose seats match by prefix, and raises the burst to 20 a minute;
/// ana registers; the runtime takes `review/cases` and opens its door, stating it takes 3 hands at
/// once; ana sends `status?` to `review/cases/k00` to `k19`, in that order, in one act. Once three
/// bells are held and no fourth came, the door answers each. Then ana waits on the message for no
/// second, and the runtime, as `review/cases/k07`, pulls its task into the turn `work` and reads
/// the message (§3.4, §4.7, §8.3, §8.4).
///
/// Expected behavior:
/// - the receipt names `message-1`, the root of its twenty tasks; the door is rung each once, for
///   `task-1` to `task-20` at the address of each in the send's order, and never held more than
///   three at once, three before it answered and no fourth;
/// - the wait lists twenty tasks, each with its `to`, in the send's order;
/// - the turn shows the message with its `selection`, the digest of the twenty addresses in their
///   order and the count 20, and no `to`, and the read lists the twenty addresses in their order.
#[test]
fn twenty_addresses_behind_one_door_are_each_rung_once_and_read_as_one_selection() {
    let door = Held::open(None);
    let (_running, ana, runtime) = served(&door);
    let keys = keys();

    let (opened, tasks) = sent(&ana, &keys);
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

    assert_eq!(opened, root());
    assert_eq!(
        rung_at(&bells),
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
    assert_eq!(in_turn, (None, &digest, u64::try_from(ADDRESSES).unwrap()));
    assert_eq!(selection.to, None);
    let Seen::Message(seen) = seen else {
        panic!("the addressee read the message as {seen:?}");
    };
    let listed: Option<Vec<&str>> = (seen.selection.as_ref())
        .and_then(|selection| selection.to.as_ref())
        .map(|to| to.iter().map(Text::as_str).collect());
    assert_eq!(listed, Some(keys.iter().map(String::as_str).collect()));
}

/// One hand that fails strands no other key: a door that closes one key's bell unanswered is still
/// rung at every other key, each once.
///
/// Scenario: as above, but the door answers every bell `taken` at once, save that of
/// `review/cases/k05`, whose connection it closes unanswered; ana sends `status?` to `k00` to `k19`
/// in one act.
///
/// Expected behavior:
/// - the receipt names `message-1`; each of the twenty keys is rung once, for the task opened for
///   it in the send's order, `k05` among them;
/// - no key is rung again within the quiet that follows.
#[test]
fn one_failing_hand_strands_no_other_key() {
    let door = Held::open(Some("review/cases/k05"));
    door.answer("taken");
    let (_running, ana, _runtime) = served(&door);
    let keys = keys();

    let (opened, tasks) = sent(&ana, &keys);
    let bells: Vec<Value> = (0..ADDRESSES).map_while(|_| door.next(WITHIN)).collect();
    let again = door.next(QUIET);

    assert_eq!(opened, root());
    assert_eq!(
        rung_at(&bells),
        sorted(tasks.iter().cloned().zip(keys.iter().cloned()))
    );
    assert!(again.is_none(), "a key rung again: {again:?}");
}
