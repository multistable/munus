// SPDX-License-Identifier: Apache-2.0
//! Readiness and a drain: `/readyz` answers what the machine reads of its anchor and its store,
//! within its bound, and `/livez` asks the machine nothing; a server stopped to drain is not ready
//! at once, serves on for the time its stop gives, then lets its waits go and lets each other call
//! in flight end.

use std::io::Write as _;
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::Duration;

use machine::Failed;
use munus_api_http::Stop;
use wire::{Open, Reason, Waited};

use crate::routes::{ACT, READ, a_seat, answering};
use crate::scripted::Holds;
use crate::served::{QUICK, Served, eventually, read};

/// A wait on `t1`, as the wire carries it.
const WAIT: &str = r#"{"as":{"seat":"agent/ana"},"of":{"task":"t1"}}"#;

/// Readiness asks the machine, within its bound, and liveness never does.
///
/// Scenario: a server over a machine that is ready. `/readyz` is asked; then the machine fails
/// its reads, and `/readyz` and `/livez` twice are asked; then the machine is ready again but
/// takes twice the bound on readiness's time, and `/readyz` is asked; then it answers at once
/// again, and `/readyz` is asked.
///
/// Expected behavior:
/// - `/readyz` is answered 200, empty, then `unavailable`, 503, twice, the machine failing and
///   then too slow, then 200 again;
/// - `/livez` is answered 200, empty, both times, the machine failing;
/// - the machine was asked whether it is ready four times: once for each `/readyz`, never for
///   `/livez`.
#[test]
fn readiness_asks_the_machine_within_its_bound_and_liveness_never_does() {
    let served = Served::start(answering(a_seat()), QUICK);
    let readiness = &served.machine.readiness;
    let ask = |path: &str| served.call("GET", path, "").send();

    let first = ask("/readyz");
    *readiness.failed.lock().unwrap() = Some(Failed::Fault("the store did not answer".to_owned()));
    let failing = ask("/readyz");
    let lived = [ask("/livez"), ask("/livez")];
    *readiness.failed.lock().unwrap() = None;
    *readiness.takes.lock().unwrap() = QUICK.ready_time * 2;
    let slow = ask("/readyz");
    *readiness.takes.lock().unwrap() = Duration::ZERO;
    let again = ask("/readyz");

    let said = [&first, &failing, &slow, &again, &lived[0], &lived[1]]
        .map(|answer| (answer.status, answer.body.is_empty()));
    assert_eq!(
        said,
        [
            (200, true),
            (503, false),
            (503, false),
            (200, true),
            (200, true),
            (200, true)
        ]
    );
    for refused in [&failing, &slow] {
        let problem = refused.problem();
        assert_eq!(
            problem.refusal().reason(),
            &Open::Known(Reason::Unavailable)
        );
    }
    assert_eq!(readiness.asked.load(Ordering::SeqCst), 4);
}

/// A server stopped to drain is not ready at once and serves on for the time its stop gives,
/// answering at once the waits it holds, as a wait of no length is answered; then it accepts no
/// more, and answers each other call in flight.
///
/// Scenario: a server over a ready machine that takes 1.2 s over an act and holds every wait. Ana
/// sends an act, and holds a wait on another connection; once the machine has both, the server is
/// stopped to drain, serving on for half a second. While it serves on, `/readyz` and a read are
/// asked.
///
/// Expected behavior:
/// - `/readyz` comes to be answered `unavailable`, 503, while the read is still answered 200;
/// - the act, in flight when the server closed, is answered 200, its receipt;
/// - the wait held is let go at the drain's start, and the call answered 200, what a wait of no
///   length on the same read answers, `nothing` here;
/// - the run returns without a failure, and a connection to the server is then refused.
#[test]
fn a_server_stopped_to_drain_is_not_ready_and_answers_its_calls_in_flight() {
    let machine = answering(a_seat())
        .acting(Duration::from_millis(1_200))
        .waiting(Ok(Waited::Nothing), Holds::Held);
    let mut served = Served::start(machine, QUICK);
    let address = served.address;
    let act = served.post("acts", ACT);
    let in_flight = thread::spawn(move || act.send());
    let mut wait = TcpStream::connect(address).unwrap();
    wait.write_all(&served.post("waits", WAIT).bytes()).unwrap();
    wait.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let machine = std::sync::Arc::clone(&served.machine);
    let both = eventually(|| {
        machine.waits.held.load(Ordering::SeqCst) == 1
            && machine.asked().iter().any(|asked| asked.call == "act")
    });

    served.stopping(Stop::Draining(Duration::from_millis(500)));
    let unready = eventually(|| served.call("GET", "/readyz", "").send().status == 503);
    let served_on = served.post("reads", READ).send();
    let acted = in_flight.join().unwrap();
    let let_go = machine.waits.let_go.load(Ordering::SeqCst);
    let ran = served.ran();
    let cut = read(&mut wait);

    assert!(both, "the machine never held both calls");
    assert!(unready, "`/readyz` was never answered 503");
    assert_eq!((served_on.status, acted.status), (200, 200), "{acted:?}");
    assert!(ran.is_ok(), "{ran:?}");
    let answered = String::from_utf8_lossy(&cut.raw).into_owned();
    assert!(answered.starts_with("HTTP/1.1 200"), "{answered}");
    assert!(
        answered.contains(r#"{"waited":"nothing","seen":[]}"#),
        "{answered}"
    );
    assert_eq!(
        let_go, 1,
        "the wait held was not let go at the drain's start"
    );
    let again = (machine.asked().iter())
        .filter(|asked| asked.call == "waited" && asked.value.ends_with(" for 0"))
        .count();
    assert_eq!(again, 1);
    assert!(TcpStream::connect(address).is_err());
}
