// SPDX-License-Identifier: Apache-2.0
//! Every leaf that exists, run as the built program against a running `munus serve --data`: a
//! session's start in an empty charter, which declares its role; the owner's `rule`, a fleet's
//! setup, among them a role open to the principals it names alone, and the charter's refusals of a
//! start and of a rule (`not_eligible`, `undeclared`, `no_power`); a send from one session to
//! another, its take, its answer, its refusal, its release and its cancel; an answer that came after
//! its task ended, told so, in `leaves/late.rs`; and `again`, which sends a kept act byte for byte.
//! Each leaf runs as a process of its own, with a state directory of the test's own and the key
//! each session is kept at, as an agent runs it. What a session that starts again is shown of what
//! its address still holds is in `leaves/started_again.rs`, what a replica that joins another is,
//! in `leaves/replicas.rs`, and what the acts of one that a newer start replaced are answered, in
//! `leaves/replaced.rs`; where a send to a list leads by its next actions, in `leaves/listed.rs`,
//! and where a plan does, in `leaves/planned.rs`; and where a kept server's ready line leads, its
//! start and the owner's rule that a second key's start needs, in `leaves/opened.rs`; and what a
//! later `rule` keeps of a role, in `leaves/ruled.rs`.

mod kept;
mod late;
mod listed;
mod opened;
mod planned;
mod replaced;
mod replicas;
mod ruled;
mod started_again;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

use crate::booked::booked;
use crate::serve::running::Running;
use kept::kept;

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
/// `owner`, and returns it with the port it listens on, one the system chooses.
fn served(place: &Place) -> (Running, u16) {
    served_at(place, 0)
}

/// Starts `munus serve` as [`served`] does, at `port`, `0` for one the system chooses, and returns
/// it with the port it listens on.
fn served_at(place: &Place, port: u16) -> (Running, u16) {
    served_with(place, port, &[])
}

/// Starts `munus serve` as [`served_at`] does, with `more` words after its own, as `--clock held`.
fn served_with(place: &Place, port: u16, more: &[&str]) -> (Running, u16) {
    let data = place.path().join("data");
    let port = port.to_string();
    let words = [
        "--data",
        data.to_str().unwrap(),
        "--port",
        &port,
        "--space",
        "dev",
        "--owner",
        "owner",
    ];
    let words: Vec<&str> = words.iter().copied().chain(more.iter().copied()).collect();
    let running = Running::start_in(place.path(), &words);
    let port = running.address().port();
    (running, port)
}

/// Runs the built program with `words`, as the session at `key` in `place`, and returns the one
/// line it printed, read as JSON.
fn leaf(place: &Place, key: &str, words: &[&str]) -> Value {
    leaf_named(place, key, None, words)
}

/// Runs the built program with `words`, as the session at `key` in `place`, named `session` in
/// `MUNUS_SESSION` where one is given, and returns the one line it printed, read as JSON.
fn leaf_named(place: &Place, key: &str, session: Option<&str>, words: &[&str]) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_munus"));
    command.args(words).current_dir(place.path()).env_clear();
    command.env("MUNUS_STATE_DIR", place.path().join("state"));
    command.env("MUNUS_KEY", key);
    if let Some(session) = session {
        command.env("MUNUS_SESSION", session);
    }
    let output = command.output().unwrap();
    let line = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str(line.trim()).unwrap_or_else(|_| panic!("no line of JSON: {line}"))
}

/// The line of the owner's `rule` at the server on `port`: `munus rule <role> --data data --port
/// <port> --eligible any --scope key`, with `more` words after.
fn rule_of<'a>(port: &'a str, more: &[&'a str]) -> Vec<&'a str> {
    let mut words = vec!["rule"];
    words.extend_from_slice(more.get(..1).unwrap_or_default());
    words.extend([
        "--data",
        "data",
        "--port",
        port,
        "--eligible",
        "any",
        "--scope",
        "key",
    ]);
    words.extend_from_slice(more.get(1..).unwrap_or_default());
    words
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
/// Scenario: a running munus whose space `dev` declares no role; `munus register --role agent
/// --data data --port <its port>` as `ana`, then `munus session`.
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
        &[
            "register",
            "--role",
            "agent",
            "--data",
            "data",
            "--port",
            &port.to_string(),
        ],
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
/// Scenario: a running munus whose owner declares the role `agent` with `munus rule agent
/// --eligible any --scope key`, open to any principal and keyed by seat, as a fleet's setup does; `ana` and `bo` each start a session. `ana` sends `bo`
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
    let (_running, port) = served(&place);
    let port = port.to_string();
    let mut lines = vec![leaf(&place, "setup", &rule_of(&port, &["agent"]))];
    for key in ["ana", "bo"] {
        lines.push(leaf(
            &place,
            key,
            &[
                "register", "--role", "agent", "--data", "data", "--port", &port,
            ],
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

/// A start at a role that nobody has declared, once the space's owner has declared one, is refused:
/// the plane reads who declared the roles that stand, so the take declares nothing.
///
/// Scenario: a running munus; `munus rule agent` as the space's owner, open to every principal;
/// `munus register --role agent` as `ana`; then `munus register --role desk` as `bo`, and `--role
/// agnet` as `cy`.
///
/// Expected behavior:
/// - the rule lands, and `ana`'s start prints its seat;
/// - `bo`'s is refused `undeclared`, the wire's reason, with its own fix, not as not built, and
///   `nearest` empty: no declared name is near `desk`;
/// - `cy`'s is refused `undeclared` too, `nearest` naming `agent`.
#[test]
fn a_start_at_an_undeclared_role_in_a_declared_charter_is_refused() {
    let place = Place::made("undeclared");
    let (_running, port) = served(&place);
    let port = port.to_string();

    let ruled = leaf(&place, "setup", &rule_of(&port, &["agent"]));
    let first = leaf(
        &place,
        "ana",
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );
    let start = |key: &str, role: &str| {
        let words = [
            "register", "--data", "data", "--port", &port, "--role", role,
        ];
        leaf(&place, key, &words)
    };
    let other = start("bo", "desk");
    let typed = start("cy", "agnet");

    assert_eq!(ruled["ok"], true, "{ruled}");
    assert_eq!(first["ok"], true, "{first}");
    for refused in [&other, &typed] {
        assert_eq!(refused["error"]["reason"], "undeclared", "{refused}");
        assert_eq!(refused["fix"], wire::Reason::Undeclared.fix(), "{refused}");
    }
    assert_eq!(other["error"]["details"]["nearest"], json!([]), "{other}");
    assert_eq!(
        typed["error"]["details"]["nearest"],
        json!(["agent"]),
        "{typed}"
    );
}

/// A second session's start in a charter the first start declared is refused `not_eligible`: the
/// first take declares its role for its own principal alone, so a fleet's setup declares the role
/// first, as the owner does with `munus rule`.
///
/// Scenario: a running munus whose charter is empty; `munus register --role agent` as `ana`, then
/// as `bo`.
///
/// Expected behavior:
/// - `ana`'s start prints its seat;
/// - `bo`'s is refused `not_eligible`, the wire's reason with its own fix, not as not built.
#[test]
fn a_second_start_in_a_charter_its_first_start_declared_is_not_eligible() {
    let place = Place::made("not-eligible");
    let (_running, port) = served(&place);
    let port = port.to_string();

    let first = leaf(
        &place,
        "ana",
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );
    let second = leaf(
        &place,
        "bo",
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );

    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(second["error"]["reason"], "not_eligible", "{second}");
    assert_eq!(second["fix"], wire::Reason::NotEligible.fix(), "{second}");
}

/// A role the owner rules for named principals, as a fleet's runtimes that are only rung, admits
/// each of them and no other, and a later rule of the role naming another replaces them.
///
/// Scenario: a running munus; `munus rule review --data data --port <its port> --eligible cases
/// --eligible desk --lease none --match prefix --scope key`; `munus register --role review` as
/// `cases`, as `desk`, then as `other`; then `munus rule review` naming `other` alone, and the
/// start as `other` again.
///
/// Expected behavior:
/// - each rule prints its receipt; `cases`'s start takes `review/cases`, and `desk`'s
///   `review/desk`;
/// - `other`'s first start is refused `not_eligible`, the wire's reason with its message and fix;
/// - `other`'s second start takes `review/other`.
#[test]
fn a_role_ruled_for_named_principals_admits_each_of_them_alone() {
    let place = Place::made("named");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let rule = |named: &[&str]| {
        let mut words = vec!["rule", "review", "--data", "data", "--port", &port];
        for name in named {
            words.extend(["--eligible", name]);
        }
        words.extend(["--lease", "none", "--match", "prefix", "--scope", "key"]);
        leaf(&place, "setup", &words)
    };
    let start = |key: &str| {
        let words = [
            "register", "--data", "data", "--port", &port, "--role", "review",
        ];
        leaf(&place, key, &words)
    };

    let ruled = rule(&["cases", "desk"]);
    let seats = [start("cases"), start("desk")];
    let refused = start("other");
    let renamed = rule(&["other"]);
    let admitted = start("other");

    assert_eq!((&ruled["ok"], &renamed["ok"]), (&json!(true), &json!(true)));
    let taken: Vec<&Value> = (seats.iter())
        .map(|started| &started["result"]["register"]["seat"])
        .collect();
    assert_eq!(taken, [&json!("review/cases"), &json!("review/desk")]);
    assert_eq!(refused["error"]["reason"], "not_eligible", "{refused}");
    assert_eq!(
        (&refused["error"]["message"], &refused["fix"]),
        (
            &json!(wire::Reason::NotEligible.message()),
            &json!(wire::Reason::NotEligible.fix())
        )
    );
    assert_eq!(
        admitted["result"]["register"]["seat"], "review/other",
        "{admitted}"
    );
}

/// A `rule` made as `owner` by another principal than the space's owner is refused, its act kept
/// apart from that principal's own session, and one made by the owner lands.
///
/// Scenario: a running munus owned by `owner`; `ana` starts a session; then `munus rule agent
/// --data data --port <its port> --eligible any --scope key --owner ana`, then the same line as the
/// owner.
///
/// Expected behavior:
/// - the first is refused `not_holder`, whose fix gives an act made as `owner` up: the plane
///   checks who makes an act as `owner` before the rule's own power;
/// - `ana`'s session is as her start left it;
/// - the second prints its receipt, and no owner's file is left, for `ana` or for `owner`.
#[test]
fn a_rule_by_another_than_the_owner_is_refused() {
    let place = Place::made("no-power");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let session =
        |key: &str| std::fs::read(place.path().join(format!("state/sessions/{key}.json")));
    let started = leaf(
        &place,
        "ana",
        &[
            "register", "--role", "agent", "--data", "data", "--port", &port,
        ],
    );
    let before = session("ana").unwrap();

    let other = leaf(
        &place,
        "setup",
        &rule_of(&port, &["agent", "--owner", "ana"]),
    );
    let owner = leaf(&place, "setup", &rule_of(&port, &["agent"]));

    assert_eq!(started["ok"], true, "{started}");
    assert_eq!(other["error"]["reason"], "not_holder", "{other}");
    assert_eq!(other["fix"], wire::Reason::NotHolder.fix(), "{other}");
    assert_eq!(session("ana").unwrap(), before);
    assert_eq!(owner["ok"], true, "{owner}");
    for key in ["owner", "ana"] {
        let file = place
            .path()
            .join(format!("state/owners/sessions/{key}.json"));
        assert!(!file.exists(), "{}", file.display());
    }
}

/// The words of the first owner's command that a refusal's fix names, as the registry writes it,
/// with `<role>` as `role`, `<principal>` as the refused start's `key`, the option before
/// `<admitted>` given once for each of `admitted`, the principals the test knows the role admits,
/// `<data>` as the test's `data`, and the running munus's `port` after them, since the test's
/// server is not at the default port.
fn fix_s_command(
    refusal: &Value,
    (role, key): (&str, &str),
    admitted: &[&str],
    port: &str,
) -> Vec<String> {
    let fix = refusal["fix"].as_str().unwrap();
    let line = (fix.split('`').skip(1).step_by(2))
        .find(|quoted| quoted.starts_with("munus rule "))
        .unwrap_or_else(|| panic!("no `munus rule` in the fix: {fix}"));
    let mut words: Vec<String> = Vec::new();
    for word in line.split_whitespace().skip(1) {
        match word {
            "<role>" => words.push(role.to_owned()),
            "<principal>" => words.push(key.to_owned()),
            "<data>" => words.push("data".to_owned()),
            "<admitted>" => {
                let option = words.pop().unwrap_or_default();
                for principal in admitted {
                    words.extend([option.clone(), (*principal).to_owned()]);
                }
            }
            other => words.push(other.to_owned()),
        }
    }
    words.extend(["--port".to_owned(), port.to_owned()]);
    words
}

/// The command each fix of the charter names, run as the registry writes it, admits the start it
/// refused: a fix clears its refusal.
///
/// Scenario: a running munus whose charter is empty; `ana` starts a session, which declares `agent`
/// for her alone, and `cy` at `--role desk`, which declares `desk` for its own; `bo`'s start at
/// `agent` is refused `not_eligible`, and `cy`'s at a second new role, `--role lab`, `undeclared`.
/// Each refusal's fix names the owner's `munus rule` line, the first it quotes: run with `<role>`
/// filled (`agent`, then `lab`), `<principal>` as the refused start's key (`bo`, in
/// `not_eligible`'s), `<admitted>` as those the role admits (`ana`, its declarer), `<data>` as
/// `data` and the running munus's port; then each start again, and `ana`'s again.
///
/// Expected behavior:
/// - `bo`'s first start is refused `not_eligible` and `cy`'s second `undeclared`;
/// - each fix's command prints its receipt;
/// - `bo`'s second start takes `agent/bo`, and `cy`'s third `lab/cy`;
/// - `ana`'s start after the fix takes `agent/ana`: following the fix shuts out no principal the
///   role admitted.
#[test]
fn each_fix_s_command_as_the_registry_writes_it_admits_the_refused_start() {
    let place = Place::made("fixes");
    let (_running, port) = served(&place);
    let port = port.to_string();
    let start = |key: &str, role: &str| {
        let words = [
            "register", "--data", "data", "--port", &port, "--role", role,
        ];
        leaf(&place, key, &words)
    };
    let first = start("ana", "agent");
    let own = start("cy", "desk");

    let mut outcomes = Vec::new();
    for (key, role, reason, admitted) in [
        ("bo", "agent", "not_eligible", &["ana"][..]),
        ("cy", "lab", "undeclared", &[]),
    ] {
        let refused = start(key, role);
        assert_eq!(refused["error"]["reason"], reason, "{refused}");
        let command = fix_s_command(&refused, (role, key), admitted, &port);
        let words: Vec<&str> = command.iter().map(String::as_str).collect();
        let ruled = leaf(&place, "setup", &words);
        let admitted = start(key, role);
        outcomes.push((ruled, admitted));
    }
    let declarer = start("ana", "agent");

    assert_eq!(first["ok"], true, "{first}");
    assert_eq!(own["result"]["register"]["seat"], "desk/cy", "{own}");
    for ((ruled, admitted), seat) in outcomes.iter().zip(["agent/bo", "lab/cy"]) {
        assert_eq!(ruled["ok"], true, "{ruled}");
        assert_eq!(admitted["result"]["register"]["seat"], seat, "{admitted}");
    }
    assert_eq!(
        declarer["result"]["register"]["seat"], "agent/ana",
        "{declarer}"
    );
}

/// A command whose server is stopped and started again inside the short time a command tries
/// again reaches it, with one note on standard error, and its one line on standard output as ever.
///
/// Scenario: a running munus, at a port the test booked for it, at which `ana` starts a session;
/// the server is killed; then `munus read seat` as `ana`, while a server is started again on the
/// same port and data a second later. The booking holds the port in between, so that the command
/// is refused there and no other server is reached.
///
/// Expected behavior:
/// - the line is the seat read, `ok`, on standard output, one line;
/// - standard error holds one note, that no server answers at the session's address and that the
///   command tries again for 10 seconds.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the gap before the server listens again is real time, as a restart's is"
)]
fn a_command_rides_a_restart_inside_its_time_with_one_note() {
    let place = Place::made("restart");
    let booking = booked();
    let (running, port) = served_at(&place, booking.port());
    let started = leaf(
        &place,
        "ana",
        &[
            "register",
            "--role",
            "agent",
            "--data",
            "data",
            "--port",
            &port.to_string(),
        ],
    );
    assert_eq!(started["ok"], true, "{started}");
    drop(running);

    let reading = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["read", "seat"])
        .current_dir(place.path())
        .env_clear()
        .env("MUNUS_STATE_DIR", place.path().join("state"))
        .env("MUNUS_KEY", "ana")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    std::thread::sleep(std::time::Duration::from_secs(1));
    let data = place.path().join("data");
    let port_word = port.to_string();
    let words = [
        "--data",
        data.to_str().unwrap(),
        "--port",
        &port_word,
        "--owner",
        "owner",
    ];
    let again = Running::start_in(place.path(), &words);
    let output = reading.wait_with_output().unwrap();
    let restarted = again.ready().map_or_else(
        || format!("never ready: {}", again.err()),
        |ready| ready.to_string(),
    );
    drop(again);

    let (out, err) = (
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    let line: Value = serde_json::from_str(out.trim()).unwrap();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert_eq!(
        line["ok"], true,
        "{line}\nthe server started again: {restarted}"
    );
    assert_eq!(
        err,
        format!(
            "note: No server answers at `http://127.0.0.1:{port}`; trying again for 10 seconds.\n"
        )
    );
}
