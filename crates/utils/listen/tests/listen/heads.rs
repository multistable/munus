// SPDX-License-Identifier: Apache-2.0
//! What a head says: the host it names, each value of a header, and the text of its path.

use hyper::Request;
use munus_listen::{decoded, named, names, values};

/// The names a test's listener goes by.
const HERE: [&str; 2] = ["here", "127.0.0.1"];

/// A call names the listener where its one `Host` does, and its address too where it gives one in
/// full.
///
/// Scenario: calls with a `Host` of ours, with it in capitals, with a port, none, two, and another's;
/// and calls whose address is written in full, each with both of ours, or one of another's.
///
/// Expected behavior:
/// - only a call whose every name is ours names the listener.
#[test]
fn a_call_names_the_listener_by_every_name_it_gives() {
    let names_us = |address: &str, hosts: &[&str]| {
        let call = (hosts.iter())
            .fold(Request::builder().uri(address), |call, host| {
                call.header("host", *host)
            })
            .body(())
            .unwrap();
        names(&call.into_parts().0, |host| named(host, &HERE))
    };

    let ours = [
        names_us("/", &["here"]),
        names_us("/", &["HERE"]),
        names_us("/", &["127.0.0.1:80"]),
        names_us("http://here:80/", &["here"]),
    ];
    let not_ours = [
        names_us("/", &[]),
        names_us("/", &["here", "here"]),
        names_us("/", &["there"]),
        names_us("/", &["here:"]),
        names_us("/", &["here.there"]),
        names_us("http://there/", &["here"]),
        names_us("http://here/", &["there"]),
    ];

    assert_eq!(ours, [true; 4]);
    assert_eq!(not_ours, [false; 7]);
}

/// Each value of a header is read as it came, so that its user judges one given twice, and one that
/// is no text.
///
/// Scenario: a head with `who` given twice, the second time in bytes that are no UTF-8, and with
/// another header.
///
/// Expected behavior:
/// - `who` has both values, in their order, whatever case it is asked in;
/// - a header the head does not hold has none.
#[test]
fn each_value_of_a_header_is_read_as_it_came() {
    let call = Request::builder()
        .header("who", "ana")
        .header("other", "x")
        .header(
            "who",
            hyper::header::HeaderValue::from_bytes(b"\xff").unwrap(),
        )
        .body(())
        .unwrap();

    let who = values(call.headers(), "WHO");

    assert_eq!(who, [b"ana".to_vec(), b"\xff".to_vec()]);
    assert_eq!(values(call.headers(), "none"), Vec::<Vec<u8>>::new());
}

/// A segment of a path is the text its escapes write, and none where one is broken.
///
/// Scenario: segments with no escape, with escapes of a space, of a `/`, and of a letter past ASCII;
/// and segments with an escape cut short, of digits that are none, and of bytes that are no UTF-8.
///
/// Expected behavior:
/// - each of the first is its text;
/// - each of the others is none.
#[test]
fn a_segment_is_the_text_its_escapes_write() {
    let texts = ["dev", "a%20b", "a%2Fb", "ana%C3%AFs"].map(decoded);
    let none = ["a%2", "a%", "a%zz", "%FF"].map(decoded);

    let texts = texts.map(Option::unwrap);
    assert_eq!(texts, ["dev", "a b", "a/b", "anaïs"]);
    assert_eq!(none, [None, None, None, None]);
}
