// SPDX-License-Identifier: Apache-2.0
//! A start of the built program in memory and on a directory: its ready line names the address
//! it listens on, which answers, and takes a body up to the wire's bound; a start at a port
//! that is taken prints its one refusal; a start with no data directory is found by its port
//! (`found`); a start with a charter (`charter`), and when
//! a space is closed to a start at a new role (`closed`); what a started
//! server's log says of its ledger (`landed`), and of an act its plane refused (`refused`); the
//! operator's read of a space's health (`health`), and of its metrics (`metrics`); `munus doctor`
//! against it (`doctor`); the page's waiting pair against the doctor's `waiting` (`judged`); and
//! the chart's alerts against the page and the doctor's bounds (`alerted`).

mod alerted;
mod charter;
mod closed;
pub(crate) mod doctor;
mod found;
mod health;
mod judged;
mod landed;
pub mod limits;
mod metrics;
mod refused;

use std::io::{Read as _, Write as _};
use std::net::TcpStream;

use super::missing;
use super::running::Running;

/// Returns the answer to `head`, then `body`, sent whole to the address `running`'s ready line
/// names, `PORT` in `head` written as its port.
fn answered(running: &Running, head: &str, body: &[u8]) -> String {
    let address = running.address();
    let mut stream = TcpStream::connect(address).unwrap();
    let head = head.replace("PORT", &address.port().to_string());
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// Returns the status line of `GET /livez` at the address `ready` names.
fn healthy(running: &Running) -> String {
    let head = "GET /livez HTTP/1.1\r\nhost: 127.0.0.1:PORT\r\n\r\n";
    let answer = answered(running, head, b"");
    answer.lines().next().unwrap_or_default().to_owned()
}

/// A start in memory, and one on a directory, each come to listen at the address its ready line
/// names, a port the system chose.
///
/// Scenario: the built program started with `--port 0`, in memory; and with `--data` naming a
/// directory of the test's own where nothing is. Each is asked `GET /livez` at the address its
/// ready line names, as soon as the line is read.
///
/// Expected behavior:
/// - the first ready line says the storage `memory`, the second `directory` with the data given,
///   each the mode `development`, the space `dev`, the owner `owner` and the clock `system`;
/// - neither port is `0`, and the two differ;
/// - each answers `HTTP/1.1 200 OK`;
/// - the second's token is the one its directory's file `token` keeps.
#[test]
fn a_start_in_memory_and_one_on_a_directory_listen_where_their_ready_lines_say() {
    let data = missing("munus-started");
    let in_memory = Running::start(&["--port", "0"]);
    let on_directory = Running::start(&["--port", "0", "--data", data.to_str().unwrap()]);

    let health = [healthy(&in_memory), healthy(&on_directory)];
    let (memory, directory) = (in_memory.ready().unwrap(), on_directory.ready().unwrap());

    assert_eq!(
        [&memory["storage"], &directory["storage"]],
        ["memory", "directory"]
    );
    assert_eq!(directory["data"], data.to_str().unwrap());
    for ready in [&memory, &directory] {
        assert_eq!(
            [
                &ready["mode"],
                &ready["space"],
                &ready["owner"],
                &ready["clock"]
            ],
            ["development", "dev", "owner", "system"]
        );
    }
    let ports = [in_memory.address().port(), on_directory.address().port()];
    assert!(
        ports[0] != 0 && ports[1] != 0 && ports[0] != ports[1],
        "{ports:?}"
    );
    assert_eq!(health, ["HTTP/1.1 200 OK", "HTTP/1.1 200 OK"]);
    let kept = std::fs::read_to_string(data.join("token")).unwrap();
    assert_eq!(directory["token"].as_str(), Some(kept.trim_end()));
}

/// A start at a port another server listens on prints its one refusal, `port_taken`, whose fix
/// names another port and whose note says what the start met, and listens nowhere.
///
/// Scenario: a server started in memory at a port the system chose; then a second start at that
/// same port.
///
/// Expected behavior:
/// - the second prints one line, `ok: false`, the refusal `port_taken` with the arguments it
///   was given and the setting of that port, `listen.port`, and exits `1`;
/// - its fix, asserted whole, starts again at another port or `0`, and its one next action is
///   `munus serve --help`;
/// - its standard error is the one note that it did not start, since another program listens at
///   that port, with the change.
#[test]
fn a_start_at_a_port_that_is_taken_prints_its_one_refusal() {
    let first = Running::start(&["--port", "0"]);
    let port = first.address().port().to_string();

    let mut second = Running::start(&["--port", &port]);
    let status = second.ended();
    let printed = second.out_once(|_| false);

    let line: serde_json::Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(printed.lines().count(), 1, "{printed}");
    assert_eq!(
        (&line["ok"], &line["command"], &line["error"]["reason"]),
        (&false.into(), &"serve".into(), &"port_taken".into())
    );
    assert_eq!(
        line["error"]["details"],
        serde_json::json!({ "setting": "listen.port" })
    );
    assert_eq!(
        line["args"],
        serde_json::json!({ "port": first.address().port() })
    );
    assert_eq!(
        (&line["fix"], &line["next_actions"]),
        (
            &"Start again naming another port in the setting that `setting` names, `listen.port`, which `--port` gives, or `a2a.port`, or `0` there for one that the system chooses, which `server.ready` then gives.".into(),
            &serde_json::json!([{ "command": "munus serve --help", "description": "Show the form and the options that `serve` takes" }])
        )
    );
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    assert_eq!(
        second.err(),
        "note: `munus serve` did not start: another program listens at the port that the start names, on the address it listens on: stop it, or name another port with `--port`, `0` for one the system chooses.\n"
    );
}

/// The program's server takes a body up to the wire's bound, `munus_wire::BODY_BOUND`, and
/// refuses one byte more, so that what the client withholds and what the server refuses are one
/// bound.
///
/// Scenario: a server of the built program in memory. The owner posts to `acts` a body of
/// exactly `BODY_BOUND` bytes, a JSON object padded with spaces that is no act; then one of a byte
/// more.
///
/// Expected behavior:
/// - the first is read whole, and answered 400 `malformed`;
/// - the second is answered 413 `too_large`, its `bound` the wire's.
#[test]
fn the_program_s_server_takes_a_body_up_to_the_wire_s_bound() {
    let running = Running::start(&["--port", "0"]);
    let token = running.ready().unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let posted = |length: usize| {
        let mut body = br#"{"padded":true}"#.to_vec();
        body.resize(length, b' ');
        let head = format!(
            "POST /v1/spaces/dev/acts HTTP/1.1\r\nhost: 127.0.0.1:PORT\r\nauthorization: Bearer {token}\r\nmunus-principal: owner\r\ncontent-type: application/json\r\ncontent-length: {length}\r\n\r\n"
        );
        let answer = answered(&running, &head, &body);
        let (status, problem) = answer.split_once("\r\n\r\n").unwrap();
        let problem: serde_json::Value = serde_json::from_str(problem).unwrap();
        (status.lines().next().unwrap().to_owned(), problem)
    };

    let whole = posted(wire::BODY_BOUND);
    let past = posted(wire::BODY_BOUND + 1);

    assert_eq!(
        (whole.0.as_str(), &whole.1["reason"]),
        ("HTTP/1.1 400 Bad Request", &"malformed".into())
    );
    assert_eq!(
        (past.0.as_str(), &past.1["reason"]),
        ("HTTP/1.1 413 Payload Too Large", &"too_large".into())
    );
    assert_eq!(past.1["details"]["bound"], wire::BODY_BOUND.to_string());
}
