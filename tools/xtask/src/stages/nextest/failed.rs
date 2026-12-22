// SPDX-License-Identifier: Apache-2.0
//! The finding of a failed test: at the line where it panicked, with what
//! its panic said, the values an assertion compared among it, in one line.

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, relative};
use crate::junit::Failed;
use crate::stage::cargo_messages::place;

use super::containers::QUOTED;
use super::report;

/// The most of a failed test's panic that its finding quotes, in characters as the finding prints
/// them, each run of whitespace one space: as much as the stage quotes of what Docker printed
/// ([`QUOTED`]). It holds an assertion's message and the two values it compared, as a test prints
/// them, and cuts a value printed as a whole document, so that the finding stays a line to read.
/// The whole, each space as it was, is in the run's report ([`report`]).
pub const SAID: usize = QUOTED;

/// Returns the finding for one failed test: at the line where it panicked,
/// else at the manifest of the crate it belongs to. It says what the test's
/// panic said, its lines in one, up to the note on a backtrace, a backtrace
/// or a second panic: an assertion's message and the values it compared.
/// Past [`SAID`] characters it is cut, and the finding names the report that
/// holds the whole.
#[must_use]
pub fn finding(case: &Failed, context: &Context) -> Finding {
    let panic = case
        .text
        .lines()
        .chain(case.message.lines())
        .find_map(opened);
    let crate_name = case.class.split("::").next().unwrap_or_default();
    let (path, line) = panic.map_or_else(
        || {
            let manifest = context
                .packages
                .iter()
                .find(|package| package.name == crate_name)
                .map_or("Cargo.toml", |package| package.manifest.as_str());
            (manifest.to_owned(), 1)
        },
        |place_text| place(place_text.trim_end_matches(':')),
    );
    let said = (case.text.lines())
        .skip_while(|line| opened(line).is_none())
        .skip(1)
        .take_while(|line| {
            opened(line).is_none()
                && !line.starts_with("note: run with `RUST_BACKTRACE")
                && !line.starts_with("stack backtrace:")
        })
        .flat_map(str::split_whitespace)
        .collect::<Vec<_>>()
        .join(" ");
    let message = if said.is_empty() {
        format!("The test `{}` failed.", case.name)
    } else if said.chars().count() > SAID {
        let start: String = said.chars().take(SAID).collect();
        let whole = relative(&report(context).to_string_lossy(), &context.root);
        format!(
            "The test `{}` failed: {start}…, cut at {SAID} characters; the whole of its output is in `{whole}`",
            case.name
        )
    } else {
        format!("The test `{}` failed: {said}", case.name)
    };
    Finding::new(
        Staged::Nextest,
        &relative(&path, &context.root),
        line,
        &message,
        &format!(
            "Run `cargo nextest run --workspace {}` to read its output, and correct the test or the code.",
            case.name
        ),
    )
}

/// Returns the place that `line` names when it opens a panic as the runtime prints one, `thread
/// '<name>' panicked at <place>`: with the thread's id in brackets after its name where the
/// toolchain prints one, and after the `* ` by which nextest lists a panic among the ways a test
/// failed. A line of a value that holds those words opens none, since a value's line opens
/// otherwise.
fn opened(line: &str) -> Option<&str> {
    let named = line
        .strip_prefix("* ")
        .unwrap_or(line)
        .strip_prefix("thread '")?;
    named.match_indices('\'').find_map(|(at, _)| {
        let after = named.get(at + 1..)?;
        let after = match after.strip_prefix(" (") {
            Some(id) => {
                let (digits, rest) = id.split_once(") ")?;
                let numbered =
                    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit());
                numbered.then_some(rest)?
            }
            None => after.strip_prefix(' ')?,
        };
        after.strip_prefix("panicked at ")
    })
}

#[cfg(test)]
mod tests {
    use super::finding;
    use crate::context::{Context, Package};
    use crate::junit::Failed;
    use std::path::PathBuf;

    fn context() -> Context {
        Context {
            root: PathBuf::from("/r"),
            target: PathBuf::from("/r/target"),
            cargo: "cargo".to_owned(),
            packages: vec![Package {
                name: "a".to_owned(),
                manifest: "crates/a/Cargo.toml".to_owned(),
                published: None,
                tests_take: Vec::new(),
            }],
            models: Vec::new(),
            node_projects: Vec::new(),
            pins: Vec::new(),
            home: "tools/xtask".to_owned(),
            change: crate::context::Change::Unknown(String::new()),
            measured: None,
            reads: crate::context::Reads::Known(Vec::new()),
        }
    }

    /// The test `tests::fails` of the crate `a`, failed with `text` as nextest reports it.
    fn failed(text: &str) -> Failed {
        Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: text.to_owned(),
            ..Failed::default()
        }
    }

    /// A failed test is a finding where it panicked, with what it said.
    ///
    /// Scenario: a workspace of one crate `a` at `crates/a`, and its test
    /// `tests::fails`, which panicked at line 27 of its crate's root, saying
    /// its assertion failed.
    ///
    /// Expected behavior:
    /// - the finding is the whole
    ///   ``[nextest] crates/a/src/lib.rs:27: The test `tests::fails` failed: assertion failed: one and one. — fix: Run `cargo nextest run --workspace tests::fails` to read its output, and correct the test or the code.``.
    #[test]
    fn a_failed_test_is_found_where_it_panicked_with_what_it_said() {
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\nassertion failed: one and one\n".to_owned(),
            ..Failed::default()
        };

        assert_eq!(
            finding(&case, &context()).to_string(),
            "[nextest] crates/a/src/lib.rs:27: The test `tests::fails` failed: assertion failed: one and one. — fix: Run `cargo nextest run --workspace tests::fails` to read its output, and correct the test or the code."
        );
    }

    /// A failed assertion's finding holds the two values it compared, its lines in one, and
    /// nothing that follows them.
    ///
    /// Scenario: the same workspace, and the test `tests::fails`, which panicked at line 27 of its
    /// crate's root on an `assert_eq!` that says its seed, printing the values it compared on a
    /// line each, then, in turn, the note on a backtrace; a backtrace; a second panic.
    ///
    /// Expected behavior:
    /// - in each turn, the finding's message is the whole ``The test `tests::fails` failed:
    ///   assertion `left == right` failed: seed 6 left: [1, 2] right: [1, 3].``, one line: the
    ///   note, the backtrace's frames and the second panic's words are none of it.
    #[test]
    fn a_failed_assertion_s_finding_holds_the_two_values_it_compared() {
        let then = [
            "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n",
            "stack backtrace:\n   0: std::panicking::begin_panic\n",
            "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:31:5:\nthe second words\n",
        ];
        for after in then {
            let case = failed(&format!(
                "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
                 assertion `left == right` failed: seed 6\n  left: [1, 2]\n right: [1, 3]\n{after}"
            ));

            assert_eq!(
                finding(&case, &context()).message,
                "The test `tests::fails` failed: assertion `left == right` failed: seed 6 left: [1, 2] right: [1, 3].",
                "{after}"
            );
        }
    }

    /// A value that holds the words of a panic or of a backtrace is quoted with the other.
    ///
    /// Scenario: the same test, whose `assert_eq!` compared a string that holds `thread 'x'
    /// panicked at a.rs:1:1:` with one that holds `stack backtrace:`, each printed on its line
    /// as the runtime prints a value, then the note on a backtrace.
    ///
    /// Expected behavior:
    /// - the finding is at line 27 of `crates/a/src/lib.rs`, where the test panicked;
    /// - its message holds the assertion and both values whole.
    #[test]
    fn a_value_holding_the_words_of_a_panic_or_a_backtrace_is_quoted_with_the_other() {
        let case = failed(
            "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
             assertion `left == right` failed\n  left: \"thread 'x' panicked at a.rs:1:1:\"\n\
             \x20right: \"stack backtrace: none\"\n\
             note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n",
        );

        let found = finding(&case, &context());

        assert_eq!(
            (found.path.as_str(), found.line, found.message.as_str()),
            (
                "crates/a/src/lib.rs",
                27,
                "The test `tests::fails` failed: assertion `left == right` failed left: \"thread 'x' panicked at a.rs:1:1:\" right: \"stack backtrace: none\"."
            )
        );
    }

    /// A panic that nextest lists among the ways a test failed is read as one it prints alone.
    ///
    /// Scenario: the same test, which panicked in a destructor while unwinding and so aborted:
    /// nextest says two errors occurred, and lists the abort and the panic each after `* `, the
    /// panic from a toolchain that prints no thread's id, its words indented under it.
    ///
    /// Expected behavior:
    /// - the finding is at line 27 of `crates/a/src/lib.rs`;
    /// - its message is the panic's words, ``panic in a destructor during cleanup``.
    #[test]
    fn a_panic_that_nextest_lists_among_the_test_s_errors_is_read_as_one_it_prints_alone() {
        let case = failed(
            "2 errors occurred executing test:\n\
             * process aborted with signal 6 (SIGABRT)\n\
             * thread 'tests::fails' panicked at crates/a/src/lib.rs:27:9:\n\
             \x20 panic in a destructor during cleanup\n",
        );

        let found = finding(&case, &context());

        assert_eq!(
            (found.path.as_str(), found.line, found.message.as_str()),
            (
                "crates/a/src/lib.rs",
                27,
                "The test `tests::fails` failed: panic in a destructor during cleanup."
            )
        );
    }

    /// A panic longer than the stage quotes is cut, and its finding names where the whole is.
    ///
    /// Scenario: the same test, whose assertion compared a value of 5000 characters, each `é`,
    /// which is two bytes, with a short one.
    ///
    /// Expected behavior:
    /// - the message is the start of the panic's words, its first 4000 characters, the assertion
    ///   and the start of the long value among them, then that it was cut at 4000 characters and
    ///   that the whole of the test's output is in `target/nextest/verify/junit.xml`.
    #[test]
    fn a_panic_past_the_bound_is_cut_and_its_finding_names_where_the_whole_is() {
        let long = "é".repeat(5_000);
        let case = failed(&format!(
            "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
             assertion `left == right` failed: seed 6\n  left: \"{long}\"\n right: \"y\"\n"
        ));
        let said =
            format!("assertion `left == right` failed: seed 6 left: \"{long}\" right: \"y\"");
        let start: String = said.chars().take(4_000).collect();

        assert_eq!(
            finding(&case, &context()).message,
            format!(
                "The test `tests::fails` failed: {start}…, cut at 4000 characters; the whole of its output is in `target/nextest/verify/junit.xml`."
            )
        );
    }

    /// A panic of as many characters as the stage quotes is whole, and one more is cut.
    ///
    /// Scenario: the same test, whose `panic!` said 4000 characters, each `é`, which is two bytes;
    /// and then one that said 4001.
    ///
    /// Expected behavior:
    /// - the first finding's message holds the 4000 characters whole, with no word of a cut;
    /// - the second's holds the first 4000 of its 4001, then that it was cut at 4000 characters.
    #[test]
    fn a_panic_of_as_many_characters_as_the_stage_quotes_is_whole_and_one_more_is_cut() {
        let said = |count: usize| {
            failed(&format!(
                "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n{}\n",
                "é".repeat(count)
            ))
        };
        let whole = "é".repeat(4_000);

        assert_eq!(
            finding(&said(4_000), &context()).message,
            format!("The test `tests::fails` failed: {whole}.")
        );
        assert_eq!(
            finding(&said(4_001), &context()).message,
            format!(
                "The test `tests::fails` failed: {whole}…, cut at 4000 characters; the whole of its output is in `target/nextest/verify/junit.xml`."
            )
        );
    }

    /// A panic's runs of whitespace count as the one space its finding prints of each.
    ///
    /// Scenario: the same test, whose assertion compared a value holding 5000 spaces between `a`
    /// and `b` with the value `c`.
    ///
    /// Expected behavior:
    /// - the finding's message holds the assertion and both values, the 5000 spaces as one, with
    ///   no word of a cut.
    #[test]
    fn a_panic_s_runs_of_whitespace_count_as_the_one_space_its_finding_prints() {
        let case = failed(&format!(
            "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
             assertion `left == right` failed\n  left: \"a{}b\"\n right: \"c\"\n",
            " ".repeat(5_000)
        ));

        assert_eq!(
            finding(&case, &context()).message,
            "The test `tests::fails` failed: assertion `left == right` failed left: \"a b\" right: \"c\"."
        );
    }

    /// A failed test that did not panic is a finding at its crate's manifest.
    ///
    /// Scenario: the same workspace, and the test `hangs` of the binary
    /// `a::outer`, which failed with no text.
    ///
    /// Expected behavior:
    /// - the finding is at line 1 of `crates/a/Cargo.toml`;
    /// - its message is ``The test `hangs` failed.``.
    #[test]
    fn a_test_that_did_not_panic_is_found_at_its_crate_s_manifest() {
        let case = Failed {
            class: "a::outer".to_owned(),
            name: "hangs".to_owned(),
            ..Failed::default()
        };

        let found = finding(&case, &context());

        assert_eq!(
            (found.path.as_str(), found.line),
            ("crates/a/Cargo.toml", 1)
        );
        assert_eq!(found.message, "The test `hangs` failed.");
    }
}
