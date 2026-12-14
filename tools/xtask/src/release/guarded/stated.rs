// SPDX-License-Identifier: Apache-2.0
//! The release's workflow held, where a credential or the sums are at stake,
//! to the form the stage states in `stated.yml`, never to a list of refused
//! forms: the workflow's own `defaults` and `env`, which reach every job; and
//! each job that holds a credential (the four publishing jobs and `attest`),
//! `digests`, which writes the sums, `approval`, which checks them, every
//! job whose outputs or artefacts one of them reads, which [`super::reach`]
//! derives from the workflow, and `review`, for what it shows the person who
//! signs; each held as a whole and step by step. A job's `name` and a step's
//! are free text; an action is compared up to its `@`, its commit pinned
//! (`ci shape`) and held by the record of the held jobs alone, since this
//! file and the record are both of the tree, and the stage cannot tell that
//! a commit is the action's own;
//! a step's `run` is compared by the lines it executes; every other key, a
//! step's `if:`, `env`, `shell` or `working-directory`, a job's `env`,
//! `defaults`, `strategy` or `permissions`, is held as stated. So no step
//! stands before the approval but the stated ones, no upload runs under
//! another `if:`, and nothing set for a whole job reaches its approval.

use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, WORKFLOW, parsed};

/// The forms the stage states.
const STATED: &str = include_str!("stated.yml");

/// Where they are stated, for a finding's fix.
const STATED_PATH: &str = "tools/xtask/src/release/guarded/stated.yml";

/// The workflow's own keys that reach every job.
const WORKFLOW_KEYS: [&str; 2] = ["defaults", "env"];

/// A value as a finding shows it: a string as it is, anything else as JSON.
pub(crate) fn shown(value: Option<&Value>) -> String {
    match value {
        None => "nothing".to_owned(),
        Some(Value::String(text)) => text.clone(),
        Some(other) => serde_json::to_string(other).unwrap_or_default(),
    }
}

/// A step as a finding names it: its `name`, else its first executed line,
/// else the action it uses.
fn label(step: &Value) -> String {
    step.get("name")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            parsed::executed(step)
                .first()
                .map(|line| (*line).to_owned())
        })
        .or_else(|| step.get("uses").and_then(Value::as_str).map(str::to_owned))
        .unwrap_or_default()
}

/// The action a step uses, up to and with its `@`.
fn action(step: &Value) -> Option<&str> {
    step.get("uses")
        .and_then(Value::as_str)
        .map(|uses| uses.split_once('@').map_or(uses, |(name, _)| name))
}

/// Whether two steps are one step: the same action, or the same lines run.
fn same_step(step: &Value, stated: &Value) -> bool {
    action(step) == action(stated) && parsed::executed(step) == parsed::executed(stated)
}

/// The first key, but `name`, `uses` and `run`, whose value the step holds
/// otherwise than the stated one, with both values.
fn differing_key(step: &Value, stated: &Value) -> Option<(String, String, String)> {
    let keys = |value: &Value| -> Vec<String> {
        value
            .as_object()
            .map_or_default(|map| map.keys().cloned().collect())
    };
    let mut all = keys(step);
    all.extend(keys(stated));
    all.sort();
    all.dedup();
    all.into_iter()
        .filter(|key| !matches!(key.as_str(), "name" | "uses" | "run"))
        .find(|key| step.get(key) != stated.get(key))
        .map(|key| {
            let (got, want) = (shown(step.get(&key)), shown(stated.get(&key)));
            (key, got, want)
        })
}

/// The finding of the first step of `job` that is not the stated one, or of
/// a step more or fewer than stated.
pub(crate) fn steps(name: &str, job: &Value, stated: &Value) -> Option<(String, String)> {
    let (held, wanted) = (parsed::steps(job), parsed::steps(stated));
    for (index, (step, want)) in held.iter().zip(wanted).enumerate() {
        let number = index + 1;
        if !same_step(step, want) {
            return Some((
                format!(
                    "runs, as its step {number}, `{}`, which is not the step the stage states there, `{}`",
                    label(step),
                    label(want)
                ),
                format!("Make step {number} of `{name}` the stated one"),
            ));
        }
        if let Some((key, got, want_value)) = differing_key(step, want) {
            return Some((
                format!(
                    "runs its step {number}, `{}`, with `{key}` as `{got}`, and the stage states `{want_value}`",
                    label(step)
                ),
                format!("Give step {number} of `{name}` the `{key}` the stage states"),
            ));
        }
    }
    match (held.get(wanted.len()), wanted.get(held.len())) {
        (Some(extra), _) => Some((
            format!(
                "runs a step that the stage does not state, `{}`, after its last stated one",
                label(extra)
            ),
            format!("Take the step out of `{name}`"),
        )),
        (None, Some(missing)) => Some((
            format!("lacks the stated step `{}`", label(missing)),
            format!("Give `{name}` its stated step"),
        )),
        (None, None) => None,
    }
}

/// The finding of the first key of `job` itself, but `name` and `steps`,
/// that it holds otherwise than stated.
pub(crate) fn keys(job: &Value, stated: &Value) -> Option<(String, String)> {
    let names = |value: &Value| -> Vec<String> {
        value
            .as_object()
            .map_or_default(|map| map.keys().cloned().collect())
    };
    let mut all = names(job);
    all.extend(names(stated));
    all.sort();
    all.dedup();
    all.into_iter()
        .filter(|key| key != "name" && key != "steps")
        .find(|key| job.get(key) != stated.get(key))
        .map(|key| {
            (
                format!(
                    "holds `{key}` as `{}`, and the stage states `{}`",
                    shown(job.get(&key)),
                    shown(stated.get(&key))
                ),
                format!("Give the job the `{key}` the stage states"),
            )
        })
}

/// The finding of each part of the workflow's `text` that is not as the
/// stage states it.
#[must_use]
pub fn stated(text: &str) -> Vec<Finding> {
    against(text, STATED)
}

/// The jobs whose form `stated.yml` states, by id.
#[must_use]
pub fn names() -> Vec<String> {
    job_names(STATED)
}

/// The jobs whose form `forms` states, by id.
pub(crate) fn job_names(forms: &str) -> Vec<String> {
    parsed::document(forms).map_or_default(|forms| {
        parsed::jobs(&forms)
            .into_iter()
            .map(|(name, _)| name.to_owned())
            .collect()
    })
}

/// The finding of each part of the workflow's `text` that is not as `forms`
/// states it.
fn against(text: &str, forms: &str) -> Vec<Finding> {
    let (Ok(document), Ok(forms)) = (parsed::document(text), parsed::document(forms)) else {
        return Vec::new();
    };
    if parsed::jobs(&document).is_empty() {
        return Vec::new();
    }
    let fix = |what: &str| {
        format!(
            "{what}, as `{STATED_PATH}` states it; a change meant there changes that file in the same change."
        )
    };
    let mut found = Vec::new();
    for key in WORKFLOW_KEYS {
        if document.get(key) != forms.get(key) {
            found.push(Finding::new(
                LINT,
                WORKFLOW,
                1,
                &format!(
                    "The workflow sets `{key}` for every job as `{}`, and the stage states `{}`, since it reaches every job's approval",
                    shown(document.get(key)),
                    shown(forms.get(key))
                ),
                &fix(&format!("Set `{key}` as the stage states it")),
            ));
        }
    }
    let jobs = parsed::jobs(&document);
    for (name, stated_job) in parsed::jobs(&forms) {
        let Some((_, job)) = jobs.iter().find(|(id, _)| *id == name) else {
            continue;
        };
        for (what, how) in keys(job, stated_job)
            .into_iter()
            .chain(steps(name, job, stated_job))
        {
            found.push(Finding::new(
                LINT,
                WORKFLOW,
                parsed::line_of_job(text, name),
                &format!("The job `{name}` {what}"),
                &fix(&how),
            ));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{against, shown, stated};
    use crate::release::parsed;

    /// The stated forms of the cases: the workflow's `defaults` and `env`, and
    /// one job of two steps.
    const FORMS: &str = "defaults:\n  run:\n    shell: bash -e {0}\nenv:\n  A: one\njobs:\n  publish-x:\n    runs-on: ubuntu-24.04\n    permissions:\n      id-token: write\n    steps:\n      - uses: actions/checkout@aaaa\n        with:\n          persist-credentials: false\n      - name: Check\n        env:\n          APPROVAL: ${{ inputs.approval }}\n        run: |\n          python3 -I packaging/approval.py gate\n";

    /// The case's workflow: the forms themselves, with another job beside them
    /// and another commit for the action.
    fn workflow() -> String {
        format!(
            "{}  build:\n    steps:\n      - run: make\n",
            FORMS.replace("@aaaa", "@bbbb")
        )
    }

    /// The messages of the findings of `text` against the case's forms.
    fn said(text: &str) -> Vec<String> {
        against(text, FORMS)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The stated forms pass, with a step's name changed, an action at another
    /// commit, and a job they do not state.
    ///
    /// Scenario: a workflow that is the stated forms, with the action
    /// `actions/checkout` at another commit and a job `build` that the forms do
    /// not state; and, apart, the same with the second step under another
    /// `name`.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding;
    /// - with the step's other name, it gives no finding.
    #[test]
    fn the_stated_forms_pass_whatever_a_name_or_a_commit() {
        assert_eq!(said(&workflow()), Vec::<String>::new());
        assert_eq!(
            said(&workflow().replace("name: Check", "name: Another")),
            Vec::<String>::new()
        );
    }

    /// Each way a stated job can differ is one finding, in words that name the
    /// job, the step and the key.
    ///
    /// Scenario: the case's workflow, each copy with one change: the
    /// approval's step given `working-directory`; its `env` given `PATH`; an
    /// `if:` with a status function on it; the job given `env`; the job given
    /// a `strategy`; a step before the approval that runs another line; a step
    /// added after the last; the last step taken out; and the workflow's own
    /// `env` given `PATH`. What varies is the change.
    ///
    /// Expected behavior:
    /// - each change gives exactly one finding, whose message is, whole, the
    ///   one beside it in the table.
    #[test]
    fn each_way_a_stated_job_differs_is_one_finding() {
        let approval = "      - name: Check\n        env:\n";
        let gone = "      - name: Check\n        env:\n          APPROVAL: ${{ inputs.approval }}\n        run: |\n          python3 -I packaging/approval.py gate\n";
        let cases = [
            (
                workflow().replace(approval, "      - name: Check\n        working-directory: packaging/decoy\n        env:\n"),
                "The job `publish-x` runs its step 2, `Check`, with `working-directory` as `packaging/decoy`, and the stage states `nothing`.".to_owned(),
            ),
            (
                workflow().replace("          APPROVAL: ${{ inputs.approval }}\n", "          APPROVAL: ${{ inputs.approval }}\n          PATH: packaging/bin\n"),
                "The job `publish-x` runs its step 2, `Check`, with `env` as `{\"APPROVAL\":\"${{ inputs.approval }}\",\"PATH\":\"packaging/bin\"}`, and the stage states `{\"APPROVAL\":\"${{ inputs.approval }}\"}`.".to_owned(),
            ),
            (
                workflow().replace(approval, "      - name: Check\n        if: ${{ always() }}\n        env:\n"),
                "The job `publish-x` runs its step 2, `Check`, with `if` as `${{ always() }}`, and the stage states `nothing`.".to_owned(),
            ),
            (
                workflow().replace("    runs-on: ubuntu-24.04\n", "    runs-on: ubuntu-24.04\n    env:\n      PATH: packaging/bin\n"),
                "The job `publish-x` holds `env` as `{\"PATH\":\"packaging/bin\"}`, and the stage states `nothing`.".to_owned(),
            ),
            (
                workflow().replace("    runs-on: ubuntu-24.04\n", "    runs-on: ubuntu-24.04\n    strategy:\n      matrix:\n        where: [a]\n"),
                "The job `publish-x` holds `strategy` as `{\"matrix\":{\"where\":[\"a\"]}}`, and the stage states `nothing`.".to_owned(),
            ),
            (
                workflow().replace("    steps:\n      - uses:", "    steps:\n      - run: npm  stage  publish x.tgz\n      - uses:"),
                "The job `publish-x` runs, as its step 1, `npm stage publish x.tgz`, which is not the step the stage states there, `actions/checkout@aaaa`.".to_owned(),
            ),
            (
                workflow().replace("  build:\n", "      - run: twine upload x.whl\n  build:\n"),
                "The job `publish-x` runs a step that the stage does not state, `twine upload x.whl`, after its last stated one.".to_owned(),
            ),
            (
                workflow().replace(gone, ""),
                "The job `publish-x` lacks the stated step `Check`.".to_owned(),
            ),
            (
                workflow().replace("env:\n  A: one\n", "env:\n  A: one\n  PATH: packaging/bin\n"),
                "The workflow sets `env` for every job as `{\"A\":\"one\",\"PATH\":\"packaging/bin\"}`, and the stage states `{\"A\":\"one\"}`, since it reaches every job's approval.".to_owned(),
            ),
        ];
        for (text, words) in cases {
            assert_eq!(said(&text), std::slice::from_ref(&words), "{words}");
        }
    }

    /// A value a finding shows reads in the order the workflow writes it.
    ///
    /// Scenario: a workflow whose `env` writes `PATH` before `A`, out of
    /// sorted order, as a finding on the workflow's own keys shows it.
    ///
    /// Expected behavior:
    /// - it is shown as `{"PATH":"packaging/bin","A":"one"}`.
    #[test]
    fn a_shown_value_reads_in_the_order_the_workflow_writes_it() {
        let document =
            parsed::document("env:\n  PATH: packaging/bin\n  A: one\n").unwrap_or_default();

        assert_eq!(
            shown(document.get("env")),
            r#"{"PATH":"packaging/bin","A":"one"}"#
        );
    }

    /// The release's own workflow is as the stage states it.
    ///
    /// Scenario: `.github/workflows/release.yml` as the tree holds it, against
    /// the forms of `stated.yml`.
    ///
    /// Expected behavior:
    /// - it gives no finding.
    #[test]
    fn the_release_s_workflow_is_as_the_stage_states_it() {
        assert_eq!(
            stated(include_str!("../../../../../.github/workflows/release.yml")),
            Vec::new()
        );
    }
}
