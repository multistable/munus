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

/// A line of flags alone that holds `--version` prints what `describe` prints with those flags.
///
/// Scenario: the built program with no variable, run on nine lines of flags alone, each holding
/// `--version`, and on `describe` followed by the same flags: `--version` alone; with `--human`,
/// before and after it; with `--help`; twice; with a flag that `describe` does not take, before and
/// after it; with a value; and with a closing `--`.
///
/// Expected behavior:
/// - each pair prints the same bytes on standard output and on standard error, and exits the same;
/// - the lines exit 0, but the one given twice, the two with the flag that is not taken and the one
///   with a value, which exit 2.
#[test]
fn the_flag_prints_what_describe_prints_with_it() {
    for (flags, exit) in [
        ("--version", 0),
        ("--version --human", 0),
        ("--human --version", 0),
        ("--version --help", 0),
        ("--version --version", 2),
        ("--version --undeclared", 2),
        ("--undeclared --version", 2),
        ("--version=1", 2),
        ("--version --", 0),
    ] {
        let line = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            let printed = munus(&words, &[]).unwrap();
            (printed.status.code(), printed.stdout, printed.stderr)
        };

        let root = line(flags);

        assert_eq!(root.0, Some(exit), "{flags}");
        assert_eq!(root, line(&format!("describe {flags}")), "{flags}");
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
