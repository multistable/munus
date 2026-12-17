// SPDX-License-Identifier: Apache-2.0
//! A2A served by the built program, beside the API, in `sends`, a message sent over it, and in
//! `streams`, a task's changes streamed: a task in each state a call can bring it to,
//! as a client of A2A reads it; a port that is taken, refused where a setting named it and giving way
//! where none did; one signal that drains both ports; and production, which serves it
//! only where its address is named.

use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;

use serde_json::{Value, json};
use wire::{Read, Signal};

mod deadlines;
mod drains;
pub mod lists;
pub mod sends;
pub mod streams;

use crate::serve::drain::eventually;
use crate::serve::held::moved;
use crate::serve::running::{RULE, Running, WITHIN, act, dev, registration};

/// The agent bo, as A2A names it.
pub const BO: &str = "/a2a/dev/agent/bo";

/// The owner's `rule` of the role that development's A2A callers act under.
pub const GUESTS: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["a2a",["eligible","any"],["scope","key"]]}"#;

/// The registration of `guest`, who calls over A2A with the token alone, at `a2a/guest`.
const GUEST: &str =
    r#"{"id":"g0","act":"take","as":{"seat":"a2a/guest"},"declared":["a2a/guest"]}"#;

/// The address that `server.ready` gives for A2A.
pub fn a2a(running: &Running) -> SocketAddr {
    let ready = running.ready().unwrap();
    let base = ready["a2a"].as_str().unwrap();
    base.strip_prefix("http://").unwrap().parse().unwrap()
}

/// The head of `GET path` on A2A's port of `running`, with its token, as A2A 1.0.
fn head(running: &Running, path: &str) -> String {
    let token = running.ready().unwrap()["token"].clone();
    format!(
        "GET {path} HTTP/1.1\r\nhost: localhost\r\nauthorization: Bearer {}\r\na2a-version: 1.0\r\n",
        token.as_str().unwrap()
    )
}

/// What `GET path` is answered on A2A's port of `running`: its status, and its body.
fn got(running: &Running, path: &str) -> (u16, Value) {
    let mut stream = TcpStream::connect(a2a(running)).unwrap();
    let call = format!("{}\r\n", head(running, path));
    stream.write_all(call.as_bytes()).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    answer(&mut stream)
}

/// The answer that comes on `stream`, until the server closes it: its status, and its body.
pub fn answer(stream: &mut TcpStream) -> (u16, Value) {
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, serde_json::from_str(body).unwrap_or_default())
}

/// A server on the held clock where the owner declared both roles, and bo and the guest registered.
fn peopled() -> Running {
    let running = Running::start(&["--port", "0", "--clock", "held"]);
    for rule in [RULE, GUESTS] {
        running.client("owner").act(&dev(), &act(rule)).unwrap();
    }
    running
        .client("bo")
        .act(&dev(), &registration("bo"))
        .unwrap();
    running.client("guest").act(&dev(), &act(GUEST)).unwrap();
    running
}

/// The act `act` of bo's on `task-<n>`, under the id `<act>-<n>`, with what `more` declares, and
/// `content` where it says any.
fn bo_s(act: &str, n: usize, more: &str, content: &str) -> String {
    format!(
        r#"{{"id":"{act}-{n}","act":"{act}","as":{{"seat":"agent/bo"}},"declared":[{more}["task","task-{n}"]]{content}}}"#
    )
}

/// Brings twelve tasks, each the guest's send to bo under the id `g<n>`, to the states a call can:
/// bo leaves the first and the last; takes the second; takes the third and reports on it; answers
/// the fourth; completes the fifth by a report; shows the sixth in a turn and attends it; declines,
/// fails and gives up as gone the next three; the guest cancels the tenth; and three sessions of
/// bo's die showing the eleventh, which his fourth sets aside. The held clock moves a minute before
/// each, so that the guest's sends are no burst.
fn brought(running: &Running) {
    let (guest, bo) = (running.client("guest"), running.client("bo"));
    let does = |line: &str| {
        bo.act(&dev(), &act(line)).unwrap();
    };
    let signals = |line: &str| {
        let signal: Signal = serde_json::from_str(line).unwrap();
        bo.signal(&dev(), &signal).unwrap();
    };
    let pulls = |turn: &str, n: usize| {
        signals(&format!(
            r#"{{"pull":{{"as":{{"seat":"agent/bo"}},"turn":"{turn}","tasks":["task-{n}"]}}}}"#
        ));
    };
    let start = moved(running, 0).1.unwrap();
    for n in 1..=12 {
        moved(running, start + 60 * u64::try_from(n).unwrap());
        let send = format!(
            r#"{{"id":"g{n}","act":"send","as":{{"seat":"a2a/guest"}},"declared":["agent/bo"],"content":"what is {n}+2?"}}"#
        );
        guest.act(&dev(), &act(&send)).unwrap();
        if matches!(n, 2..=6 | 11) {
            does(&bo_s("take", n, "", ""));
        }
        match n {
            3 => does(&bo_s("report", n, "", "")),
            4 => does(&bo_s("answer", n, "", r#","content":"6""#)),
            5 => does(&bo_s("report", n, r#""completion","#, "")),
            6 => {
                pulls("shown", n);
                signals(r#"{"cursor":{"as":{"seat":"agent/bo"},"task":"task-6"}}"#);
                does(r#"{"id":"u1","act":"attend","as":{"seat":"agent/bo"},"declared":["shown"]}"#);
            }
            7 => does(&bo_s("refuse", n, r#"["reason","declined"],"#, "")),
            8 => does(&bo_s("refuse", n, r#"["reason","failed"],"#, "")),
            9 => does(&bo_s("refuse", n, r#"["reason","gone"],"#, "")),
            10 => {
                let cancel = r#"{"id":"g99","act":"cancel","as":{"seat":"a2a/guest"},"declared":[["task","task-10"]]}"#;
                guest.act(&dev(), &act(cancel)).unwrap();
            }
            11 => {
                for session in 1..=3 {
                    pulls(&format!("died-{session}"), n);
                    does(&format!(
                        r#"{{"id":"s{session}","act":"take","as":{{"seat":"agent/bo"}},"declared":["agent/bo"]}}"#
                    ));
                }
                pulls("fourth", n);
            }
            _ => {}
        }
    }
}

/// Each state that a call can bring a task to is what a client of A2A reads, as the built program
/// serves it.
///
/// Scenario: on the held clock, twelve tasks of the guest's brought to their states ([`brought`]),
/// each read over A2A by the token alone; then the clock passes every deadline, and the last, which
/// waited until then, is read again.
///
/// Expected behavior:
/// - each is in the state its position or its ending has (§4.5; A2A 1.0, §4.1.3), the eleventh,
///   which munus reads as set aside, waiting again;
/// - the answer alone has an artifact, which holds what bo answered, and every task has one
///   conversation, its first message's;
/// - the last, once its deadline passed, has failed, and says so.
#[test]
fn each_state_a_call_can_reach_is_read_through_the_program() {
    let running = peopled();
    brought(&running);

    let tasks: Vec<Value> = (1..=12)
        .map(|n| {
            let (status, task) = got(&running, &format!("{BO}/tasks/task-{n}"));
            assert_eq!(status, 200, "{task}");
            task
        })
        .collect();
    let read = r#"{"as":{"seat":"a2a/guest"},"of":{"task":"task-11"}}"#;
    let read: Read = serde_json::from_str(read).unwrap();
    let aside = running.client("guest").read(&dev(), &read).unwrap();
    let now = moved(&running, 0).1.unwrap();
    moved(&running, now + 15 * 86_400);
    let (_, expired) = got(&running, &format!("{BO}/tasks/task-12"));

    let states: Vec<&str> = (tasks.iter())
        .map(|task| task["status"]["state"].as_str().unwrap())
        .map(|state| state.trim_start_matches("TASK_STATE_"))
        .collect();
    assert_eq!(
        states,
        [
            "SUBMITTED",
            "SUBMITTED",
            "WORKING",
            "COMPLETED",
            "COMPLETED",
            "COMPLETED",
            "REJECTED",
            "FAILED",
            "FAILED",
            "CANCELED",
            "SUBMITTED",
            "SUBMITTED"
        ]
    );
    for (at, task) in tasks.iter().enumerate() {
        let answered = at == 3;
        assert_eq!(task["artifacts"].is_array(), answered, "{task}");
        assert_eq!(task["contextId"], task["history"][0]["contextId"], "{task}");
        assert_eq!(task["history"][0]["messageId"], format!("g{}", at + 1));
    }
    let aside = serde_json::to_value(aside).unwrap();
    assert_eq!(aside["task"]["position"], "set_aside");
    assert_eq!(tasks[3]["artifacts"][0]["parts"], json!([{ "text": "6" }]));
    assert_eq!(expired["status"]["state"], "TASK_STATE_FAILED");
    assert_eq!(
        expired["status"]["message"]["parts"][0]["text"],
        "The task's deadline passed before it was answered."
    );
}

/// A2A's port that another program holds is refused by its own setting's name, so that an operator
/// knows which of the two to change, and the API listens nowhere.
///
/// Scenario: the built program started at a port the system chooses, its A2A at one the test holds.
///
/// Expected behavior:
/// - it prints one refusal, `port_taken`, its `setting` `a2a.port`, and exits `1`;
/// - its note says that A2A's port is the one, and how to name another.
#[test]
fn a_port_of_a2a_s_that_is_taken_is_refused_by_its_setting() {
    let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = held.local_addr().unwrap().port().to_string();
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));

    let mut start = Running::start_with(
        &folder,
        &["--port", "0"],
        &[("MUNUS_A2A_PORT", port.as_str())],
    );
    assert_eq!(start.ready(), None);
    let status = start.ended();
    let printed = start.out_once(|_| false);

    let line: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(
        (&line["error"]["reason"], &line["error"]["details"]),
        (&json!("port_taken"), &json!({ "setting": "a2a.port" }))
    );
    assert_eq!(status.and_then(|status| status.code()), Some(1));
    let note = start.err();
    assert!(
        note.contains("serves A2A on") && note.contains("`a2a.port`"),
        "{note}"
    );
}

/// In development a port of A2A's that no setting named, and that another program holds, gives way
/// to one the system chooses, so that a port nobody asked for never stops a server.
///
/// Scenario: the built program started in development at a free port, the port after it held by
/// the test, and no setting naming A2A's.
///
/// Expected behavior:
/// - it is ready, its A2A at a port of its own, neither its API's nor the one held.
#[test]
fn a_port_of_a2a_s_no_setting_named_gives_way_where_it_is_taken() {
    let (port, held) = (0..100)
        .find_map(|_| {
            let free = std::net::TcpListener::bind("127.0.0.1:0").ok()?;
            let port = free.local_addr().ok()?.port();
            let held = std::net::TcpListener::bind(("127.0.0.1", port.checked_add(1)?)).ok()?;
            drop(free);
            Some((port, held))
        })
        .unwrap();
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));

    let running = Running::start_with(&folder, &["--port", &port.to_string()], &[]);
    let ready = running.ready();

    let ready = ready.unwrap_or_else(|| panic!("not ready: {}", running.err()));
    let a2a = a2a(&running).port();
    assert_ne!(a2a, port, "{ready}");
    assert_ne!(a2a, held.local_addr().unwrap().port(), "{ready}");
}

/// One signal drains both ports: a call in flight on A2A's is answered, and then neither takes a
/// connection.
///
/// Scenario: the built program, whose drain serves on for no time; a `GetTask` over JSON-RPC sent to
/// A2A's port but for its body's last byte; then `SIGTERM`; and, once the API's port takes no more
/// connections, that byte.
///
/// Expected behavior:
/// - the call is answered 200, the task not found, as the guest has none;
/// - the server stops with `server.stopped`, why `terminated`, and exits `0`;
/// - neither port takes a connection after.
#[test]
fn one_signal_drains_both_ports() {
    let mut running = Running::start(&["--port", "0"]);
    let (api, a2a) = (running.address(), a2a(&running));
    let body = r#"{"jsonrpc":"2.0","id":1,"method":"GetTask","params":{"id":"task-1"}}"#;
    let call = format!(
        "{}content-length: {}\r\n\r\n{body}",
        head(&running, BO).replacen("GET", "POST", 1),
        body.len()
    );
    let (most, last) = call.split_at(call.len() - 1);
    let mut stream = TcpStream::connect(a2a).unwrap();
    stream.set_read_timeout(Some(WITHIN)).unwrap();
    stream.write_all(most.as_bytes()).unwrap();

    running.signal("TERM");
    let closed = eventually(|| TcpStream::connect(api).is_err());
    stream.write_all(last.as_bytes()).unwrap();
    let (status, answer) = answer(&mut stream);
    let ended = running.ended();

    assert!(
        closed,
        "the API's port still takes connections after the signal"
    );
    assert_eq!((status, &answer["error"]["code"]), (200, &json!(-32001)));
    let out = running.out_once(|_| false);
    let stopped = r#"{"event":"server.stopped","why":"terminated"}"#;
    assert_eq!(out.lines().last(), Some(stopped));
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert!(TcpStream::connect(a2a).is_err());
}

/// Production serves A2A only where its address is named, and says who it refuses for want of an
/// address to act as.
///
/// Scenario: the built program in production, trusting an issuer whose keys cannot be read, with no
/// setting of A2A's; then with `a2a.public_url` over plain HTTP and its cards for anyone, whose
/// card is read naming the host clients call, with no credential, and a task with none.
///
/// Expected behavior:
/// - the first's ready line has no `a2a` and no warning;
/// - the second's gives the address, and warns that it is plain HTTP;
/// - the card is answered, its URL under that address and its scheme naming the issuer;
/// - the task is answered 401.
#[test]
fn production_serves_a2a_only_where_its_address_is_named() {
    let started = |name: &str, variables: &[(&str, &str)]| {
        let data = crate::serve::missing(&format!("a2a-{name}"));
        let data = data.to_str().unwrap().to_owned();
        let issuers = r#"[{"issuer":"platform","jwks":"http://127.0.0.1:1/keys","audience":"munus-dev","prefix":"pl"}]"#;
        let mut standing = vec![
            ("MUNUS_LISTEN_ADDRESS", "127.0.0.1"),
            ("MUNUS_LISTEN_PORT", "0"),
            ("MUNUS_LISTEN_DRAIN", "0"),
            ("MUNUS_OWNER", "pl:operator:7"),
            ("MUNUS_IDENTITY_KIND", "oidc"),
            ("MUNUS_IDENTITY_ISSUERS", issuers),
        ];
        standing.extend(variables);
        let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        Running::start_with(
            &folder,
            &["--mode", "production", "--data", &data],
            &standing,
        )
    };
    let port = free();
    let open = [
        ("MUNUS_A2A_PUBLIC_URL", "http://agents.example"),
        ("MUNUS_A2A_PORT", port.as_str()),
        ("MUNUS_A2A_PUBLIC_CARDS", "true"),
    ];

    let closed = started("closed", &[]).ready().unwrap();
    let running = started("open", &open);
    let ready = running.ready().unwrap();
    let asked = |path: &str| {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        let call =
            format!("GET {path} HTTP/1.1\r\nhost: agents.example\r\na2a-version: 1.0\r\n\r\n");
        stream.write_all(call.as_bytes()).unwrap();
        stream.set_read_timeout(Some(WITHIN)).unwrap();
        answer(&mut stream)
    };
    let (card, task) = (
        asked(&format!("{BO}/.well-known/agent-card.json")),
        asked(&format!("{BO}/tasks/task-1")),
    );

    assert_eq!(
        (&closed["a2a"], &closed["warning"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(ready["a2a"], "http://agents.example");
    let warning = ready["warning"].as_str().unwrap();
    assert!(warning.contains("plain HTTP"), "{warning}");
    assert_eq!(card.0, 200);
    assert_eq!(
        card.1["supportedInterfaces"][0]["url"],
        format!("http://agents.example{BO}")
    );
    let bearer = &card.1["securitySchemes"]["bearer"]["httpAuthSecurityScheme"];
    assert_eq!(
        bearer["description"],
        "A token issued by `platform` for the audience `munus-dev`."
    );
    assert_eq!(task.0, 401);
}

/// A port of this machine that nothing listens at, as a setting writes it: production's A2A, whose
/// ready line gives the address clients call and not the port, is started at a port the test knows.
fn free() -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port().to_string()
}
