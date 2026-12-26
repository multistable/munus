// SPDX-License-Identifier: Apache-2.0
//! The credential command, bounded as the program runs it: in time, by the profile's
//! `credential_wait`, its whole process group killed past it, and in length, 8 KiB, as a credential
//! in `MUNUS_TOKEN` is; each refused before any call.

use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use super::{Place, Printed, holds_none, leaf};

/// Returns whether the process `id` has ended, gone or ended and not yet reaped, looking again
/// every 10 ms for a second, as a killed process ends once it runs again.
fn gone(id: &str) -> bool {
    let (_kept, never) = mpsc::channel::<()>();
    (0..100).any(|_| {
        let shown = Command::new("ps")
            .args(["-o", "stat=", "-p", id])
            .output()
            .unwrap();
        let stat = String::from_utf8_lossy(&shown.stdout).trim().to_owned();
        let ended = stat.is_empty() || stat.starts_with('Z');
        if !ended {
            let _waited = never.recv_timeout(Duration::from_millis(10));
        }
        ended
    })
}

/// A credential command is bounded in time and in length, as the program runs it: one that does
/// not end within the profile's `credential_wait` is killed with every program it started, and one
/// that prints more than 8 KiB is ended there, each refused `credential_unusable` before any call.
/// A credential of more than 8 KiB in `MUNUS_TOKEN` is refused before any call too, so that no
/// start sends a token that a server must refuse with a 431.
///
/// Scenario: no server running, and for each line a profile of its own, named by `MUNUS_PROFILE`,
/// naming one and a `credential_wait` of 1 second. At once, `munus register --role agent` as `ana`,
/// `bo` and `cy`, with, as `credential`: a command that sleeps 30 seconds; one that starts a sleep
/// of 30 seconds in the background, which holds its output, writes that sleep's id to a file,
/// prints a text the run makes and ends; and `yes`. Then as `dee`, with no command and
/// `MUNUS_TOKEN` set to 8,193 bytes; then `munus session` as `dee`.
///
/// Expected behavior:
/// - the first two are refused `credential_unusable`, source `/bin/sh`, saying that it did not end
///   within 1 second, and the sleep left behind has ended;
/// - `yes` is refused, source `yes`, saying that it printed more than 8 KiB;
/// - `MUNUS_TOKEN`'s is refused, source `MUNUS_TOKEN`, saying that it holds more than 8 KiB, and
///   `session` finds no session: no start was kept;
/// - the text the command printed is in no output.
#[test]
fn a_credential_command_is_bounded_in_time_and_length() {
    let place = Place::made("bounded");
    let left = place.path().join("left");
    let planted = format!("planted{}", std::process::id());
    let commands = [
        ("ana", r#"["/bin/sh", "-c", "sleep 30"]"#.to_owned()),
        (
            "bo",
            format!(
                r#"["/bin/sh", "-c", "sleep 30 & echo $! > '{}'; echo {planted}"]"#,
                left.display()
            ),
        ),
        ("cy", r#"["yes"]"#.to_owned()),
    ];
    let profiles: Vec<(&str, String)> = (commands.iter())
        .map(|(key, command)| {
            let file = place.path().join(format!("{key}.toml"));
            let text = format!(
                "server = \"http://127.0.0.1:1\"\ncredential = {command}\ncredential_wait = 1\n"
            );
            std::fs::write(&file, text).unwrap();
            (*key, file.to_string_lossy().into_owned())
        })
        .collect();

    let refused: Vec<Printed> = std::thread::scope(|scope| {
        let running: Vec<_> = (profiles.iter())
            .map(|(key, file)| {
                let place = &place;
                scope.spawn(move || {
                    leaf(
                        place,
                        key,
                        &["register", "--role", "agent"],
                        &[("MUNUS_PROFILE", file)],
                    )
                })
            })
            .collect();
        running.into_iter().map(|run| run.join().unwrap()).collect()
    });
    std::fs::write(
        place.path().join("profile/munus/profile.toml"),
        "server = \"http://127.0.0.1:1\"\n",
    )
    .unwrap();
    let long = leaf(
        &place,
        "dee",
        &["register", "--role", "agent"],
        &[("MUNUS_TOKEN", &"a".repeat(8_193))],
    );
    let none = leaf(&place, "dee", &["session"], &[]);

    for (printed, (source, said)) in refused.iter().zip([
        ("/bin/sh", "it did not end within 1 second"),
        ("/bin/sh", "it did not end within 1 second"),
        ("yes", "it printed more than 8 KiB"),
    ]) {
        let error = &printed.line["error"];
        assert_eq!(error["reason"], "credential_unusable", "{}", printed.line);
        assert_eq!(error["details"]["source"], source, "{}", printed.line);
        assert_eq!(error["details"]["why"], said, "{}", printed.line);
    }
    let id = std::fs::read_to_string(&left).unwrap();
    assert!(gone(id.trim()), "the sleep {id} still runs");
    let error = &long.line["error"];
    assert_eq!(error["reason"], "credential_unusable", "{}", long.line);
    assert_eq!(error["details"]["source"], "MUNUS_TOKEN", "{}", long.line);
    assert_eq!(
        error["details"]["why"], "it holds more than 8 KiB",
        "{}",
        long.line
    );
    assert_eq!(none.line["error"]["reason"], "no_session", "{}", none.line);
    let printed: Vec<&str> = (refused.iter())
        .map(|printed| printed.streams.as_str())
        .collect();
    holds_none(&printed, &[&planted]);
}
