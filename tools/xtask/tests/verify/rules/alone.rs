// SPDX-License-Identifier: Apache-2.0
//! What the tests timed again alone leave: a report of each, kept in a store of its own, and a
//! line of the stage's note for each, with its time in the run and its time alone.

use xtask::finding::Exit;

use super::{FINDING_RS, SLOW_SOURCE};
use crate::fake::{Fake, heads, run};

/// A report of the tool's tests `cases`, each named in `finding::tests` with its seconds.
fn timed(cases: &[(&str, &str)]) -> String {
    let cases: Vec<String> = (cases.iter())
        .map(|(name, seconds)| {
            format!(
                r#"<testcase name="finding::tests::{name}" classname="xtask" time="{seconds}"/>"#
            )
        })
        .collect();
    let cases = cases.concat();
    format!(r#"<testsuites><testsuite name="xtask">{cases}</testsuite></testsuites>"#)
}

/// A machine whose run of the tests says `slow` took 5.21 s and `busy` 4.5 s, past the allowance,
/// and `quick` 4 ms; the report in the first store of the tests timed again alone says `slow` took
/// 5.18 s, and the report in the second says `busy` took 0.9 s.
fn timed_twice() -> Fake {
    let run = timed(&[("slow", "5.210"), ("busy", "4.500"), ("quick", "0.004")]);
    Fake::clean()
        .with_file("/r/target/nextest/verify/junit.xml", &run)
        .with_file(
            "/r/target/nextest/alone/1/verify-alone/junit.xml",
            &timed(&[("slow", "5.180")]),
        )
        .with_file(
            "/r/target/nextest/alone/2/verify-alone/junit.xml",
            &timed(&[("busy", "0.900")]),
        )
        .with_file(FINDING_RS, SLOW_SOURCE)
}

/// Each test timed again alone in one run has a store of its own, whose report is kept with its
/// time alone.
///
/// Scenario: [`timed_twice`]: `slow` and `busy` are past the allowance in the run, and the first
/// store of the tests timed alone holds `slow`'s time, the second `busy`'s.
///
/// Expected behavior:
/// - nextest ran twice with the profile `verify-alone`: for `slow`, with the store's configuration
///   `nextest-store-alone-1.toml`, then for `busy`, with `nextest-store-alone-2.toml`;
/// - those configurations keep the stores at `/r/target/nextest/alone/1` and `alone/2`;
/// - each store's report was removed once, before its run, and never after;
/// - `busy` fits alone by the time in its own report, so the one finding is `slow`'s.
#[test]
fn each_test_timed_again_alone_keeps_a_report_of_its_own_with_its_own_time() {
    let fake = timed_twice();

    let run = run("verify --tests", &fake);

    let alone = fake.lines("--profile verify-alone");
    assert_eq!(alone.len(), 2);
    for (line, (name, turn)) in alone.iter().zip([("slow", 1), ("busy", 2)]) {
        assert!(
            line.contains(&format!("test(=finding::tests::{name})")),
            "{line}"
        );
        let store = format!("/r/target/xtask/nextest-store-alone-{turn}.toml");
        assert!(line.contains(&format!("xtask-store:{store}")), "{line}");
        assert_eq!(
            fake.wrote(&store),
            Some(format!(
                "[store]\ndir = \"/r/target/nextest/alone/{turn}\"\n"
            ))
        );
        let report = format!("/r/target/nextest/alone/{turn}/verify-alone/junit.xml");
        assert_eq!(fake.removals(&report), 1, "{report}");
    }
    assert_eq!(heads(&run.out), ["[TEST-027] tools/xtask/src/finding.rs:6"]);
}

/// A test still past its allowance alone is found as it was, and the note says it among the tests
/// timed again alone.
///
/// Scenario: [`timed_twice`], in which `slow` took 5.21 s in the run and 5.18 s alone.
///
/// Expected behavior:
/// - `verify --tests` exits 1, and its one finding is `slow`'s whole `TEST-027`, in its words;
/// - standard error holds the note's line for `slow`, the first timed again.
#[test]
fn a_test_still_past_its_allowance_alone_is_found_and_said_among_those_timed_again() {
    let run = run("verify --tests", &timed_twice());

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[TEST-027] tools/xtask/src/finding.rs:6: The test `finding::tests::slow` took 5.21 s, and 5.18 s timed again alone, past the 4 s a test may take. — fix: Make the test faster: pass the clock in as a parameter, wait on no real time, and do the work it repeats once."
        ]
    );
    assert!(
        (run.err.iter())
            .any(|line| line
                == "  1. `xtask` `finding::tests::slow`: 5.21 s in the run, 5.18 s alone."),
        "{:?}",
        run.err
    );
}

/// The stage's note says each test timed again alone on a line of its own: its time in the run and
/// its time alone, in turn, after where their reports are kept.
///
/// Scenario: [`timed_twice`].
///
/// Expected behavior:
/// - the note of `nextest` ends that it timed 2 tests again alone, each with a report of its own
///   in `target/nextest/alone/<turn>/verify-alone/junit.xml`;
/// - the two lines after it are `slow`'s, 5.21 s in the run and 5.18 s alone, then `busy`'s, 4.50 s
///   and 0.90 s.
#[test]
fn the_note_says_each_test_timed_again_alone_on_a_line_of_its_own() {
    let run = run("verify --tests", &timed_twice());

    let at = (run.err.iter())
        .position(|line| line.starts_with("note: `nextest` ran"))
        .unwrap();
    assert!(
        run.err[at].ends_with(
            " It timed 2 test(s) again alone, each with a report of its own in `target/nextest/alone/<turn>/verify-alone/junit.xml`:"
        ),
        "{}",
        run.err[at]
    );
    assert_eq!(
        run.err[at + 1..at + 3],
        [
            "  1. `xtask` `finding::tests::slow`: 5.21 s in the run, 5.18 s alone.",
            "  2. `xtask` `finding::tests::busy`: 4.50 s in the run, 0.90 s alone.",
        ]
    );
}
