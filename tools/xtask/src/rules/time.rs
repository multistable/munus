// SPDX-License-Identifier: Apache-2.0
//! Each test's time allowance (`TEST-027`): a test that runs past 4 seconds
//! fails, once it has been timed again alone and is still past them.
//!
//! nextest marks a test slow at 2 seconds and ends one that hangs at a
//! minute, by the `verify` profile of `tools/xtask/nextest.toml`; it ends
//! nothing at 4 seconds. The test stage reads every case's time from the
//! report, runs each case past the allowance alone under the profile
//! [`ALONE`], keeping the report of each such run, and gives this module both
//! times to judge.

use std::time::Duration;

use crate::context::Context;
use crate::finding::Finding;
use crate::finding::lints::House;
use crate::junit::Timed;
use crate::system::System;

/// The id of a test past its allowance.
pub const LINT: House = House::Test027;

/// How long a test may run.
pub const ALLOWED: Duration = Duration::from_secs(4);

/// The profile of `tools/xtask/nextest.toml` that times a case alone.
pub const ALONE: &str = "verify-alone";

/// Returns the cases that ran past the allowance.
#[must_use]
pub fn over(cases: &[Timed]) -> Vec<&Timed> {
    cases.iter().filter(|case| case.took > ALLOWED).collect()
}

/// Returns a finding for each case past the allowance that is still past it
/// when `alone` times it again; a case that cannot be timed again keeps its
/// first time. `place` gives each case's file and line.
pub fn judge(
    cases: &[Timed],
    mut alone: impl FnMut(&Timed) -> Option<Duration>,
    place: impl Fn(&Timed) -> (String, u32),
) -> Vec<Finding> {
    over(cases)
        .into_iter()
        .filter_map(|case| {
            let again = alone(case).unwrap_or(case.took);
            (again > ALLOWED).then(|| {
                let (path, line) = place(case);
                Finding::new(
                    LINT,
                    &path,
                    line,
                    &format!(
                        "The test `{}` took {} s, and {} s timed again alone, past the {} s a test may take.",
                        case.name,
                        seconds(case.took),
                        seconds(again),
                        ALLOWED.as_secs()
                    ),
                    "Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once.",
                )
            })
        })
        .collect()
}

/// The line that says a case timed again alone, the `turn`-th: its binary, its name, its time in
/// the run, and its time alone, or that it gave none.
#[must_use]
pub fn again(turn: usize, case: &Timed, alone: Option<Duration>) -> String {
    let alone = alone.map_or_else(
        || "no time alone".to_owned(),
        |took| format!("{} s alone", seconds(took)),
    );
    format!(
        "{turn}. `{}` `{}`: {} s in the run, {alone}.",
        case.class,
        case.name,
        seconds(case.took)
    )
}

/// A duration in seconds, to two places.
fn seconds(duration: Duration) -> String {
    format!("{:.2}", duration.as_secs_f64())
}

/// Returns the file and line of a case's test function: the module its name
/// gives, in its crate's `src/` or its binary's folder under `tests/`, at the
/// line that declares the function. Where no file holds it, the crate's
/// manifest, at line 1.
#[must_use]
pub fn place(case: &Timed, context: &Context, system: &dyn System) -> (String, u32) {
    let (package, binary) = case
        .class
        .split_once("::")
        .map_or((case.class.as_str(), None), |(package, binary)| {
            (package, Some(binary))
        });
    let manifest = context
        .packages
        .iter()
        .find(|found| found.name == package)
        .map_or("Cargo.toml", |found| found.manifest.as_str());
    let folder = manifest.trim_end_matches("Cargo.toml");
    let (function, modules) = case
        .name
        .rsplit_once("::")
        .map_or((case.name.as_str(), ""), |(modules, function)| {
            (function, modules)
        });
    let declared = format!("fn {function}(");
    candidates(folder, binary, modules)
        .into_iter()
        .find_map(|path| {
            let text = system.read(&context.root.join(&path)).ok()?;
            let index = text.lines().position(|line| line.contains(&declared))?;
            Some((path, u32::try_from(index + 1).unwrap_or(u32::MAX)))
        })
        .unwrap_or_else(|| (manifest.to_owned(), 1))
}

/// The files that may hold a test of `modules`, deepest first: a test's own
/// module, such as `tests`, may sit inline in the file of the module above.
fn candidates(folder: &str, binary: Option<&str>, modules: &str) -> Vec<String> {
    let segments: Vec<&str> = modules.split("::").filter(|s| !s.is_empty()).collect();
    let mut found = Vec::new();
    for depth in (0..=segments.len()).rev() {
        let path = segments.get(..depth).unwrap_or_default().join("/");
        match (binary, path.is_empty()) {
            (None, false) => {
                found.push(format!("{folder}src/{path}.rs"));
                found.push(format!("{folder}src/{path}/mod.rs"));
            }
            (None, true) => {
                found.push(format!("{folder}src/lib.rs"));
                found.push(format!("{folder}src/main.rs"));
            }
            (Some(binary), false) => found.push(format!("{folder}tests/{binary}/{path}.rs")),
            (Some(binary), true) => {
                found.push(format!("{folder}tests/{binary}.rs"));
                found.push(format!("{folder}tests/{binary}/main.rs"));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{candidates, judge, over};
    use crate::junit::Timed;
    use std::time::Duration;

    fn case(name: &str, millis: u64) -> Timed {
        Timed {
            class: "xtask".to_owned(),
            name: name.to_owned(),
            file: None,
            took: Duration::from_millis(millis),
        }
    }

    /// A test of four seconds fits its allowance, and one a millisecond longer
    /// does not.
    ///
    /// Scenario: two tests of the tool, one that took 4,000 milliseconds and
    /// one that took 4,001.
    ///
    /// Expected behavior:
    /// - the one past the allowance is the test of 4,001 milliseconds alone.
    #[test]
    fn four_seconds_fit_and_a_millisecond_more_does_not() {
        let cases = [case("fits", 4000), case("past", 4001)];

        let names: Vec<&str> = over(&cases).iter().map(|c| c.name.as_str()).collect();

        assert_eq!(names, ["past"]);
    }

    /// A test still past its allowance when timed again alone is found, and one
    /// that fits alone is not.
    ///
    /// Scenario: three tests: `slow`, which took 5 seconds and 5.02 timed again
    /// alone; `busy`, which took 4.5 seconds and 0.3 timed again alone; and
    /// `quick`, which took 10 milliseconds; each placed at line 7 of
    /// `a/src/lib.rs`.
    ///
    /// Expected behavior:
    /// - the one finding is the whole
    ///   ``[TEST-027] a/src/lib.rs:7: The test `slow` took 5.00 s, and 5.02 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once.``.
    #[test]
    fn a_test_still_past_its_allowance_alone_is_found_and_one_that_fits_alone_is_not() {
        let cases = [case("slow", 5000), case("busy", 4500), case("quick", 10)];
        let alone = |timed: &Timed| match timed.name.as_str() {
            "slow" => Some(Duration::from_millis(5020)),
            _ => Some(Duration::from_millis(300)),
        };

        let found: Vec<String> = judge(&cases, alone, |_| ("a/src/lib.rs".to_owned(), 7))
            .iter()
            .map(ToString::to_string)
            .collect();

        assert_eq!(
            found,
            [
                "[TEST-027] a/src/lib.rs:7: The test `slow` took 5.00 s, and 5.02 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
            ]
        );
    }

    /// A test that cannot be timed again alone keeps its first time.
    ///
    /// Scenario: one test that took 4.2 seconds, which cannot be timed again
    /// alone.
    ///
    /// Expected behavior:
    /// - it gives one finding;
    /// - the finding gives 4.20 seconds as its time alone.
    #[test]
    fn a_test_that_cannot_be_timed_again_keeps_its_first_time() {
        let found = judge(&[case("slow", 4200)], |_| None, |_| (String::new(), 1));

        assert_eq!(found.len(), 1);
        assert!(found[0].message.contains("4.20 s timed again alone"));
    }

    /// A test's module is looked for in its own file, then in the files of the
    /// modules above.
    ///
    /// Scenario: the module `stages::format::tests` of the tool's library, and
    /// the module `contract` of its test binary `verify`.
    ///
    /// Expected behavior:
    /// - the files for the library's module are, deepest first, the module's
    ///   own file in either form, the files of `format` and of `stages` in
    ///   either form, then `lib.rs` and `main.rs`;
    /// - the files for the binary's module are its own file, then the binary's
    ///   `verify.rs` and `verify/main.rs`.
    #[test]
    fn a_test_s_module_is_looked_for_in_its_file_then_in_the_files_above() {
        assert_eq!(
            candidates("tools/xtask/", None, "stages::format::tests"),
            [
                "tools/xtask/src/stages/format/tests.rs",
                "tools/xtask/src/stages/format/tests/mod.rs",
                "tools/xtask/src/stages/format.rs",
                "tools/xtask/src/stages/format/mod.rs",
                "tools/xtask/src/stages.rs",
                "tools/xtask/src/stages/mod.rs",
                "tools/xtask/src/lib.rs",
                "tools/xtask/src/main.rs",
            ]
        );
        assert_eq!(
            candidates("a/", Some("verify"), "contract"),
            [
                "a/tests/verify/contract.rs",
                "a/tests/verify.rs",
                "a/tests/verify/main.rs",
            ]
        );
    }
}
