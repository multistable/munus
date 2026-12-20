// SPDX-License-Identifier: Apache-2.0
//! A send's deadline, asked by munus's send extension, through the built program over its own
//! ledger: each form of it, as the machine takes it, and one on a send that joins, refused.

use std::io::Write as _;
use std::net::{SocketAddr, TcpStream};

use serde_json::{Value, json};

use super::sends::{at, sending};
use super::{BO, GUESTS, answer};
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// The address of munus's send extension.
const SEND: &str = "https://w3id.org/munus/a2a/send/v1";

/// The address of munus's custody extension.
const CUSTODY: &str = "https://w3id.org/munus/a2a/custody/v1";

/// What ana is answered over JSON-RPC at bo's address for `method` with `params`, naming send and
/// custody.
fn named((address, token): &(SocketAddr, String), method: &str, params: &Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let call = format!(
        "POST {BO} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {token}\r\nmunus-principal: ana\r\na2a-version: 1.0\r\na2a-extensions: {SEND}, {CUSTODY}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
        body.len()
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    answer(&mut stream).1
}

/// The request of ana's message `id`, answered at once, asking the deadline `deadline`.
fn by(id: &str, deadline: &str) -> Value {
    let mut request = sending(id, &format!("what is {id}?"));
    request["metadata"] = json!({ SEND: { "deadline": deadline } });
    request
}

/// Each form of a send's deadline reaches the machine as the act's, and the task keeps it; one on
/// a send that joins is refused at the edge; one changed under an id already used is refused.
///
/// Scenario: `munus serve` in development, bo registered; ana, naming send and custody, sends
/// `m1` with a deadline in 2000, `m2` with the last instant RFC 3339 writes, `m3` with one in
/// 2030, then `m3` again with one in 2031, and `m4`, joining `task-3`, with one in 2030; each task
/// read back.
///
/// Expected behavior:
/// - `m1`'s task opens with its deadline, and reads closed, its ending `expired`;
/// - `m2`'s and `m3`'s tasks wait with the deadlines asked, to the second;
/// - `m3` again is refused `-32602` as another act under its id, and `task-3` keeps 2030;
/// - `m4` is refused `-32602`, naming send's deadline and saying that the task's stands.
#[test]
fn each_form_of_a_send_s_deadline_is_taken_as_the_machine_takes_it() {
    let running = Running::start(&["--port", "0"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    let at = at(&running);
    let custody = |task: &str| {
        let read = named(&at, "GetTask", &json!({ "id": task }));
        read["result"]["metadata"][CUSTODY].clone()
    };
    let opened = |id: &str, deadline: &str| {
        let sent = named(&at, "SendMessage", &by(id, deadline));
        sent["result"]["task"]["id"].as_str().unwrap().to_owned()
    };

    let past = opened("m1", "2000-01-01T00:00:00Z");
    let last = opened("m2", "9999-12-31T23:59:59Z");
    let later = opened("m3", "2030-01-01T00:00:00Z");
    let again = named(&at, "SendMessage", &by("m3", "2031-01-01T00:00:00Z"));
    let mut joining = by("m4", "2030-01-01T00:00:00Z");
    joining["message"]["taskId"] = json!(later);
    let joined = named(&at, "SendMessage", &joining);

    assert_eq!(
        custody(&past),
        json!({ "position": "closed", "ending": "expired", "deadline": "2000-01-01T00:00:00Z" })
    );
    assert_eq!(
        custody(&last),
        json!({ "position": "waiting", "deadline": "9999-12-31T23:59:59Z" })
    );
    assert_eq!(
        custody(&later),
        json!({ "position": "waiting", "deadline": "2030-01-01T00:00:00Z" })
    );
    assert_eq!(again["error"]["code"], -32602, "{again}");
    assert_eq!(
        again["error"]["data"][0]["reason"], "ID_CONFLICT",
        "{again}"
    );
    let violation = &joined["error"]["data"][0]["fieldViolations"][0];
    assert_eq!(joined["error"]["code"], -32602, "{joined}");
    assert_eq!(violation["field"], format!("metadata.{SEND}.deadline"));
    assert!(
        violation["description"]
            .as_str()
            .unwrap()
            .contains("the task's stands"),
        "{joined}"
    );
}
