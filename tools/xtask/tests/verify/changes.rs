// SPDX-License-Identifier: Apache-2.0
//! The changed set and what it runs: nothing changed, one model changed, the
//! tool changed, the workspace's build changed, the two answers outside a
//! git repository, and a merged commit judged on `main` against itself.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, exits, heads, run, tool_lines};
use crate::known::recorded;

/// The notes of the stages that did not run, as `stage: why`.
fn skipped(err: &[String]) -> Vec<String> {
    err.iter()
        .filter_map(|line| line.strip_prefix("note: `"))
        .filter_map(|line| line.split_once("` did not run. "))
        .map(|(stage, why)| format!("{stage}: {why}"))
        .collect()
}

/// With nothing changed, no stage runs, and each says why.
///
/// Scenario: in git, on the clean machine, the change against `main` holds
/// no path.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - `verify` passes and prints no finding;
/// - its first note names the empty change against `main`;
/// - each stage of the list, `features` after `shear`, `replay` after
///   `nextest`, `release` after `doctest` and `chart` after it, notes that
///   nothing changed, and
///   none of their programs ran;
/// - its last note says it ran 0 of 25 stages.
#[test]
fn with_nothing_changed_no_stage_runs_and_each_says_why() {
    let fake = Fake::clean().in_git("", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(run.out, Vec::<String>::new());
    assert_eq!(
        run.err.first().map(String::as_str),
        Some("note: the change against `main`, from `0123456789ab`, holds 0 path(s).")
    );
    let why = "Nothing changed against `main`.";
    assert_eq!(
        skipped(&run.err),
        [
            "rustfmt",
            "clippy",
            "rustdoc",
            "wasm32v1-none",
            "reuse",
            "deny",
            "shear",
            "features",
            "package",
            "site",
            "inheritance",
            "sizes",
            "ast-grep",
            "map",
            "jscpd",
            "guides",
            "known",
            "gen",
            "nextest",
            "replay",
            "doctest",
            "release",
            "chart",
            "models/rebuild-1",
            "models/reference"
        ]
        .map(|stage| format!("{stage}: {why}"))
    );
    assert_eq!(
        run.err.last().map(String::as_str),
        Some("note: `verify` ran 0 of 25 stage(s) in 0.00 s.")
    );
    assert!(
        !fake.ran("cargo clippy")
            && !fake.ran("nextest")
            && !fake.ran("uv run")
            && !fake.ran("reuse --root . lint")
            && !fake.ran("ast-grep")
            && !fake.ran("pnpm")
            && !fake.ran("--example")
            && !fake.ran("-p replay")
    );
}

/// A change inside one model runs that model's suite alone.
///
/// Scenario: in git, the change against `main` modifies one file of the model
/// `models/rebuild-1`, and nothing else.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - it runs one model's suite, the suite of `models/rebuild-1`, and not the
///   suite of `models/reference`;
/// - it runs `reuse lint`;
/// - it runs no clippy, no nextest and no doc test;
/// - the stage `models/reference` notes that the change touches nothing under
///   `models/reference`;
/// - `clippy` notes that the change touches no Rust crate and no file of the
///   workspace's build.
#[test]
fn a_change_inside_one_model_runs_that_model_s_suite_alone() {
    let fake = Fake::clean().in_git("M\0models/rebuild-1/kernel/admit.py\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(fake.lines("uv run").len(), 1);
    assert!(fake.ran("models-rebuild-1.xml") && !fake.ran("models-reference.xml"));
    assert!(fake.ran("reuse --root . lint"));
    assert!(!fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("cargo test --doc"));
    assert!(skipped(&run.err).contains(
        &"models/reference: The change touches nothing under `models/reference`.".to_owned()
    ));
    assert!(
        skipped(&run.err).contains(
            &"clippy: The change touches no Rust crate and no file of the workspace's build."
                .to_owned()
        )
    );
}

/// An untracked file in a model is part of the change.
///
/// Scenario: in git, the change against `main` holds no tracked path, and an
/// untracked test file sits in the model `models/reference`.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - it runs the suite of `models/reference`, and not the suite of
///   `models/rebuild-1`.
#[test]
fn an_untracked_file_in_a_model_is_part_of_the_change() {
    let fake = Fake::clean().in_git("", "models/reference/tests/test_x.py\0");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("models-reference.xml") && !fake.ran("models-rebuild-1.xml"));
}

/// A change to the tool runs its stages on its crate, and nextest is given
/// the crate and no narrower choice: every test of the crate runs, and a
/// crate that holds no test is no failure.
///
/// Scenario: in git, the change against `main` modifies a file of the
/// tool's stages and deletes a file of a folder `old` of its source.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - `rustfmt`, `clippy`, `rustdoc` and the doc tests each run on
///   `-p xtask`;
/// - nextest runs once, on `-p xtask` with `--no-tests warn` and no
///   narrower filter, with the tool's own configuration;
/// - no model's suite runs.
#[test]
fn a_change_to_the_tool_runs_its_stages_on_its_crate_and_every_test_of_it() {
    let fake = Fake::clean().in_git(
        "M\0tools/xtask/src/stages/format.rs\0D\0tools/xtask/src/old/gone.rs\0",
        "",
    );

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    for stage in [
        "cargo fmt -p xtask",
        "cargo clippy -p xtask",
        "cargo doc -p xtask",
        "cargo test --doc -p xtask",
    ] {
        assert!(fake.ran(stage), "{stage}");
    }
    assert_eq!(
        fake.lines("nextest run"),
        [
            "cargo nextest run -p xtask --no-tests warn --profile verify --config-file /r/tools/xtask/nextest.toml --tool-config-file xtask-store:/r/target/xtask/nextest-store.toml --user-config-file none --cargo-message-format json --locked --config env.SNAPSHOTS=\"\""
        ]
    );
    assert!(!fake.ran("uv run"));
}

/// A change to the workspace's build runs every crate's tests.
///
/// Scenario: in git, the change against `main` modifies `Cargo.lock`, and
/// nothing else.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - nextest runs over the whole workspace, with the profile `verify`;
/// - the doc tests run over the whole workspace;
/// - no model's suite runs.
#[test]
fn a_change_to_the_workspace_s_build_runs_every_crate() {
    let fake = Fake::clean().in_git("M\0Cargo.lock\0", "");

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("cargo nextest run --workspace --profile verify"));
    assert!(fake.ran("cargo test --doc --workspace"));
    assert!(!fake.ran("uv run"));
}

/// A change to the specification or to a hub runs the licence stage and the portal's build alone.
///
/// Scenario: in git, the change against `main` modifies `docs/spec/kernel.md`
/// and `tools/AGENTS.md`, and nothing else.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - it runs `reuse lint` and builds the portal with `pnpm run build`;
/// - it runs no clippy, no nextest and no model's suite.
#[test]
fn a_change_to_the_specification_or_a_hub_runs_the_licence_check_and_the_site_alone() {
    let fake = Fake::clean().in_git("M\0docs/spec/kernel.md\0M\0tools/AGENTS.md\0", "");

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(fake.ran("reuse --root . lint") && fake.ran("pnpm run build"));
    assert!(!fake.ran("cargo clippy") && !fake.ran("nextest run") && !fake.ran("uv run"));
}

/// Outside a git repository every stage runs, and a note says why.
///
/// Scenario: the clean machine stands outside a git repository, so the changed
/// set is unknown.
///
/// Expected behavior:
/// - `verify` exits 0;
/// - its first note says that `/r` is not in a git repository, so the changed
///   set is unknown and every stage runs;
/// - no stage notes that it did not run;
/// - clippy runs over the whole workspace, and both models' suites run.
#[test]
fn outside_a_git_repository_every_stage_runs_and_a_note_says_why() {
    let fake = Fake::clean();

    let run = run("verify", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert_eq!(
        run.err.first().map(String::as_str),
        Some(
            "note: `/r` is not in a git repository, so the changed set is unknown. Every stage runs."
        )
    );
    assert_eq!(skipped(&run.err), Vec::<String>::new());
    assert!(
        fake.ran("cargo clippy --workspace")
            && fake.ran("models-rebuild-1.xml")
            && fake.ran("models-reference.xml")
    );
}

/// Outside a git repository a base is refused, with the fix.
///
/// Scenario: the clean machine stands outside a git repository, and `verify`
/// is asked to measure the change against `--base main`.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - its one tool line says that `git` failed, because `--base main` asks for a
///   comparison with git and `/r` is not in a git repository, with the fix to
///   run without `--base` or in a git checkout.
#[test]
fn outside_a_git_repository_a_base_is_refused_with_the_fix() {
    let run = run("verify --base main", &Fake::clean());

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `git` failed: `--base main` asks for a comparison with git. `/r` is not in a git repository, so the changed set is unknown. — fix: Run `cargo xtask verify` without `--base` to run every stage, or run it in a git checkout."
        ]
    );
}

/// A base that names no commit is refused.
///
/// Scenario: in git, `verify` is asked to measure the change against
/// `--base nope`, and git finds no commit by that name.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - its first tool line begins by saying that `git` failed, because
///   `--base nope` names no commit.
#[test]
fn a_base_that_names_no_commit_is_refused() {
    let fake = Fake::clean()
        .in_git("", "")
        .answering("quiet nope", exits(1, ""));

    let run = run("verify --base nope", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert!(
        tool_lines(&run.err)[0].starts_with("tool `git` failed: `--base nope` names no commit.")
    );
}

/// Without `git` on `PATH`, every stage runs.
///
/// Scenario: `git` is not on `PATH`, so the changed set is unknown, and
/// `verify --fast` runs.
///
/// Expected behavior:
/// - `verify --fast` exits 0;
/// - the first line on standard error says that `git` was not found on `PATH`,
///   so the changed set is unknown and every stage runs;
/// - each stage that did not run notes only that `--fast` runs the lints
///   alone.
#[test]
fn without_git_on_the_path_every_stage_runs() {
    let fake = Fake::clean().answering("git rev-parse --show-toplevel", Answer::Missing);

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::Clean);
    assert!(run.err[0].contains(
        "`git` was not found on `PATH`, so the changed set is unknown. Every stage runs."
    ));
    assert!(
        skipped(&run.err)
            .iter()
            .all(|line| line.ends_with("`--fast` runs the lints alone."))
    );
}

// A change is judged once, on its pull request, against its base; on `main`
// every stage runs over the whole workspace, with `--all --base HEAD`, and
// the stages that judge a change judge none there. The case is the one that
// turned `main` red when a pull request was squashed: a commit that adds
// known entries and moves a file of tests, with no trailer in its message.
// Judged as its pull request judged it, its findings stand; judged as
// `main`'s run judges the merged commit, it has none to answer for. The
// machine is `cases/known/known-new.txt`, a branch that adds two known
// entries with no trailer, whose change here also moves
// `tools/xtask/src/old.rs` to `tools/xtask/src/report/old.rs`.

const CASE: &str = include_str!("cases/known/known-new.txt");

/// The base of the recorded branch, `main`.
const BASE: &str = "dbb183c832bbb54c0f2e53ba8d52609e4abd76c6";

/// The same, abbreviated as the tool names it.
const BASE_SHORT: &str = "dbb183c832bb";

/// The commit that the merge made on `main`.
const MERGED: &str = "5118aa6a0b1c2d3e4f5a6b7c8d9e0f1a2b3c4d5e";

/// The same, abbreviated as the tool names it.
const MERGED_SHORT: &str = "5118aa6a0b1c";

/// The file of tests that the change moves, the same in both places.
const MOVED: &str = "// SPDX-License-Identifier: Apache-2.0
//! A file of tests that the change moves.

#[cfg(test)]
mod tests {
    #[test]
    fn a_moved_test_holds() {
        assert_eq!(1 + 1, 2);
    }
}
";

/// What ast-grep reads of the moved file's tests, in the base's copy.
const SCANNED: &str = r#"{"file":"/r/target/xtask/known/07d65407b49cb8e4/base/tools/xtask/src/old.rs","range":{"byteOffset":{"end":188,"start":0},"start":{"line":0}},"ruleId":"rust-file"}
{"file":"/r/target/xtask/known/07d65407b49cb8e4/base/tools/xtask/src/old.rs","range":{"byteOffset":{"end":178,"start":158},"start":{"line":7}},"ruleId":"rust-oracle"}
{"file":"/r/target/xtask/known/07d65407b49cb8e4/base/tools/xtask/src/old.rs","metaVariables":{"single":{"NAME":{"text":"a_moved_test_holds"}}},"range":{"byteOffset":{"end":185,"start":124},"start":{"line":6}},"ruleId":"rust-test"}
{"file":"/r/target/xtask/known/07d65407b49cb8e4/base/tools/xtask/src/old.rs","metaVariables":{"single":{"NAME":{"text":"tests"}}},"range":{"byteOffset":{"end":187,"start":96},"start":{"line":4}},"ruleId":"rust-scope"}
"#;

/// The recorded branch, with the moved file of tests, and `main` at the
/// merged commit, whose tree is the branch's.
fn merged() -> Fake {
    let (fake, _, _) = recorded(CASE);
    let short = BASE_SHORT;
    let head = MERGED_SHORT;
    let known = CASE
        .split_once("\n=== /r/known.toml\n")
        .and_then(|(_, rest)| rest.split_once("\n=== "))
        .map_or("", |(text, _)| text);
    fake.answering(
        &format!("git diff --name-status -z --no-renames --relative {BASE}"),
        exits(
            0,
            "M\0known.toml\0D\0tools/xtask/src/old.rs\0A\0tools/xtask/src/report/old.rs\0",
        ),
    )
    .answering(
        &format!("git ls-tree -z --name-only {short} -- tools/xtask/src/old.rs"),
        exits(0, "tools/xtask/src/old.rs\0"),
    )
    .answering(
        &format!("git ls-tree -z --name-only {short} -- tools/xtask/src/report/old.rs"),
        exits(0, ""),
    )
    .answering(
        &format!("git show {short}:./tools/xtask/src/old.rs"),
        exits(0, MOVED),
    )
    .answering("--inline-rules", exits(0, SCANNED))
    .with_file("/r/tools/xtask/src/report/old.rs", MOVED)
    .answering(
        "git rev-parse --verify --quiet HEAD^{commit}",
        exits(0, &format!("{MERGED}\n")),
    )
    .answering(
        &format!("git merge-base {MERGED} HEAD"),
        exits(0, &format!("{MERGED}\n")),
    )
    .answering(
        &format!("git diff --name-status -z --no-renames --relative {MERGED}"),
        exits(0, ""),
    )
    .answering(
        &format!(
            "git log --format=%(trailers:key=Known-Finding,key=Test-Change,unfold) {head}..HEAD"
        ),
        exits(0, "\n"),
    )
    .answering(
        &format!("git ls-tree -z --name-only {head} -- "),
        exits(0, "known.toml\0"),
    )
    .answering(&format!("git show {head}:./known.toml"), exits(0, known))
}

/// The findings of the stages that judge a change against its base: the
/// known entries a change adds, the tests it weakens, the list it leaves
/// stale.
fn judging(heads: &[String]) -> Vec<&str> {
    heads
        .iter()
        .map(String::as_str)
        .filter(|head| {
            head.starts_with("[KNOWN-")
                || head.starts_with("[TEST-016]")
                || head.starts_with("[known]")
        })
        .collect()
}

/// The findings of every other stage: the recorded tree, run whole, has no
/// hubs and no licence beside its crates, whatever the base.
fn others(heads: &[String]) -> Vec<String> {
    let judged = judging(heads);
    heads
        .iter()
        .filter(|head| !judged.contains(&head.as_str()))
        .cloned()
        .collect()
}

/// A change judged as its pull request judges it answers for its known entries and its moved tests.
///
/// Scenario: a recorded branch adds two entries to `known.toml` with no
/// trailer, and its change here also moves a file of tests from
/// `tools/xtask/src/old.rs` to `tools/xtask/src/report/old.rs`; it is judged
/// against its base, `main`, with every stage but the tests.
///
/// Expected behavior:
/// - `verify --fast --all --base main` exits 1;
/// - the findings of the stages that judge a change are, in order, `KNOWN-001`
///   at `known.toml:10` and at `known.toml:13`, and `TEST-016` at
///   `tools/xtask/src/old.rs:1`.
#[test]
fn a_change_judged_as_its_pull_request_judges_it_answers_for_its_entries_and_its_moved_tests() {
    let fake = merged();

    let run = run("verify --fast --all --base main", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        judging(&heads(&run.out)),
        [
            "[KNOWN-001] known.toml:10",
            "[KNOWN-001] known.toml:13",
            "[TEST-016] tools/xtask/src/old.rs:1",
        ]
    );
}

/// The merged commit, judged as `main`'s run judges it, has no change to answer for.
///
/// Scenario: the same recorded branch, merged, so that `main` stands at the
/// merged commit whose tree is the branch's; it is judged once against `HEAD`,
/// as `main`'s run judges it, and once against `main`, as its pull request did.
///
/// Expected behavior:
/// - judged against `HEAD`, the stages that judge a change give no finding;
/// - every other stage gives the same findings both ways;
/// - a note of the run against `HEAD` says that the change, from the merged
///   commit, holds 0 paths;
/// - `verify` asked git for the merge base of the merged commit and `HEAD`.
#[test]
fn the_merged_commit_judged_as_main_s_run_judges_it_has_no_change_to_answer_for() {
    let fake = merged();

    let main = run("verify --fast --all --base HEAD", &fake);
    let pull_request = run("verify --fast --all --base main", &fake);

    assert_eq!(judging(&heads(&main.out)), Vec::<&str>::new());
    assert_eq!(others(&heads(&main.out)), others(&heads(&pull_request.out)));
    assert!(
        main.err.iter().any(|line| line.contains(&format!(
            "the change against `HEAD`, from `{MERGED_SHORT}`, holds 0 path(s)"
        ))),
        "{:?}",
        main.err
    );
    assert!(fake.ran(&format!("git merge-base {MERGED} HEAD")));
}

/// The plan gives `verify` a pull request's base, and on `main` gives it `HEAD`.
///
/// Scenario: in git, a change to `README.md`, and `ci plan` asked for four
/// events: a pull request with the base `main`, a push to `main`, a pull
/// request with no base, and a schedule.
///
/// Expected behavior:
/// - for the pull request, the jobs due are `plan`, `verify` and `kept`,
///   against `main`;
/// - for the push to `main`, the jobs due are `plan` and `verify`, against
///   `HEAD`;
/// - for the pull request with no base, `ci plan` exits 2;
/// - for the schedule, the jobs due are `plan`, `advisories` and `rules`.
#[test]
fn the_plan_gives_verify_a_pull_request_s_base_and_on_main_head() {
    let fake = Fake::clean().in_git("M\0README.md\0", "");

    let pull_request = run("ci plan --event pull_request --base main", &fake);
    let main = run(
        "ci plan --event push --ref refs/heads/main --base main",
        &fake,
    );
    let unbased = run("ci plan --event pull_request", &fake);
    let scheduled = run("ci plan --event schedule", &fake);

    assert_eq!(pull_request.out, ["due=plan verify kept", "against=main"]);
    assert_eq!(main.out, ["due=plan verify", "against=HEAD"]);
    assert_eq!(unbased.exit, Exit::ToolFailed);
    assert_eq!(scheduled.out, ["due=plan advisories rules"]);
}

/// A git that does not answer while the changed set is read is git's failure, in the tool's one sentence.
///
/// Scenario: in git, `verify --fast` runs where `git diff` fails with a
/// line that opens with `fatal:` and a hint on its usage after it.
///
/// Expected behavior:
/// - `verify` exits 2;
/// - its one tool line says what was asked, that the changed set was being
///   read, and git's `fatal:` line, never the hint, with the fix to run the
///   same question.
#[test]
fn a_git_that_does_not_answer_while_the_changed_set_is_read_is_git_s_failure_in_the_one_sentence() {
    let fake = Fake::clean().in_git("", "").answering(
        "git diff --name-status",
        Answer::Exits(
            128,
            String::new(),
            "fatal: bad object 0123456789abcdef0123\nusage: git diff [<options>]\n".to_owned(),
        ),
    );

    let run = run("verify --fast", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `git` failed: `git diff` failed while the changed set was read. It printed: fatal: bad object 0123456789abcdef0123. — fix: Run `git diff` in the repository to read its error, and correct what stops it."
        ]
    );
}
