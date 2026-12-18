// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask ci kept`: a test that the base's runners run and the
//! change's do not is `TEST-016`, unless a trailer names it as the rule on
//! sources does; two lists of one tree, and a list that is missing, cut or
//! empty, are the tool's failure. Run through `xtask::run`, on a machine that
//! holds the side's lists and answers git from a table, as the job `kept`
//! runs it with no toolchain. The recorded cases are in [`cases`], and the
//! listing lines of the workflow held to the stages' own in [`lines`].

mod cases;
mod lines;

use std::path::{Path, PathBuf};
use std::time::Instant;

use xtask::finding::Exit;
use xtask::system::{Invocation, Output, RunError, System};

/// A machine that holds files and answers each program by its whole command
/// line, and starts nothing.
pub(super) struct Machine {
    /// Each file, by its path.
    pub files: Vec<(String, String)>,
    /// Each command line, `<program> <args>`, with its exit and what it
    /// printed.
    pub answers: Vec<(String, i32, String)>,
    clock: Instant,
}

impl Machine {
    /// Returns a machine that holds `files` and gives `answers`.
    pub fn new(files: Vec<(String, String)>, answers: Vec<(String, i32, String)>) -> Self {
        Self {
            files,
            answers,
            clock: fixed_instant(),
        }
    }
}

impl System for Machine {
    fn run(&self, invocation: &Invocation) -> Result<Output, RunError> {
        let line = format!("{} {}", invocation.program, invocation.args.join(" "));
        self.answers
            .iter()
            .find(|(asked, _, _)| *asked == line)
            .map(|(_, code, stdout)| Output {
                code: Some(*code),
                signal: None,
                stdout: stdout.clone(),
                stderr: String::new(),
            })
            .ok_or_else(|| RunError::Refused(format!("no answer for `{line}`")))
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        let wanted = path.to_string_lossy();
        self.files
            .iter()
            .find(|(file, _)| *file == wanted)
            .map(|(_, text)| text.clone())
            .ok_or_else(|| "No such file or directory".to_owned())
    }

    fn remove(&self, _path: &Path) -> Result<(), String> {
        Err("the machine writes nothing".to_owned())
    }

    fn write(&self, _path: &Path, _text: &str) -> Result<(), String> {
        Err("the machine writes nothing".to_owned())
    }

    fn list(&self, directory: &Path) -> Vec<PathBuf> {
        let mut entries: Vec<PathBuf> = self
            .files
            .iter()
            .filter_map(|(file, _)| {
                let first = Path::new(file)
                    .strip_prefix(directory)
                    .ok()?
                    .components()
                    .next()?;
                Some(directory.join(first))
            })
            .collect();
        entries.sort();
        entries.dedup();
        entries
    }

    fn var(&self, _name: &str) -> Option<String> {
        None
    }

    fn now(&self) -> Instant {
        self.clock
    }
}

/// The instant at which the machine's clock stands still.
#[expect(
    clippy::disallowed_methods,
    reason = "read once, and the machine's clock never moves from it"
)]
fn fixed_instant() -> Instant {
    Instant::now()
}

/// Runs `cargo xtask ci kept` on the folders `lists` and `change` against
/// `base`, and returns its exit, what it printed on standard output, and on
/// standard error.
pub(super) fn kept(
    machine: &Machine,
    base: &str,
    lists: &str,
    change: &str,
) -> (Exit, Vec<String>, String) {
    let args: Vec<String> = [
        "ci",
        "kept",
        "--base",
        lists,
        "--change",
        change,
        "--against",
        base,
    ]
    .map(str::to_owned)
    .to_vec();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, machine, &mut out, &mut err);
    let printed = String::from_utf8_lossy(&out)
        .lines()
        .map(str::to_owned)
        .collect();
    (exit, printed, String::from_utf8_lossy(&err).into_owned())
}

/// The base's commit in the hand-made lists; the change's is `c0`.
const BASE: &str = "b0";

/// nextest's list of a crate `crates/a` under `/r`: its library's test
/// `m::tests::kept` and `m::tests::gone`, each held as `held` says.
fn nextest(tests: &[(&str, &str)]) -> String {
    let cases: Vec<String> = tests
        .iter()
        .map(|(name, held)| {
            let filter = match *held {
                "runs" => r#"{"status":"matches"}"#.to_owned(),
                reason => format!(r#"{{"status":"mismatch","reason":"{reason}"}}"#),
            };
            format!(
                r#""{name}":{{"kind":"test","ignored":{},"filter-match":{filter}}}"#,
                *held == "ignored"
            )
        })
        .collect();
    format!(
        r#"{{"rust-suites":{{"a":{{"binary-id":"a","binary-name":"a","kind":"lib","cwd":"/r/crates/a","status":"listed","testcases":{{{}}}}}}}}}"#,
        cases.join(",")
    )
}

/// A machine whose base and change list `base` and `change`, with the
/// model `models/m` collected as `collected` at each side, the client
/// `sdk/c` collecting [`CLIENT`] at each, the trailers `trailers`, and each
/// folder's commit as given.
fn machine(lists: [(&str, String, &str); 2], trailers: &str) -> Machine {
    with_client(lists, [CLIENT, CLIENT], trailers)
}

/// The machine of [`machine`], with the client `sdk/c` collecting
/// `clients`, the base's then the change's.
fn with_client(lists: [(&str, String, &str); 2], clients: [&str; 2], trailers: &str) -> Machine {
    let mut files = Vec::new();
    for ((side, nextest, collected), client) in lists.into_iter().zip(clients) {
        let (folder, commit) = side.split_once('@').unwrap_or((side, ""));
        files.push((format!("/t/{folder}/commit"), format!("{commit}\n")));
        files.push((format!("/t/{folder}/nextest.json"), nextest));
        if !collected.is_empty() {
            files.push((format!("/t/{folder}/models/m.txt"), collected.to_owned()));
        }
        files.push((format!("/t/{folder}/sdk/c.txt"), client.to_owned()));
    }
    let projects = "models/m/pyproject.toml\nmodels/m/tests/test_a.py\nsdk/c/pyproject.toml\nsdk/c/tests/test_c.py\nsdk/README.md\n";
    let answers = [
        ("git rev-parse --show-toplevel", "/r\n"),
        ("git rev-parse --verify b0^{commit}", "b0\n"),
        ("git rev-parse --verify HEAD", "c0\n"),
        ("git ls-tree -r --name-only b0 -- models sdk", projects),
        ("git ls-tree -r --name-only c0 -- models sdk", projects),
        (
            "git log --format=%(trailers:key=Known-Finding,key=Test-Change,unfold) b0..HEAD",
            trailers,
        ),
        (
            "git ls-tree -r --name-only b0 -- crates/a",
            "crates/a/Cargo.toml\ncrates/a/src/lib.rs\ncrates/a/src/m.rs\n",
        ),
    ]
    .map(|(line, out)| (line.to_owned(), 0, out.to_owned()))
    .to_vec();
    Machine::new(files, answers)
}

/// pytest's collection of the client `sdk/c`: one test.
const CLIENT: &str = "tests/test_c.py::test_y\n\n1 test collected\n";

/// pytest's collection of `models/m`: two cases of one test.
const BOTH: &str =
    "tests/test_a.py::test_x[one]\ntests/test_a.py::test_x[two]\n\n2 tests collected\n";

/// A test that the base runs and the change does not list is one finding at
/// its file, by the trailer the rule on sources reads.
///
/// Scenario: a crate `crates/a` whose library holds the tests
/// `m::tests::kept` and `m::tests::gone` in `src/m.rs`; the change's list
/// holds `kept` alone; the model `models/m` collects the same at each side;
/// no commit carries a trailer.
///
/// Expected behavior:
/// - `ci kept` exits 1;
/// - it prints the one whole finding of `TEST-016` at `crates/a/src/m.rs:1`,
///   whose fix names `crates/a/src/m.rs::tests::gone`.
#[test]
fn a_test_the_change_does_not_list_is_one_finding_at_its_file() {
    let machine = machine(
        [
            (
                "base@b0",
                nextest(&[("m::tests::kept", "runs"), ("m::tests::gone", "runs")]),
                BOTH,
            ),
            ("change@c0", nextest(&[("m::tests::kept", "runs")]), BOTH),
        ],
        "",
    );

    let (exit, printed, _) = kept(&machine, BASE, "/t/base", "/t/change");

    assert_eq!(exit, Exit::Findings);
    assert_eq!(
        printed,
        [
            "[TEST-016] crates/a/src/m.rs:1: The change's runner does not list the test `m::tests::gone` of `a`, which the base's runner runs: it was removed, renamed or is no longer compiled, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: crates/a/src/m.rs::tests::gone <reason>` to a commit of the branch."
        ]
    );
}

/// A test that the change lists as ignored or leaves out by its filter is
/// found with how, and one the base did not run is not.
///
/// Scenario: the base runs `m::tests::kept`, `m::tests::ignored` and
/// `m::tests::filtered`, and lists `m::tests::was_off` as ignored; the change
/// runs `kept` and `was_off`, lists `ignored` as ignored, and leaves
/// `filtered` out by `default-filter`; no trailer.
///
/// Expected behavior:
/// - `ci kept` exits 1 with two findings, in order: `filtered`, left out by
///   `default-filter`; `ignored`, listed as ignored;
/// - nothing is found of `kept` or `was_off`.
#[test]
fn a_test_ignored_or_filtered_in_the_change_is_found_with_how() {
    let machine = machine(
        [
            (
                "base@b0",
                nextest(&[
                    ("m::tests::kept", "runs"),
                    ("m::tests::ignored", "runs"),
                    ("m::tests::filtered", "runs"),
                    ("m::tests::was_off", "ignored"),
                ]),
                BOTH,
            ),
            (
                "change@c0",
                nextest(&[
                    ("m::tests::kept", "runs"),
                    ("m::tests::ignored", "ignored"),
                    ("m::tests::filtered", "default-filter"),
                    ("m::tests::was_off", "runs"),
                ]),
                BOTH,
            ),
        ],
        "",
    );

    let (exit, printed, _) = kept(&machine, BASE, "/t/base", "/t/change");
    let whats: Vec<&str> = printed
        .iter()
        .filter_map(|line| line.split_once(": ").map(|(_, what)| what))
        .filter_map(|what| what.split_once(", and no commit").map(|(what, _)| what))
        .collect();

    assert_eq!(exit, Exit::Findings);
    assert_eq!(
        whats,
        [
            "The change's runner lists the test `m::tests::filtered` of `a` and leaves it out by `default-filter`, where the base's runner runs it",
            "The change's runner lists the test `m::tests::ignored` of `a` as ignored, where the base's runner runs it",
        ]
    );
}

/// A trailer with a reason admits a lost test, and one that names a test
/// still run admits nothing and is no finding.
///
/// Scenario: the change does not list `m::tests::gone`; once a commit names
/// `crates/a/src/m.rs::tests::gone` with a reason; once it names only the
/// test `crates/a/src/m.rs::tests::kept`, which both sides run, with a
/// reason; once it names `gone` with the fix's own `<reason>`.
///
/// Expected behavior:
/// - with the trailer of `gone`, `ci kept` exits 0 and prints nothing;
/// - with the trailer of `kept`, it exits 1 with one finding, for `gone`;
/// - with `<reason>`, the finding says the trailer gives no reason.
#[test]
fn a_trailer_with_a_reason_admits_a_lost_test_and_one_for_a_kept_test_admits_nothing() {
    let judged = |trailers: &str| {
        let machine = machine(
            [
                (
                    "base@b0",
                    nextest(&[("m::tests::kept", "runs"), ("m::tests::gone", "runs")]),
                    BOTH,
                ),
                ("change@c0", nextest(&[("m::tests::kept", "runs")]), BOTH),
            ],
            trailers,
        );
        kept(&machine, BASE, "/t/base", "/t/change")
    };

    let named = judged("Test-Change: crates/a/src/m.rs::tests::gone folded into kept\n");
    let other = judged("Test-Change: crates/a/src/m.rs::tests::kept loosened on purpose\n");
    let unreasoned = judged("Test-Change: crates/a/src/m.rs::tests::gone <reason>\n");

    assert_eq!((named.0, named.1.len()), (Exit::Clean, 0));
    assert_eq!(other.0, Exit::Findings);
    assert!(
        other.1.len() == 1 && other.1.iter().all(|line| line.contains("`m::tests::gone`")),
        "{:?}",
        other.1
    );
    assert!(
        unreasoned
            .1
            .iter()
            .all(|line| line.contains("the `Test-Change` trailer that names it gives no reason")),
        "{:?}",
        unreasoned.1
    );
}

/// A model's case that the change does not collect is found, and a trailer
/// that names its function admits each of its cases.
///
/// Scenario: the model `models/m` collects `test_x[one]` and `test_x[two]`
/// at the base and `test_x[one]` in the change; once with no trailer, once
/// with a trailer that names `models/m/tests/test_a.py::test_x`, and once
/// with one that names the case `test_x[one]` alone.
///
/// Expected behavior:
/// - with no trailer, one finding at `models/m/tests/test_a.py:1` for the
///   test `tests/test_a.py::test_x[two]` of `models/m`;
/// - with the function's trailer, `ci kept` exits 0;
/// - with the other case's trailer, the finding stands.
#[test]
fn a_lost_case_of_a_model_is_found_and_its_function_s_trailer_admits_it() {
    let rust = nextest(&[("m::tests::kept", "runs")]);
    let judged = |trailers: &str| {
        let machine = machine(
            [
                ("base@b0", rust.clone(), BOTH),
                (
                    "change@c0",
                    rust.clone(),
                    "tests/test_a.py::test_x[one]\n\n1 test collected\n",
                ),
            ],
            trailers,
        );
        kept(&machine, BASE, "/t/base", "/t/change")
    };

    let none = judged("");
    let function = judged("Test-Change: models/m/tests/test_a.py::test_x the cases merged\n");
    let case = judged("Test-Change: models/m/tests/test_a.py::test_x[one] kept\n");

    assert_eq!(none.0, Exit::Findings);
    assert!(
        none.1.len() == 1
            && none.1.iter().all(|line| line.starts_with(
                "[TEST-016] models/m/tests/test_a.py:1: The change's runner does not collect the test `tests/test_a.py::test_x[two]` of `models/m`"
            )),
        "{:?}",
        none.1
    );
    assert_eq!((function.0, function.1.len()), (Exit::Clean, 0));
    assert_eq!((case.0, case.1.len()), (Exit::Findings, 1));
}

/// A client's test that the change does not collect is found as a model's
/// is: the job lists the clients of `sdk/` beside the models.
///
/// Scenario: the client `sdk/c` collects `test_y` at the base and `test_z`
/// in its place in the change; the model and the crate keep every test; no
/// trailer.
///
/// Expected behavior:
/// - `ci kept` exits 1 with one finding, at `sdk/c/tests/test_c.py:1`, for
///   the test `tests/test_c.py::test_y` of `sdk/c`.
#[test]
fn a_lost_test_of_a_client_is_found_as_a_model_s_is() {
    let rust = nextest(&[("m::tests::kept", "runs")]);
    let machine = with_client(
        [("base@b0", rust.clone(), BOTH), ("change@c0", rust, BOTH)],
        [CLIENT, "tests/test_c.py::test_z\n\n1 test collected\n"],
        "",
    );

    let (exit, stdout, _) = kept(&machine, BASE, "/t/base", "/t/change");

    assert_eq!(exit, Exit::Findings);
    assert!(
        stdout.len() == 1
            && stdout[0].starts_with(
                "[TEST-016] sdk/c/tests/test_c.py:1: The change's runner does not collect the test `tests/test_c.py::test_y` of `sdk/c`"
            ),
        "{stdout:?}"
    );
}

/// Two lists of one tree, or a list that is missing, cut or empty, are the
/// tool's failure and never a pass.
///
/// Scenario: the same lost test, judged with, in turn: the base's folder
/// listed at the change's commit; the change's folder listed at the base's;
/// the base's list of nextest cut in its middle; the base's list holding no
/// test; the base's folder with no `commit`; and the change's folder with
/// no collection of `models/m`.
///
/// Expected behavior:
/// - each exits 2 and prints nothing on standard output;
/// - each says on standard error why, in its row's words.
#[test]
fn one_tree_listed_twice_or_a_list_missing_cut_or_empty_fails_the_tool() {
    let full = nextest(&[("m::tests::kept", "runs"), ("m::tests::gone", "runs")]);
    let change = nextest(&[("m::tests::kept", "runs")]);
    let cut = full.get(..full.len() / 2).unwrap_or_default().to_owned();
    let empty = r#"{"rust-suites":{"a":{"cwd":"/r/crates/a","status":"listed","testcases":{}}}}"#
        .to_owned();
    let cases = [
        (
            ("base@c0", full.clone(), BOTH),
            ("change@c0", change.clone(), BOTH),
            "The base's lists were made at `c0`, and the base is `b0`",
        ),
        (
            ("base@b0", full.clone(), BOTH),
            ("change@b0", change.clone(), BOTH),
            "The change's lists were made at `b0`, and the change is `c0`",
        ),
        (
            ("base@b0", cut, BOTH),
            ("change@c0", change.clone(), BOTH),
            "The base's list of nextest cannot be judged. It is not JSON",
        ),
        (
            ("base@b0", empty, BOTH),
            ("change@c0", change.clone(), BOTH),
            "The base's list of nextest cannot be judged. It lists no test.",
        ),
        (
            ("base", full.clone(), BOTH),
            ("change@c0", change.clone(), BOTH),
            "The base's lists were made at ``, and the base is `b0`",
        ),
        (
            ("base@b0", full, BOTH),
            ("change@c0", change, ""),
            "The change's list `/t/change/models/m.txt` cannot be read",
        ),
    ];
    for (base, change, why) in cases {
        let (exit, printed, err) = kept(&machine([base, change], ""), BASE, "/t/base", "/t/change");

        assert_eq!((exit, printed.len()), (Exit::ToolFailed, 0), "{why}");
        assert!(err.contains(why), "{why}: {err}");
    }
}

/// A test is the same only in the same binary: one moved to another is lost.
///
/// Scenario: the base's library `a` runs `m::tests::moved`; the change runs
/// a test of that name in a test binary `a::t` of the same crate, and not
/// in the library; no trailer.
///
/// Expected behavior:
/// - `ci kept` exits 1 with one finding, for `m::tests::moved` of `a`.
#[test]
fn a_test_moved_to_another_binary_is_lost_from_its_own() {
    let moved = nextest(&[("m::tests::moved", "runs")]);
    let elsewhere = moved
        .replace(
            r#""binary-id":"a","binary-name":"a","kind":"lib""#,
            r#""binary-id":"a::t","binary-name":"t","kind":"test""#,
        )
        .replace(r#"{"a":{"#, r#"{"a::t":{"#);
    let machine = machine(
        [("base@b0", moved, BOTH), ("change@c0", elsewhere, BOTH)],
        "",
    );

    let (exit, printed, _) = kept(&machine, BASE, "/t/base", "/t/change");

    assert_eq!(exit, Exit::Findings);
    assert!(
        printed.len() == 1
            && printed
                .iter()
                .all(|line| line.contains("`m::tests::moved` of `a`,")),
        "{printed:?}"
    );
}

/// A git that does not answer while the lists are judged is git's failure, in the tool's one sentence.
///
/// Scenario: `ci kept` on a machine where git fails when asked for the
/// repository's root, printing nothing; and on a machine that cannot start
/// git at all.
///
/// Expected behavior:
/// - each exits 2 and prints nothing on standard output;
/// - the first says what was asked and what was being read;
/// - the second says that the question did not run, with why.
#[test]
fn a_git_that_does_not_answer_while_the_lists_are_judged_is_git_s_failure_in_the_one_sentence() {
    let root = "git rev-parse --show-toplevel".to_owned();
    let cases = [
        (
            Machine::new(Vec::new(), vec![(root, 128, String::new())]),
            "tool `git` failed: `git rev-parse` failed while the lists were judged. — fix: Run `cargo xtask ci kept` in the repository's checkout, with the history that holds the base.",
        ),
        (
            Machine::new(Vec::new(), Vec::new()),
            "tool `git` failed: `git rev-parse` did not run while the lists were judged. The program `git` could not start: no answer for `git rev-parse --show-toplevel`. — fix: Run `cargo xtask ci kept` in the repository's checkout, with the history that holds the base.",
        ),
    ];
    for (machine, line) in cases {
        let (exit, printed, err) = kept(&machine, BASE, "/t/base", "/t/change");

        assert_eq!((exit, printed.len()), (Exit::ToolFailed, 0), "{line}");
        assert_eq!(err.lines().collect::<Vec<_>>(), [line]);
    }
}
