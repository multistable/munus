// SPDX-License-Identifier: Apache-2.0
//! `doctor --release`'s check that crates.io holds a name for each crate the
//! release publishes: `stable-crates` and `internal-crates` of
//! `packaging/release.toml`. crates.io takes a crate's first version only from
//! a person's credential, never by trusted publishing, so a name it does not
//! hold stops the publishing run half-way; a person publishes it first at a
//! placeholder, `0.0.0` (docs/release.md, "A name no release has published
//! yet"). crates.io is asked through its sparse index, a file for each name.

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::system::{Invocation, System};

use super::LINT;
use super::base::HOME;

/// The crates that `text`, the release's home, lists to publish, each with its line.
fn listed(text: &str) -> Vec<(String, u32)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !matches!(key.trim(), "stable-crates" | "internal-crates") {
            continue;
        }
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        let names = value.trim().trim_start_matches('[').trim_end_matches(']');
        for name in names.split(',') {
            let name = name.trim().trim_matches('"');
            if !name.is_empty() {
                found.push((name.to_owned(), number));
            }
        }
    }
    found
}

/// The address of `name`'s file in crates.io's sparse index.
fn indexed(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    let part = |range: std::ops::Range<usize>| lower.get(range).unwrap_or_default().to_owned();
    match lower.len() {
        0..=2 => format!("https://index.crates.io/{}/{lower}", lower.len()),
        3 => format!("https://index.crates.io/3/{}/{lower}", part(0..1)),
        _ => format!(
            "https://index.crates.io/{}/{}/{lower}",
            part(0..2),
            part(2..4)
        ),
    }
}

/// Checks that crates.io holds a name for each crate the release publishes.
#[must_use]
pub fn check(context: &Context, system: &dyn System) -> Outcome {
    let text = system.read(&context.root.join(HOME)).unwrap_or_default();
    let mut outcome = Outcome::default();
    for (name, line) in listed(&text) {
        let address = indexed(&name);
        let invocation = Invocation::new(
            "curl",
            &["-fsS", "-o", "/dev/null", &address],
            &context.root,
        );
        let ran = system.run(&invocation);
        let Ok(output) = ran else {
            let why = ran.err().map_or_default(|error| error.sentence("curl"));
            return Outcome::failed(ToolFailure::new(
                "curl",
                &why,
                "Install curl, and run `cargo xtask doctor --release` again.",
            ));
        };
        if !output.succeeded() {
            outcome.findings.push(Finding::new(
                LINT,
                HOME,
                line,
                &format!("crates.io holds no crate `{name}`, and a publishing run cannot make one: it would stop there, half-way. `{}` printed: {}", invocation.shown(), output.last_words()),
                "Publish the crate once by hand at the placeholder `0.0.0` and set its trusted publisher, as docs/release.md says (\"A name no release has published yet\"); then run the dry run again.",
            ));
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::{indexed, listed};

    /// The crates to publish are read from both lists, each at its line, and
    /// each name's file is where crates.io's sparse index keeps it.
    ///
    /// Scenario: a home whose line 2 lists two stable crates and line 3 one
    /// internal crate, beside a list of another key; then names of one, three
    /// and many letters.
    ///
    /// Expected behavior:
    /// - the three crates, at lines 2, 2 and 3, and none of the other list;
    /// - the files `1/a`, `3/a/abc` and `mu/nu/munus-wire`.
    #[test]
    fn the_crates_are_read_from_both_lists_and_found_in_the_index() {
        let text = "[release]\nstable-crates = [\"munus\", \"munus-wire\"]\ninternal-crates = [\"munus-kit\"]\nother = [\"x\"]\n";

        assert_eq!(
            listed(text),
            [
                ("munus".to_owned(), 2),
                ("munus-wire".to_owned(), 2),
                ("munus-kit".to_owned(), 3)
            ]
        );
        assert_eq!(
            ["a", "abc", "munus-wire"].map(indexed),
            [
                "https://index.crates.io/1/a",
                "https://index.crates.io/3/a/abc",
                "https://index.crates.io/mu/nu/munus-wire",
            ]
        );
    }
}
