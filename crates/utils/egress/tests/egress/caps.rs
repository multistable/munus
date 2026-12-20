// SPDX-License-Identifier: Apache-2.0
//! The caps: an answer's body past its size, a call not answered in its time, a connection
//! refused, and the calls made at once.

use std::future::Future as _;
use std::task::Poll;
use std::time::Duration;

use munus_egress::{Caps, Egress, Policy, Unanswered};

use crate::nobody::nobody;
use crate::scripted::{Answering, Server, run};

/// A fifth of a second: the time a call is given where the test waits for it to run out.
const SHORT: Duration = Duration::from_millis(200);

/// A second.
const SECOND: Duration = Duration::from_secs(1);

/// Returns the outbound call to this machine's loopback address, its answers capped at 1 KiB and
/// its calls at once at `at_once`.
fn egress(at_once: usize) -> Egress {
    let caps = Caps {
        largest: 1_024,
        at_once,
        ..Caps::STANDARD
    };
    Egress::new(Policy::read(&["127.0.0.1"]).unwrap(), caps)
}

/// An answer whose body is past the cap is refused, its length declared or not, and one at the
/// cap is read.
///
/// Scenario: servers that answer bodies of 1,024 and 1,025 bytes with their lengths, and of
/// 4,096 bytes in chunks with none, under a cap of 1 KiB.
///
/// Expected behavior:
/// - the first is read whole; the other two are refused as too large.
#[test]
fn an_answer_past_the_cap_is_refused() {
    let at = Server::answering(Answering::Whole(200, Vec::new(), vec![b'a'; 1_024]));
    let past = Server::answering(Answering::Whole(200, Vec::new(), vec![b'a'; 1_025]));
    let chunked = Server::answering(Answering::Chunked(vec![b'a'; 4_096]));
    let egress = egress(8);

    let answers = [&at, &past, &chunked].map(|server| {
        run(egress.post(&server.url("/door"), &[], String::new(), SECOND))
            .map(|answer| answer.body.len())
    });

    assert_eq!(
        answers,
        [
            Ok(1_024),
            Err(Unanswered::TooLarge),
            Err(Unanswered::TooLarge)
        ]
    );
}

/// A call not answered whole in its time is refused as timed out, and a connection refused is
/// unreached.
///
/// Scenario: a server that answers a head and ten bytes of a hundred and then holds; one that
/// answers nothing; and a port where nothing listens, held for the test so that no other socket
/// is given it; each called within a fifth of a second.
///
/// Expected behavior:
/// - the first two are timed out; the third is unreached.
#[test]
fn a_call_not_answered_in_its_time_is_timed_out_and_a_refused_connection_unreached() {
    let stalled = Server::answering(Answering::Stalled);
    let silent = Server::answering(Answering::Silent);
    let nobody = nobody();
    let closed = nobody.address();
    let egress = egress(8);
    let call = |url: String| run(egress.post(&url, &[], String::new(), SHORT));

    let answers = [
        call(stalled.url("/door")),
        call(silent.url("/door")),
        call(format!("http://{closed}/door")),
    ];

    assert_eq!(
        answers,
        [
            Err(Unanswered::TimedOut),
            Err(Unanswered::TimedOut),
            Err(Unanswered::Unreached)
        ]
    );
}

/// A call past the calls at once waits for a slot within its own time.
///
/// Scenario: one call at once; a first call to a server that answers nothing, given a long time
/// and running; once that server has read it, a second call, to a server that answers at once,
/// given a fifth of a second.
///
/// Expected behavior:
/// - the second is timed out, and its server is never connected to.
#[test]
fn a_call_past_the_calls_at_once_waits_for_a_slot_within_its_time() {
    let silent = Server::answering(Answering::Silent);
    let ready = Server::answering(Answering::Whole(200, Vec::new(), b"ok".to_vec()));
    let egress = egress(1);

    let held = silent.url("/door");
    let second = run(async {
        let first = egress.post(&held, &[], String::new(), Duration::from_secs(30));
        let mut first = std::pin::pin!(first);
        while silent.asked().is_empty() {
            let polled = std::future::poll_fn(|context| Poll::Ready(first.as_mut().poll(context)));
            if let Poll::Ready(answered) = polled.await {
                panic!("the first call came to {answered:?}");
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        egress
            .post(&ready.url("/door"), &[], String::new(), SHORT)
            .await
    });

    assert_eq!(second, Err(Unanswered::TimedOut));
    assert_eq!(ready.connections(), 0);
}
