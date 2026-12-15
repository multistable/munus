// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller holds: the connections at once, and the time of a head and of a body.

use std::io::Read as _;
use std::time::Duration;

use munus_listen::Bounds;

use crate::scripted::{Listening, QUICK, bytes, read};

/// Past the bound on connections a caller waits for a slot, and is answered once one closes.
///
/// Scenario: a listener of two connections, both held by calls that the test lets go; then a third
/// call is sent whole, and a tenth of a second passes. The first is let go.
///
/// Expected behavior:
/// - nothing is answered to the third call while both are held;
/// - the first held call is answered, and the third then, the second still held.
#[test]
fn a_caller_past_the_bound_waits_for_a_slot() {
    let bounds = Bounds {
        connections: 2,
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let mut held = [bytes("/held", b""), bytes("/held", b"")].map(|call| {
        let stream = listening.opened(&call);
        listening.holds();
        stream
    });
    let mut third = listening.opened(&bytes("/phase", b""));
    let patient = third.read_timeout().unwrap();
    third
        .set_read_timeout(Some(Duration::from_millis(100)))
        .unwrap();
    let early = third.read(&mut [0_u8; 1]);
    third.set_read_timeout(patient).unwrap();

    listening.let_go();
    let first = read(&mut held[0]);
    let answered = read(&mut third);

    assert!(early.is_err(), "the third was answered: {early:?}");
    assert_eq!(first, "200 let go");
    assert_eq!(answered, "200 Serving");
}

/// A head or a body that does not come whole in its time is cut off with no answer, and another
/// caller is served meanwhile.
///
/// Scenario: a listener whose bounds on a head's and a body's time are a quarter of a second. One
/// caller sends half a head and stops; another sends a whole head declaring 40 bytes of body and
/// sends 10; another's call comes whole.
///
/// Expected behavior:
/// - the whole call is answered;
/// - each slow caller's connection is closed with no answer.
#[test]
fn a_slow_head_and_a_slow_body_are_cut_off() {
    let listening = Listening::start(QUICK);
    let mut slow_head = listening.opened(b"POST /whole HTTP/1.1\r\nhost: he");
    let call = bytes("/whole", &[b'a'; 40]);
    let mut slow_body = listening.opened(&call[..call.len() - 30]);

    let answered = listening.call("/whole", b"whole");
    let cut = [read(&mut slow_head), read(&mut slow_body)];

    assert_eq!(answered, "200 5");
    assert_eq!(cut, ["", ""]);
}
