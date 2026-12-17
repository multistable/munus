// SPDX-License-Identifier: Apache-2.0
//! What the tests give the client and its scripted server: the token and the principal, a client
//! that pauses briefly between attempts, and one value of the wire for each call and each answer,
//! the answers written as the wire's fixtures write them.

use std::net::SocketAddr;
use std::num::NonZeroU32;
use std::time::Duration;

use munus_client::{Class, Client, Failure};
use serde_json::{Value, json};
use wire::{
    Act, ActName, AgentSeat, Content, MadeAs, Problem, Pull, Read, Receipt, Refusal, Signal, Text,
    Thing,
};

/// The development token the client calls with.
pub const TOKEN: &str = "dev_0123456789abcdef0123456789abcdef";

/// What a read of a task in its waiting position sees, a line of the wire's fixtures.
pub const SEEN: &str = r#"{"task":{"position":"waiting","unattended":true}}"#;

/// What a pull into the turn `u1` is answered with, a line of the wire's fixtures.
pub const SIGNALLED: &str = r#"{"pull":{"turn":"u1","shown":[{"task":"t1","message":{"author":"agent/ana","kind":"post"}}]}}"#;

/// What a wait on a task that has ended answers, a line of the wire's fixtures.
pub const WAITED: &str = r#"{"waited":"ended","seen":[{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false}}]}"#;

/// The problem of the limit for a pair, with the rule that refused, a line of the wire's fixtures.
pub const PAIR: &str = r#"{"type":"https://github.com/multistable/munus/blob/main/docs/reasons/pair.md","status":409,"title":"A message would pass the limit on exchanges between two parties.","code":"refused","reason":"pair","details":{},"fix":"Send again once the window holds fewer exchanges, or end the loop; the space's owner may set another limit for a pair.","rule":"limit for a pair"}"#;

/// The problem of an id under which another act is recorded, with its details, a line of the wire's fixtures.
pub const ID_CONFLICT: &str = r#"{"type":"https://github.com/multistable/munus/blob/main/docs/reasons/id_conflict.md","status":409,"title":"Another act of the author is recorded under the act's id.","code":"refused","reason":"id_conflict","details":{"recorded":"t1"},"fix":"Make each act under an id of its own, and send a retry exactly as the act was first sent."}"#;

/// The space every call is made in.
pub fn space() -> Text {
    Text::new("dev").unwrap()
}

/// The principal every call is made by.
pub fn principal() -> Text {
    Text::new("ana").unwrap()
}

/// The seat `agent/bo`, the session's own where one is seated.
pub fn bo() -> AgentSeat {
    AgentSeat::new(Text::new("agent/bo").unwrap())
}

/// A client of `server` that pauses at most a millisecond between attempts, doubling to four.
pub fn client(server: SocketAddr) -> Client {
    Client::new(server, TOKEN, &principal())
        .unwrap()
        .backoff(Duration::from_millis(1), Duration::from_millis(4))
}

/// The act `a1`, an attend made as `agent/bo`.
pub fn act() -> Act {
    Act::new(
        Text::new("a1").unwrap(),
        ActName::Attend,
        MadeAs::Seat(bo().seat),
    )
}

/// A message's content as an agent writes one: a text with letters past ASCII, numbers whole and
/// not, and an object within it.
pub fn said() -> Value {
    json!({"text": "A quote for the fleet, please: é, 💬.", "lines": [1, 2.5, -3], "by": {"day": "friday"}})
}

/// The act `s1`, a send made as `agent/bo` that states the seat it is to, `agent/cy`, and its
/// deadline, and carries `content`.
pub fn sent(content: Value) -> Act {
    let mut act = Act::new(
        Text::new("s1").unwrap(),
        ActName::Send,
        MadeAs::Seat(bo().seat),
    );
    act.declared = vec![json!("agent/cy"), json!(["deadline", "1209600"])];
    act.content = Some(Content::new(content));
    act
}

/// The receipt of `act()`, as the wire makes it.
pub fn receipt() -> Receipt {
    Receipt::new(&act()).unwrap()
}

/// A pull into the turn `u1` of the task `t1`, made as `agent/bo`.
pub fn pull() -> Signal {
    Signal::Pull(Pull::new(
        bo(),
        Text::new("u1").unwrap(),
        vec![Text::new("t1").unwrap()],
    ))
}

/// A read of the task `t1`, made as `agent/bo`.
pub fn read() -> Read {
    Read::new(
        MadeAs::Seat(bo().seat),
        Thing::Task(Text::new("t1").unwrap()),
    )
}

/// The problem of a wait the server did not hold, `busy`, answered with 503.
pub fn busy() -> String {
    written(&Problem::new(Refusal::busy(), 503, None).unwrap())
}

/// The problem of a call that could not finish, which the same call may meet no longer, answered with 503.
pub fn transient() -> String {
    written(&Problem::new(Refusal::timed_out(), 503, None).unwrap())
}

/// `value` written as JSON, as the server writes an answer.
pub fn written(value: &impl serde::Serialize) -> String {
    serde_json::to_string(value).unwrap()
}

/// `line` read as the shape `T`, as the client reads an answer.
pub fn shape<T: serde::de::DeserializeOwned>(line: &str) -> T {
    serde_json::from_str(line).unwrap()
}

/// A client of `server` that makes one attempt of each call.
pub fn once(server: SocketAddr) -> Client {
    client(server).attempts(NonZeroU32::MIN)
}

/// The class of the failure of each of `client`'s four calls, in the order act, signal, read,
/// wait, and whether each handed back a retry.
pub fn classes(client: &Client) -> Vec<(Class, bool)> {
    let failures: [Failure; 4] = [
        client.act(&space(), &act()).unwrap_err(),
        client.signal(&space(), &pull()).unwrap_err(),
        client.read(&space(), &read()).unwrap_err(),
        client.wait(&space(), &read(), 0).unwrap_err(),
    ];
    failures
        .into_iter()
        .map(|failure| (failure.class().clone(), failure.retry().is_some()))
        .collect()
}
