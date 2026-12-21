// SPDX-License-Identifier: Apache-2.0
//! The decisions of `cargo xtask ci`, with no network: the verdict of `ci-ok`
//! over a run's list of jobs as GitHub's API gives it, each way a run must
//! not be green among its cases; the plan of what a run is due; the shape of
//! the workflows ([`shape`]) and the rules of `main` ([`rules`]); and the
//! list of the four Docker Hub images CI pulls and their copies
//! ([`images`]). The verdict runs through `xtask::run`, on a machine that
//! holds two files and starts no program, as the job `ci-ok` runs it with no
//! toolchain.

mod elsewhere;
mod held;
mod images;
mod kept;
mod pins;
mod required;
mod rules;
mod scanned;
mod semantic;
mod settings;
mod shape;
mod swallowed;

use std::path::{Path, PathBuf};
use std::time::Instant;

use xtask::ci::plan;
use xtask::ci::verdict::{Job, jobs, verdict};
use xtask::context::{Change, Changed};
use xtask::finding::Exit;
use xtask::system::{Invocation, Output, RunError, System};

/// The workflow as `ci-ok` reads it, for the jobs' lines.
const WORKFLOW: &str = "name: ci\non:\n  pull_request:\njobs:\n  plan:\n    runs-on: x\n  verify:\n    runs-on: x\n  advisories:\n    runs-on: x\n  ci-ok:\n    runs-on: x\n";

/// A machine that holds files and nothing else.
struct Files {
    files: Vec<(PathBuf, String)>,
    clock: Instant,
}

impl System for Files {
    fn run(&self, _invocation: &Invocation) -> Result<Output, RunError> {
        Err(RunError::NotFound)
    }

    fn read(&self, path: &Path) -> Result<String, String> {
        self.files
            .iter()
            .find(|(file, _)| file == path)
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
                let first = file.strip_prefix(directory).ok()?.components().next()?;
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

/// The API's answer for a run whose jobs ended as `ended` says, `ci-ok`
/// still running beside them.
fn listed(ended: &[(&str, &str)]) -> String {
    let mut jobs: Vec<String> = ended
        .iter()
        .map(|(name, conclusion)| {
            format!(r#"{{"id":1,"name":"{name}","status":"completed","conclusion":"{conclusion}","steps":[]}}"#)
        })
        .collect();
    jobs.push(r#"{"id":9,"name":"ci-ok","status":"in_progress","conclusion":null}"#.to_owned());
    format!(
        r#"{{"total_count":{},"jobs":[{}]}}"#,
        jobs.len(),
        jobs.join(",")
    )
}

/// Runs `cargo xtask ci verdict` on `due` and the run's list, and returns its
/// exit and what it printed on standard output.
fn judged(due: &str, list: &str) -> (Exit, Vec<String>) {
    let machine = Files {
        files: vec![
            (
                PathBuf::from(".github/workflows/ci.yml"),
                WORKFLOW.to_owned(),
            ),
            (PathBuf::from("jobs.json"), list.to_owned()),
        ],
        clock: fixed_instant(),
    };
    let args: Vec<String> = ["ci", "verdict", "--due", due, "--jobs", "jobs.json"]
        .map(str::to_owned)
        .to_vec();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = xtask::run(&args, &machine, &mut out, &mut err);
    let printed = String::from_utf8_lossy(&out)
        .lines()
        .map(str::to_owned)
        .collect();
    (exit, printed)
}

/// A run whose every due job succeeded is green, and a job it was not due may
/// be skipped.
///
/// Scenario: a run due `plan` and `verify`, whose list of jobs holds `plan` and
/// `verify` succeeded, `advisories` skipped, and `ci-ok` still running;
/// `cargo xtask ci verdict` judges it on a machine that holds the workflow and
/// the list and starts no program.
///
/// Expected behavior:
/// - the verdict exits 0 and prints nothing on standard output.
#[test]
fn every_due_job_that_succeeded_is_green_and_a_job_not_due_may_be_skipped() {
    let list = listed(&[
        ("plan", "success"),
        ("verify", "success"),
        ("advisories", "skipped"),
    ]);

    assert_eq!(judged("plan verify", &list), (Exit::Clean, Vec::new()));
}

/// A due job that was skipped is not a success.
///
/// Scenario: a run due `plan` and `verify`, whose `plan` succeeded and whose
/// `verify`, at line 7 of the workflow, was skipped.
///
/// Expected behavior:
/// - the verdict exits 1;
/// - it prints the one whole finding
///   ``[ci-ok] .github/workflows/ci.yml:7: The job `verify` was due, and it was skipped: a job that did not run is not a success. — fix: Read the log of `verify` in this run, mend what it reports, and run the workflow again; `ci-ok` is green only when every job the run is due succeeds.``.
#[test]
fn a_due_job_that_was_skipped_is_not_a_success() {
    let list = listed(&[("plan", "success"), ("verify", "skipped")]);

    let (exit, printed) = judged("plan verify", &list);

    assert_eq!(exit, Exit::Findings);
    assert_eq!(
        printed,
        [
            "[ci-ok] .github/workflows/ci.yml:7: The job `verify` was due, and it was skipped: a job that did not run is not a success. — fix: Read the log of `verify` in this run, mend what it reports, and run the workflow again; `ci-ok` is green only when every job the run is due succeeds."
        ]
    );
}

/// A due job missing from the run's list never started, as when the workflow
/// drops it.
///
/// Scenario: a run due `plan` and `verify`, whose list of jobs holds `plan`,
/// succeeded, and no `verify`.
///
/// Expected behavior:
/// - the verdict exits 1;
/// - it prints one finding;
/// - the finding opens with
///   ``[ci-ok] .github/workflows/ci.yml:7: The job `verify` was due, and it is not in the run's list of jobs: it never started.``.
#[test]
fn a_due_job_missing_from_the_list_never_started_as_when_the_workflow_drops_it() {
    let list = listed(&[("plan", "success")]);

    let (exit, printed) = judged("plan verify", &list);

    assert_eq!(exit, Exit::Findings);
    assert_eq!(printed.len(), 1);
    assert!(printed[0].starts_with("[ci-ok] .github/workflows/ci.yml:7: The job `verify` was due, and it is not in the run's list of jobs: it never started."));
}

/// A due job that failed, was cancelled or timed out makes the run red, each
/// with its own words.
///
/// Scenario: a run due `plan` and `verify`, whose `plan` succeeded. What varies
/// is how `verify` ended: failed, cancelled, or timed out.
///
/// Expected behavior:
/// - each verdict exits 1;
/// - each prints one finding, which says `verify` was due and, in turn, that it
///   failed, that it was cancelled before it passed, or that it ended
///   `timed_out`, which is not `success`.
#[test]
fn a_due_job_that_failed_was_cancelled_or_timed_out_is_red_each() {
    for (conclusion, said) in [
        ("failure", "it failed"),
        ("cancelled", "it was cancelled before it passed"),
        ("timed_out", "it ended `timed_out`, which is not `success`"),
    ] {
        let list = listed(&[("plan", "success"), ("verify", conclusion)]);

        let (exit, printed) = judged("plan verify", &list);

        assert_eq!(exit, Exit::Findings, "{conclusion}");
        assert!(
            printed.len() == 1 && printed[0].contains(&format!("was due, and {said}.")),
            "{conclusion}: {printed:?}"
        );
    }
}

/// A job that ran and failed makes the run red, though the run was not due it.
///
/// Scenario: a run due `plan` and `verify`, both succeeded, whose `advisories`,
/// at line 9 of the workflow, ran and failed.
///
/// Expected behavior:
/// - the verdict exits 1;
/// - its first finding opens with
///   ``[ci-ok] .github/workflows/ci.yml:9: The job `advisories` was not due, and it ran and it failed.``.
#[test]
fn a_job_that_ran_and_failed_is_red_though_the_run_was_not_due_it() {
    let list = listed(&[
        ("plan", "success"),
        ("verify", "success"),
        ("advisories", "failure"),
    ]);

    let (exit, printed) = judged("plan verify", &list);

    assert_eq!(exit, Exit::Findings);
    assert!(printed[0].starts_with("[ci-ok] .github/workflows/ci.yml:9: The job `advisories` was not due, and it ran and it failed."));
}

/// A due job that has not ended is not a success.
///
/// Scenario: a run due `plan`, whose `plan` has no conclusion yet.
///
/// Expected behavior:
/// - the verdict gives one finding;
/// - its message is ``The job `plan` was due, and it has not ended.``.
#[test]
fn a_job_that_has_not_ended_is_not_a_success() {
    let found = verdict(
        &["plan".to_owned()],
        &[Job {
            name: "plan".to_owned(),
            conclusion: None,
        }],
        WORKFLOW,
    );

    assert_eq!(found.len(), 1);
    assert_eq!(
        found[0].message,
        "The job `plan` was due, and it has not ended."
    );
}

/// A list of jobs that cannot be read, or a run due nothing, is a tool failure
/// and never green.
///
/// Scenario: a run due `plan` whose list is not JSON; one whose list holds no
/// `jobs`; a run due nothing, whose `plan` succeeded; and a list with a job
/// that has no `name`.
///
/// Expected behavior:
/// - the list that is not JSON exits 2;
/// - the list with no `jobs` exits 2;
/// - the run due nothing exits 2;
/// - the job with no `name` is refused with ``A job has no `name`.``.
#[test]
fn a_list_that_cannot_be_read_or_a_run_due_nothing_is_a_failed_tool_never_green() {
    assert_eq!(judged("plan", "not json").0, Exit::ToolFailed);
    assert_eq!(judged("plan", r#"{"total_count":0}"#).0, Exit::ToolFailed);
    assert_eq!(
        judged("", &listed(&[("plan", "success")])).0,
        Exit::ToolFailed
    );
    assert_eq!(
        jobs(r#"{"jobs":[{"conclusion":"success"}]}"#),
        Err("A job has no `name`.".to_owned())
    );
}

fn change(paths: &[&str]) -> Change {
    Change::Known {
        base: "main".to_owned(),
        from: "0123456789ab".to_owned(),
        paths: paths
            .iter()
            .map(|path| Changed {
                path: (*path).to_owned(),
                deleted: false,
            })
            .collect(),
    }
}

/// The plan is due `verify` on every change, and the advisories on a change to
/// a dependency or on the schedule.
///
/// Scenario: a pull request that changes `README.md`; a pull request that
/// changes a crate's manifest; the schedule; and a run started by hand on a
/// branch, and on `main`.
///
/// Expected behavior:
/// - the first pull request is due `plan`, `verify` and `kept`;
/// - the pull request that changes a manifest is due `plan`, `verify`,
///   `advisories` and `kept`;
/// - the schedule is due `plan`, `advisories` and `rules`;
/// - the run by hand on a branch is refused, and the one on `main` is planned.
#[test]
fn the_plan_is_due_verify_on_every_change_and_the_advisories_on_a_dependency_or_the_schedule() {
    assert_eq!(
        plan::due("pull_request", None, &change(&["README.md"])),
        Ok(vec!["plan", "verify", "kept"])
    );
    assert_eq!(
        plan::due(
            "pull_request",
            None,
            &change(&["crates/cli/cli/Cargo.toml"])
        ),
        Ok(vec!["plan", "verify", "advisories", "kept"])
    );
    assert_eq!(
        plan::due("schedule", None, &change(&[])),
        Ok(vec!["plan", "advisories", "rules"])
    );
    assert!(plan::due("workflow_dispatch", Some("refs/heads/topic"), &change(&[])).is_err());
    assert!(plan::due("workflow_dispatch", Some(plan::MAIN), &change(&[])).is_ok());
}

/// The repository's workflow, as committed.
const CI: &str = include_str!("../../../../.github/workflows/ci.yml");

/// `verify` judges the change against the base that the plan gives.
///
/// Scenario: the workflow as committed, read as its parsed document.
///
/// Expected behavior:
/// - the job `plan` gives its step's `against=` as the output `against`;
/// - the step `verify` reads that output as `AGAINST`;
/// - its script runs `verify --all` against `AGAINST`, with no array of
///   arguments.
#[test]
fn verify_judges_the_change_against_the_base_that_the_plan_gives() {
    let document = xtask::ci::shape::parse(CI).unwrap_or_default();
    let output = document
        .pointer("/jobs/plan/outputs/against")
        .and_then(|value| value.as_str());
    let steps = document
        .pointer("/jobs/verify/steps")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let verify = steps
        .iter()
        .find(|step| step.get("id").and_then(|id| id.as_str()) == Some("verify"));
    let against = verify
        .and_then(|step| step.pointer("/env/AGAINST"))
        .and_then(|value| value.as_str());
    let run = verify
        .and_then(|step| step.get("run"))
        .and_then(|value| value.as_str())
        .unwrap_or_default();

    assert_eq!(output, Some("${{ steps.plan.outputs.against }}"));
    assert_eq!(against, Some("${{ needs.plan.outputs.against }}"));
    assert!(
        run.contains("cargo xtask verify --all --base \"$AGAINST\"") && !run.contains("args"),
        "{run}"
    );
}

/// The job `advisories` audits the site's lockfile with pnpm at its pin.
///
/// Scenario: the workflow `.github/workflows/ci.yml` as committed, its steps of
/// the job `advisories`.
///
/// Expected behavior:
/// - a step fetches `pnpm` checked against the checksum of its pin, and it
///   comes before the step that runs `pnpm --dir site audit`.
#[test]
fn the_advisories_job_audits_the_site_s_lockfile_with_pnpm_at_its_pin() {
    let document = xtask::ci::shape::parse(CI).unwrap_or_default();
    let steps = document
        .pointer("/jobs/advisories/steps")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let at = |what: &dyn Fn(&serde_json::Value) -> bool| steps.iter().position(what);
    let pnpm = at(&|step| {
        step.pointer("/with/name").and_then(|value| value.as_str()) == Some("pnpm")
            && step
                .pointer("/with/sha256")
                .and_then(|value| value.as_str())
                == Some("${{ steps.pins.outputs.pnpm-sha256 }}")
    });
    let audit = at(&|step| {
        step.get("run")
            .and_then(|value| value.as_str())
            .is_some_and(|run| run.contains("pnpm --dir site audit"))
    });

    assert!(
        pnpm.is_some_and(|pnpm| audit.is_some_and(|audit| pnpm < audit)),
        "{pnpm:?} {audit:?}"
    );
}

/// A plan given an empty base, or one of zeros, has none.
///
/// Scenario: `ci plan` is given the base as GitHub gives it: empty on the
/// schedule, forty zeros for a push that makes a branch, and a commit on a
/// pull request.
///
/// Expected behavior:
/// - the empty base is no base;
/// - the base of zeros is no base;
/// - the commit is the base given.
#[test]
fn a_plan_given_an_empty_base_or_one_of_zeros_has_none() {
    let asked = |base: &str| {
        let args = [
            "plan",
            "--event",
            "push",
            "--ref",
            "refs/heads/main",
            "--base",
            base,
        ]
        .map(str::to_owned);
        match xtask::ci::parse(&args) {
            Ok(xtask::ci::Ask::Plan { base, .. }) => Some(base),
            Ok(_) | Err(_) => None,
        }
    };
    let sha = "0123456789abcdef0123456789abcdef01234567";

    assert_eq!(asked(""), Some(xtask::changed::Base::Default));
    assert_eq!(
        asked("0000000000000000000000000000000000000000"),
        Some(xtask::changed::Base::Default)
    );
    assert_eq!(
        asked(sha),
        Some(xtask::changed::Base::Given(sha.to_owned()))
    );
}
