// SPDX-License-Identifier: Apache-2.0
//! The bound on a body, the wire's `BODY_BOUND`: a call within it is sent, and one past it is
//! withheld before anything is sent, since the server would refuse it and might be read as a
//! reset; an act withheld so is sure not to be recorded, and a retry as unsure as it was. And the
//! bound on a token, `Client::LONGEST_TOKEN`: a client of a token past it is refused at its making,
//! so that no call carries a head the server answers 431, which would leave an act unsure.

use munus_client::{Class, Client, Retry, Unsendable, Withheld};
use serde_json::json;
use wire::{BODY_BOUND, MadeAs, Pull, Read, Receipt, Signal, Text, Thing};

use crate::given::{act, bo, client, principal, receipt, sent, space, written};
use crate::scripted::{Scripted, Step};

/// The act `s1`, written in `length` bytes, whose content is `filler` again and again, then as
/// many `x`s as the bytes left need.
fn of_length(length: usize, filler: &str) -> wire::Act {
    let left = length - written(&sent(json!(""))).len();
    let text = format!(
        "{}{}",
        filler.repeat(left / filler.len()),
        "x".repeat(left % filler.len())
    );
    sent(json!(text))
}

/// An act written in the bound's bytes is sent, and one a byte past it is withheld, sure not to be
/// recorded, whether its characters are of one byte or of more.
///
/// Scenario: a scripted server that answers each act with the receipt the plane makes of it. For
/// each of two contents, one of `x`s and one of `é` and `💬`, of two bytes and four, the client
/// sends `s1` with that content made long enough for the act to be `BODY_BOUND` bytes as the wire
/// writes it, the most a server takes; then `s1` with a content one byte longer.
///
/// Expected behavior:
/// - for the content of more bytes than characters, the act one byte past the bound holds fewer
///   characters than the bound, so only a count of bytes withholds it;
/// - the first act of each is answered with its receipt, and the server heard its `BODY_BOUND`
///   bytes;
/// - the second of each is withheld as too large, with no retry: nothing was sent, so it is not
///   recorded;
/// - the server heard nothing more.
#[test]
fn an_act_in_the_bound_s_bytes_is_sent_and_one_a_byte_past_it_is_withheld() {
    let server = Scripted::start(vec![Step::Receipt]);

    for filler in ["x", "é💬"] {
        let (within, past) = (
            of_length(BODY_BOUND, filler),
            of_length(BODY_BOUND + 1, filler),
        );

        let sent_within = client(server.address()).act(&space(), &within);
        let heard = server.heard();
        let withheld = client(server.address()).act(&space(), &past).unwrap_err();

        let past_written = written(&past);
        assert_eq!(past_written.len(), BODY_BOUND + 1, "{filler}");
        if filler.len() > 1 {
            assert!(past_written.chars().count() < BODY_BOUND, "{filler}");
        }
        assert_eq!(sent_within, Ok(Receipt::new(&within).unwrap()), "{filler}");
        assert_eq!(heard.body.len(), BODY_BOUND, "{filler}");
        assert_eq!(
            (withheld.class(), withheld.retry()),
            (&Class::Withheld(Withheld::TooLarge), None),
            "{filler}"
        );
        assert_eq!(server.rest(), [], "{filler}");
    }
}

/// A retry whose act is past the bound is withheld, and as unsure as it was.
///
/// Scenario: the text of a retry of `s1` by `ana`, to a scripted server that would answer with
/// the act's receipt, whose act is a byte past `BODY_BOUND`, as a retry written by a client that
/// did not hold the bound would be; a client of that server, as `ana`, sends it again.
///
/// Expected behavior:
/// - it is withheld as too large, and hands the same retry back: it may have landed before;
/// - the server heard nothing.
#[test]
fn a_retry_whose_act_is_past_the_bound_is_withheld_and_as_unsure_as_it_was() {
    let server = Scripted::start(vec![Step::Receipt]);
    let text = json!({
        "server": format!("http://{}", server.address()),
        "principal": principal().as_str(),
        "space": space().as_str(),
        "id": "s1",
        "body": written(&of_length(BODY_BOUND + 1, "x")),
    });
    let retry: Retry = serde_json::from_value(text).unwrap();

    let withheld = client(server.address()).again(&retry).unwrap_err();

    assert_eq!(
        (withheld.class(), withheld.retry()),
        (&Class::Withheld(Withheld::TooLarge), Some(&retry))
    );
    assert_eq!(server.rest(), []);
}

/// A signal, a read and a wait past the bound are each withheld, and nothing is sent.
///
/// Scenario: a scripted server that would answer 200; the client sends a pull of a task whose id
/// is `BODY_BOUND` bytes, a read of that task, and a wait of a second on it.
///
/// Expected behavior:
/// - each is withheld as too large, with no retry;
/// - the server heard nothing.
#[test]
fn a_signal_a_read_and_a_wait_past_the_bound_are_each_withheld() {
    let server = Scripted::start(vec![Step::Answer(200, "{}".to_owned())]);
    let task = Text::new(&"t".repeat(BODY_BOUND)).unwrap();
    let pull = Signal::Pull(Pull::new(
        bo(),
        Text::new("u1").unwrap(),
        vec![task.clone()],
    ));
    let read = Read::new(MadeAs::Seat(bo().seat), Thing::Task(task));
    let client = client(server.address());

    let failures = [
        client.signal(&space(), &pull).unwrap_err(),
        client.read(&space(), &read).unwrap_err(),
        client.wait(&space(), &read, 1).unwrap_err(),
    ];

    for failure in &failures {
        assert_eq!(
            (failure.class(), failure.retry()),
            (&Class::Withheld(Withheld::TooLarge), None)
        );
    }
    assert_eq!(server.rest(), []);
}

/// A token of the bound's bytes, 8192, is sent whole, and a client of one a byte past it is
/// refused at its making, as the command line refuses such a credential before it sends.
///
/// Scenario: a scripted server that answers the act `a1` with its receipt; a client of a token of
/// `Client::LONGEST_TOKEN` bytes, as `ana`, sends it; then a client of a token one byte longer is
/// made, as `ana` and as an issuer's.
///
/// Expected behavior:
/// - the bound is 8192 bytes, so that no token the server reads is refused for its length;
/// - the act is answered with its receipt, and the server heard the whole token after `Bearer`;
/// - each longer one is refused `Unsendable::LongToken`, which says the bound, and nothing more is
///   heard.
#[test]
fn a_token_of_the_bound_s_bytes_is_sent_and_a_client_of_one_past_it_is_refused() {
    let server = Scripted::start(vec![Step::Receipt]);
    let token = "t".repeat(Client::LONGEST_TOKEN);
    let longer = format!("{token}t");

    let sent = Client::new(server.address(), &token, &principal())
        .unwrap()
        .act(&space(), &act());
    let heard = server.heard();
    let made = Client::new(server.address(), &longer, &principal()).map(|_| ());
    let issued = Client::issued(server.address(), &longer).map(|_| ());

    assert_eq!(Client::LONGEST_TOKEN, 8192);
    assert_eq!(sent, Ok(receipt()));
    let authorization = heard
        .headers
        .iter()
        .find(|(name, _)| name == "authorization");
    assert_eq!(
        authorization.map(|(_, value)| value.len()),
        Some("Bearer ".len() + token.len())
    );
    assert_eq!(
        (made, issued),
        (Err(Unsendable::LongToken), Err(Unsendable::LongToken))
    );
    assert!(Unsendable::LongToken.to_string().contains("8192 bytes"));
    assert_eq!(server.rest(), []);
}
