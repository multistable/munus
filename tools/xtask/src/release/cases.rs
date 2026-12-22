// SPDX-License-Identifier: Apache-2.0
//! The cases that the release's own scripts hold of themselves, each run by
//! the stage with the count of cases it holds ([`SCRIPTS`]).
//! `packaging/package.py check` plants each fault in a good wheel and holds
//! that the one list of what a wheel may hold refuses it, and holds `PyPI`'s
//! rule for a platform tag, the tags against a binary's header, the locks,
//! the build tools' licences, npm's order, the npm packages' lack of install
//! scripts and the one gzip, and plants each fault in the Python client's
//! good wheel and source distribution, and in the TypeScript client's good
//! npm package, its `dist/` and its `package.json`, as well. `packaging/review.py check` holds which release
//! is the last. `packaging/gate.py check` holds each condition of the gate,
//! and `packaging/published.py cases` each registry's whole path, on recorded
//! answers of GitHub and of the registries. `packaging/approval.py check`
//! signs and verifies with keys it makes, and holds each refusal of the
//! signed approval and of a change to its signers. `packaging/npm/check.js` runs the
//! package that chooses with no platform's package, with `MUNUS_BINARY`, and
//! with its platform's package, and holds that it asks no network. Each
//! prints one line a case, `pass: …` or `FAIL: …`. A failed case, a script
//! that fails with none failed, or another count of cases than the stage
//! holds, is a finding on the script. And every Python file of `packaging/`
//! holds at most [`LINES`] lines, as a Rust file does (`STRUCT-001`).

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::release::LINT;
use crate::release::script;
use crate::stage::tool::Tool;
use crate::system::{Invocation, System};

/// The chooser's cases, from the root, which Node runs.
pub const CHOOSER_CASES: &str = "packaging/npm/check.js";

/// Each script of `packaging/` that `uv` runs with its own cases: its path,
/// the argument that runs them, and how many cases it holds.
pub const SCRIPTS: [(&str, &str, usize); 5] = [
    ("packaging/package.py", "check", 145),
    ("packaging/review.py", "check", 9),
    ("packaging/gate.py", "check", 17),
    ("packaging/published.py", "cases", 16),
    ("packaging/approval.py", "check", 60),
];

/// The most lines a Python file of `packaging/` holds, the number that
/// `STRUCT-001` holds a Rust file to.
pub const LINES: usize = 500;

/// Every Python file of `packaging/`, at any depth, with its text, each path
/// from the root.
#[must_use]
pub fn scripts(context: &Context, system: &dyn System) -> Vec<(String, String)> {
    crate::release::stated::under(system, &context.root.join("packaging"))
        .into_iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "py"))
        .filter_map(|path| {
            let text = system.read(&path).ok()?;
            let shown = crate::finding::relative(&path.display().to_string(), &context.root);
            Some((shown, text))
        })
        .collect()
}

/// The finding of each Python file of `files`, each a path and its text,
/// that holds more than [`LINES`] lines.
#[must_use]
pub fn sizes(files: &[(String, String)]) -> Vec<Finding> {
    files
        .iter()
        .filter(|(path, _)| {
            std::path::Path::new(path)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("py"))
        })
        .filter_map(|(path, text)| {
            let lines = text.lines().count();
            (lines > LINES).then(|| {
                Finding::new(
                    LINT,
                    path,
                    1,
                    &format!("`{path}` holds {lines} lines, and a Python file of `packaging/` holds at most {LINES}, as a Rust file does (`STRUCT-001`)"),
                    "Move a part of it into a module of its own beside it, which the script loads with `own` from its own folder.",
                )
            })
        })
        .collect()
}

/// How many cases the chooser's script holds.
pub const CHOOSER_COUNT: usize = 9;

/// What one script answered: its path, its count of cases, whether it
/// passed, and what it printed.
pub type Answer = (&'static str, usize, bool, String);

/// Runs every script's cases; returns each answer.
///
/// # Errors
///
/// Returns the outcome of `uv` or `node` that cannot start.
pub fn ask(context: &Context, system: &dyn System) -> Result<Vec<Answer>, Outcome> {
    let mut answers = Vec::new();
    for (path, argument, count) in SCRIPTS {
        let (_, output) = script(context, system, path, &[argument])?;
        answers.push((path, count, output.succeeded(), output.stdout));
    }
    let node = Tool::new(
        "node",
        "Install the Node that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names, and put it on `PATH`; `cargo xtask doctor` shows the version.",
    );
    let chooser = node.launch(
        system,
        &Invocation::new("node", &[CHOOSER_CASES], &context.root),
    )?;
    answers.push((
        CHOOSER_CASES,
        CHOOSER_COUNT,
        chooser.succeeded(),
        chooser.stdout,
    ));
    Ok(answers)
}

/// The findings of one script's answer.
#[must_use]
pub fn answers(answer: (&str, usize, bool, &str)) -> Vec<Finding> {
    let (file, count, passed, printed) = answer;
    let fix = format!(
        "Make each case of `{file}` pass, and keep the {count} that the stage holds; a new case moves the count in `tools/xtask/src/release/cases.rs`."
    );
    let cases: Vec<&str> = printed
        .lines()
        .filter(|line| line.starts_with("pass: ") || line.starts_with("FAIL: "))
        .collect();
    let mut found: Vec<Finding> = cases
        .iter()
        .filter_map(|line| line.strip_prefix("FAIL: "))
        .map(|case| {
            Finding::new(
                LINT,
                file,
                1,
                &format!("A case of `{file}` fails: {case}"),
                &fix,
            )
        })
        .collect();
    if found.is_empty() && !passed {
        found.push(Finding::new(
            LINT,
            file,
            1,
            &format!("`{file}` fails, and no case says why"),
            &fix,
        ));
    }
    if cases.len() != count {
        found.push(Finding::new(
            LINT,
            file,
            1,
            &format!(
                "`{file}` holds {} cases, and the stage holds {count}",
                cases.len()
            ),
            &fix,
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{LINES, answers, sizes};

    /// The judge of a script's answer finds a case that fails, a failure that
    /// no case explains, and a lost case.
    ///
    /// Scenario: a script's answer against the count of cases that the stage
    /// holds for it: two cases that pass, the script passing, and a count of
    /// two; the second case failing; the script failing while both cases pass;
    /// and two cases passing where the stage holds three.
    ///
    /// Expected behavior:
    /// - two passing cases, the script passing and the count matching, give no
    ///   finding;
    /// - the failing case gives one finding, whose message holds
    ///   ``A case of `x.py` fails: two``;
    /// - the script failing while both cases pass gives a first finding whose
    ///   message holds `no case says why`;
    /// - two cases where the stage holds three give a first finding whose
    ///   message holds `holds 2 cases, and the stage holds 3`.
    #[test]
    fn a_failed_case_a_silent_failure_and_a_lost_case_are_each_found() {
        let two = "pass: one\npass: two\n";

        assert_eq!(answers(("x.py", 2, true, two)), Vec::new());
        let failed = answers(("x.py", 2, false, "pass: one\nFAIL: two\n"));
        assert_eq!(failed.len(), 1);
        assert!(failed[0].message.contains("A case of `x.py` fails: two"));
        let silent = answers(("x.py", 2, false, two));
        assert!(silent[0].message.contains("no case says why"));
        let lost = answers(("x.py", 3, true, two));
        assert!(
            lost[0]
                .message
                .contains("holds 2 cases, and the stage holds 3")
        );
    }

    /// The size rule finds a Python file of `packaging/` past 500 lines, and
    /// no file at 500 or of another kind.
    ///
    /// Scenario: three files of `packaging/`: a script of 501 lines, a script of
    /// 500 lines, and a text file of 600 lines.
    ///
    /// Expected behavior:
    /// - the rule gives one finding, the whole of it: at line 1 of the script of
    ///   501 lines, with its message and its fix.
    #[test]
    fn a_python_file_of_the_packaging_past_500_lines_is_a_finding() {
        let lines = |count: usize| "x = 1\n".repeat(count);
        let files = [
            ("packaging/long.py".to_owned(), lines(LINES + 1)),
            ("packaging/even.py".to_owned(), lines(LINES)),
            ("packaging/notes.txt".to_owned(), lines(600)),
        ];

        assert_eq!(
            sizes(&files)
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>(),
            [
                "[release] packaging/long.py:1: `packaging/long.py` holds 501 lines, and a Python file of `packaging/` holds at most 500, as a Rust file does (`STRUCT-001`). — fix: Move a part of it into a module of its own beside it, which the script loads with `own` from its own folder."
            ]
        );
    }
}
