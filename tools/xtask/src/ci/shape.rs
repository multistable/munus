// SPDX-License-Identifier: Apache-2.0
//! The shape that every workflow and every action of the repository holds,
//! judged on each file's parsed document, read by `serde-saphyr` with its
//! booleans strict, so that `on` stays a key, and a key given twice is refused.
//! On a pull request GitHub runs the pull request's own workflow, so a change
//! could weaken the gate and pass it; this check, the code owners' review of
//! `.github/` and zizmor stand against that.
//!
//! | Rule | Why |
//! |---|---|
//! | the workflow states `permissions: {}` at its top, and each job its own `permissions` | a job holds the least it needs |
//! | each job states `timeout-minutes` | a job that hangs ends |
//! | no `pull_request_target`; no `paths` or `paths-ignore` under any event; a workflow that runs on `pull_request` states, under it, no `branches` or `branches-ignore`, and `types` exactly `[opened, synchronize, reopened, edited]` (one with no `pull_request` is asked for neither) | no job runs a stranger's code with a secret, and the required check reports on every push of every pull request, and again when its base changes |
//! | no `continue-on-error`, at any level | a failure is never read as a pass |
//! | every `uses` is the repository's own action in the self-repository form (`$/…`), or a full commit hash | an action cannot change under the workflow, nor be swapped on disk by an earlier step |
//! | every checkout states `persist-credentials: false` | no later step finds the token on disk |
//! | every setup of Node is given `node-version` as a step's output, `${{ steps.… }}`, and no `node-version-file` | a job runs the Node that the pins name, never a range or a version that a file or the workflow states beside them |
//! | no `${{ … }}` inside a `run` script | a value reaches a script only through `env`, never as code |
//! | every `shell`, at any level, is `bash --noprofile --norc -euo pipefail {0}`, and a workflow states it as its default | a failing command, an unset variable or a broken pipe stops a script |
//! | a job with a `strategy` states `fail-fast: false` | a cancelled leg never hides a real red |
//! | exactly one job across the workflows has the id `ci-ok`; in the workflow that holds it, no job states a `name`; in any other, no job's `name` can read `ci-ok`, its expressions taken as any text | the required check is reported by the one job that judges, and the verdict finds each job of its run by its id |
//! | `ci-ok` runs `if: always()`, needs every other job, and no step of it runs on any other condition | the required check answers whatever happened, and judges every time |
//! | a job, in any workflow, that fetches the tool `plan` uploads (the artefact `xtask`, one whose path is the tool, by a name or pattern that can match it, by an id from the job that uploads it, or every artefact of a run that holds it) fetches by `artifact-ids` alone; runs nothing it fetched before a step checks it with `sha256sum --check`; and gives no token to the step that runs it. An artefact of a workflow's own, which is not the tool, is not held here | nothing that code in `verify` writes into the run's artefacts can stand in for the tool that judges, or hold a token |
//! | in the workflow that holds `ci-ok`, each job that `ci-ok` waits for, and `ci-ok`, holds the steps of [`required::REQUIRED`] whole, in order: each its name, its script line for line and its `env:`, and nothing else; the workflow's `env:` and `defaults`, and each such job's runner, condition and settings, are what the shape states; no script writes to `GITHUB_PATH` or `GITHUB_ENV`; and no other line of the job names one of its commands | a step whose failure is a verdict cannot be let through in a form that no list foresaw: any other form is the step changed |
//! | the semantic tier's workflow runs on `pull_request` alone, its one job skips a fork's pull request and Dependabot's and is granted `contents: read` alone, and it holds the steps of [`semantic::SEMANTIC`] whole, in order, with no other line that names perch | perch's key reaches no stranger's change and nothing but the tier's command |
//!
//! A finding of the last three rules is at the line of the step it is about.

use serde_json::{Map, Value};

use crate::changed::full_id;
use crate::finding::Finding;
use crate::finding::lints::Staged;

use super::CHECK;

pub(in crate::ci) use self::fetched::could_be;
use self::fetched::{Uploaded, fetched};
use self::required::required;

mod fetched;
mod lines;
pub mod required;
pub mod semantic;
mod shell;

/// The id of every finding of the shape.
pub const LINT: Staged = Staged::Ci;

/// The one shell that every script runs under.
pub const SHELL: &str = "bash --noprofile --norc -euo pipefail {0}";

/// The keys that filter the events of a pull request, which would keep the
/// required check from reporting.
const FILTERS: [&str; 4] = ["branches", "branches-ignore", "paths", "paths-ignore"];

/// The kinds of a pull request's activity that start a run: the defaults,
/// and `edited`, which a change of base fires.
const TYPES: [&str; 4] = ["opened", "synchronize", "reopened", "edited"];

/// Names what holds a step: a workflow's job, whose default is the one
/// shell, or an action, where each script states its shell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Holder {
    /// A job of a workflow.
    Workflow,
    /// A composite action.
    Action,
}

/// The findings of one file, each at the line its words are on.
struct Found<'f> {
    path: &'f str,
    text: &'f str,
    findings: Vec<Finding>,
}

impl Found<'_> {
    /// A finding at the first line that holds `near`, else at line 1.
    fn at(&mut self, near: &str, what: &str, fix: &str) {
        let line = self
            .text
            .lines()
            .position(|line| !near.is_empty() && line.contains(near))
            .and_then(|index| u32::try_from(index + 1).ok())
            .unwrap_or(1);
        self.findings
            .push(Finding::new(LINT, self.path, line, what, fix));
    }

    /// A finding at the line of the step at `index` of the job `job`, else at
    /// the first line that holds `near`.
    fn at_step(&mut self, job: &str, index: usize, near: &str, what: &str, fix: &str) {
        match lines::step(self.text, job, index) {
            Some(line) => self
                .findings
                .push(Finding::new(LINT, self.path, line, what, fix)),
            None => self.at(near, what, fix),
        }
    }
}

/// Reads a workflow or an action as YAML.
///
/// # Errors
///
/// Returns the parser's reason when the text is not one YAML document.
pub fn parse(text: &str) -> Result<Value, String> {
    serde_saphyr::from_str_with_options::<Value>(
        text,
        serde_saphyr::options! { strict_booleans: true },
    )
    .map_err(|error| error.to_string())
}

/// Returns a finding for each rule that the workflow or action at `path`,
/// whose text is `text`, breaks. An action (`action.yml`) is held to the
/// rules of its steps.
#[must_use]
pub fn findings(path: &str, text: &str) -> Vec<Finding> {
    let mut found = Found {
        path,
        text,
        findings: Vec::new(),
    };
    match parse(text) {
        Err(why) => found.at(
            "",
            &format!("The file is not one YAML document that `ci shape` can read: {why}"),
            "Write it as one YAML document, each key once.",
        ),
        Ok(document) => {
            everywhere(&mut found, &document);
            if path.ends_with("action.yml") {
                let steps = document.pointer("/runs/steps").and_then(Value::as_array);
                for step in steps.into_iter().flatten() {
                    self::step(&mut found, step, Holder::Action);
                }
            } else {
                top(&mut found, &document);
                jobs(&mut found, &document);
                if path == semantic::WORKFLOW {
                    semantic::held(&mut found, &document);
                }
            }
        }
    }
    found.findings
}

/// Returns a finding unless exactly one job across `workflows`, each a path
/// and its text, has the id `ci-ok`.
#[must_use]
pub fn across(workflows: &[(String, String)]) -> Vec<Finding> {
    let holders: Vec<&str> = workflows
        .iter()
        .filter(|(_, text)| {
            parse(text).is_ok_and(|document| document.pointer(&format!("/jobs/{CHECK}")).is_some())
        })
        .map(|(path, _)| path.as_str())
        .collect();
    if holders.len() == 1 {
        return Vec::new();
    }
    let path = holders.get(1).copied().unwrap_or(super::WORKFLOW);
    vec![Finding::new(
        LINT,
        path,
        1,
        &format!(
            "{} job(s) across the workflows have the id `{CHECK}`, and the required check must be reported by exactly one",
            holders.len()
        ),
        &format!("Keep the one job `{CHECK}` of `{}`.", super::WORKFLOW),
    )]
}

/// The rules that hold at any depth: no `continue-on-error`, and every
/// `shell` the one shell.
fn everywhere(found: &mut Found<'_>, value: &Value) {
    match value {
        Value::Object(map) => {
            for (key, inner) in map {
                if key == "continue-on-error" {
                    found.at(
                        "continue-on-error",
                        "`continue-on-error` lets a failed step or job read as passed",
                        "Remove it; a job that may fail is not one the run is due.",
                    );
                }
                if key == "shell" && inner.as_str() != Some(SHELL) {
                    let shown = inner.as_str().unwrap_or("not a word");
                    found.at(
                        &format!("shell: {shown}"),
                        &format!("A script runs under `{shown}`, not `{SHELL}`"),
                        &format!("Give it `shell: {SHELL}`, or no `shell` in a workflow, whose default it is."),
                    );
                }
                everywhere(found, inner);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| everywhere(found, item)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// The rules of the workflow as a whole: its permissions, its shell and its
/// triggers.
fn top(found: &mut Found<'_>, document: &Value) {
    if document.get("permissions") != Some(&Value::Object(Map::new())) {
        found.at(
            "permissions:",
            "The workflow does not state `permissions: {}` at its top",
            "Add `permissions: {}` at the top, and grant each job what it uses in its own `permissions`.",
        );
    }
    if document
        .pointer("/defaults/run/shell")
        .and_then(Value::as_str)
        != Some(SHELL)
    {
        found.at(
            "defaults:",
            &format!("The workflow's scripts do not run under `{SHELL}` by default"),
            &format!("State it once: `defaults:`, `run:`, `shell: {SHELL}`."),
        );
    }
    let events = document.get("on").cloned().unwrap_or(Value::Null);
    let named: Vec<(String, Value)> = match events {
        Value::String(event) => vec![(event, Value::Null)],
        Value::Array(list) => list
            .into_iter()
            .filter_map(|event| event.as_str().map(|event| (event.to_owned(), Value::Null)))
            .collect(),
        Value::Object(map) => map.into_iter().collect(),
        Value::Null | Value::Bool(_) | Value::Number(_) => Vec::new(),
    };
    for (event, filters) in named {
        if event == "pull_request_target" {
            found.at(
                "pull_request_target",
                "The workflow runs on `pull_request_target`, which gives a stranger's change the repository's secrets",
                "Run on `pull_request`.",
            );
        }
        for key in FILTERS {
            let filtered = filters.get(key).is_some();
            let held = event == "pull_request" || key.starts_with("paths");
            if filtered && held {
                found.at(
                    &format!("{key}:"),
                    &format!("`{event}` is filtered by `{key}`, so on some changes the workflow does not run and its required check never reports"),
                    "Remove the filter; `cargo xtask ci plan` decides inside the run what a change is due.",
                );
            }
        }
        if event == "pull_request" {
            activity(found, &filters);
        }
    }
}

/// The rule of `pull_request`'s `types`: exactly the four kinds that start a
/// run, `edited` among them.
fn activity(found: &mut Found<'_>, filters: &Value) {
    let mut named: Vec<&str> = filters
        .get("types")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |types| {
            types.iter().filter_map(Value::as_str).collect()
        });
    named.sort_unstable();
    let mut wanted = TYPES.to_vec();
    wanted.sort_unstable();
    if named != wanted {
        found.at(
            "pull_request:",
            &format!("`pull_request` does not state `types: [{}]`, so a run is not started on each push, or not again when the base changes", TYPES.join(", ")),
            &format!("Give `pull_request` exactly `types: [{}]`.", TYPES.join(", ")),
        );
    }
}

/// The rules of each job, and of `ci-ok` among them.
fn jobs(found: &mut Found<'_>, document: &Value) {
    let Some(jobs) = document.get("jobs").and_then(Value::as_object) else {
        found.at("jobs:", "The workflow holds no jobs", "Give it `jobs:`.");
        return;
    };
    let holds_required = jobs.contains_key(CHECK);
    if holds_required {
        required(found, document, jobs);
    }
    let uploaded = Uploaded::of(jobs);
    for (id, job) in jobs {
        let near = format!("  {id}:");
        let name = job.get("name");
        if holds_required && name.is_some() {
            found.at(
                &near,
                &format!("The job `{id}` states a `name`, which GitHub reports in place of its id"),
                "Remove the `name`; a job is reported by its id.",
            );
        } else if let Some(name) = name
            .and_then(Value::as_str)
            .filter(|name| could_be(name, CHECK))
        {
            found.at(
                &near,
                &format!("The job `{id}` is named `{name}`, which GitHub can report as the required check `{CHECK}`"),
                &format!("Give it a name that cannot read `{CHECK}`; the required check is reported by the one job `{CHECK}` of `{}`.", super::WORKFLOW),
            );
        }
        if job.get("timeout-minutes").is_none() {
            found.at(
                &near,
                &format!("The job `{id}` states no `timeout-minutes`"),
                "Give it `timeout-minutes`, with a comment on what the number covers.",
            );
        }
        if job.get("permissions").is_none() {
            found.at(
                &near,
                &format!("The job `{id}` states no `permissions`"),
                "Give it `permissions`, the least it uses: `contents: read` to read the tree.",
            );
        }
        if job.get("strategy").is_some()
            && job.pointer("/strategy/fail-fast") != Some(&Value::Bool(false))
        {
            found.at(
                &near,
                &format!("The job `{id}` has a `strategy` without `fail-fast: false`"),
                "Add `fail-fast: false`, so that a cancelled leg never hides a real red.",
            );
        }
        let steps = job.get("steps").and_then(Value::as_array);
        for step in steps.into_iter().flatten() {
            self::step(found, step, Holder::Workflow);
        }
        fetched(found, id, steps.map_or(&[], Vec::as_slice), &uploaded);
        if id == CHECK {
            answers(found, job, jobs);
        }
    }
}

/// The rules of `ci-ok`, given every job of its workflow.
fn answers(found: &mut Found<'_>, job: &Value, jobs: &Map<String, Value>) {
    let near = format!("  {CHECK}:");
    if !job.get("if").and_then(Value::as_str).is_some_and(always) {
        found.at(&near, &format!("The job `{CHECK}` does not run `if: always()`, so a failure before it skips it, and a skipped required check reads as passed"), "Give it `if: ${{ always() }}`.");
    }
    let needs: Vec<&str> = match job.get("needs") {
        Some(Value::String(one)) => vec![one.as_str()],
        Some(Value::Array(many)) => many.iter().filter_map(Value::as_str).collect(),
        Some(_) | None => Vec::new(),
    };
    for other in jobs.keys().filter(|other| *other != CHECK) {
        if !needs.contains(&other.as_str()) {
            found.at(&near, &format!("The job `{CHECK}` does not need `{other}`, so it can answer before `{other}` ends"), &format!("Add `{other}` to its `needs`."));
        }
    }
    let steps = job.get("steps").and_then(Value::as_array);
    for step in steps.into_iter().flatten() {
        if let Some(condition) = step
            .get("if")
            .and_then(Value::as_str)
            .filter(|condition| !always(condition))
        {
            found.at(&format!("if: {condition}"), &format!("A step of `{CHECK}` runs only `if: {condition}`, so the run can end without its verdict"), &format!("Let every step of `{CHECK}` run, or run it on `always()` alone."));
        }
    }
}

/// Returns whether a condition is `always()`, in either spelling.
fn always(condition: &str) -> bool {
    matches!(condition.trim(), "${{ always() }}" | "always()")
}

/// The rules of one step: its `uses`, a checkout's credentials, its script's
/// expressions, and, in an action, its shell.
fn step(found: &mut Found<'_>, step: &Value, holder: Holder) {
    if let Some(uses) = step.get("uses").and_then(Value::as_str) {
        if !pinned(uses) {
            found.at(uses, &format!("`{uses}` is not pinned by a full commit hash"), "Pin it by its 40-character commit, with its version in a comment, `owner/action@<commit> # vX.Y.Z`; name the repository's own action as `$/<path>`.");
        }
        let kept = step.pointer("/with/persist-credentials");
        let dropped =
            kept == Some(&Value::Bool(false)) || kept.and_then(Value::as_str) == Some("false");
        if uses.starts_with("actions/checkout@") && !dropped {
            found.at(
                uses,
                "The checkout keeps its credentials on disk",
                "Add `persist-credentials: false` under its `with:`.",
            );
        }
        let output = step
            .pointer("/with/node-version")
            .and_then(Value::as_str)
            .is_some_and(one_output);
        let file = step.pointer("/with/node-version-file").is_some();
        if uses.starts_with("actions/setup-node@") && (file || !output) {
            found.at(
                uses,
                "The setup of Node is not given its version by a step's output alone",
                "Give it `node-version: ${{ steps.pins.outputs.node }}`, from the step that runs `cargo xtask ci pins`, and no `node-version-file`.",
            );
        }
    }
    if let Some(script) = step.get("run").and_then(Value::as_str) {
        if let Some(line) = script.lines().find(|line| line.contains("${{")) {
            found.at(line.trim(), "An expression is written inside a `run` script", "Pass the value through the step's `env:`, and read it in the script as `\"$NAME\"`.");
        }
        if holder == Holder::Action && step.get("shell").is_none() {
            let first = script.lines().next().unwrap_or_default().trim();
            found.at(
                first,
                &format!("A script of the action does not run under `{SHELL}`"),
                &format!("Give each step with `run:` the line `shell: {SHELL}`."),
            );
        }
    }
}

/// Returns whether a `uses:` value is the repository's own action in the
/// self-repository form, or names a commit by its full hash.
fn pinned(value: &str) -> bool {
    let value = value.split_whitespace().next().unwrap_or_default();
    value.starts_with("$/")
        || value
            .rsplit_once('@')
            .is_some_and(|(_, commit)| full_id(commit))
}

/// Returns whether `given` is one step's one output and nothing else,
/// `${{ steps.<id>.outputs.<name> }}`: an expression that holds more can give
/// another version.
fn one_output(given: &str) -> bool {
    let inner = given
        .trim()
        .strip_prefix("${{")
        .and_then(|rest| rest.strip_suffix("}}"));
    let words: Vec<&str> = inner.map_or_else(Vec::new, |inner| inner.trim().split('.').collect());
    let named = |word: &str| {
        !word.is_empty()
            && (word.chars()).all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    };
    matches!(words[..], ["steps", id, "outputs", name] if named(id) && named(name))
}

#[cfg(test)]
mod tests {
    use super::{always, parse, pinned};

    /// A `uses:` is pinned when it names a full commit in lower case, or the
    /// repository's own action in the self-repository form.
    ///
    /// Scenario: six values of `uses:`: a checkout at a full commit of 40
    /// characters, the repository's own action written `$/…`, the same action
    /// written by a relative path, a checkout at a version's tag, one at a
    /// short commit, and one at a full commit in capitals.
    ///
    /// Expected behavior:
    /// - the full commit and the action written `$/…` are pinned;
    /// - the relative path, the tag, the short commit and the commit in
    ///   capitals are not.
    #[test]
    fn a_use_is_pinned_by_its_full_commit_or_is_the_repository_s_own() {
        assert!(pinned(
            "actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1"
        ));
        assert!(pinned("$/.github/actions/release-tool"));
        assert!(!pinned("./.github/actions/release-tool"));
        assert!(!pinned("actions/checkout@v7"));
        assert!(!pinned("actions/checkout@3d3c42e5"));
        assert!(!pinned(
            "actions/checkout@3D3C42E5AAC5BA805825DA76410C181273BA90B1"
        ));
    }

    /// `on` stays a key when a workflow is read, and a key given twice is
    /// refused.
    ///
    /// Scenario: a document that holds `on:` with `push:` under it and the line
    /// `yes: no`; a document that gives `jobs` twice; and three conditions:
    /// `always()` written as an expression, written bare, and `false` as an
    /// expression.
    ///
    /// Expected behavior:
    /// - the first document is read, with the key `on` and the key `yes` whose
    ///   value is the word `no`;
    /// - the document with `jobs` twice is refused;
    /// - `always()` is read as always in both spellings, and the expression of
    ///   `false` is not.
    #[test]
    fn on_stays_a_key_and_a_key_given_twice_is_refused() {
        let document = parse("on:\n  push:\nyes: no\n");
        assert!(
            document
                .as_ref()
                .is_ok_and(|document| document.get("on").is_some()
                    && document.get("yes").and_then(|value| value.as_str()) == Some("no")),
            "{document:?}"
        );
        assert!(parse("jobs: 1\njobs: 2\n").is_err());
        assert!(always("${{ always() }}") && always("always()") && !always("${{ false }}"));
    }
}
