// SPDX-License-Identifier: Apache-2.0
//! The program as a reader meets it: each line's standard output, standard
//! error and exit class, in both forms, against the snapshots kept beside
//! this file, one file for each stream and one, `.exit`, for the exit class;
//! what `serve` prints (`serve`); and what holds of the process for every
//! line: its exit status, the readable form, colour, a closed pipe and a
//! hostile line's time; the program's own version (`version`); the API's routes over the machine in process,
//! through the client (`routes`); A2A beside it (`a2a`); and every leaf run as the program against
//! a running `munus serve --data` (`leaves`). The
//! census, in `cli`'s tests, holds each leaf to the contract through the
//! outermost writer, and leaves these to the host.
//!
//! The program runs with no variable but those a case sets, so that the
//! caller's own `MUNUS_OUTPUT` or `NO_COLOR` never reaches it. Run with
//! `SNAPSHOTS=overwrite` to write the snapshots again, on purpose, as Cargo
//! writes its own.

#[cfg(test)]
mod a2a;
#[cfg(test)]
mod booked;
#[cfg(test)]
mod front;
#[cfg(test)]
mod journeys;
#[cfg(test)]
mod leaves;
#[cfg(test)]
mod routes;
#[cfg(test)]
mod serve;
#[cfg(test)]
mod version;

use std::io::Read as _;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

/// A case: its name, the line after the program's name, and the variables it sets.
type Case = (
    &'static str,
    Vec<String>,
    &'static [(&'static str, &'static str)],
);

/// Returns each case.
fn cases() -> Vec<Case> {
    let words = |line: &[&str]| {
        line.iter()
            .map(|word| (*word).to_owned())
            .collect::<Vec<_>>()
    };
    let half = "a".repeat(100);
    vec![
        ("tree", words(&[]), &[]),
        ("leaf", words(&["describe", "--help"]), &[]),
        ("leaf-whole", words(&["describe", "apply", "--full"]), &[]),
        ("word", words(&["describe", "word", "grant"]), &[]),
        ("reason", words(&["describe", "unknown_name"]), &[]),
        ("code", words(&["describe", "code", "refused"]), &[]),
        ("event", words(&["describe", "event", "act.refused"]), &[]),
        (
            "setting",
            words(&["describe", "setting", "store.data"]),
            &[],
        ),
        ("output", words(&["describe", "output", "failed"]), &[]),
        (
            "skill",
            words(&["describe", "skill", "operating-munus"]),
            &[],
        ),
        ("unknown-name", words(&["describe", "refsued"]), &[]),
        ("unknown-command", words(&["descrbe", "grant"]), &[]),
        ("unknown-option", words(&["describe", "--humn"]), &[]),
        ("invalid-usage", words(&["describe", "word"]), &[]),
        ("invalid-value", words(&["describe", &half, &half]), &[]),
        (
            "invalid-setting",
            words(&["describe", "grant"]),
            &[("MUNUS_OUTPUT", "loud")],
        ),
        (
            "escape",
            words(&[
                "describe",
                "\u{1b}]0;title\u{7}\u{1b}[2J\u{202e}x\u{7f}\u{9b}",
            ]),
            &[],
        ),
        ("long-word", words(&["describe", &"a".repeat(HOSTILE)]), &[]),
        ("serve-leaf", words(&["serve", "--help"]), &[]),
        ("serve-widen", words(&["serve", "--host", "0.0.0.0"]), &[]),
        ("serve-port", words(&["serve", "--port", "65536"]), &[]),
        ("serve-clock", words(&["serve", "--clock", "fast"]), &[]),
        (
            "serve-twice",
            words(&["serve", "--space", "dev", "--space", "eng"]),
            &[],
        ),
    ]
}

/// The length of the hostile word, in bytes. What the tests hold is the
/// program's own bound, `cli::bound::ARGUMENT` (128 bytes), and this is far
/// above it. It stays under what Linux admits for one argument at `execve`,
/// 131,072 bytes with its closing NUL (`MAX_ARG_STRLEN`): a longer word is
/// refused by the system with `E2BIG` before the program starts, which would
/// test the system and not the program. macOS has no such limit for one
/// argument.
const HOSTILE: usize = 100_000;

/// Each form, by the name its snapshots carry, with the words that ask for it.
const FORMS: [(&str, &[&str]); 2] = [("json", &[]), ("human", &["--human"])];

/// Returns what the program printed and its exit class, for `words` under
/// `variables`; the test that calls it fails when the program cannot start.
fn munus(words: &[String], variables: &[(&str, &str)]) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_munus"))
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .output()
}

/// Returns `words` with `more` after them.
fn and(words: &[String], more: &[&str]) -> Vec<String> {
    words
        .iter()
        .cloned()
        .chain(more.iter().map(|word| (*word).to_owned()))
        .collect()
}

/// Returns the three files of `output`, each by the extension of its snapshot.
fn files(output: &Output) -> [(&'static str, Vec<u8>); 3] {
    let code = output.status.code();
    let class = code.map_or_else(|| "none\n".to_owned(), |code| format!("{code}\n"));
    [
        ("stdout", output.stdout.clone()),
        ("stderr", output.stderr.clone()),
        ("exit", class.into_bytes()),
    ]
}

/// Every case prints what its snapshots hold, in both forms.
///
/// Scenario: the built program, with no variable but those a case sets and `SNAPSHOTS` not
/// set to `overwrite`, and a table of twenty-three cases, each a line: the tree; a leaf's help;
/// a leaf's whole description; a word; a reason; a code; an event of the log; a setting; a name an output holds; a skill; lines refused `unknown_name`, `unknown_command`,
/// `unknown_option`, `invalid_usage` and `invalid_value`; `describe grant` under
/// `MUNUS_OUTPUT=loud`; a name that holds the controls of a terminal; a word of 100,000
/// characters; and `serve`'s help and four starts it refuses: an address asked for with
/// `--host 0.0.0.0`, the port 65536, the clock `fast`, and a second `--space`. What varies
/// is the case, and the form: JSON, or the readable form asked for with `--human`.
///
/// Expected behavior:
/// - the standard output, the standard error and the exit class of every case, in each form,
///   are byte for byte what its snapshots hold: no snapshot differs.
#[test]
fn every_case_prints_what_its_snapshots_hold_in_both_forms() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/munus/snapshots");
    let overwrite = std::env::var("SNAPSHOTS").is_ok_and(|value| value == "overwrite");
    let mut differ = Vec::new();
    for (case, words, variables) in cases() {
        for (form, asks) in FORMS {
            for (file, printed) in files(&munus(&and(&words, asks), variables).unwrap()) {
                let path = folder.join(format!("{case}.{form}.{file}"));
                if overwrite {
                    std::fs::write(&path, &printed).unwrap();
                } else if std::fs::read(&path).ok().as_ref() != Some(&printed) {
                    differ.push(path.display().to_string());
                }
            }
        }
    }
    assert!(
        differ.is_empty(),
        "These snapshots differ from what the program prints: {differ:#?}. Read the change, then run with `SNAPSHOTS=overwrite` to write them again."
    );
}

/// In JSON, the program prints its one line and exits with its exit class.
///
/// Scenario: the built program, with no variable but those a case sets, run on each line of
/// the table of cases, in JSON. What varies is the case.
///
/// Expected behavior:
/// - standard output is one line, ended by a newline, and standard error is empty;
/// - the line reads back as an output that `Output::line()` writes back byte for byte;
/// - the exit status is the output's exit class.
#[test]
fn in_json_the_program_prints_its_one_line_and_exits_with_its_class() {
    for (case, words, variables) in cases() {
        let printed = munus(&words, variables).unwrap();
        let stdout = String::from_utf8(printed.stdout).unwrap();
        let line = stdout.strip_suffix('\n').unwrap();
        assert!(!line.contains('\n') && printed.stderr.is_empty(), "{case}");
        let output: wire::Output = serde_json::from_str(line).unwrap();
        assert_eq!(output.line().unwrap(), line, "{case}");
        let class = i32::from(output.exit_class().number());
        assert_eq!(printed.status.code(), Some(class), "{case}");
    }
}

/// In the readable form, a result goes to standard output, a refusal to standard error, and
/// the exit class stays.
///
/// Scenario: the built program, with no variable but those a case sets, run on each line of
/// the table of cases, in JSON and again with `--human`. What varies is the case.
///
/// Expected behavior:
/// - the readable form exits with the same status as JSON;
/// - where JSON exits 0, the rendering is on standard output and nothing is on standard
///   error; where it exits otherwise, the rendering is on standard error and nothing is on
///   standard output.
#[test]
fn in_the_readable_form_a_result_goes_to_stdout_a_refusal_to_stderr_and_the_class_stays() {
    for (case, words, variables) in cases() {
        let json = munus(&words, variables).unwrap();
        let human = munus(&and(&words, &["--human"]), variables).unwrap();
        assert_eq!(human.status.code(), json.status.code(), "{case}");
        let refused = json.status.code() != Some(0);
        assert_eq!(
            (human.stdout.is_empty(), human.stderr.is_empty()),
            (refused, !refused),
            "{case}"
        );
    }
}

/// `MUNUS_OUTPUT` asks for the readable form, the flag `--human` wins, and a value not
/// understood is refused even with the flag.
///
/// Scenario: the built program and the line `describe grant`, run four times: with `--human`
/// and no variable; without it, under `MUNUS_OUTPUT=human`; with it, under
/// `MUNUS_OUTPUT=json`; and with it, under `MUNUS_OUTPUT=loud`.
///
/// Expected behavior:
/// - under `human`, standard output is what the flag prints;
/// - with the flag under `json`, standard output is what the flag prints;
/// - under `loud`, the program exits 2 and prints nothing on standard output;
/// - under `loud`, the rendering on standard error holds `reason: invalid_setting` and
///   `next: none`.
#[test]
fn the_variable_asks_for_the_readable_form_the_flag_wins_and_a_bad_value_is_refused_even_with_the_flag()
 {
    let grant = and(&[], &["describe", "grant"]);
    let flag = munus(&and(&grant, &["--human"]), &[]).unwrap();
    let variable = munus(&grant, &[("MUNUS_OUTPUT", "human")]).unwrap();
    assert_eq!(variable.stdout, flag.stdout);
    let both = munus(&and(&grant, &["--human"]), &[("MUNUS_OUTPUT", "json")]).unwrap();
    assert_eq!(both.stdout, flag.stdout);
    let refused = munus(&and(&grant, &["--human"]), &[("MUNUS_OUTPUT", "loud")]).unwrap();
    let rendered = String::from_utf8(refused.stderr).unwrap();
    assert_eq!(
        (refused.status.code(), refused.stdout.is_empty()),
        (Some(2), true)
    );
    assert!(
        rendered.contains("reason: invalid_setting") && rendered.contains("next: none"),
        "{rendered}"
    );
}

/// No code of the terminal is written to a pipe, or under `NO_COLOR`, whatever the caller
/// gave.
///
/// Scenario: the built program, its streams pipes, asked for the readable form on three
/// lines: `describe`; `clam`, which it refuses; and `describe` with a name that sets the
/// terminal's title and clears its screen. Each runs with no variable and under
/// `NO_COLOR=1`. What varies is the line and the variables.
///
/// Expected behavior:
/// - neither stream holds a control byte but the newline, nor DEL.
#[test]
fn no_code_of_the_terminal_is_written_to_a_pipe_or_under_no_color_whatever_the_caller_gave() {
    let escape = and(
        &[],
        &["describe", "\u{1b}]0;title\u{7}\u{1b}[2J", "--human"],
    );
    for variables in [&[][..], &[("NO_COLOR", "1")][..]] {
        for words in [
            and(&[], &["describe", "--human"]),
            and(&[], &["clam", "--human"]),
            escape.clone(),
        ] {
            let printed = munus(&words, variables).unwrap();
            let raw = |bytes: &[u8]| {
                bytes
                    .iter()
                    .any(|byte| (*byte < 0x20 && *byte != b'\n') || *byte == 0x7f)
            };
            assert!(!raw(&printed.stdout) && !raw(&printed.stderr), "{words:?}");
        }
    }
}

/// The line holds no character at which a reader of lines would end a line.
///
/// Scenario: the built program and the line `describe` with a name that holds NEL, the
/// separators of lines and of paragraphs, a control of C1 and DEL, in JSON and in the
/// readable form.
///
/// Expected behavior:
/// - standard output holds none of NEL, `U+2028`, `U+2029`, `U+009B`, DEL, a carriage
///   return, a vertical tab, a form feed, or the separators `U+001C` to `U+001E`;
/// - it holds one newline, at its end;
/// - its line reads back as an output that `Output::line()` writes back byte for byte;
/// - the rendering on standard error holds none of those characters either;
/// - every line of the rendering ends with a newline.
#[test]
fn the_line_holds_no_character_at_which_a_reader_of_lines_would_end_a_line() {
    let name = "a\u{85}b\u{2028}c\u{9b}d\u{7f}e\u{2029}f";
    let printed = munus(&and(&[], &["describe", name]), &[]).unwrap();
    let stdout = String::from_utf8(printed.stdout).unwrap();
    let enders = [
        '\u{85}', '\u{2028}', '\u{2029}', '\u{9b}', '\u{7f}', '\r', '\u{b}', '\u{c}', '\u{1c}',
        '\u{1d}', '\u{1e}',
    ];
    assert!(!stdout.contains(enders), "{stdout:?}");
    assert_eq!(
        (stdout.matches('\n').count(), stdout.ends_with('\n')),
        (1, true)
    );
    let output: wire::Output = serde_json::from_str(stdout.trim_end()).unwrap();
    assert_eq!(output.line().unwrap(), stdout.trim_end());
    let rendered = munus(&and(&[], &["describe", name, "--human"]), &[]).unwrap();
    let rendered = String::from_utf8(rendered.stderr).unwrap();
    assert!(!rendered.contains(enders), "{rendered:?}");
    assert_eq!(rendered.matches('\n').count(), rendered.lines().count());
}

/// Help prints the same bytes as `describe`, and `describe tree` gives the same result and
/// offers the same next actions.
///
/// Scenario: the built program with no variable, run on four pairs of lines: `--help` and
/// `describe`; the empty line and `describe`; `describe --help` and `describe describe`; and
/// `describe tree` and `describe`.
///
/// Expected behavior:
/// - `--help` prints on standard output the bytes that `describe` prints;
/// - the empty line prints the bytes that `describe` prints;
/// - `describe --help` prints the bytes that `describe describe` prints;
/// - the outputs of `describe tree` and `describe` differ in `args` alone, which are the key
///   `tree` for the one and empty for the other;
/// - `describe` offers three next actions.
#[test]
fn help_prints_the_same_bytes_as_describe() {
    let line = |words: &[&str]| munus(&and(&[], words), &[]).unwrap().stdout;
    assert_eq!(line(&["--help"]), line(&["describe"]));
    assert_eq!(line(&[]), line(&["describe"]));
    assert_eq!(
        line(&["describe", "--help"]),
        line(&["describe", "describe"])
    );
    let output =
        |words: &[&str]| -> serde_json::Value { serde_json::from_slice(&line(words)).unwrap() };
    let (mut keyed, bare) = (output(&["describe", "tree"]), output(&["describe"]));
    assert_eq!(keyed["args"], serde_json::json!({ "key": "tree" }));
    assert_eq!(bare["args"], serde_json::json!({}));
    keyed["args"] = bare["args"].clone();
    assert_eq!(keyed, bare);
    assert_eq!(bare["next_actions"].as_array().map(Vec::len), Some(3));
}

/// A closed pipe on a success exits 1, with a note.
///
/// Scenario: the built program with no variable, run on the line `describe`, which succeeds,
/// with its standard output a pipe whose reader is closed before the program starts, so that
/// its first write always meets a closed pipe.
///
/// Expected behavior:
/// - it exits 1;
/// - standard error is asserted whole, one line:
///   ``note: `munus` stopped on a fault of its own: a stream could not be written.``.
#[test]
fn a_closed_pipe_on_a_success_exits_one_with_a_note() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let mut child = Command::new(env!("CARGO_BIN_EXE_munus"))
        .arg("describe")
        .env_clear()
        .stdout(writer)
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let status = child.wait().unwrap();
    let mut note = String::new();
    child
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut note)
        .unwrap();
    assert_eq!(status.code(), Some(1));
    assert_eq!(
        note,
        "note: `munus` stopped on a fault of its own: a stream could not be written.\n"
    );
}

/// A hostile line, and the widest line the bounds admit, are answered in well under a second
/// and at a bounded length.
///
/// Scenario: the built program with no variable, started once beforehand so that its first
/// start is not timed, and eight lines: `describe` with a word of 100,000 characters; a path
/// of 100,000 characters; `describe --x` with a word of 120; 40,000 words; `describe` with
/// 60,000 words; the widest line the bounds admit, `bound::WORDS` words of
/// `bound::ARGUMENT` characters; `describe` with one word fewer of that width; and `serve`,
/// whose `--data` widens its line's bound, with one word fewer of `bound::DIRECTORY`
/// characters. What varies is the line.
///
/// Expected behavior:
/// - each is answered in under 500 milliseconds;
/// - each prints on standard output at most `bound::REFUSAL` bytes and its newline.
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "this test measures how long a hostile line takes on the system's clock"
)]
fn a_hostile_line_and_the_widest_the_bounds_admit_are_answered_in_well_under_a_second_and_bounded()
{
    let wide = "w".repeat(cli::bound::ARGUMENT);
    let widest: Vec<String> = vec![wide.clone(); cli::bound::WORDS];
    let mut under_describe = and(&[], &["describe"]);
    under_describe.extend(vec![wide; cli::bound::WORDS - 1]);
    let mut under_serve = and(&[], &["serve"]);
    under_serve.extend(vec![
        "s".repeat(cli::bound::DIRECTORY);
        cli::bound::WORDS - 1
    ]);
    // The system's first start of a freshly built program is not the line's work: start it once, untimed.
    munus(&and(&[], &["describe"]), &[]).unwrap();
    for words in [
        and(&[], &["describe", &"a".repeat(HOSTILE)]),
        and(&[], &[&"b".repeat(HOSTILE)]),
        and(&[], &["describe", "--x", &"c".repeat(120)]),
        vec!["zz".to_owned(); 40_000],
        and(&["describe".to_owned()], &vec!["zz"; 60_000]),
        widest,
        under_describe,
        under_serve,
    ] {
        let started = std::time::Instant::now();
        let printed = munus(&words, &[]).unwrap();
        let took = started.elapsed();
        assert!(took.as_millis() < 500, "{took:?}");
        assert!(
            printed.stdout.len() <= cli::bound::REFUSAL + 1,
            "{}",
            printed.stdout.len()
        );
    }
}
