// SPDX-License-Identifier: Apache-2.0
//! A call's body: whole within its bound, over it, or read off and thrown away.

use std::io::Write as _;

use munus_listen::Bounds;

use crate::scripted::{Listening, QUICK, read};

/// A body at its bound is read whole, and one past it is over, however it comes, its caller reading
/// the answer whole and never a reset.
///
/// Scenario: a listener whose bound on a body is 1 KiB, called with bodies of 1,024 bytes, 1,025,
/// 2,048 and 1,025 in chunks with no length declared; each sent whole before its answer is read.
///
/// Expected behavior:
/// - the first is answered its 1,024 bytes;
/// - each other is over.
#[test]
fn a_body_is_whole_at_its_bound_and_over_past_it() {
    let listening = Listening::start(QUICK);

    let answers = [1_024, 1_025, 2_048].map(|size| listening.call("/whole", &vec![b'a'; size]));
    let mut chunked = listening
        .opened(b"POST /whole HTTP/1.1\r\nhost: here\r\ntransfer-encoding: chunked\r\n\r\n");
    write!(chunked, "401\r\n{}\r\n0\r\n\r\n", "a".repeat(1_025)).unwrap();

    assert_eq!(answers, ["200 1024", "413 over", "413 over"]);
    assert_eq!(read(&mut chunked), "413 over");
}

/// A body that declares more than twice its bound is over at once, unread.
///
/// Scenario: a listener whose bound on a body is 1 KiB, called with a head that declares 2,049 bytes
/// and no byte of them.
///
/// Expected behavior:
/// - it is answered that it is over, its body never waited for, where a body that does not come is
///   cut off with no answer.
#[test]
fn a_body_that_declares_past_twice_its_bound_is_over_unread() {
    let listening = Listening::start(QUICK);
    let mut declared =
        listening.opened(b"POST /whole HTTP/1.1\r\nhost: here\r\ncontent-length: 2049\r\n\r\n");

    assert_eq!(read(&mut declared), "413 over");
}

/// The body of a call refused for its head is read off before the refusal, so that its caller reads
/// the refusal and never a reset, however often it calls.
///
/// Scenario: a listener whose bound on a body is 64 KiB, called forty times, each on a connection of
/// its own, at a path refused unread, with a body of 100 KiB, more than hyper reads with a head,
/// written whole before the answer is read.
///
/// Expected behavior:
/// - each of the forty is answered the refusal whole.
#[test]
fn a_refused_call_s_body_is_read_off_and_its_answer_comes_whole() {
    let bounds = Bounds {
        body: 65_536,
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let body = vec![b'a'; 102_400];

    let answers: Vec<String> = (0..40).map(|_| listening.call("/off", &body)).collect();

    assert_eq!(answers, vec!["400 refused"; 40]);
}
