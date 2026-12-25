// SPDX-License-Identifier: Apache-2.0
//! The program's own version, as the program says it: `munus --version`, and `munus describe
//! --version`, which it is read as; and `munus describe version`, which describes the name
//! `version` that outputs hold.

use serde_json::{Value, json};

use super::munus;

/// `munus --version` prints one line of JSON whose result is the program's own version, and
/// exits 0.
///
/// Scenario: the built program with no variable, run on `--version`.
///
/// Expected behavior:
/// - it exits 0, and standard error is empty;
/// - standard output is one line, whose command is `describe` and whose result, asserted whole, is
///   `version`, the version the program was built at;
/// - it offers no next action.
#[test]
fn the_program_says_its_own_version() {
    let printed = munus(&["--version".to_owned()], &[]).unwrap();

    let stdout = String::from_utf8(printed.stdout).unwrap();
    assert_eq!(printed.status.code(), Some(0), "{stdout}");
    assert_eq!(String::from_utf8(printed.stderr).unwrap(), "");
    let line: Value = serde_json::from_str(stdout.strip_suffix('\n').unwrap()).unwrap();
    assert_eq!(line["command"], "describe");
    assert_eq!(
        line["result"],
        json!({ "version": env!("CARGO_PKG_VERSION") })
    );
    assert_eq!(line["next_actions"], json!([]));
}

/// `--version` prints the bytes that `describe --version` prints, in both forms.
///
/// Scenario: the built program with no variable, run on `--version` and on `describe --version`,
/// each in JSON and with `--human`.
///
/// Expected behavior:
/// - in each form the two print the same bytes on standard output, and exit 0.
#[test]
fn the_flag_prints_what_describe_prints_with_it() {
    for form in [&[][..], &["--human"][..]] {
        let line = |words: &[&str]| {
            let words: Vec<String> = (words.iter().chain(form))
                .map(|word| (*word).to_owned())
                .collect();
            let printed = munus(&words, &[]).unwrap();
            (printed.status.code(), printed.stdout)
        };

        let flag = line(&["--version"]);

        assert_eq!(flag.0, Some(0), "{form:?}");
        assert_eq!(flag, line(&["describe", "--version"]), "{form:?}");
    }
}

/// `munus describe version` describes the name `version` that outputs hold, not the program's own
/// version.
///
/// Scenario: the built program with no variable, run on `describe version`.
///
/// Expected behavior:
/// - it exits 0;
/// - its line is asserted whole: the name's four places, the first the key `version` of what
///   `describe` prints for `--version`, then the check of `doctor` and the version that a card's
///   runtime gives itself, in what the acts and in what the reads print; its `args`, the name
///   alone; and its one next action, `munus describe output id`.
#[test]
fn describe_version_describes_the_name_that_outputs_hold() {
    let printed = munus(&["describe".to_owned(), "version".to_owned()], &[]).unwrap();

    assert_eq!(printed.status.code(), Some(0));
    let line: Value = serde_json::from_slice(&printed.stdout).unwrap();
    assert_eq!(
        line,
        json!({
            "ok": true,
            "command": "describe",
            "args": { "name": "version" },
            "result": { "output": { "name": "version", "places": [
                { "key": {
                    "leaves": ["describe"],
                    "at": "/anyOf/0/oneOf/9/properties/version",
                    "meaning": "The program's own version, as its build states it."
                } },
                { "member": {
                    "leaves": ["doctor"],
                    "at": "/properties/doctor/properties/checks/items/properties/id/oneOf/2",
                    "meaning": "The server's release is this program's."
                } },
                { "key": {
                    "leaves": ["pull", "attend", "cursor", "card"],
                    "at": "/$defs/CardKept/properties/version",
                    "meaning": "The version its runtime gives itself."
                } },
                { "key": {
                    "leaves": ["read", "wait"],
                    "at": "/$defs/CardSeen/properties/version",
                    "meaning": "The version its runtime gives itself."
                } }
            ] } },
            "next_actions": [{
                "command": "munus describe output id",
                "description": "Describe a name its places hold beside it"
            }]
        })
    );
}
