// SPDX-License-Identifier: Apache-2.0
//! What `serve` prints and serves, through the built program: the start lines of a server on a
//! kept directory, `server.ready` and `server.stopped`, against the snapshots kept beside the
//! program's own, in both forms; a start in memory and on a directory, listening where its ready
//! line says (`started`); an act through the client, kept across a kill (`restarted`); a stop by
//! a signal, which lets a held wait go (`stopped`); the held clock (`held`); a task past its
//! seat's cap, started once a place is free (`capped`); acts refused by a guard or at a held seat,
//! each its own reason (`guarded`); a runtime's registration of a prefix, rung at a door on this
//! machine (`regions`), and rung there through a journey of faults on the held clock (`faults`); a
//! wait on the system's clock, answered past its seconds
//! and within a second after (`waited`); a start in production, let in by its issuers alone
//! (`production`), and every leaf that speaks to a plane run against it with a profile's
//! credential command. Then the token
//! that starts of the program keep in one directory, however they race there or are killed. Each
//! server a test starts listens on `127.0.0.1` at a port the system chooses, and is killed when
//! the test ends.

mod capped;
pub(crate) mod drain;
mod faults;
mod guarded;
pub(crate) mod held;
mod postgres;
mod production;
mod refused;
pub(crate) mod regions;
mod restarted;
pub(crate) mod running;
pub mod started;
mod stopped;
mod unread;
mod waited;

use std::path::{Path, PathBuf};

use self::running::Running;
use super::FORMS;

/// The token kept in the start's directory, so that the start prints the same bytes on every run.
const KEPT: &str = "dev_0123456789abcdef0123456789abcdef";

/// Returns the folder of the snapshots.
fn snapshots() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/munus/snapshots")
}

/// Returns the snapshots of `case` in `form` that differ from `printed`, by path, or
/// writes them again when `SNAPSHOTS` asks for it.
fn differing(
    case: &str,
    form: &str,
    printed: impl IntoIterator<Item = (&'static str, Vec<u8>)>,
) -> Vec<String> {
    let overwrite = std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite");
    let mut differ = Vec::new();
    for (file, bytes) in printed {
        let path = snapshots().join(format!("{case}.{form}.{file}"));
        if overwrite {
            std::fs::write(&path, &bytes).unwrap();
        } else if std::fs::read(&path).ok().as_ref() != Some(&bytes) {
            differ.push(path.display().to_string());
        }
    }
    differ
}

/// Returns a folder of the test's own whose directory `kept`, of the mode `0700`, keeps the token [`KEPT`], with the mode `0600`.
fn kept_folder() -> PathBuf {
    kept_folder_named("munus-start")
}

/// Returns the folder `name` of the test's own, made anew, whose directory `kept`, of the mode
/// `0700`, keeps the token [`KEPT`], with the mode `0600`.
fn kept_folder_named(name: &str) -> PathBuf {
    use std::os::unix::fs::OpenOptionsExt as _;

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(folder.join("kept")).unwrap();
    // The start refuses a directory group or others may write, so its mode is set whatever the umask.
    std::fs::set_permissions(
        folder.join("kept"),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(folder.join("kept/token"))
        .unwrap();
    std::io::Write::write_all(&mut file, format!("{KEPT}\n").as_bytes()).unwrap();
    folder
}

/// Returns `printed` with each address of the loopback address written `127.0.0.1:PORT`, the port
/// that a next action names written `--port PORT`, since the system chooses the port, and the
/// test's own `folder`, which a next action names whole, written `FOLDER`.
fn unported(printed: &str, folder: &Path) -> String {
    let printed = printed.replace(&*folder.to_string_lossy(), "FOLDER");
    ["127.0.0.1:", "--port "]
        .into_iter()
        .fold(printed, |printed, before| {
            let mut shown = String::new();
            let mut rest = printed.as_str();
            while let Some(at) = rest.find(before) {
                let (ahead, after) = rest.split_at(at + before.len());
                shown.push_str(ahead);
                shown.push_str("PORT");
                rest = after.trim_start_matches(|digit: char| digit.is_ascii_digit());
            }
            shown.push_str(rest);
            shown
        })
}

/// A server's start lines on a kept directory are what their snapshots hold, in both forms:
/// `server.ready` once it listens, and `server.stopped` once a signal stops it.
///
/// Scenario: the built program, with no variable, run in a folder of the test's own on the line
/// `serve --data kept --port 0 --clock held --space kit --owner owner`, the line the kit's driver
/// starts with, where the directory `kept` already keeps a token with the mode `0600`. Once it is
/// ready, it is sent `SIGTERM`. What varies is the form: JSON, or the readable form asked for with
/// `--human`. The port the system chose is written `PORT`, and the test's folder `FOLDER`.
///
/// Expected behavior:
/// - the port the ready line names is not `0`;
/// - the standard output, the standard error and the exit class, in each form, are byte for byte
///   what the snapshots `serve-start.*` hold: no snapshot differs.
#[test]
fn a_server_s_start_lines_on_a_kept_directory_are_what_their_snapshots_hold_in_both_forms() {
    let folder = kept_folder();
    let line = [
        "--data", "kept", "--port", "0", "--clock", "held", "--space", "kit", "--owner", "owner",
    ];
    let mut differ = Vec::new();
    for (form, asks) in FORMS {
        let words: Vec<&str> = line.iter().chain(asks).copied().collect();
        let mut running = Running::start_in(&folder, &words);
        let ready = running.out_when(|text| text.contains("token"));
        assert!(!ready.contains("127.0.0.1:0\""), "{ready}");
        assert!(!ready.contains("127.0.0.1:0\n"), "{ready}");
        let status = running.signalled("TERM").unwrap();
        let code = status
            .code()
            .map_or_else(|| "none\n".to_owned(), |code| format!("{code}\n"));
        let printed = [
            (
                "stdout",
                unported(&running.out_once(|_| false), &folder).into_bytes(),
            ),
            ("stderr", running.err().into_bytes()),
            ("exit", code.into_bytes()),
        ];
        differ.extend(differing("serve-start", form, printed));
    }
    assert!(
        differ.is_empty(),
        "These snapshots differ from what the program prints: {differ:#?}. Read the change, then run with `SNAPSHOTS=overwrite` to write them again."
    );
}

/// Returns a path of the test's own where nothing is: a directory or a file an earlier run left
/// there is removed.
pub(crate) fn missing(name: &str) -> PathBuf {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    if path.is_dir() {
        std::fs::remove_dir_all(&path).unwrap();
    } else if path.exists() {
        std::fs::remove_file(&path).unwrap();
    }
    path
}

/// Returns the token a server gave in its ready line, none where its first line is no ready line.
fn gave(running: &Running) -> Option<String> {
    running
        .ready()
        .and_then(|ready| ready["token"].as_str().map(str::to_owned))
}

/// Returns what the file `token` of `data` holds but its newline, none where there is none.
fn token_in(data: &Path) -> Option<String> {
    let text = std::fs::read_to_string(data.join("token")).ok()?;
    Some(text.trim_end_matches('\n').to_owned())
}

/// Returns a start of the program on the directory `data`, at a port the system chooses.
fn start_on(data: &Path) -> Running {
    Running::start(&["--data", data.to_str().unwrap(), "--port", "0"])
}

/// Starts of the program that race on one directory keep one token, and none is refused.
///
/// Scenario: twelve directories of the test's own that do not exist, each given as `--data`
/// to six starts of the built program at ports the system chooses, spawned one right after the
/// other; each is killed once the round is read.
///
/// Expected behavior:
/// - every start comes to listen, and its ready line gives the token that the directory's file
///   `token` holds.
#[test]
fn starts_of_the_program_that_race_on_one_directory_keep_one_token_and_none_is_refused() {
    for round in 0..12 {
        let data = missing(&format!("munus-race-{round}"));
        let starts: Vec<Running> = (0..6).map(|_| start_on(&data)).collect();
        let given: Vec<Option<String>> = starts.iter().map(gave).collect();
        let kept = token_in(&data);
        assert!(kept.is_some(), "round {round}");
        for (start, token) in starts.iter().zip(given) {
            assert_eq!(token, kept, "round {round}: {}", start.err());
        }
    }
}

/// Starts of the program killed at any step leave the token whole or none, and the store and the
/// anchor whole, or none of either, so that the next start keeps them and comes to listen.
///
/// Scenario: sixteen directories of the test's own that do not exist, each given as `--data`
/// to eight starts of the built program at ports the system chooses, spawned one right after the
/// other and killed in that order as soon as the last is spawned, so that each is cut short at
/// the step it reached; then to one start more.
///
/// Expected behavior:
/// - the last start comes to listen;
/// - it gives the token that the killed starts kept, where they kept one, and the one the
///   file `token` then holds.
#[test]
fn starts_of_the_program_killed_at_any_step_leave_the_token_whole_or_none() {
    for round in 0..16 {
        let data = missing(&format!("munus-killed-{round}"));
        let mut starts: Vec<Running> = (0..8).map(|_| start_on(&data)).collect();
        for start in &mut starts {
            start.killed();
        }
        let left = token_in(&data);
        let next = start_on(&data);
        let token = gave(&next);
        assert!(token.is_some(), "round {round}: {}", next.err());
        assert_eq!(left.or_else(|| token.clone()), token, "round {round}");
        assert_eq!(token_in(&data), token, "round {round}");
    }
}
