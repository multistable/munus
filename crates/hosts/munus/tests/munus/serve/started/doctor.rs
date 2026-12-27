// SPDX-License-Identifier: Apache-2.0
//! `munus doctor` against the built program serving a folder of its own on the held clock: a
//! quiet space is healthy at the program's own release; a door that stops answering, a task that
//! has waited past half its deadline and a task set aside each fail their check, the last followed
//! by the redrive that mends it; and a program of another release fails `version`. The store that
//! does not answer is the Postgres tests' (`postgres.rs`).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use wire::Signal;

use super::super::held::moved;
use super::super::running::{RULE, Running, act, dev, registration};

/// Returns a folder of the test's own, `doctor-<name>-<process>`, made empty.
pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("doctor-{name}-{}", std::process::id()));
    drop(std::fs::remove_dir_all(&folder));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// Returns a server serving `folder`'s `data` on the held clock, where the owner declared `agent`
/// and ana registered.
fn served(folder: &Path) -> Running {
    let running = Running::start_in(
        folder,
        &["--data", "data", "--port", "0", "--clock", "held"],
    );
    running.client("owner").act(&dev(), &act(RULE)).unwrap();
    running
        .client("ana")
        .act(&dev(), &registration("ana"))
        .unwrap();
    running
}

/// Returns what `munus doctor --data <data> --port <port>`, then `more`, prints, run by the built
/// program in `folder` with its state directory there and no other variable; it exits 0.
pub(crate) fn doctored(folder: &Path, data: &Path, port: u16, more: &[&str]) -> Value {
    let port = port.to_string();
    let data = data.to_string_lossy();
    let output = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(["doctor", "--data", &data, "--port", &port])
        .args(more)
        .current_dir(folder)
        .env_clear()
        .env("MUNUS_STATE_DIR", folder.join("state"))
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(output.status.code(), Some(0), "{printed}");
    serde_json::from_str(&printed).unwrap()
}

/// Returns the check `id` of `output`.
pub(crate) fn check<'a>(output: &'a Value, id: &str) -> &'a Value {
    (output
        .pointer("/result/doctor/checks")
        .and_then(Value::as_array))
    .and_then(|checks| checks.iter().find(|check| check["id"] == id))
    .unwrap_or(&Value::Null)
}

/// Returns `doctored` of `running`'s folder and port.
pub(crate) fn doctor(folder: &Path, running: &Running, more: &[&str]) -> Value {
    doctored(folder, &folder.join("data"), running.address().port(), more)
}

/// Sends ana's task to `agent/bo`, `task-1`.
fn sent(running: &Running) {
    let send = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status"}"#;
    running.client("ana").act(&dev(), &act(send)).unwrap();
}

/// A quiet space is healthy at the program's own release, which its host hands the command line.
///
/// Scenario: the built program serving a folder; `munus doctor --data data --port <its port>`.
///
/// Expected behavior:
/// - `ok` and `healthy` are true, and every check, `version` among them, is `ok`.
#[test]
fn a_quiet_space_is_healthy_at_the_program_s_own_release() {
    let folder = folder("quiet");
    let running = served(&folder);

    let output = doctor(&folder, &running, &[]);

    assert_eq!(output["ok"], true, "{output}");
    assert_eq!(
        output.pointer("/result/doctor/healthy"),
        Some(&Value::Bool(true)),
        "{output}"
    );
    assert_eq!(check(&output, "version")["state"], "ok");
}

/// A door that stops answering fails `doors`, the registrant's move at the seat it registered,
/// named by the registration the log's lines of that door name.
///
/// Scenario: bo registers and opens a door at a port where nothing listens, its wait 1 s; ana
/// sends bo a task; the held clock moves on a second at a time until the hand has run out.
///
/// Expected behavior:
/// - `doors` fails, saying `agent/bo`, `acts` `registrant`, `seat` `agent/bo`;
/// - its `registration` is bo's registration, the one each of the server's `bell.unanswered`
///   lines names;
/// - `ok` stays true.
#[test]
fn a_door_that_stops_answering_fails_doors() {
    let folder = folder("door");
    let running = served(&folder);
    let bo = running.client("bo");
    let hold = bo.act(&dev(), &registration("bo")).unwrap().opened[0]
        .fact
        .as_str()
        .to_owned();
    let nowhere = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/bell", nowhere.local_addr().unwrap());
    drop(nowhere);
    let opening = format!(r#"{{"door":{{"registration":"{hold}","url":"{url}","wait":"1"}}}}"#);
    let signal: Signal = serde_json::from_str(&opening).unwrap();
    bo.signal(&dev(), &signal).unwrap();
    sent(&running);
    let start = moved(&running, 0).1.unwrap();

    let mut output = doctor(&folder, &running, &[]);
    for step in 1..=30 {
        if check(&output, "doors")["state"] == "failed" {
            break;
        }
        moved(&running, start + 2 * step);
        output = doctor(&folder, &running, &[]);
    }

    let doors = check(&output, "doors");
    assert_eq!(
        doors["message"],
        "The door of \"agent/bo\" has stopped answering."
    );
    assert_eq!(
        (&doors["acts"], &doors["seat"]),
        (&Value::from("registrant"), &Value::from("agent/bo"))
    );
    assert_eq!(doors["registration"], hold.as_str());
    let out = running.out_when(|text| text.contains("\"bell.unanswered\""));
    let unanswered: Vec<Value> = (out.lines())
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|line| line["event"] == "bell.unanswered")
        .map(|line| line["registration"].clone())
        .collect();
    assert!(!unanswered.is_empty(), "{out}");
    assert!(
        unanswered
            .iter()
            .all(|named| *named == doors["registration"]),
        "{out}"
    );
    assert_eq!(output["ok"], true);
}

/// A task that has waited past half its deadline fails `waiting`.
///
/// Scenario: ana sends a task to `agent/bo`, which nobody holds, and its deadline is the default;
/// the held clock moves eight days on.
///
/// Expected behavior:
/// - `waiting` fails, saying `task-1`, its 691,200 s waited and `agent/bo`, the
///   operator's move, with no next command.
#[test]
fn a_task_past_half_its_deadline_fails_waiting() {
    let folder = folder("waiting");
    let running = served(&folder);
    let start = moved(&running, 0).1.unwrap();
    sent(&running);
    let before = doctor(&folder, &running, &[]);
    moved(&running, start + 8 * 86_400);

    let output = doctor(&folder, &running, &[]);

    assert_eq!(check(&before, "waiting")["state"], "ok", "{before}");
    let waiting = check(&output, "waiting");
    assert_eq!(
        waiting["message"],
        "Task task-1 has waited 691200 s at \"agent/bo\", past half its deadline.",
        "{output}"
    );
    assert_eq!(waiting["acts"], "operator");
    assert!(waiting.get("next").is_none(), "{waiting}");
}

/// A task set aside fails `set_aside`, followed by its redrive as the owner, which mends it.
///
/// Scenario: ana sends bo a task, which he takes; three of his sessions die showing it, each
/// taking `agent/bo` again, and his fourth pull sets it aside; `munus doctor`; the next action it offers, run as it
/// is; `munus doctor` again.
///
/// Expected behavior:
/// - `set_aside` fails, saying `task-1` and `agent/bo`, followed by `munus redrive task-1 --owner
///   owner --data <data> --port <port>`;
/// - that line succeeds, and `set_aside` is then `ok`.
#[test]
fn a_task_set_aside_fails_set_aside_and_its_redrive_mends_it() {
    let folder = folder("aside");
    let running = served(&folder);
    let bo = running.client("bo");
    bo.act(&dev(), &registration("bo")).unwrap();
    sent(&running);
    let taken =
        r#"{"id":"t1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
    bo.act(&dev(), &act(taken)).unwrap();
    let pull = |turn: &str| {
        let line = format!(
            r#"{{"pull":{{"as":{{"seat":"agent/bo"}},"turn":"{turn}","tasks":["task-1"]}}}}"#
        );
        bo.signal(&dev(), &serde_json::from_str::<Signal>(&line).unwrap())
            .unwrap();
    };
    for session in 1..=3 {
        pull(&format!("died-{session}"));
        let take = format!(
            r#"{{"id":"s{session}","act":"take","as":{{"seat":"agent/bo"}},"declared":["agent/bo"]}}"#
        );
        bo.act(&dev(), &act(&take)).unwrap();
    }
    pull("fourth");

    let output = doctor(&folder, &running, &[]);
    let aside = check(&output, "set_aside");
    let next = aside["next"].as_str().unwrap_or_default().to_owned();
    let words: Vec<&str> = next.split(' ').skip(1).collect();
    let redriven = Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(&words)
        .current_dir(&folder)
        .env_clear()
        .env("MUNUS_STATE_DIR", folder.join("state"))
        .output()
        .unwrap();
    let after = doctor(&folder, &running, &[]);

    assert_eq!(
        aside["message"], "Task task-1 was set aside at \"agent/bo\".",
        "{output}"
    );
    let data = folder.join("data");
    let port = running.address().port();
    assert_eq!(
        next,
        format!(
            "munus redrive task-1 --owner owner --data {} --port {port}",
            data.display()
        )
    );
    assert_eq!(
        output["next_actions"][0]["command"],
        Value::from(next.as_str())
    );
    let printed = String::from_utf8_lossy(&redriven.stdout);
    assert_eq!(redriven.status.code(), Some(0), "{printed}");
    assert_eq!(check(&after, "set_aside")["state"], "ok", "{after}");
}

/// A program of another release than the server's fails `version`, saying both.
///
/// Scenario: the built program serving a folder; `munus doctor --data data --port <its port>` run
/// in process by a command line whose world states the release `0.0.0-other`.
///
/// Expected behavior:
/// - `version` fails, saying `0.0.0-other` and the server's release, the operator's move;
/// - every other check is `ok`.
#[test]
fn a_program_of_another_release_fails_version() {
    let folder = folder("release");
    let running = served(&folder);
    let state = folder.join("state");
    let world = cli::World::new(
        move |name| (name == "MUNUS_STATE_DIR").then(|| state.clone().into_os_string()),
        Some(folder.clone()),
        cli::SystemRandom,
        cli::SystemPlane::trying(std::num::NonZeroU32::MIN),
    )
    .releasing("0.0.0-other");
    let tree = cli::tree_in(world).unwrap();
    let port = running.address().port().to_string();
    let words: Vec<String> = ["doctor", "--data", "data", "--port", &port]
        .map(str::to_owned)
        .to_vec();

    let answered =
        cli::answer(&tree, &words, &cli::Settings::default(), &cli::SystemClock).unwrap();
    let output: Value = serde_json::from_str(&answered.output().line().unwrap()).unwrap();

    let version = check(&output, "version");
    assert_eq!(
        version["message"],
        Value::from(format!(
            "This program is 0.0.0-other; the server is {}.",
            env!("CARGO_PKG_VERSION")
        )),
        "{output}"
    );
    assert_eq!(version["acts"], "operator");
    let failed: Vec<&Value> = (output
        .pointer("/result/doctor/checks")
        .and_then(Value::as_array))
    .into_iter()
    .flatten()
    .filter(|check| check["state"] != "ok")
    .collect();
    assert_eq!(failed, [version]);
}
