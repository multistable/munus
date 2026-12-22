// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask ci floor`: the member's suite on the Node of the pin `node-floor`, 22.24.0 in the
//! fake manifest, whatever the change, and the refusal of any other Node before anything runs.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, run, tool_lines};
use crate::run::{PASSED, REPORT};
use crate::{Member, tree};

/// The tree in git with the member and a change of no file of it, Node writing a report whose two
/// cases passed, and `node --version` answering `version`.
fn on(version: &str) -> Fake {
    tree("M\0README.md\0", Member::Held)
        .with_file(REPORT, PASSED)
        .answering("node --version", exits(0, &format!("v{version}\n")))
}

/// On the Node of the pin, the member's suite runs once, as the stage runs it but for
/// `--test-forbid-only`, which Node 22 does not know, though the change touches no file of it.
///
/// Scenario: in git, a change of `README.md` alone; `node --version` answers `v22.24.0`, the pin
/// `node-floor`; Node's two cases pass.
///
/// Expected behavior:
/// - `ci floor` exits 0;
/// - Node runs the suite once, in `/r/sdk/typescript`, with the stage's arguments but
///   `--test-forbid-only`.
#[test]
fn on_the_floor_s_node_the_suite_runs_whatever_the_change() {
    let fake = on("22.24.0");

    let run = run("ci floor", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        fake.lines("node --test"),
        [format!(
            "node --test --test-timeout=60000 --test-reporter=junit --test-reporter-destination={REPORT} tests/*.test.ts"
        )]
    );
    assert_eq!(
        fake.folders("node --test"),
        [std::path::PathBuf::from("/r/sdk/typescript")]
    );
}

/// Any other Node is refused before the suite runs, naming the Node found, the pin, and where the
/// pin is.
///
/// Scenario: `node --version` answers `v26.15.1`, the pin `node`, then `v22.23.5`, a patch below
/// the floor; the pin `node-floor` is 22.24.0, at line 17 of `tools/xtask/Cargo.toml`.
///
/// Expected behavior:
/// - each run of `ci floor` exits 2, with one failed tool, `node`, whose message names the Node
///   found, the pin and its line, and whose fix is to put the pin's Node first on `PATH`;
/// - no suite runs.
#[test]
fn any_other_node_is_refused_before_the_suite_runs() {
    for found in ["26.15.1", "22.23.5"] {
        let fake = on(found);

        let run = run("ci floor", &fake);

        assert_eq!(run.exit, Exit::ToolFailed, "{found}");
        assert_eq!(
            tool_lines(&run.err),
            [format!(
                "tool `node` failed: `cargo xtask ci floor` runs the suite of `sdk/typescript` on Node 22.24.0, the pin `node-floor` at `tools/xtask/Cargo.toml:17`, and `node --version` reports {found}. — fix: Put Node 22.24.0 first on `PATH`, as CI's job `verify` does with `actions/setup-node` at the pin `cargo xtask ci pins` prints, and run `cargo xtask ci floor` again. The suite on another Node is `cargo xtask verify`'s."
            )]
        );
        assert_eq!(fake.lines("node --test"), Vec::<String>::new(), "{found}");
    }
}

/// A Node that is not on `PATH` is refused with how to install the pin's.
///
/// Scenario: `node --version` finds no program `node`.
///
/// Expected behavior:
/// - `ci floor` exits 2, its one failed tool `node` saying it was not found, its fix to install
///   Node 22.24.0.
#[test]
fn no_node_is_refused_with_how_to_install_the_floor_s() {
    let fake = on("22.24.0").answering("node --version", Answer::Missing);

    let run = run("ci floor", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `node` failed: The program `node` was not found on `PATH`. — fix: Install Node 22.24.0, and put it on `PATH`."
        ]
    );
}
