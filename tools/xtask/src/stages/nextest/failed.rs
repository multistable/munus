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

/// The most of a failed test's panic that its finding quotes, in characters: as much as the stage
/// quotes of what Docker printed ([`QUOTED`]). It holds an assertion's message and the two values
/// it compared, as a test prints them, and cuts a value printed as a whole document, so that the
/// finding stays a line to read. The whole is in the run's report ([`report`]).
pub const SAID: usize = QUOTED;

/// Returns the finding for one failed test: at the line where it panicked,
/// else at the manifest of the crate it belongs to. It says what the test's
/// panic said, its lines in one, up to the note on a backtrace: an
/// assertion's message and the values it compared. Past [`SAID`] characters
/// it is cut, and the finding names the report that holds the whole.
#[must_use]
pub fn finding(case: &Failed, context: &Context) -> Finding {
    let panic = case
        .text
        .lines()
        .chain(case.message.lines())
        .find_map(|line| line.split_once(" panicked at ").map(|(_, place)| place));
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
        .skip_while(|line| !line.contains(" panicked at "))
        .skip(1)
        .take_while(|line| {
            !line.contains(" panicked at ")
                && !line.starts_with("note: run with `RUST_BACKTRACE")
                && !line.starts_with("stack backtrace:")
        })
        .map(str::trim)
        .filter(|line| !line.is_empty())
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

    /// A failed assertion's finding holds the two values it compared, its lines in one.
    ///
    /// Scenario: the same workspace, and the test `tests::fails`, which panicked at line 27 of its
    /// crate's root on an `assert_eq!` that says its seed, printing the values it compared on a
    /// line each, then the note on a backtrace.
    ///
    /// Expected behavior:
    /// - the finding's message is the whole ``The test `tests::fails` failed: assertion `left ==
    ///   right` failed: seed 6 left: [1, 2] right: [1, 3].``, one line.
    #[test]
    fn a_failed_assertion_s_finding_holds_the_two_values_it_compared() {
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
                   assertion `left == right` failed: seed 6\n  left: [1, 2]\n right: [1, 3]\n\
                   note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"
                .to_owned(),
            ..Failed::default()
        };

        assert_eq!(
            finding(&case, &context()).message,
            "The test `tests::fails` failed: assertion `left == right` failed: seed 6 left: [1, 2] right: [1, 3]."
        );
    }

    /// A panic longer than the stage quotes is cut, and its finding names where the whole is.
    ///
    /// Scenario: the same test, whose assertion compared a value of 5000 characters with a short
    /// one.
    ///
    /// Expected behavior:
    /// - the message is the start of the panic's words, its first 4000 characters, the assertion
    ///   and the start of the long value among them, then that it was cut at 4000 characters and
    ///   that the whole of the test's output is in `target/nextest/verify/junit.xml`.
    #[test]
    fn a_panic_past_the_bound_is_cut_and_its_finding_names_where_the_whole_is() {
        let long = "x".repeat(5_000);
        let case = Failed {
            class: "a".to_owned(),
            name: "tests::fails".to_owned(),
            text: format!(
                "thread 'tests::fails' (7) panicked at crates/a/src/lib.rs:27:9:\n\
                 assertion `left == right` failed: seed 6\n  left: \"{long}\"\n right: \"y\"\n"
            ),
            ..Failed::default()
        };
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
