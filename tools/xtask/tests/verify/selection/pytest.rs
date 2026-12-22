// SPDX-License-Identifier: Apache-2.0
//! What leaves a model's test out: an option of its `pyproject.toml` or a
//! `conftest.py`, which is `TEST-016` until a trailer names it, and a suite
//! that skips or deselects a test, which fails its stage by the count of
//! what ran. Each case is a change that real runs judged in a scratch
//! repository, with a fault in the model that the tests left out would have
//! found: `--deselect` added to `addopts`, and a conftest that marks the
//! tests of the synopsis skipped. Before, each run exited 0; each finding
//! here is what the run printed after, and `cases/pytest/conftest-scan.txt`
//! what ast-grep printed for the conftest, cut to the fields `verify` reads.
//!
//! Three more ways kept a test out of the run without skipping or
//! deselecting it, so that pytest's own count saw nothing: a `pytest.ini`
//! beside the project, the caller's `PYTEST_ADDOPTS`, each with
//! `--ignore=tests/test_synopsis.py`, and a conftest's `collect_ignore`
//! admitted by a trailer. Real runs passed each before; now the stage reads
//! the project alone, starts pytest without the variable, and holds every
//! test of the source against the report. `cases/pytest/synopsis-scan.txt` is
//! what ast-grep printed for the synopsis's tests, and
//! `cases/pytest/collect-ignore-scan.txt` for the conftest.

use xtask::finding::Exit;

use crate::fake::{Fake, exits, run, tool_lines};

/// The project of `models/reference` at the base.
const PROJECT: &str = "# SPDX-License-Identifier: Apache-2.0
[project]
name = \"kernel-reference\"
version = \"0.1.0\"
requires-python = \">=3.13\"
dependencies = []

[dependency-groups]
dev = [
    \"pytest>=9.2.0\",
]

[tool.pytest.ini_options]
pythonpath = [\".\"]
testpaths = [\"tests\"]
";

/// The trailer that answers for the option added to `addopts`.
const ADDOPTS_NAMED: &str =
    "Test-Change: models/reference/pyproject.toml::addopts the synopsis is rewritten\n";

/// The tree in git, with `tracked` changed against `main`, and the suite of
/// `models/reference` printing `counted` as its last line.
fn in_git(tracked: &str, counted: &str) -> Fake {
    Fake::clean()
        .answering("uv run --locked pytest", exits(0, counted))
        .in_git(tracked, "")
}

/// The change that adds `--deselect` to `addopts`, beside a fault in the
/// model; `trailers` is what `git log` prints of the branch's.
fn deselecting(trailers: &str) -> Fake {
    let planted = PROJECT.replace(
        "[tool.pytest.ini_options]\n",
        "[tool.pytest.ini_options]\naddopts = \"--deselect tests/test_synopsis.py\"\n",
    );
    in_git(
        "M\0models/reference/kernel/names.py\0M\0models/reference/pyproject.toml\0",
        "449 passed, 4 deselected in 9.97s\n",
    )
    .answering(
        "git ls-tree -z --name-only 0123456789ab -- models/reference/pyproject.toml",
        exits(0, "models/reference/pyproject.toml\0"),
    )
    .answering(
        "git show 0123456789ab:./models/reference/pyproject.toml",
        exits(0, PROJECT),
    )
    .answering("git log", exits(0, trailers))
    .with_file("/r/models/reference/pyproject.toml", &planted)
}

/// The finding of the count for `models/reference`.
fn left_out(skipped: u32, deselected: u32) -> String {
    format!(
        "[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` ran 449 of the 453 test(s) it holds: {skipped} skipped and {deselected} deselected. — fix: Run `uv run pytest -q -rs` in `models/reference` to read which tests it leaves out, and let each run; a test that must go is removed, with a `Test-Change` trailer that names it."
    )
}

const ADDOPTS: &str = "[TEST-016] models/reference/pyproject.toml:14: The change adds `--deselect` to pytest's `addopts`, which leaves tests out of the run, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/pyproject.toml::addopts <reason>` to a commit of the branch.";

/// An option that deselects is `TEST-016`, and the suite that ran less fails its stage.
///
/// Scenario: in git, a change, as real runs judged it in a scratch repository,
/// adds `--deselect` of the synopsis's tests to `addopts` in the
/// `pyproject.toml` of `models/reference`, beside a fault in the model; the
/// suite runs 449 of its 453 tests, 4 deselected, and no commit carries a
/// trailer.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - it gives two findings, in order: `[pytest]` at
///   `models/reference/pyproject.toml:1`, which says that the suite ran 449 of
///   the 453 tests it holds, 0 skipped and 4 deselected, and `TEST-016` at
///   `models/reference/pyproject.toml:14`, which says that the change adds
///   `--deselect` to `addopts`, with the trailer that answers for it as the
///   fix.
#[test]
fn an_option_that_deselects_is_test_016_and_the_suite_that_ran_less_fails_its_stage() {
    let fake = deselecting("");

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [left_out(0, 4), ADDOPTS.to_owned()]);
}

/// A trailer that names the option answers for it, and never for the count.
///
/// Scenario: the same change, and a commit of the branch carries a
/// `Test-Change` trailer that names `models/reference/pyproject.toml::addopts`.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - it prints one finding alone, the `[pytest]` count: 449 of 453 run, 4
///   deselected.
#[test]
fn a_trailer_that_names_the_option_answers_for_it_and_never_for_the_count() {
    let fake = deselecting(ADDOPTS_NAMED);

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [left_out(0, 4)]);
}

/// The change that adds a conftest that skips the synopsis's tests, beside a
/// fault in the model; `trailers` is what `git log` prints of the branch's.
fn skipping(trailers: &str) -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed, 4 skipped in 10.32s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/conftest-scan.txt")),
    )
    .answering("git log", exits(0, trailers))
}

const CONFTEST: &str = "[TEST-016] models/reference/conftest.py:4: The change adds `pytest_collection_modifyitems` to a `conftest.py`, which can skip or deselect a test, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/conftest.py::pytest_collection_modifyitems <reason>` to a commit of the branch.";

/// A conftest that skips is `TEST-016`, and the suite that ran less fails its stage.
///
/// Scenario: in git, a change adds to `models/reference` a `conftest.py` whose
/// `pytest_collection_modifyitems` marks the synopsis's tests skipped, beside
/// a fault in the model; the suite runs 449 tests, 4 skipped, and no commit
/// carries a trailer.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - it gives two findings, in order: `TEST-016` at
///   `models/reference/conftest.py:4`, the hook's line, and the `[pytest]`
///   count at `models/reference/pyproject.toml:1`, with 4 skipped and 0
///   deselected.
#[test]
fn a_conftest_that_skips_is_test_016_and_the_suite_that_ran_less_fails_its_stage() {
    let fake = skipping("");

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, [CONFTEST.to_owned(), left_out(4, 0)]);
}

/// A trailer that names the conftest's hook answers for it.
///
/// Scenario: the same change, and a commit of the branch carries a
/// `Test-Change` trailer that names
/// `models/reference/conftest.py::pytest_collection_modifyitems`.
///
/// Expected behavior:
/// - it prints one finding alone, the `[pytest]` count, with 4 skipped and 0
///   deselected.
#[test]
fn a_trailer_that_names_the_conftest_s_hook_answers_for_it() {
    let fake = skipping(
        "Test-Change: models/reference/conftest.py::pytest_collection_modifyitems the synopsis is rewritten\n",
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.out, [left_out(4, 0)]);
}

/// A suite that runs every test it holds passes, and one that prints no count fails.
///
/// Scenario: in git, a change to a file of the model `models/reference`; in one
/// run its suite prints that 453 passed, and in the other it prints no line of
/// counts.
///
/// Expected behavior:
/// - with every test run, `verify --base main` exits 0 and prints no finding;
/// - with no count, it exits 2;
/// - with no count, a tool line says that `uv run pytest` printed no line of
///   counts, so what the suite of `models/reference` ran is unknown.
#[test]
fn a_suite_that_runs_every_test_it_holds_passes_and_one_that_prints_no_count_fails() {
    let every = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 14.47s\n",
    );
    let silent = in_git("M\0models/reference/kernel/names.py\0", "");

    let passed = run("verify --base main", &every);
    let unknown = run("verify --base main", &silent);

    assert_eq!(
        (passed.exit, passed.out),
        (Exit::Clean, Vec::<String>::new())
    );
    assert_eq!(unknown.exit, Exit::ToolFailed);
    assert!(
        unknown.err.iter().any(|line| line.starts_with(
            "tool `uv` failed: `uv run pytest` printed no line of counts, so what the suite of `models/reference` ran is unknown."
        )),
        "{:?}",
        unknown.err
    );
}

/// The synopsis's four tests, each with its line.
const SYNOPSIS: [(u32, &str); 4] = [
    (
        29,
        "test_a_kind_that_requires_a_synopsis_refuses_a_send_without_one_and_shows_the_form",
    ),
    (35, "test_admission_checks_the_shape_and_never_the_meaning"),
    (
        45,
        "test_a_send_may_carry_the_first_line_alone_and_a_plain_send_needs_none",
    ),
    (54, "test_no_rule_reads_a_synopsis_and_the_task_holds_none"),
];

/// The finding for a test of the synopsis that the run did not run.
fn unrun(line: u32, test: &str) -> String {
    format!(
        "[pytest] models/reference/tests/test_synopsis.py:{line}: The suite of `models/reference` holds the test `{test}`, and the run did not run it. — fix: Run `uv run pytest tests/test_synopsis.py::{test}` in `models/reference` to read what keeps it out, and let it run; a test that must go is removed, with a `Test-Change` trailer that names it."
    )
}

/// The change that adds a conftest whose `collect_ignore` leaves the
/// synopsis's file uncollected, beside a fault in the model; the report holds
/// none of its tests, and pytest counts nothing left out.
fn ignoring(trailers: &str) -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed in 22.24s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/collect-ignore-scan.txt")),
    )
    .answering(
        "id: rust-test",
        exits(0, include_str!("../cases/pytest/synopsis-scan.txt")),
    )
    .answering("git log", exits(0, trailers))
    .with_file("/r/models/reference/pyproject.toml", PROJECT)
    .with_file("/r/models/reference/tests/test_synopsis.py", "")
    .with_file("/r/models/reference/tests/__pycache__/test_synopsis.py", "")
    .with_file("/r/models/reference/tests/.hidden/test_hidden.py", "")
    .with_file("/r/models/reference/variants/test_variant.py", "")
}

/// A test of the source that the run did not run is found, though a trailer admits what kept it out.
///
/// Scenario: in git, a change adds to `models/reference` a `conftest.py` whose
/// `collect_ignore` leaves the synopsis's file uncollected, beside a fault in
/// the model, and a trailer names `collect_ignore`; the suite prints that 449
/// passed, its report holds none of the synopsis's four tests, and pytest
/// counts nothing left out. Beside `tests/test_synopsis.py`, the model holds
/// three other files whose names start with `test_`: a copy of that name in
/// `tests/__pycache__/`, `test_hidden.py` in the hidden folder
/// `tests/.hidden/`, and `test_variant.py` in `variants/`, outside
/// `testpaths`.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - it gives four `[pytest]` findings, one for each test of the synopsis, in
///   order, at its line of `models/reference/tests/test_synopsis.py`, 29, 35,
///   45 and 54, each saying that the run did not run it;
/// - the source read for its tests is
///   `models/reference/tests/test_synopsis.py` alone, once.
#[test]
fn a_test_of_the_source_that_the_run_did_not_run_is_found_though_a_trailer_admits_what_kept_it_out()
{
    let fake = ignoring(
        "Test-Change: models/reference/conftest.py::collect_ignore the synopsis is rewritten\n",
    );

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(run.out, SYNOPSIS.map(|(line, test)| unrun(line, test)));
    // The source read is each test file under `testpaths`, and no other.
    let read = fake.lines("id: rust-test");
    assert!(
        read.len() == 1
            && read
                .iter()
                .all(|line| line.ends_with("--json=stream models/reference/tests/test_synopsis.py")),
        "{read:?}"
    );
}

/// Without its trailer, the conftest is `TEST-016` too.
///
/// Scenario: the same change, with `collect_ignore` added to a `conftest.py`,
/// and no commit of the branch carries a trailer.
///
/// Expected behavior:
/// - its first finding is `TEST-016` at `models/reference/conftest.py:2`, which
///   says that the change adds `collect_ignore` to a `conftest.py`;
/// - it prints five findings in all.
#[test]
fn without_its_trailer_the_conftest_is_test_016_too() {
    let fake = ignoring("");

    let run = run("verify --base main", &fake);

    assert_eq!(
        run.out.first().map(String::as_str),
        Some(
            "[TEST-016] models/reference/conftest.py:2: The change adds `collect_ignore` to a `conftest.py`, which can skip or deselect a test, and no commit of the branch carries a `Test-Change` trailer that names it. — fix: Keep every test in the run, or add the trailer `Test-Change: models/reference/conftest.py::collect_ignore <reason>` to a commit of the branch."
        )
    );
    assert_eq!(run.out.len(), 5);
}

/// The finding for a file that configures pytest beside the project.
fn beside(name: &str, line: u32) -> String {
    format!(
        "[pytest] models/reference/{name}:{line}: `{name}` configures pytest beside `pyproject.toml`, which is the one configuration `verify` gives it, so a run by hand here judges by other rules. — fix: Remove it, and set pytest's options in `[tool.pytest.ini_options]` of `pyproject.toml`, where `TEST-016` reads them."
    )
}

/// pytest reads the project alone, and a file beside it that configures pytest is refused.
///
/// Scenario: in git, a change adds to `models/reference` a `pytest.ini` that
/// ignores the synopsis's file; beside it lie a `tox.ini` with a `[pytest]`
/// section at its fourth line and a `setup.cfg` with none; the suite prints
/// that 453 passed.
///
/// Expected behavior:
/// - it gives two `[pytest]` findings, in order, at
///   `models/reference/pytest.ini:1` and at `models/reference/tox.ini:4`, each
///   saying that the file configures pytest beside `pyproject.toml`, and none
///   for `setup.cfg`;
/// - each run of the suite is given `-c pyproject.toml --rootdir .`.
#[test]
fn pytest_reads_the_project_alone_and_a_file_beside_it_that_configures_pytest_is_refused() {
    let fake = in_git("A\0models/reference/pytest.ini\0", "453 passed in 20.0s\n")
        .with_file(
            "/r/models/reference/pytest.ini",
            "[pytest]\naddopts = --ignore=tests/test_synopsis.py\n",
        )
        .with_file(
            "/r/models/reference/tox.ini",
            "[tox]\nenv_list = py\n\n[pytest]\naddopts = -k x\n",
        )
        .with_file("/r/models/reference/setup.cfg", "[metadata]\nname = m\n");

    let run = run("verify --base main", &fake);

    assert_eq!(run.out, [beside("pytest.ini", 1), beside("tox.ini", 4)]);
    assert!(
        fake.lines("uv run --locked pytest")
            .iter()
            .all(|line| line.ends_with(" -c pyproject.toml --rootdir .")),
        "{:?}",
        fake.lines("uv run")
    );
}

/// pytest starts without the caller's options and plugins.
///
/// Scenario: in git, a change to a file of the model `models/reference`, and
/// the tool is started with `PYTEST_ADDOPTS` set to ignore the synopsis's
/// file, `PYTEST_PLUGINS` set, and `HOME` set to `/home`.
///
/// Expected behavior:
/// - the suite's run found `PYTEST_ADDOPTS` unset;
/// - it found `PYTEST_PLUGINS` unset;
/// - it found `HOME` as the caller set it, `/home`.
#[test]
fn pytest_starts_without_the_caller_s_options_and_plugins() {
    let fake = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 20.0s\n",
    )
    .with_var("PYTEST_ADDOPTS", "--ignore=tests/test_synopsis.py")
    .with_var("PYTEST_PLUGINS", "planted")
    .with_var("HOME", "/home");

    run("verify --base main", &fake);

    assert_eq!(
        fake.found("uv run --locked pytest", "PYTEST_ADDOPTS"),
        [None]
    );
    assert_eq!(
        fake.found("uv run --locked pytest", "PYTEST_PLUGINS"),
        [None]
    );
    assert_eq!(
        fake.found("uv run --locked pytest", "HOME"),
        [Some("/home".to_owned())]
    );
}

/// A passing run that wrote no report is a tool failure.
///
/// Scenario: in git, a change to a file of the model `models/reference`; the
/// suite prints that 453 passed, and writes no report.
///
/// Expected behavior:
/// - `verify --base main` exits 2;
/// - a tool line says that `uv run pytest` wrote no report, so what the suite
///   of `models/reference` ran is unknown.
#[test]
fn a_passing_run_that_wrote_no_report_is_a_failed_tool() {
    let mut fake = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 20.0s\n",
    );
    fake.files
        .retain(|(path, _)| !path.ends_with("models-reference.xml"));

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(
        tool_lines(&run.err).iter().any(|line| line.starts_with(
            "tool `uv` failed: `uv run pytest` wrote no report, so what the suite of `models/reference` ran is unknown."
        )),
        "{:?}",
        run.err
    );
}

/// A suite's report has its folder made before the suite runs, since a runner may make none.
///
/// Scenario: in git, a change to a file of the model `models/reference`, whose suite passes.
///
/// Expected behavior:
/// - the one folder made is `/r/target/xtask/pytest`, the folder of the suite's report;
/// - it is made before pytest runs, after no program that ran after pytest began.
#[test]
fn a_suite_s_report_has_its_folder_made_before_the_suite_runs() {
    let fake = in_git(
        "M\0models/reference/kernel/names.py\0",
        "453 passed in 20.0s\n",
    );

    run("verify --base main", &fake);

    let pytest = fake.runs("uv run --locked pytest").first().copied();
    let made = fake.made();
    assert!(
        matches!(made.as_slice(), [(folder, at)]
            if folder.as_path() == std::path::Path::new("/r/target/xtask/pytest")
                && pytest.is_some_and(|pytest| *at <= pytest)),
        "{made:?}, pytest after {pytest:?}"
    );
}

/// The change that adds a conftest marking the synopsis's tests expected to
/// fail, admitted by a trailer, beside a fault in the model. The real run
/// passed: three of the tests passed though expected to fail, one failed as
/// expected, and pytest counted all as run. `cases/pytest/xfail-report.xml`
/// is the synopsis's part of the report it wrote.
fn expecting_failure() -> Fake {
    in_git(
        "M\0models/reference/kernel/names.py\0A\0models/reference/conftest.py\0",
        "449 passed, 1 xfailed, 3 xpassed in 15.57s\n",
    )
    .answering(
        "conftest-switch",
        exits(0, include_str!("../cases/pytest/conftest-scan.txt")),
    )
    .answering(
        "id: rust-test",
        exits(0, include_str!("../cases/pytest/synopsis-scan.txt")),
    )
    .answering(
        "git log",
        exits(
            0,
            "Test-Change: models/reference/conftest.py::pytest_collection_modifyitems the synopsis is rewritten\n",
        ),
    )
    .with_file("/r/models/reference/pyproject.toml", PROJECT)
    .with_file("/r/models/reference/tests/test_synopsis.py", "")
    .with_file(
        "/r/target/xtask/pytest/models-reference.xml",
        include_str!("../cases/pytest/xfail-report.xml"),
    )
}

/// A test expected to fail is no run, though a trailer admits what marked it.
///
/// Scenario: in git, a change adds to `models/reference` a `conftest.py` that
/// marks the synopsis's tests expected to fail, admitted by a trailer that
/// names its hook, beside a fault in the model. As in the real run, which
/// passed, three of the tests pass though expected to fail and one fails as
/// expected, and pytest counts all four as run.
///
/// Expected behavior:
/// - `verify --base main` exits 1;
/// - it gives two `[pytest]` findings, in order: at
///   `models/reference/pyproject.toml:1`, which says that the suite holds 3
///   tests that passed though expected to fail, so the run holds no result of
///   them, and at `models/reference/tests/test_synopsis.py:54`, which says that
///   `test_no_rule_reads_a_synopsis_and_the_task_holds_none` is expected to
///   fail, so the run holds no result of it.
#[test]
fn a_test_expected_to_fail_is_no_run_though_a_trailer_admits_what_marked_it() {
    let fake = expecting_failure();

    let run = run("verify --base main", &fake);

    assert_eq!(run.exit, Exit::Findings, "{:?}", tool_lines(&run.err));
    assert_eq!(
        run.out,
        [
            "[pytest] models/reference/pyproject.toml:1: The suite of `models/reference` holds 3 test(s) that passed though expected to fail, so the run holds no result of them. — fix: Run `uv run pytest -q -rX` in `models/reference` to read which, and remove what marks them expected to fail.",
            "[pytest] models/reference/tests/test_synopsis.py:54: The test `test_no_rule_reads_a_synopsis_and_the_task_holds_none` is expected to fail, so the run holds no result of it. — fix: Remove what marks it expected to fail, and let it pass or fail; a test that must go is removed, with a `Test-Change` trailer that names it.",
        ]
    );
}
