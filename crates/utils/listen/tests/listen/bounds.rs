// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller holds: the connections at once, the time of a head and of a body, and
//! the time an answer waits to be read.

use std::io::Read as _;
use std::net::TcpStream;
use std::sync::mpsc::channel;
use std::time::Duration;

use munus_listen::Bounds;

use crate::scripted::{LONG, Listening, QUICK, bytes, read};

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

/// Waits for `pause`, on a channel no one sends on.
fn paced(pause: Duration) {
    let (_pace, paced) = channel::<()>();
    let _paced = paced.recv_timeout(pause);
}

/// Returns how many bytes come on `stream` before it closes, its answer whole or cut short.
fn came(stream: &mut TcpStream) -> usize {
    let mut bytes = Vec::new();
    let _ended = stream.read_to_end(&mut bytes);
    bytes.len()
}

/// Callers that stop reading their answers hold no other up: the place of each is freed once its
/// answer has waited its time to be read, and the answer is cut short.
///
/// Scenario: a listener of two connections, whose bound on an answer's wait to be read is a
/// quarter of a second. Two callers each ask for an answer of 16 MiB and read nothing. Then two
/// more callers each ask for a stream, which says `one` and stays open; and once both have an
/// answer, the first two read what came.
///
/// Expected behavior:
/// - both streams begin within the three seconds a test waits, open at once: the place of each of
///   the first two was freed;
/// - each of the first two reads less than its whole answer, its connection closed.
#[test]
fn callers_that_stop_reading_their_answers_hold_no_other_up() {
    let bounds = Bounds {
        connections: 2,
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let mut stopped = [(); 2].map(|()| listening.opened(&bytes("/long", b"")));

    let mut streams = [(); 2].map(|()| listening.opened(&bytes("/stream", b"")));
    let began = (streams.each_mut()).map(|stream| stream.read(&mut [0_u8; 1]).ok());
    let came = stopped.each_mut().map(came);

    assert_eq!(began, [Some(1); 2]);
    assert!(came.iter().all(|bytes| *bytes < LONG), "{came:?}");
}

/// A caller that goes on reading its answer, a little at a time, is answered whole: the bound is on
/// a stall, not on the answer.
///
/// Scenario: a listener whose bound on an answer's wait to be read is half a second. One caller
/// asks for an answer of 16 MiB and reads 128 KiB of it fifteen times, a tenth of a second between
/// two: within the bound, more than gives room back to the connection, and less than has to go
/// before Linux says that it may be written. Then it reads the rest at once.
///
/// Expected behavior:
/// - the answer comes whole, though it took three times the bound.
#[test]
fn a_caller_that_reads_its_answer_slowly_is_answered_whole() {
    let bounds = Bounds {
        stall_time: Duration::from_millis(500),
        ..QUICK
    };
    let listening = Listening::start(bounds);
    let mut slow = listening.opened(&bytes("/long", b""));

    let mut part = vec![0_u8; 128 * 1_024];
    for read in 0..15 {
        assert!(
            slow.read_exact(&mut part).is_ok(),
            "cut short after {read} reads"
        );
        paced(Duration::from_millis(100));
    }
    let rest = read(&mut slow);

    assert!(
        rest.len() >= LONG - 15 * part.len() - 1_024,
        "{}",
        rest.len()
    );
}

/// An answer held open with nothing to send is no stall: it goes on past the bound, and what is
/// said later comes.
///
/// Scenario: a listener whose bound on an answer's wait to be read is a quarter of a second. A
/// caller asks for a stream, which says `one` at once; half a second passes; then the test lets
/// the stream say `two` and end.
///
/// Expected behavior:
/// - the caller reads both, to the stream's end.
#[test]
fn an_answer_held_open_with_nothing_to_send_is_not_cut_off() {
    let listening = Listening::start(QUICK);
    let mut stream = listening.opened(&bytes("/stream", b""));

    paced(Duration::from_millis(500));
    listening.let_go();
    let came = read(&mut stream);

    assert_eq!(came, "200 3\r\none\r\n3\r\ntwo\r\n0");
}
