// SPDX-License-Identifier: Apache-2.0
//! The page's two waiting values against `munus doctor`'s judgement of the same health: a server
//! in process over a machine that answers one health to both reads, its page read, and the built
//! program's `munus doctor` run against it. The page's pair says "past half" exactly where the
//! doctor fails `waiting`, whether a task waits, states its opening, or states its deadline. Its
//! server, health and reads of the page serve the chart's alerts too (`alerted`).

use std::collections::BTreeMap;
use std::fs::Permissions;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::sync::Arc;

use api_http::{Clock, Mode, Server};
use listen::Stop;
use machine::{
    Acted, Awaited, Development, Failed, Health, Heard, Metrics, Naming, Speak, TaskWithMessages,
    TasksSent,
};
use tokio::sync::oneshot;
use wire::{
    Act, CardSeen, HealthAside, HealthCourier, HealthDoors, Natural, Position, Read, Seen, Signal,
    TaskSeen, Text, Until,
};

use super::doctor::{check, doctored};

/// Development's token, which every call of the test carries.
const TOKEN: &str = "dev_0123456789abcdef0123456789abcdef";

/// The time each health is read at.
const AT: u64 = 10_000;

/// A machine that answers one health to a read of it and of the metrics, and is ready; every other
/// call is not built.
struct Fixed(Health);

/// Returns the answer of a call the test's machine does not build.
fn unbuilt<T>() -> std::future::Ready<Result<T, Failed>> {
    std::future::ready(Err(Failed::NotBuilt("the test's machine".to_owned())))
}

impl Speak for Fixed {
    fn serves_named(&self, space: &Text) -> bool {
        space.as_str() == "dev"
    }

    fn act(
        &self,
        _: &Text,
        _: &BTreeMap<String, String>,
        _: &Act,
    ) -> impl Future<Output = Result<Acted, Failed>> + Send {
        unbuilt()
    }

    fn heard(&self, _: &Text, _: &Signal) -> impl Future<Output = Result<Heard, Failed>> + Send {
        unbuilt()
    }

    fn viewed(&self, _: &Text, _: &Read) -> impl Future<Output = Result<Seen, Failed>> + Send {
        unbuilt()
    }

    fn task_with_messages(
        &self,
        _: &Text,
        _: &Read,
        _: usize,
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        unbuilt()
    }

    fn tasks_with_messages(
        &self,
        _: &Text,
        _: &Read,
        _: (&[Text], usize),
    ) -> impl Future<Output = Result<Vec<Option<TaskWithMessages>>, Failed>> + Send {
        unbuilt()
    }

    fn task_changes(
        &self,
        _: &Text,
        _: &Read,
        _: (usize, Natural, u64),
    ) -> impl Future<Output = Result<Option<TaskWithMessages>, Failed>> + Send {
        unbuilt()
    }

    fn tasks_sent(
        &self,
        _: &Text,
        _: &Read,
        _: Naming,
    ) -> impl Future<Output = Result<TasksSent, Failed>> + Send {
        unbuilt()
    }

    fn waited_until(
        &self,
        _: &Text,
        _: &Read,
        _: (Option<u64>, Until),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        unbuilt()
    }

    fn changed_since(
        &self,
        _: &Text,
        _: &Read,
        _: (usize, Position, Option<u64>),
    ) -> impl Future<Output = Result<Awaited, Failed>> + Send {
        unbuilt()
    }

    fn carded(&self, _: &Text) -> impl Future<Output = Result<Option<CardSeen>, Failed>> + Send {
        unbuilt()
    }

    fn ready(&self) -> impl Future<Output = Result<(), Failed>> + Send {
        std::future::ready(Ok(()))
    }

    fn health(&self, _: &Text) -> impl Future<Output = Result<Option<Health>, Failed>> + Send {
        std::future::ready(Ok(Some(self.0.clone())))
    }

    fn metrics(&self, _: &Text) -> impl Future<Output = Result<Option<Metrics>, Failed>> + Send {
        std::future::ready(Ok(Some(Metrics {
            health: self.0.clone(),
            refusals: None,
        })))
    }
}

/// The health at [`AT`] whose task that has waited longest is opened at `opened` with the
/// deadline `deadline`, each where it states one, or where nothing waits, none.
pub(super) fn health(task: Option<(Option<u64>, Option<u64>)>) -> Health {
    let waiting = task.map(|(opened, deadline)| {
        let mut task = TaskSeen::new(Position::Waiting);
        task.unattended = true;
        task.id = Text::new("task-1").ok();
        task.to = Text::new("agent/bo").ok();
        task.opened_at = opened.map(Natural::from);
        task.deadline = deadline.map(Natural::from);
        task
    });
    Health {
        at: Natural::from(AT),
        waiting,
        doors: HealthDoors::new(Vec::new(), 0),
        courier: HealthCourier::new(None),
        set_aside: HealthAside::new(Vec::new(), 0),
    }
}

/// Serves `health` on `runtime` as development does, at the program's own release: its address,
/// and what stops it once dropped.
pub(super) fn served(
    runtime: &tokio::runtime::Runtime,
    health: Health,
) -> (SocketAddr, oneshot::Sender<()>) {
    let bound = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    bound.set_nonblocking(true).unwrap();
    let address = bound.local_addr().unwrap();
    let identity = Arc::new(Development::new(TOKEN));
    let (stop, stopped) = oneshot::channel::<()>();
    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(bound).unwrap();
        let server = Server::new(
            listener,
            Arc::new(Fixed(health)),
            identity,
            Mode::Development,
            Clock::System,
        )
        .stating(Text::new(env!("CARGO_PKG_VERSION")).unwrap(), || 0);
        let stopping = async {
            let _gone = stopped.await;
            Stop::Now
        };
        let _ran = server.run(stopping).await;
    });
    (address, stop)
}

/// Returns the page at `address`, read as the owner with the token.
pub(super) fn page(address: SocketAddr) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    let head = format!(
        "GET /metrics HTTP/1.1\r\nhost: 127.0.0.1:{}\r\nauthorization: Bearer {TOKEN}\r\nmunus-principal: owner\r\nconnection: close\r\n\r\n",
        address.port()
    );
    stream.write_all(head.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
        .split_once("\r\n\r\n")
        .map_or(answer.clone(), |(_, body)| body.to_owned())
}

/// Returns the value of the sample of `page` named `named`, as written.
pub(super) fn sample<'a>(page: &'a str, named: &str) -> &'a str {
    (page.lines())
        .find_map(|line| line.strip_prefix(named)?.strip_prefix(' '))
        .unwrap_or_default()
}

/// Returns a folder of the test's own, `judged-<name>-<process>`, its data directory holding the
/// token, each open to this user alone, as a start keeps them.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("judged-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&folder));
    let data = folder.join("data");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::set_permissions(&data, Permissions::from_mode(0o700)).unwrap();
    std::fs::write(data.join("token"), TOKEN).unwrap();
    std::fs::set_permissions(data.join("token"), Permissions::from_mode(0o600)).unwrap();
    folder
}

/// The page's waiting pair says the task has waited past half its time to its deadline exactly
/// where `munus doctor` fails `waiting` on the same health: where nothing waits, the task states
/// no opening, it states no deadline, or it states both, past half, at it and under it.
///
/// Scenario: for each health at 10,000, a server in process over a machine that answers it to the
/// health read and the metrics: nothing waiting; a task with no opening and its deadline at
/// 10,500; one opened at 9,000 with no deadline; and one opened at 9,000 with its deadline at
/// 10,500, at 11,000, its bound, where it has waited half the time to it, and at 12,000. Its page is read as the owner, then the
/// built program's `munus doctor --data data --port <port>` runs against it.
///
/// Expected behavior:
/// - the pairs are `0 0`, `0 0`, `1000 +Inf`, `1000 1500`, `1000 2000` and `1000 3000`, each value
///   a number of the text form;
/// - the pair's wait, doubled, is past its time to deadline in the fourth alone, and the doctor
///   fails `waiting` there alone, every other `ok`.
#[test]
fn the_page_s_pair_is_past_half_exactly_where_the_doctor_fails_waiting() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let cases = [
        ("none", None),
        ("unopened", Some((None, Some(10_500)))),
        ("endless", Some((Some(9_000), None))),
        ("past", Some((Some(9_000), Some(10_500)))),
        ("bound", Some((Some(9_000), Some(11_000)))),
        ("within", Some((Some(9_000), Some(12_000)))),
    ];

    let judged = cases.map(|(name, task)| {
        let (address, _stop) = served(&runtime, health(task));
        let page = page(address);
        let folder = folder(name);
        let output = doctored(
            &folder,
            &folder.join("data"),
            address.port(),
            &["--owner", "owner"],
        );
        let pair = (
            sample(&page, "munus_waiting_oldest_seconds").to_owned(),
            sample(&page, "munus_waiting_oldest_deadline_seconds").to_owned(),
        );
        let past = match (pair.0.parse::<f64>(), pair.1.parse::<f64>()) {
            (Ok(waited), Ok(span)) => Some(waited * 2.0 > span),
            _ => None,
        };
        (pair, past, check(&output, "waiting")["state"].clone())
    });

    let expected = [
        ("0", "0", false, "ok"),
        ("0", "0", false, "ok"),
        ("1000", "+Inf", false, "ok"),
        ("1000", "1500", true, "failed"),
        ("1000", "2000", false, "ok"),
        ("1000", "3000", false, "ok"),
    ]
    .map(|(waited, span, past, state)| {
        (
            (waited.to_owned(), span.to_owned()),
            Some(past),
            serde_json::Value::from(state),
        )
    });
    assert_eq!(judged, expected);
}
