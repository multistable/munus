// SPDX-License-Identifier: Apache-2.0
//! The contract of `cargo xtask a2a-kit`: what it makes of the tool's exit and of its lines.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, run};

/// `a2a-kit` takes the tool's exit for whose an ending is, and the tool's last line for what
/// happened and its fix; and where the run is not clean, the lines that say why are printed.
///
/// Scenario: a run of the tool that is clean; one that exits 1 and one that exits 2, each after a
/// line of the kit's, with an ending for its last line; one that exits 1 having stopped the kit in
/// the middle of a case, whose line the kit left unfinished and the tool ended; one that cargo
/// could not compile, at the exit 101, with no ending; and one that a signal ended, silent.
///
/// Expected behavior:
/// - the first exits 0 and prints the result alone;
/// - the second exits 1 and prints the kit's line, the result, and one finding at
///   `docs/a2a-kit.toml`, with the tool's words and the tool's fix;
/// - the third exits 2 and prints the kit's line and the result, and on standard error one failed
///   tool, with the tool's words and the tool's fix;
/// - the fourth exits 1, its finding the tool's words alone, and the case named in the kit's line;
/// - the fifth exits 2 and prints the compiler's line, and one failed tool that repeats it;
/// - the sixth exits 2, and is one failed tool that says the signal.
#[test]
fn the_tool_s_exit_says_whose_it_is() {
    let answered = |answer: Answer| {
        let run = run(
            "a2a-kit",
            &Fake::clean().answering("cargo run --locked --quiet -p a2a-kit --", answer),
        );
        (run.exit, run.out, run.err)
    };
    let run = |code: i32, out: &str, err: &str| {
        answered(Answer::Exits(code, out.to_owned(), err.to_owned()))
    };
    let lines =
        |lines: &[&str]| -> Vec<String> { lines.iter().map(|line| (*line).to_owned()).collect() };

    assert_eq!(
        run(0, "result: 1 pass\n", "test_a PASSED\n"),
        (Exit::Clean, lines(&["result: 1 pass"]), lines(&[]))
    );
    assert_eq!(
        run(
            1,
            "result: 1 fail\n",
            "test_a FAILED\na2a-kit: 1 failed: A-1 — fix: Mend munus\n"
        ),
        (
            Exit::Findings,
            lines(&[
                "test_a FAILED",
                "a2a-kit: 1 failed: A-1 — fix: Mend munus",
                "result: 1 fail",
                "[a2a-kit] docs/a2a-kit.toml:1: 1 failed: A-1. — fix: Mend munus."
            ]),
            lines(&[])
        )
    );
    assert_eq!(
        run(
            2,
            "result: 1 no result\n",
            "test_a SKIPPED\na2a-kit: the run has no result: late — fix: Run it again\n"
        ),
        (
            Exit::ToolFailed,
            lines(&[
                "test_a SKIPPED",
                "a2a-kit: the run has no result: late — fix: Run it again",
                "result: 1 no result"
            ]),
            lines(&["tool `a2a-kit` failed: The run has no result: late. — fix: Run it again."])
        )
    );
    assert_eq!(
        run(
            1,
            "",
            "test_a PASSED\ntest_b[jsonrpc] \na2a-kit: munus ended during the run, signal: 9 (SIGKILL) — fix: Mend it\n"
        ),
        (
            Exit::Findings,
            lines(&[
                "test_a PASSED",
                "test_b[jsonrpc] ",
                "a2a-kit: munus ended during the run, signal: 9 (SIGKILL) — fix: Mend it",
                "[a2a-kit] docs/a2a-kit.toml:1: Munus ended during the run, signal: 9 (SIGKILL). — fix: Mend it."
            ]),
            lines(&[])
        )
    );
    assert_eq!(
        answered(Answer::Killed(9, String::new())),
        (
            Exit::ToolFailed,
            lines(&[]),
            lines(&[
                "tool `a2a-kit` failed: The signal 9 ended it before it said how it ended. — fix: Run it again: a signal comes from whoever stopped it, or from a machine that ran out of memory."
            ])
        )
    );
    assert_eq!(
        run(101, "", "error[E0425]: cannot find `x`\n"),
        (
            Exit::ToolFailed,
            lines(&["error[E0425]: cannot find `x`"]),
            lines(&[
                "tool `a2a-kit` failed: It did not say how it ended: error[E0425]: cannot find `x`. — fix: Read its lines above, and mend what stopped it: a compile error is the change's."
            ])
        )
    );
}
