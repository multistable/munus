// SPDX-License-Identifier: Apache-2.0
//! Every leaf that exists, run as the built program against a running `munus serve --data`: a
//! session's start in an empty charter, which declares its role; a send from one session to
//! another, its take, its answer, its refusal, its release and its cancel; and `again`, which
//! sends a kept act byte for byte. Each leaf runs as a process of its own, with a state directory
//! of the test's own and the key each session is kept at, as an agent runs it.

use std::path::{Path, PathBuf};
use std::process::Command;

use client::Retry;
use serde_json::{Value, json};
use wire::{Act, ActName, Content, MadeAs, Text};

use crate::serve::running::Running;

/// A directory of the test's own, open to its user alone, removed when dropped.
struct Place(PathBuf);

impl Place {
    /// Makes the directory `leaves-<name>-<process>` under the test's folder.
    fn made(name: &str) -> Self {
        use std::os::unix::fs::DirBuilderExt as _;
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("leaves-{name}-{}", std::process::id()));
        let _gone = std::fs::remove_dir_all(&path);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .unwrap();
        Self(path)
    }

    /// Returns its path.
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _removed = std::fs::remove_dir_all(&self.0);
    }
}

/// Starts `munus serve` keeping its store in `place`'s `data`, serving the space `dev` owned by
/// `owner`, and returns it with the port it listens on.
fn served(place: &Place) -> (Running, u16) {
    let data = place.path().join("data");
    let words = [
        "--data",
        data.to_str().unwrap(),
        "--port",
        "0",
        "--space",
        "dev",
        "--owner",
        "owner",
    ];
    let running = Running::start_in(place.path(), &words);
    let port = running.address().port();
    (running, port)
}

/// Runs the built program with `words`, as the session at `key` in `place`, and returns the one
/// line it printed, read as JSON.
fn leaf(place: &Place, key: &str, words: &[&str]) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(place.path())
        .env_clear()
        .env("MUNUS_STATE_DIR", place.path().join("state"))
        .env("MUNUS_KEY", key)
        .output()
        .unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(line.trim()).unwrap_or_else(|_| panic!("no line of JSON: {line}"))
}

/// Returns the id of the task a receipt's act opened.
fn opened(receipt: &Value) -> String {
    let opened = receipt["result"]["opened"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let task = opened.iter().find(|fact| fact["kind"] == "task");
    task.and_then(|fact| fact["fact"].as_str())
        .unwrap_or_default()
        .to_owned()
}

/// A session's start in an empty charter takes its seat, which declares its role: the plane reads
/// the roles that stand, none, before the first take.
///
/// Scenario: a running munus whose space `dev` declares no role; `munus register --data data
/// --port <its port>` as `ana`, then `munus session`.
///
/// Expected behavior:
/// - the start prints the seat `agent/ana` and the hold its take began;
/// - the session reads that seat.
#[test]
fn a_start_in_an_empty_charter_takes_its_seat() {
    let place = Place::made("empty");
    let (_running, port) = served(&place);

    let started = leaf(
        &place,
        "ana",
        &["register", "--data", "data", "--port", &port.to_string()],
    );
    let shown = leaf(&place, "ana", &["session"]);

    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(started["result"]["register"]["seat"], "agent/ana");
    assert!(
        started["result"]["register"]["hold"].is_string(),
        "{started}"
    );
    assert_eq!(shown["result"]["session"]["seat"], "agent/ana", "{shown}");
}

/// Every act leaf runs against a running munus, from one session to another, and `again` sends a
/// kept act byte for byte, which lands.
///
/// Scenario: a running munus whose owner declares the role `agent`, open to any principal and
/// keyed by seat, as a fleet's setup does; `ana` and `bo` each start a session. `ana` sends `bo`
/// four messages; `bo` takes the first and answers it, takes the second and refuses it, takes the
/// third and releases it; `ana` cancels the fourth. Then a send of `ana`'s, kept in her session's
/// file as a lost answer leaves it and never sent, goes through `munus again <id>`; and `munus
/// session` as `ana`.
///
/// Expected behavior:
/// - every line prints `ok: true`;
/// - each send opens a task, and each act on one prints its receipt;
/// - `again` prints the receipt of the kept act's own id, and the session keeps no act after it.
#[test]
fn every_act_leaf_runs_against_a_running_munus_and_again_lands() {
    let place = Place::made("acts");
    let (running, port) = served(&place);
    let rule = json!({ "id": "r1", "act": "rule", "as": "owner",
        "declared": ["agent", ["eligible", "any"], ["scope", "key"]] });
    running
        .client("owner")
        .act(
            &Text::new("dev").unwrap(),
            &serde_json::from_value(rule).unwrap(),
        )
        .unwrap();
    let port = port.to_string();
    let mut lines = Vec::new();
    for key in ["ana", "bo"] {
        lines.push(leaf(
            &place,
            key,
            &["register", "--data", "data", "--port", &port],
        ));
    }
    let tasks: Vec<String> = (0..4)
        .map(|n| {
            let sent = leaf(
                &place,
                "ana",
                &["send", "agent/bo", "--text", &format!("note {n}")],
            );
            let task = opened(&sent);
            lines.push(sent);
            task
        })
        .collect();
    for (task, act) in tasks.iter().zip(["answer", "refuse", "release"]) {
        lines.push(leaf(&place, "bo", &["take", task]));
        let words: Vec<&str> = match act {
            "answer" => vec![act, task, "--text", "done"],
            "refuse" => vec![act, task, "--reason", "declined"],
            _ => vec![act, task],
        };
        lines.push(leaf(&place, "bo", &words));
    }
    lines.push(leaf(&place, "ana", &["cancel", &tasks[3]]));
    let id = kept(&place, &port);
    let again = leaf(&place, "ana", &["again", &id]);
    let shown = leaf(&place, "ana", &["session"]);

    for line in &lines {
        assert_eq!(line["ok"], true, "{line}");
    }
    assert!(tasks.iter().all(|task| !task.is_empty()), "{tasks:?}");
    assert_eq!(again["ok"], true, "{again}");
    assert_eq!(again["result"]["id"], id.as_str());
    assert_eq!(shown["result"]["session"]["unsure"], json!([]), "{shown}");
}

/// Keeps in `ana`'s session's file a send to `agent/bo` that was never sent, as a lost answer
/// leaves an act, and returns its id.
fn kept(place: &Place, port: &str) -> String {
    let id = "0123456789abcdef0123456789abcdef";
    let mut act = Act::new(
        Text::new(id).unwrap(),
        ActName::Send,
        MadeAs::Seat(Text::new("agent/ana").unwrap()),
    );
    act.declared = vec![json!("agent/bo")];
    act.content = Some(Content::new(json!("kept")));
    let server = format!("http://127.0.0.1:{port}").parse().unwrap();
    let retry = Retry::of(
        &server,
        &Text::new("ana").unwrap(),
        &Text::new("dev").unwrap(),
        &act,
    )
    .unwrap();
    let sessions = cli::session::Sessions::of(&place.path().join("state"));
    let mut session = sessions.read("ana").unwrap().unwrap();
    session.unsure.push(cli::session::Kept {
        id: id.to_owned(),
        says: r#"{"args":{"text":"kept","to":"agent/bo"},"leaf":"send"}"#.to_owned(),
        retry,
        start: None,
    });
    sessions.write(&session, &cli::SystemRandom).unwrap();
    id.to_owned()
}

/// A start at a role that the charter does not declare, once the charter declares one, is refused:
/// the plane reads the roles that stand, which are not none, so the take declares nothing.
///
/// Scenario: a running munus; `munus register` as `ana`, whose take declares the role `agent` in
/// the empty charter; then `munus register --role desk` as `bo`.
///
/// Expected behavior:
/// - `ana`'s start prints its seat;
/// - `bo`'s is refused, naming the plane's `undeclared`, and no seat is taken.
#[test]
fn a_start_at_an_undeclared_role_in_a_declared_charter_is_refused() {
    let place = Place::made("undeclared");
    let (_running, port) = served(&place);
    let port = port.to_string();

    let first = leaf(
        &place,
        "ana",
        &["register", "--data", "data", "--port", &port],
    );
    let other = leaf(
        &place,
        "bo",
        &[
            "register", "--data", "data", "--port", &port, "--role", "desk",
        ],
    );

    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(other["ok"], false, "{other}");
    assert!(other.to_string().contains("undeclared"), "{other}");
}
