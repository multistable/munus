// SPDX-License-Identifier: Apache-2.0
//! What a generator prints, read into findings: a stale file is `[gen]`, and
//! a break `OUT-003`, worded for what the file was judged against. A build of
//! the generator that fails is the compiler's finding, as `clippy` gives it.

use crate::context::Context;
use crate::finding::{Finding, Outcome};
use crate::r#gen::{Generator, OUT_003, STALE};
use crate::stage::cargo_lints::cargo_findings;
use crate::stage::cargo_messages::{Levels, compiler_findings};
use crate::stage::tool::at_file;
use crate::system::{Invocation, Output, System};

/// Names one line of a generator's report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// It wrote the file at this path.
    Wrote(String),
    /// The file at this path is not what it writes.
    Stale(String),
    /// The file at this path breaks an older client, as the sentence says.
    Break {
        /// The file, from the root.
        path: String,
        /// How it breaks an older client, in the generator's words.
        how: String,
    },
}

/// Names what a generator judged a file against.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Against<'a> {
    /// The file as committed, against what the sources give now.
    Sources,
    /// The file as the change leaves it, against its copy at the base.
    Base {
        /// The base, as named.
        base: &'a str,
        /// The commit the change is measured from.
        from: &'a str,
    },
}

/// Returns the lines of a generator's report that `stdout` holds; cargo's
/// messages, and any line of another form, are none.
#[must_use]
pub fn lines(stdout: &str) -> Vec<Line> {
    stdout
        .lines()
        .filter_map(|line| {
            let (word, rest) = line.split_once(' ')?;
            match word {
                "wrote" => Some(Line::Wrote(rest.to_owned())),
                "stale" => Some(Line::Stale(rest.to_owned())),
                "break" => rest.split_once(": ").map(|(path, how)| Line::Break {
                    path: path.to_owned(),
                    how: how.to_owned(),
                }),
                _ => None,
            }
        })
        .collect()
}

/// Returns the finding of one line, or `None` for a file that was written.
#[must_use]
pub fn finding(generator: &Generator, line: &Line, against: Against<'_>) -> Option<Finding> {
    match line {
        Line::Wrote(_) => None,
        Line::Stale(path) => Some(at_file(
            STALE,
            path,
            &format!(
                "The file is not what the generator `{}` writes from the sources as they stand",
                generator.name()
            ),
            "Run `cargo xtask gen`, and commit what it writes",
        )),
        Line::Break { path, how } => Some(match against {
            Against::Sources => at_file(
                OUT_003,
                path,
                &format!(
                    "The sources now give a file that breaks a client written against the committed one: {how}"
                ),
                generator.mend,
            ),
            Against::Base { base, from } => at_file(
                OUT_003,
                path,
                &format!(
                    "The file breaks a client written against its copy at `{base}`, from `{from}`: {how}"
                ),
                &format!(
                    "Restore the file with `git checkout {from} -- {path}`, since a generated file is never edited by hand. {}",
                    generator.mend
                ),
            ),
        }),
    }
}

/// Runs `invocation` of `generator` and returns what it found: the
/// compiler's findings when it does not build, each line's finding, or its
/// failure.
#[must_use]
pub fn run(
    generator: &Generator,
    context: &Context,
    system: &dyn System,
    invocation: &Invocation,
    against: Against<'_>,
) -> Outcome {
    match generator.tool().launch(system, invocation) {
        Ok(output) => outcome(generator, context, invocation, &output, against).0,
        Err(failed) => failed,
    }
}

/// Returns what one run of `generator` found, and the files it wrote.
#[must_use]
pub fn outcome(
    generator: &Generator,
    context: &Context,
    invocation: &Invocation,
    output: &Output,
    against: Against<'_>,
) -> (Outcome, Vec<String>) {
    let read = lines(&output.stdout);
    let mut findings = compiler_findings(&output.stdout, &context.root, Levels::Errors, "rustc");
    findings.extend(cargo_findings(&output.stderr, &context.root));
    findings.extend(
        read.iter()
            .filter_map(|line| finding(generator, line, against)),
    );
    let wrote = read
        .into_iter()
        .filter_map(|line| match line {
            Line::Wrote(path) => Some(path),
            Line::Stale(_) | Line::Break { .. } => None,
        })
        .collect();
    (generator.tool().judge(invocation, output, findings), wrote)
}

#[cfg(test)]
mod tests {
    use super::{Against, Line, finding, lines};
    use crate::r#gen::GENERATORS;

    /// Each line of a generator's report is read, and cargo's messages and
    /// other lines are not.
    ///
    /// Scenario: what a generator prints on standard output: one of cargo's
    /// messages, a line `wrote`, a line `stale`, a line `break` with its path
    /// and how it breaks, a line `break` with no sentence, and a line of noise.
    ///
    /// Expected behavior:
    /// - the lines read are, in order, the file written, the stale file, and
    ///   the break with its path and how, and no other.
    #[test]
    fn each_line_of_a_report_is_read_and_cargo_s_messages_are_not() {
        let stdout = "{\"reason\":\"build-finished\",\"success\":true}\nwrote crates/w/a.json\nstale crates/w/b.json\nbreak crates/w/c.json: the shape: the field `x` is removed.\nbreak no-sentence\nnoise\n";

        assert_eq!(
            lines(stdout),
            [
                Line::Wrote("crates/w/a.json".to_owned()),
                Line::Stale("crates/w/b.json".to_owned()),
                Line::Break {
                    path: "crates/w/c.json".to_owned(),
                    how: "the shape: the field `x` is removed.".to_owned()
                },
            ]
        );
    }

    /// A stale file is a `[gen]` finding, and a break is an `OUT-003` finding
    /// worded for what it was judged against.
    ///
    /// Scenario: the generator `munus-wire`, a stale registry of the wire, and
    /// a schema of the wire that breaks a client because a field is removed,
    /// judged once against the sources as they stand and once against its copy
    /// at the base `main`; and a line that says a file was written.
    ///
    /// Expected behavior:
    /// - the stale registry is the whole finding
    ///   ``[gen] crates/wire/registry.v1.json:1: The file is not what the generator `munus-wire schemas` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes.``;
    /// - the break against the sources is an `OUT-003` finding at line 1 that
    ///   says the sources now give a file that breaks a client written against
    ///   the committed one, and how, and whose fix opens with
    ///   `Undo the change`;
    /// - the break against the base is an `OUT-003` finding at line 1 that
    ///   names `main` and its commit, and how, and whose fix opens by restoring
    ///   the file from that commit with `git checkout`, then `Undo the change`;
    /// - the file written is no finding.
    #[test]
    fn a_stale_file_is_gen_and_a_break_is_out_003_worded_for_what_it_was_judged_against() {
        let wire = &GENERATORS[0];
        let stale = Line::Stale("crates/wire/registry.v1.json".to_owned());
        let broken = Line::Break {
            path: "crates/wire/schemas/output.v1.json".to_owned(),
            how: "the shape: the field `note` is removed.".to_owned(),
        };
        let shown = |line: &Line, against| finding(wire, line, against).map(|f| f.to_string());

        assert_eq!(
            shown(&stale, Against::Sources).as_deref(),
            Some(
                "[gen] crates/wire/registry.v1.json:1: The file is not what the generator `munus-wire schemas` writes from the sources as they stand. — fix: Run `cargo xtask gen`, and commit what it writes."
            )
        );
        let sources = shown(&broken, Against::Sources).unwrap_or_default();
        assert!(sources.starts_with("[OUT-003] crates/wire/schemas/output.v1.json:1: The sources now give a file that breaks a client written against the committed one: the shape: the field `note` is removed. — fix: Undo the change"));
        let base = shown(
            &broken,
            Against::Base {
                base: "main",
                from: "0123456789ab",
            },
        )
        .unwrap_or_default();
        assert!(base.starts_with("[OUT-003] crates/wire/schemas/output.v1.json:1: The file breaks a client written against its copy at `main`, from `0123456789ab`: the shape: the field `note` is removed. — fix: Restore the file with `git checkout 0123456789ab -- crates/wire/schemas/output.v1.json`, since a generated file is never edited by hand. Undo the change"));
        assert_eq!(
            finding(wire, &Line::Wrote("a".to_owned()), Against::Sources),
            None
        );
    }
}
