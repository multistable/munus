// SPDX-License-Identifier: Apache-2.0
//! A start of the built program with no data directory, found by its port: it keeps its token in the
//! user's state directory once its port is bound, the next start at the address uses it again, and
//! one with a data directory removes it, but a start refused for its port, which keeps and removes
//! nothing. Each test's state directory is its own, and its port one the system chose, booked for
//! the program; each server's A2A is at another the system chooses, never at the port after its own,
//! which another test may have booked.

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use super::super::running::Running;
use super::doctor::folder;
use crate::booked::{Booked, booked};

/// The variable that puts a server's A2A at a port the system chooses.
const A2A: (&str, &str) = ("MUNUS_A2A_PORT", "0");

/// Starts `munus serve` at `booked`'s port, then `more`, in `folder`, whose `state` is its state
/// directory.
fn served(folder: &Path, booked: &Booked, more: &[&str]) -> Running {
    let state = folder.join("state").to_string_lossy().into_owned();
    let port = booked.port().to_string();
    let words = [&["--port", &port], more].concat();
    Running::start_with(folder, &words, &[A2A, ("MUNUS_STATE_DIR", &state)])
}

/// Returns the directory of `folder`'s state that keeps the token of the server at `booked`'s port.
fn kept(folder: &Path, booked: &Booked) -> PathBuf {
    folder.join(format!("state/servers/127.0.0.1-{}", booked.port()))
}

/// Returns what the built program answers to `words` as the session at `key`, run in another
/// directory than the server's, `folder`'s `elsewhere`, with `folder`'s state directory.
fn leaf(folder: &Path, key: &str, words: &[&str]) -> Value {
    let elsewhere = folder.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .current_dir(elsewhere)
        .env_clear()
        .env("MUNUS_STATE_DIR", folder.join("state"))
        .env("MUNUS_KEY", key)
        .output()
        .unwrap();
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Returns the token `running`'s ready line gives.
fn token(running: &Running) -> String {
    let ready = running.ready();
    let ready = ready.unwrap_or_else(|| panic!("not ready: {}", running.err()));
    ready["token"].as_str().unwrap().to_owned()
}

/// Returns the task that a message of `key`'s to `to` opens, `text` sent in `folder`.
fn sent(folder: &Path, key: &str, to: &str, text: &str) -> String {
    let output = leaf(folder, key, &["send", to, "--text", text]);
    let opened = &output["result"]["opened"][0]["fact"];
    opened
        .as_str()
        .unwrap_or_else(|| panic!("{output}"))
        .to_owned()
}

/// An id of an earlier server with no data directory names nothing at the next one at its address.
///
/// Scenario: at one port, a server with no data directory, where bo sends ana a message, killed; a
/// second one; ana and cy each register there, and cy sends ana a message; then ana answers bo's
/// task, by the id she was given.
///
/// Expected behavior:
/// - the two tasks have two ids;
/// - the answer is refused `not_custodian`, and cy's task is as it was, waiting.
#[test]
fn an_id_of_an_earlier_server_names_nothing_at_the_next_one() {
    let (folder, booked) = (folder("found-apart"), booked());
    let port = booked.port().to_string();
    let registers = |key: &str| {
        let output = leaf(&folder, key, &["register", "--role", key, "--port", &port]);
        assert_eq!(output["ok"], true, "{key}: {output}");
    };
    let mut first = served(&folder, &booked, &[]);
    assert!(first.ready().is_some());
    registers("ana");
    registers("bo");
    let earlier = sent(&folder, "bo", "ana/ana", "bo's question");
    assert!(first.signalled("KILL").is_some());

    let second = served(&folder, &booked, &[]);
    assert!(second.ready().is_some());
    registers("ana");
    registers("cy");
    let task = sent(&folder, "cy", "ana/ana", "cy's question");
    assert_ne!(task, earlier);
    let answered = leaf(&folder, "ana", &["answer", &earlier, "--text", "for bo"]);
    assert_eq!(answered["error"]["reason"], "not_custodian", "{answered}");
    let read = leaf(&folder, "cy", &["read", "task", &task]);
    assert_eq!(read["result"]["task"]["position"], "waiting", "{read}");
}

/// Two agents reach a server with no data directory by its port, from another folder, with no rule,
/// and one answers the other's message.
///
/// Scenario: `munus serve --port <port>`; its ready line's one command, run as printed; then ana and
/// bo each register at a role of their own with `--port` alone, ana sends bo a message, bo answers
/// the task and ana reads it.
///
/// Expected behavior:
/// - the ready line offers `munus register --role agent --port <port> --space dev`, which starts a
///   session as printed;
/// - each command succeeds, and ana reads the task ended;
/// - the token's directory is `0700` and its file `0600`, and the server noted nothing.
#[test]
fn two_agents_reach_a_server_with_no_folder_by_its_port() {
    let (folder, booked) = (folder("found-first"), booked());
    let mut running = served(&folder, &booked, &[]);
    let port = booked.port().to_string();
    let offered = running.ready().unwrap()["next_actions"][0]["command"].clone();

    assert_eq!(
        offered,
        format!("munus register --role agent --port {port} --space dev")
    );
    let words: Vec<&str> = offered.as_str().unwrap().split(' ').skip(1).collect();
    for (key, words) in [
        ("cy", words),
        ("ana", vec!["register", "--role", "ana", "--port", &port]),
        ("bo", vec!["register", "--role", "bo", "--port", &port]),
    ] {
        let output = leaf(&folder, key, &words);
        assert_eq!(output["ok"], true, "{key}: {output}");
    }
    let task = sent(&folder, "ana", "bo/bo", "ready?");
    let answered = leaf(&folder, "bo", &["answer", &task, "--text", "yes"]);
    assert_eq!(answered["ok"], true, "{answered}");
    let read = leaf(&folder, "ana", &["read", "task", &task]);
    assert!(read.to_string().contains("completed"), "{read}");

    let keeps = kept(&folder, &booked);
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode(&keeps), mode(&keeps.join("token"))), (0o700, 0o600));
    assert!(running.signalled("TERM").is_some());
    assert_eq!(running.err(), "");
}

/// The line that `not_eligible`'s fix names admits the refused start at a server with no data
/// directory too, once the port that names the server is beside it.
///
/// Scenario: `munus serve --port <port>`; ana registers at the role `agent`, which declares it for
/// her alone, and bo's start there is refused; the line that the refusal's fix quotes is run as the
/// space's owner, `<role>` as `agent`, `<admitted>` as `ana` and `<principal>` as `bo`, with
/// `--port`; then each registers again.
///
/// Expected behavior:
/// - bo's first start is refused `not_eligible`;
/// - the line succeeds, and so does each start after it.
#[test]
fn the_line_of_not_eligible_s_fix_admits_a_start_at_a_server_with_no_folder() {
    let (folder, booked) = (folder("found-admitted"), booked());
    let running = served(&folder, &booked, &[]);
    assert!(running.ready().is_some());
    let port = booked.port().to_string();
    let start = ["register", "--role", "agent", "--port", &port];

    let first = leaf(&folder, "ana", &start);
    assert_eq!(first["ok"], true, "{first}");
    let refused = leaf(&folder, "bo", &start);
    assert_eq!(refused["error"]["reason"], "not_eligible", "{refused}");
    let fix = refused["fix"].as_str().unwrap();
    let line = (fix
        .split('`')
        .find(|quoted| quoted.starts_with("munus rule ")))
    .unwrap();
    let line = [
        ("<role>", "agent"),
        ("<admitted>", "ana"),
        ("<principal>", "bo"),
    ]
    .iter()
    .fold(line.to_owned(), |line, (name, word)| {
        line.replace(name, word)
    });
    let mut words: Vec<&str> = line.split(' ').skip(1).collect();
    words.extend(["--port", &port]);
    let ruled = leaf(&folder, "setup", &words);
    assert_eq!(ruled["ok"], true, "{ruled}");
    for key in ["ana", "bo"] {
        let output = leaf(&folder, key, &start);
        assert_eq!(output["ok"], true, "{key}: {output}");
    }
}

/// The token stays after the server stops, the next server with no data directory at the address
/// uses it again, and one with a data directory removes it.
///
/// Scenario: at one port, a server with no data directory, stopped; the same server started again,
/// stopped; then one with `--data`; and `munus register` by the port.
///
/// Expected behavior:
/// - once the first has stopped, the file kept for its address holds its token still;
/// - the second gives the first's token;
/// - the third's token is another, what was kept for the address is gone, and the start is refused
///   `no_server`.
#[test]
fn a_token_is_used_again_and_a_server_with_a_folder_removes_it() {
    let (folder, booked) = (folder("found-again"), booked());
    let port = booked.port().to_string();
    let start = ["register", "--role", "ana", "--port", &port];
    let mut first = served(&folder, &booked, &[]);
    let given = token(&first);
    assert!(first.signalled("TERM").is_some());

    let file = std::fs::read_to_string(kept(&folder, &booked).join("token")).unwrap();
    assert_eq!(file.trim_end(), given);
    let mut second = served(&folder, &booked, &[]);
    assert_eq!(token(&second), given);
    assert!(second.signalled("TERM").is_some());

    let third = served(&folder, &booked, &["--data", "data"]);
    assert_ne!(token(&third), given);
    assert!(!kept(&folder, &booked).exists());
    let gone = leaf(&folder, "ana", &start);
    assert_eq!(gone["error"]["reason"], "no_server", "{gone}");
}

/// A start refused for its port neither removes the token of the server that listens there nor
/// keeps one for it.
///
/// Scenario: a server with no data directory at a port, and a start with `--data` at the same port;
/// then, at another, a server with `--data`, and a start with none at the same port.
///
/// Expected behavior:
/// - each second start is refused `port_taken`;
/// - the first server's token stands, and `munus register` reaches it;
/// - nothing is kept for the other's address.
#[test]
fn a_start_refused_for_its_port_neither_removes_nor_keeps_a_token() {
    let folder = folder("found-taken");
    let refused = |mut start: Running| {
        assert!(start.ended().is_some());
        let line: Value = serde_json::from_str(&start.out_once(|_| false)).unwrap();
        assert_eq!(line["error"]["reason"], "port_taken", "{line}");
    };
    let (bare, kept_there) = (booked(), booked());

    let first = served(&folder, &bare, &[]);
    let given = token(&first);
    refused(served(&folder, &bare, &["--data", "other"]));
    let file = std::fs::read_to_string(kept(&folder, &bare).join("token")).unwrap();
    assert_eq!(file.trim_end(), given);
    let port = bare.port().to_string();
    let start = leaf(
        &folder,
        "ana",
        &["register", "--role", "ana", "--port", &port],
    );
    assert_eq!(start["ok"], true, "{start}");

    let second = served(&folder, &kept_there, &["--data", "data"]);
    assert!(second.ready().is_some());
    refused(served(&folder, &kept_there, &[]));
    assert!(!kept(&folder, &kept_there).exists());
}

/// A server that cannot keep its token starts as one that keeps none, and says so; one whose port is
/// the system's keeps none and says nothing.
///
/// Scenario: a start at a port for which a token open to the group is kept; one with no state
/// directory; one with `--data` where a directory stands in the place of the token it removes; and
/// one with `--port 0`. Each is stopped.
///
/// Expected behavior:
/// - each is ready, the first with another token than the one kept, which stays as it was;
/// - the first two and the last offer `munus serve --help`;
/// - standard error is, whole, a note that names the token's path; one that names the two variables;
///   one that names the path it could not clear; and nothing.
#[test]
fn a_server_that_cannot_keep_its_token_starts_and_says_so() {
    let folder = folder("found-unkept");
    let (open, stateless, odd) = (booked(), booked(), booked());
    std::fs::create_dir_all(kept(&folder, &open)).unwrap();
    let file = kept(&folder, &open).join("token");
    let planted = "dev_0123456789abcdef0123456789abcdef\n";
    std::fs::write(&file, planted).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
    std::fs::create_dir_all(kept(&folder, &odd).join("token")).unwrap();
    let state = folder.join("state").to_string_lossy().into_owned();
    let bare = stateless.port().to_string();
    let help = Value::from("munus serve --help");

    for (mut running, offers_help, said) in [
        (
            served(&folder, &open, &[]),
            true,
            format!(
                "note: this server's token could not be kept at {}, so no `munus register` reaches it.\n",
                file.display()
            ),
        ),
        (
            Running::start_with(&folder, &["--port", &bare], &[A2A]),
            true,
            "note: this server's token is kept nowhere, since neither `XDG_STATE_HOME` nor `HOME` names a state directory, so no `munus register` reaches it.\n".to_owned(),
        ),
        (
            served(&folder, &odd, &["--data", "data"]),
            false,
            format!(
                "note: what is at {}, where the token of a server with no data directory is kept, could not be removed.\n",
                kept(&folder, &odd).join("token").display()
            ),
        ),
        (
            Running::start_with(&folder, &["--port", "0"], &[A2A, ("MUNUS_STATE_DIR", &state)]),
            true,
            String::new(),
        ),
    ] {
        assert_ne!(token(&running), planted.trim_end());
        let ready = running.ready().unwrap();
        assert_eq!(ready["next_actions"][0]["command"] == help, offers_help, "{ready}");
        assert!(running.signalled("TERM").is_some());
        assert_eq!(running.err(), said);
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), planted);
    let servers = std::fs::read_dir(folder.join("state/servers")).unwrap();
    assert_eq!(servers.count(), 2);
}
