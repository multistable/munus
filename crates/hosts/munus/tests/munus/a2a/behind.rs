// SPDX-License-Identifier: Apache-2.0
//! A stream that falls behind, in process: A2A's edge over the machine over the embedded store in
//! memory, on a clock the test moves, where each read of a task's changes that a stream makes waits
//! for the test's word. So one stream reads after each step, and another only once the task has
//! ended, with no sleep and nothing changed in what serves them.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use api_a2a::{Callers, Cards, Declares, Facing, Hosts, Others, Server};
use kernel::shape::ledger::{Name, Space, Time};
use kernel::shape::parties::Principal;
use listen::Stop;
use machine::{
    Acted, Awaited, Development, Failed, Heard, Machine, Naming, Setting, Speak, TaskWithMessages,
    TasksSent,
};
use serde_json::{Value, json};
use store::MemoryAnchor;
use store_embedded::{Clock, Embedded, Memory};
use tokio::runtime::Runtime;
use tokio::sync::{Semaphore, oneshot};
use wire::{Act, CardSeen, Natural, Position, Read, Seen, Signal, Text, Until};

use super::streams::{Listening, statuses};
use super::{BO, GUEST, GUESTS};
use crate::serve::running::{RULE, act, registration};

/// Development's token, which every call of the test carries.
const TOKEN: &str = "a-token-of-development";

/// A clock that reads what the test sets it to.
#[derive(Clone, Debug, Default)]
struct Hands(Arc<AtomicU64>);

impl Clock for Hands {
    fn now(&self) -> Time {
        Time(self.0.load(Ordering::SeqCst))
    }
}

/// The machine the edges ask.
type Served = Machine<Embedded<Hands>, MemoryAnchor>;

/// The machine as one edge asks it: each read of a task's changes waits for a word of the test's,
/// which sets the pace its stream reads at; every other call is the machine's at once.
struct Paced {
    /// The machine.
    machine: Arc<Served>,
    /// The words given and not yet taken.
    words: Arc<Semaphore>,
}

impl Speak for Paced {
    fn serves_named(&self, space: &Text) -> bool {
        Speak::serves_named(&*self.machine, space)
    }

    fn act(
        &self,
        principal: &Text,
        asserted: &BTreeMap<String, String>,
        act: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        Speak::act(&*self.machine, principal, asserted, act)
    }

    fn heard(
        &self,
        principal: &Text,
        signal: &Signal,
    ) -> impl Future<Output = Result<Heard, Failed>> + Send {
        Speak::heard(&*self.machine, principal, signal)
    }

    fn viewed(
        &self,
        principal: &Text,
        read: &Read,
    ) -> impl Future<Output = Result<Seen, Failed>> + Send {
        Speak::viewed(&*self.machine, principal, read)
    }

    fn task_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        newest: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        Speak::task_with_messages(&*self.machine, principal, read, newest)
    }

    fn tasks_with_messages(
        &self,
        principal: &Text,
        read: &Read,
        page: (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send {
        Speak::tasks_with_messages(&*self.machine, principal, read, page)
    }

    async fn task_changes(
        &self,
        principal: &Text,
        read: &Read,
        changes: (usize, Natural, u64),
    ) -> Result<Option<TaskWithMessages>, Failed> {
        let Ok(word) = self.words.acquire().await else {
            return Ok(None);
        };
        word.forget();
        Speak::task_changes(&*self.machine, principal, read, changes).await
    }

    fn tasks_sent(
        &self,
        principal: &Text,
        read: &Read,
        naming: Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send {
        Speak::tasks_sent(&*self.machine, principal, read, naming)
    }

    fn waited_until(
        &self,
        principal: &Text,
        read: &Read,
        waiting: (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        Speak::waited_until(&*self.machine, principal, read, waiting)
    }

    fn changed_since(
        &self,
        principal: &Text,
        read: &Read,
        past: (usize, Position, Option<u64>),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        Speak::changed_since(&*self.machine, principal, read, past)
    }

    fn carded(&self, seat: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        Speak::carded(&*self.machine, seat)
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        Speak::ready(&*self.machine)
    }
}

/// The machine of the space `dev`, owned by `owner`, over a store in memory named `name` on
/// `hands`, where the owner declared the role `agent` and the role development's A2A callers act
/// under, bo took `agent/bo`, and the guest `a2a/guest`.
fn peopled(runtime: &Runtime, name: &str, hands: &Hands) -> (Arc<Served>, Memory<Hands>) {
    let place = Memory::new(name, hands.clone()).unwrap();
    let setting = Setting::new(
        Space(Name("dev".to_owned())),
        Principal(Name("owner".to_owned())),
    );
    let machine = Arc::new(Machine::new(
        place.open().unwrap(),
        MemoryAnchor::new(),
        setting,
    ));
    runtime.block_on(machine.make()).unwrap();
    let acts = [
        ("owner", act(RULE)),
        ("owner", act(GUESTS)),
        ("bo", registration("bo")),
        ("guest", act(GUEST)),
    ];
    for (who, line) in acts {
        made(runtime, &machine, who, &line);
    }
    (machine, place)
}

/// Makes `line` through `machine` as `who`, and holds that it was admitted.
fn made(runtime: &Runtime, machine: &Served, who: &str, line: &Act) {
    let who = Text::new(who).unwrap();
    let acted = runtime.block_on(Speak::act(machine, &who, &BTreeMap::new(), line));
    assert!(matches!(acted, Ok(Acted::Receipt(_))), "{acted:?}");
}

/// Serves A2A over `machine` on `runtime` as development does, each read of a task's changes
/// waiting for one of `words`: its address, and what stops it once dropped.
fn edge(
    runtime: &Runtime,
    machine: &Arc<Served>,
    words: &Arc<Semaphore>,
) -> ((SocketAddr, String), oneshot::Sender<()>) {
    let bound = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    bound.set_nonblocking(true).unwrap();
    let address = bound.local_addr().unwrap();
    let paced = Arc::new(Paced {
        machine: Arc::clone(machine),
        words: Arc::clone(words),
    });
    let facing = Facing {
        space: Text::new("dev").unwrap(),
        base: "http://127.0.0.1".to_owned(),
        hosts: Hosts::Loopback,
        callers: Callers {
            named: BTreeMap::new(),
            others: Others::Under(Text::new("a2a").unwrap()),
        },
        cards: Cards::Anyone,
        root: None,
        issuers: Vec::new(),
        declares: Declares::CharterOrRule,
    };
    let identity = Arc::new(Development::new(TOKEN).unstated("guest"));
    let (stop, stopped) = oneshot::channel::<()>();
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(bound).unwrap();
        let server = Server::new(listener, paced, identity, facing);
        let stopping = async {
            let _gone = stopped.await;
            Stop::Now
        };
        let _ran = server.run(stopping).await;
    });
    ((address, TOKEN.to_owned()), stop)
}

/// The statuses each event of `events` tells, by its state and its time alone.
fn said(events: &[Value]) -> Vec<(Value, Value)> {
    (statuses(events).into_iter())
        .map(|status| (status["state"].clone(), status["timestamp"].clone()))
        .collect()
}

/// A stream that reads a task's changes only once it has ended tells what a stream that read after
/// each step told: its working status as of when its seat took it on, then its end.
///
/// Scenario: in process, on a clock the test moves, the guest's send to bo at 100 opens `task-1`,
/// and two edges over the one machine each give the guest a subscription to it; at 105 bo reports
/// on it, which takes it on, and the first stream reads; at 110 bo answers it, and the first stream
/// reads again, and then, for the first time since it began, the second.
///
/// Expected behavior:
/// - the first stream tells `WORKING` as of 105, when bo took the task on, then `COMPLETED` as of
///   110;
/// - the second tells the same statuses, whole: not `WORKING` as of 100, when the task was opened.
#[test]
fn a_stream_that_reads_only_once_the_task_has_ended_tells_what_one_that_kept_up_told() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let hands = Hands::default();
    hands.0.store(100, Ordering::SeqCst);
    let (machine, _place) = peopled(&runtime, "a stream that falls behind", &hands);
    let send = r#"{"id":"g1","act":"send","as":{"seat":"a2a/guest"},"declared":["agent/bo"],"content":"what is 2+2?"}"#;
    made(&runtime, &machine, "guest", &act(send));
    let (kept, behind) = (Arc::new(Semaphore::new(0)), Arc::new(Semaphore::new(0)));
    let (kept_at, _kept_stop) = edge(&runtime, &machine, &kept);
    let (behind_at, _behind_stop) = edge(&runtime, &machine, &behind);
    let (path, nothing) = (format!("{BO}/tasks/task-1:subscribe"), json!({}));
    let subscribe = (path.as_str(), &nothing);
    let mut keeping = Listening::open(&kept_at, "guest", subscribe);
    let mut lagging = Listening::open(&behind_at, "guest", subscribe);
    keeping.first(1);
    lagging.first(1);

    hands.0.store(105, Ordering::SeqCst);
    let report = r#"{"id":"report-1","act":"report","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    made(&runtime, &machine, "bo", &act(report));
    kept.add_permits(1);
    keeping.first(2);
    hands.0.store(110, Ordering::SeqCst);
    let answer = r#"{"id":"answer-1","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"4"}"#;
    made(&runtime, &machine, "bo", &act(answer));
    kept.add_permits(1);
    let kept_up = keeping.all();
    behind.add_permits(1);
    let fell_behind = lagging.all();

    assert_eq!(
        said(&kept_up),
        [
            (json!("TASK_STATE_WORKING"), json!("1970-01-01T00:01:45Z")),
            (json!("TASK_STATE_COMPLETED"), json!("1970-01-01T00:01:50Z")),
        ]
    );
    assert_eq!(statuses(&fell_behind), statuses(&kept_up));
}
