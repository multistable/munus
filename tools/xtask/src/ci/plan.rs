// SPDX-License-Identifier: Apache-2.0
//! What a run of the workflow is due, from the event that started it and the
//! change it judges:
//!
//! | Job | Due |
//! |---|---|
//! | `plan` | always: it is this decision |
//! | `verify` | on a pull request and on a push to `main` |
//! | `advisories` | on the schedule, and on a change to a manifest, the lockfile or `deny.toml`, or to the site's manifest or lockfile |
//! | `rules` | on the schedule: it holds the rules of `main`, which no change moves |
//! | `walk` | on a run started by hand on `main` alone: it walks the reference model and the kernel from seeds no run used before, and `cargo xtask land` starts it once it has merged a change to what is walked |
//! | `kept` | on a pull request, whatever it changes: it holds that every test the base's runners run, the change's run ([`super::kept`]) |
//! | `a2a-kit` | on a pull request or a push to `main` that changes the A2A edge, the machine, the kernel, the stores, the server's host, the command line's serve settings, the client, the wire or the tool `a2a-kit` and its result: it runs A2A's conformance kit, a third party's program, in containers alone, and holds its result to `docs/a2a-kit.toml` |
//!
//! A run started by hand (`workflow_dispatch`) is planned as the schedule's,
//! with the walk beside them, when its ref is `main`, and refused on any
//! other ref: those jobs do not include `verify`, so on a branch such a run
//! would put a green
//! `ci-ok` on a commit that `verify` never judged. A refused plan fails, and
//! so `ci-ok` is red.
//!
//! The plan fails closed: a change that cannot be read, an empty change, or a
//! change to the workflows, the actions or this code owes everything a change
//! can owe. The advisories are the one check that needs the network: a new
//! advisory can turn red a change that touched no dependency, so a change
//! that touches none is not due it, and the schedule finds it instead.
//!
//! A change is judged once, where its commits are: on its pull request,
//! against the pull request's base. On a push to `main`, `verify` still runs
//! every stage over the whole workspace, so that the merged tree is verified
//! in full, but against `HEAD`, the pushed commit itself: the change is
//! empty, and the stages that judge a change against its base (the known
//! entries and `TEST-016`, a new copy, `OUT-003`, a hub that grew) have none
//! to judge. A squashed merge leaves its commits' trailers where git's own
//! reading does not find them, and the pull request's last run was already
//! against the `main` it merges into, so nothing is lost. [`against`] gives
//! that base, which `ci plan` prints as `against=`.

use crate::changed::Base;
use crate::context::Change;

/// The jobs that every run is due.
const ALWAYS: [&str; 1] = ["plan"];

/// The one ref that a run started by hand may be planned on.
pub const MAIN: &str = "refs/heads/main";

/// The jobs of the schedule, beside `plan`.
const SCHEDULED: [&str; 2] = ["advisories", "rules"];

/// The jobs of a run started by hand on `main` alone, beside the schedule's.
const BY_HAND: [&str; 1] = ["walk"];

/// The name of a manifest, whose change anywhere in the tree makes the
/// advisories due.
const MANIFEST: &str = "Cargo.toml";

/// The lockfiles and the dependency policy, from the root, whose change makes
/// the advisories due: the crates' lockfile and policy, and each pnpm
/// project's manifest, lockfile and pnpm's settings, which hold its
/// overrides, whose packages the job audits too: the site's and the
/// TypeScript client's.
const DEPENDENCIES: [&str; 8] = [
    "Cargo.lock",
    "deny.toml",
    "site/package.json",
    "site/pnpm-lock.yaml",
    "site/pnpm-workspace.yaml",
    "sdk/typescript/package.json",
    "sdk/typescript/pnpm-lock.yaml",
    "sdk/typescript/pnpm-workspace.yaml",
];

/// What the conformance kit's result rests on, from the root: a change under any of them makes the
/// job `a2a-kit` due.
const KIT: [&str; 12] = [
    "crates/contexts/plane/api/",
    "crates/contexts/plane/application/machine/",
    "crates/contexts/plane/domain/kernel/",
    "crates/contexts/plane/ports/store/",
    "crates/contexts/plane/infrastructure/store-embedded/",
    "crates/contexts/plane/infrastructure/store-postgres/",
    "crates/hosts/munus/",
    "crates/cli/cli/src/serve/",
    "crates/cli/client/",
    "crates/wire/",
    "tools/a2a-kit/",
    "docs/a2a-kit.toml",
];

/// What decides and runs the plan: a change under any of them owes
/// everything, since it may change what is owed.
const PLANNERS: [&str; 3] = [".github/", "tools/xtask/src/ci/", "tools/xtask/tests/ci/"];

/// Returns the jobs that a run started by `event` on `reference` is due,
/// given the change it judges, in the workflow's order.
///
/// # Errors
///
/// Returns why, as a sentence, when `event` is one the workflow does not
/// answer, so that a new trigger is decided here first, or a run started by
/// hand on a ref other than `main`.
pub fn due(
    event: &str,
    reference: Option<&str>,
    change: &Change,
) -> Result<Vec<&'static str>, String> {
    let mut due = ALWAYS.to_vec();
    match event {
        "pull_request" | "push" => {
            due.push("verify");
            if everything(change) || dependencies(change) {
                due.push("advisories");
            }
            if everything(change) || kit(change) {
                due.push("a2a-kit");
            }
            if event == "pull_request" {
                due.push("kept");
            }
        }
        "schedule" => due.extend(SCHEDULED),
        "workflow_dispatch" if reference == Some(MAIN) => {
            due.extend(SCHEDULED);
            due.extend(BY_HAND);
        }
        "workflow_dispatch" => {
            return Err(format!(
                "A run started by hand on `{}` is refused: by hand, only `{MAIN}` is planned, as the schedule's run, which does not verify the change.",
                reference.unwrap_or("no ref")
            ));
        }
        other => {
            return Err(format!(
                "The event `{other}` is not one that `{}` answers: `pull_request`, `push`, `schedule` and `workflow_dispatch` on `main`.",
                super::WORKFLOW
            ));
        }
    }
    Ok(due)
}

/// The base that `verify` is given on `main`: the pushed commit itself, so
/// that the change it judges is empty.
pub const MERGED: &str = "HEAD";

/// Returns the base that `verify` judges the run's change against, for a run
/// started by `event` and planned against `base`: a pull request's own base,
/// and [`MERGED`] on a push to `main`; none for a run that is not due
/// `verify`.
///
/// # Errors
///
/// Returns why, as a sentence, when a pull request's run is given no base,
/// so that its change is never judged against a guessed one.
pub fn against(event: &str, base: &Base) -> Result<Option<String>, String> {
    match (event, base) {
        ("pull_request", Base::Given(base)) => Ok(Some(base.clone())),
        ("pull_request", Base::Default) => Err(
            "A pull request's run is given no `--base`, so its change cannot be judged against the commit it merges into.".to_owned(),
        ),
        ("push", _) => Ok(Some(MERGED.to_owned())),
        _ => Ok(None),
    }
}

/// Returns whether the change owes everything: it cannot be read, it is
/// empty, or it touches what plans.
fn everything(change: &Change) -> bool {
    match change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => {
            paths.is_empty()
                || paths.iter().any(|changed| {
                    PLANNERS
                        .iter()
                        .any(|planner| changed.path.starts_with(planner))
                })
        }
    }
}

/// Returns whether the change touches what the conformance kit's result rests on.
fn kit(change: &Change) -> bool {
    match change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => {
            (paths.iter()).any(|changed| KIT.iter().any(|kit| changed.path.starts_with(kit)))
        }
    }
}

/// Returns whether the change touches a dependency.
fn dependencies(change: &Change) -> bool {
    match change {
        Change::Unknown(_) => true,
        Change::Known { paths, .. } => paths.iter().any(|changed| {
            let name = changed.path.rsplit('/').next().unwrap_or_default();
            name == MANIFEST || DEPENDENCIES.contains(&changed.path.as_str())
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{MERGED, against, due};
    use crate::changed::Base;
    use crate::context::{Change, Changed};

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

    /// A pull request that touches no dependency is not due the advisories.
    ///
    /// Scenario: two pull requests: one that changes a source file of the wire,
    /// and one that changes `docs/Cargo.lock.md`, whose name only holds that of
    /// the lockfile.
    ///
    /// Expected behavior:
    /// - each is due `plan`, `verify` and `kept`, and not `advisories`; the wire's change is due
    ///   `a2a-kit` too, since the conformance kit's result rests on it.
    #[test]
    fn a_pull_request_that_touches_no_dependency_is_not_due_the_advisories() {
        assert_eq!(
            due("pull_request", None, &change(&["crates/wire/src/lib.rs"])),
            Ok(vec!["plan", "verify", "a2a-kit", "kept"])
        );
        assert_eq!(
            due("pull_request", None, &change(&["docs/Cargo.lock.md"])),
            Ok(vec!["plan", "verify", "kept"])
        );
    }

    /// A change to a manifest, the lockfile or the dependency policy makes the
    /// advisories due.
    ///
    /// Scenario: a push to `main` that changes one file. What varies is the
    /// file: a crate's manifest, `Cargo.lock`, `deny.toml` and the root
    /// manifest.
    ///
    /// Expected behavior:
    /// - each push is due `plan`, `verify` and `advisories`, in that order.
    #[test]
    fn a_manifest_the_lockfile_or_the_policy_makes_the_advisories_due() {
        for path in [
            "crates/cli/cli/Cargo.toml",
            "Cargo.lock",
            "deny.toml",
            "Cargo.toml",
        ] {
            assert_eq!(
                due("push", None, &change(&[path])),
                Ok(vec!["plan", "verify", "advisories"]),
                "{path}"
            );
        }
    }

    /// A change to what the conformance kit's result rests on makes the job `a2a-kit` due, and a
    /// change elsewhere does not.
    ///
    /// Scenario: pull requests that each change one file: of the A2A edge, of the machine, of the
    /// kernel, of the stores, of the server's host, of the command line's serve settings, of the
    /// client, of the tool `a2a-kit`, the result's file; and one of the command line elsewhere.
    ///
    /// Expected behavior:
    /// - each of the first ones is due `plan`, `verify`, `a2a-kit` and `kept`;
    /// - the command line's is due `plan`, `verify` and `kept` alone.
    #[test]
    fn a_change_to_what_the_kit_judges_makes_it_due() {
        for path in [
            "crates/contexts/plane/api/api-a2a/src/call.rs",
            "crates/contexts/plane/application/machine/src/speak.rs",
            "crates/contexts/plane/domain/kernel/src/lib.rs",
            "crates/contexts/plane/ports/store/src/lib.rs",
            "crates/contexts/plane/infrastructure/store-embedded/src/lib.rs",
            "crates/contexts/plane/infrastructure/store-postgres/src/lib.rs",
            "crates/hosts/munus/src/main.rs",
            "crates/cli/cli/src/serve/settings/table.rs",
            "crates/cli/client/src/lib.rs",
            "tools/a2a-kit/src/shim.rs",
            "docs/a2a-kit.toml",
        ] {
            assert_eq!(
                due("pull_request", None, &change(&[path])),
                Ok(vec!["plan", "verify", "a2a-kit", "kept"]),
                "{path}"
            );
        }
        assert_eq!(
            due(
                "pull_request",
                None,
                &change(&["crates/cli/cli/src/lib.rs"])
            ),
            Ok(vec!["plan", "verify", "kept"])
        );
    }

    /// A change to a pnpm project's manifest, lockfile or pnpm's settings
    /// makes the advisories due, and a change to its other files does not.
    ///
    /// Scenario: for each pnpm project, the site and the TypeScript client
    /// at `sdk/typescript`, four pull requests, each of which changes one
    /// file of it: its lockfile, its manifest, `pnpm-workspace.yaml`, which
    /// holds the overrides of its packages, and another file, the site's
    /// sidebars or the client's `src/index.ts`.
    ///
    /// Expected behavior:
    /// - the lockfile, the manifest and the settings are each due `plan`,
    ///   `verify`, `advisories` and `kept`;
    /// - the other file is due `plan`, `verify` and `kept` alone.
    #[test]
    fn a_pnpm_project_s_manifest_or_lockfile_makes_the_advisories_due_and_its_other_files_do_not() {
        for (project, other) in [("site", "sidebars.js"), ("sdk/typescript", "src/index.ts")] {
            for file in ["pnpm-lock.yaml", "package.json", "pnpm-workspace.yaml"] {
                let path = format!("{project}/{file}");
                assert_eq!(
                    due("pull_request", None, &change(&[&path])),
                    Ok(vec!["plan", "verify", "advisories", "kept"]),
                    "{path}"
                );
            }
            assert_eq!(
                due(
                    "pull_request",
                    None,
                    &change(&[&format!("{project}/{other}")])
                ),
                Ok(vec!["plan", "verify", "kept"]),
                "{project}"
            );
        }
    }

    /// A change that cannot be read, an empty change, or a change to what plans
    /// owes every job a change can owe.
    ///
    /// Scenario: a push whose change cannot be read, a pull request whose
    /// change is empty, and pull requests that each change one file of what
    /// plans: the workflow, an action, the plan's code and the tests of `ci`.
    ///
    /// Expected behavior:
    /// - the push is due `plan`, `verify`, `advisories` and `a2a-kit`;
    /// - each pull request is due `plan`, `verify`, `advisories`, `a2a-kit` and `kept`.
    #[test]
    fn an_unread_an_empty_or_a_planner_s_change_owes_everything() {
        let everything = Ok(vec!["plan", "verify", "advisories", "a2a-kit", "kept"]);
        assert_eq!(
            due("push", None, &Change::Unknown("no git".to_owned())),
            Ok(vec!["plan", "verify", "advisories", "a2a-kit"])
        );
        assert_eq!(due("pull_request", None, &change(&[])), everything);
        for path in [
            ".github/workflows/ci.yml",
            ".github/actions/release-tool/action.yml",
            "tools/xtask/src/ci/plan.rs",
            "tools/xtask/tests/ci/main.rs",
        ] {
            assert_eq!(
                due("pull_request", None, &change(&[path])),
                everything,
                "{path}"
            );
        }
    }

    /// A run started by hand is planned on `main` as the schedule's, and
    /// refused on any other ref.
    ///
    /// Scenario: a run started by hand on `main` that changes `README.md`; and
    /// runs started by hand on a branch, on a pull request's merge ref, and
    /// with no ref.
    ///
    /// Expected behavior:
    /// - the run on `main` is due `plan`, `advisories`, `rules` and `walk`;
    /// - each other run is refused, with a reason that opens with
    ///   `A run started by hand on`.
    #[test]
    fn a_run_by_hand_is_planned_on_main_as_the_schedule_and_refused_on_any_other_ref() {
        assert_eq!(
            due(
                "workflow_dispatch",
                Some(super::MAIN),
                &change(&["README.md"])
            ),
            Ok(vec!["plan", "advisories", "rules", "walk"])
        );
        for reference in [
            Some("refs/heads/ci-required-job"),
            Some("refs/pull/2/merge"),
            None,
        ] {
            let refused = due("workflow_dispatch", reference, &change(&[]))
                .map_err(|why| why.starts_with("A run started by hand on"));
            assert_eq!(refused, Err(true), "{reference:?}");
        }
    }

    /// A pull request is judged against its base, and a push to `main` against
    /// the pushed commit.
    ///
    /// Scenario: a pull request and a push, each given a commit as its base; a
    /// push given no base; the schedule and a run started by hand, given none;
    /// and a pull request given none.
    ///
    /// Expected behavior:
    /// - the pull request is judged against the commit it is given;
    /// - the push given a commit is judged against `HEAD`, and so is the push
    ///   given none;
    /// - the schedule and the run started by hand are judged against no base;
    /// - the pull request given no base is refused, with a reason that opens
    ///   with ``A pull request's run is given no `--base` ``.
    #[test]
    fn a_pull_request_is_judged_against_its_base_and_main_against_itself() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            against("pull_request", &Base::Given(sha.to_owned())),
            Ok(Some(sha.to_owned()))
        );
        assert_eq!(
            against("push", &Base::Given(sha.to_owned())),
            Ok(Some(MERGED.to_owned()))
        );
        assert_eq!(against("push", &Base::Default), Ok(Some("HEAD".to_owned())));
        for event in ["schedule", "workflow_dispatch"] {
            assert_eq!(against(event, &Base::Default), Ok(None), "{event}");
        }
        let refused = against("pull_request", &Base::Default)
            .map_err(|why| why.starts_with("A pull request's run is given no `--base`"));
        assert_eq!(refused, Err(true));
    }

    /// The schedule is due the advisories and the rules, and an event the
    /// workflow does not answer is refused.
    ///
    /// Scenario: a run of the schedule that changes `README.md`, and a run
    /// started by `pull_request_target`.
    ///
    /// Expected behavior:
    /// - the schedule's run is due `plan`, `advisories` and `rules`;
    /// - the run of `pull_request_target` is refused, with a reason that names
    ///   `pull_request_target`.
    #[test]
    fn the_schedule_is_due_the_advisories_and_the_rules_and_another_event_is_refused() {
        assert_eq!(
            due("schedule", None, &change(&["README.md"])),
            Ok(vec!["plan", "advisories", "rules"])
        );
        let refused = due("pull_request_target", None, &change(&[]))
            .map_err(|why| why.contains("`pull_request_target`"));
        assert_eq!(refused, Err(true));
    }
}
