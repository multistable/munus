// SPDX-License-Identifier: Apache-2.0
//! Nothing but the release's workflow publishes, beside the image of `main`
//! and the copies of CI's images, each held whole. The stage reads every
//! workflow under `.github/workflows/` and every action under
//! `.github/actions/`, through the one `System`, and holds each to forms it
//! admits, never to a list of refused spellings, since what lets a job
//! publish is a grant to write, the environment that a registry's trusted
//! publisher matches, or a stored secret:
//!
//! - every workflow states `permissions: {}` at its top, and every job its
//!   own `permissions` as a mapping whose every grant is `read` or `none`, so
//!   that no job takes the repository's default; the release's stated jobs
//!   hold their grants as `guarded/stated.yml` states them, and the jobs of
//!   `image.yml` and `ci-images.yml` theirs as their whole forms state;
//! - no job but the release's four publishing jobs and the rehearsal of its
//!   tag names an environment, and theirs is held as stated;
//! - no expression of any workflow or action reaches the context `secrets`,
//!   in any case and by any way (a dot, an index, a function's argument),
//!   but at the places of `SECRETS` of `guarded/minted.rs`, each the whole
//!   value of one key of one step; and no job holds a `secrets` key; a step
//!   whose id is `secrets` is no secret;
//! - no workflow is started by a tag's making or deletion (`push` that is
//!   not held to branches, `create`, `delete`) or by a release (`release`),
//!   since a tag or a release that the release's App makes starts what its
//!   token starts, where one made with a run's own token starts nothing; and
//!   `TAG_STARTED` states none.

use std::path::Path;

use serde_json::Value;

use crate::context::Context;
use crate::finding::Finding;
use crate::release::publishing::CHAIN;
use crate::release::{LINT, WORKFLOW, parsed};
use crate::system::System;

/// The workflows that a tag's making or deletion, or a release, may start:
/// none.
const TAG_STARTED: [&str; 0] = [];

/// The events that a tag's making or deletion, or a release, set off.
const TAG_EVENTS: [&str; 3] = ["create", "delete", "release"];

/// The jobs of the release's workflow bound to the environment `release`:
/// the five publishing jobs and the rehearsal of the tag.
fn bound(name: &str) -> bool {
    CHAIN.contains(&name) || name == crate::release::shape::REHEARSER
}

/// The events of a workflow's `on` that a tag's making or deletion, or a
/// release, start: each of [`TAG_EVENTS`] it names, and `push` unless it is
/// held to branches (`branches` or `branches-ignore`, and no `tags` or
/// `tags-ignore`).
fn tag_started(document: &Value) -> Vec<String> {
    let on = document.get("on");
    let events: Vec<(&str, Option<&Value>)> = match on {
        Some(Value::Object(map)) => map
            .iter()
            .map(|(key, value)| (key.as_str(), Some(value)))
            .collect(),
        Some(other) => parsed::names(Some(other))
            .into_iter()
            .map(|key| (key, None))
            .collect(),
        None => Vec::new(),
    };
    events
        .into_iter()
        .filter(|(event, filters)| {
            if TAG_EVENTS.contains(event) {
                return true;
            }
            if *event != "push" {
                return false;
            }
            let has = |key: &str| filters.is_some_and(|filters| filters.get(key).is_some());
            !(has("branches") || has("branches-ignore")) || has("tags") || has("tags-ignore")
        })
        .map(|(event, _)| event.to_owned())
        .collect()
}

/// What a job may be granted, where the stage does not state its grants.
const GRANTS: [&str; 2] = ["read", "none"];

/// Every workflow and every action of the tree, each its path from the root
/// and its text.
#[must_use]
pub fn read(context: &Context, system: &dyn System) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for folder in [".github/workflows", ".github/actions"] {
        for path in crate::release::stated::under(system, &context.root.join(folder)) {
            let named = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            let workflow = folder.ends_with("workflows")
                && Path::new(named)
                    .extension()
                    .is_some_and(|extension| extension == "yml" || extension == "yaml");
            let action = named == "action.yml" || named == "action.yaml";
            if !(workflow || action) {
                continue;
            }
            if let Ok(text) = system.read(&path) {
                files.push((
                    crate::finding::relative(&path.display().to_string(), &context.root),
                    text,
                ));
            }
        }
    }
    files
}

/// Whether an expression reaches the context `secrets`: the name, in any
/// case, at the head of a path (not after a `.`, as a step's id is in
/// `steps.secrets.outcome`, and not inside a quoted string).
fn reaches_secrets(expression: &str) -> bool {
    parsed::heads(expression)
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case("secrets"))
}

/// Whether `permissions` is a mapping whose every grant [`GRANTS`] admits.
fn reads_only(permissions: Option<&Value>) -> bool {
    permissions.and_then(Value::as_object).is_some_and(|map| {
        map.values()
            .all(|grant| grant.as_str().is_some_and(|grant| GRANTS.contains(&grant)))
    })
}

/// One finding of the file `path`, at `line`.
fn at(path: &str, line: u32, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, path, line, message, fix)
}

/// The finding of each workflow or action of `files` that holds a way to
/// publish outside the release's publishing jobs, or a grant the stage does
/// not admit.
#[must_use]
pub fn publish_only_in_the_release(files: &[(String, String)]) -> Vec<Finding> {
    let mut found = Vec::new();
    let stated = crate::release::guarded::stated::names();
    for (path, text) in files {
        let document = match parsed::document(text) {
            Ok(document) => document,
            Err(why) => {
                found.push(at(
                    path,
                    1,
                    &format!("`{path}` is not one YAML document that the stage reads ({why}), and every workflow and action is one, with no merge key, anchor or alias, so that the stage judges what GitHub runs"),
                    "Write it as one YAML document, each key once, with no merge key (`<<`), anchor (`&`) or alias (`*`).",
                ));
                continue;
            }
        };
        // The admitted places of a secret or a token taken out, what is left
        // is read.
        let read = crate::release::guarded::minted::without_admitted(path, &document);
        let mut spoken: Vec<&str> = parsed::strings(&read)
            .into_iter()
            .flat_map(parsed::spans)
            .collect();
        spoken.extend(
            parsed::conditions(&read)
                .into_iter()
                .flat_map(parsed::condition),
        );
        if let Some(expression) = spoken.iter().find(|expression| reaches_secrets(expression)) {
            found.push(at(
                path,
                1,
                &format!("`{path}` reaches the context `secrets` in `{}`, beside the places that `SECRETS` of `tools/xtask/src/release/guarded/minted.rs` states, and no expression reaches a secret elsewhere: a stored secret is a way to publish that the signed approval does not guard", expression.trim()),
                "Take the secret out; a step that needs one is stated as a row of `SECRETS`, the whole value of one of its keys, in the change that needs it.",
            ));
        }
        if !path.starts_with(".github/workflows/") {
            continue;
        }
        for event in tag_started(&document) {
            if !TAG_STARTED.contains(&path.as_str()) {
                found.push(at(
                    path,
                    1,
                    &format!("`{path}` is started by `{event}`, which a tag's making or deletion, or a release, sets off, and no workflow is, since a tag or a release that the release's App makes starts what its token starts"),
                    "Take the event out, or hold `push` to `branches`; a workflow that must start so is stated in `TAG_STARTED` of `tools/xtask/src/release/workflows.rs`.",
                ));
            }
        }
        if document
            .get("permissions")
            .and_then(Value::as_object)
            .is_none_or(|map| !map.is_empty())
        {
            found.push(at(
                path,
                1,
                &format!("`{path}` does not state `permissions: {{}}` at its top, and every workflow does, so that no job takes the repository's default"),
                "State `permissions: {}` at the workflow's top, and each job's own grants in the job.",
            ));
        }
        let release = path == WORKFLOW;
        let image = path == crate::release::guarded::main_image::IMAGE_WORKFLOW;
        let image_jobs = crate::release::guarded::main_image::names();
        let copies = path == crate::release::guarded::ci_images::COPIES_WORKFLOW;
        let copies_jobs = crate::release::guarded::ci_images::names();
        for (name, job) in parsed::jobs(&document) {
            let stated = (release && stated.iter().any(|one| one == name))
                || (image && image_jobs.iter().any(|one| one == name))
                || (copies && copies_jobs.iter().any(|one| one == name));
            jobs(&mut found, (path, text, release, stated), name, job);
        }
    }
    found
}

/// The findings of one job `name` of the workflow `path`, whose text is
/// `text`, which is the release's when `release`, and whose form
/// `guarded/stated.yml` states when `stated`.
fn jobs(
    found: &mut Vec<Finding>,
    (path, text, release, stated): (&str, &str, bool, bool),
    name: &str,
    job: &Value,
) {
    let line = parsed::line_of_job(text, name);
    if !(reads_only(job.get("permissions")) || stated) {
        found.push(at(
            path,
            line,
            &format!("The job `{name}` of `{path}` states its `permissions` otherwise than as a mapping of `read` or `none`, and every job states them so but the release's stated jobs, those of the image of `main` and that of the copies of CI's images: a job that states none takes the repository's default, and one that may write can make a release or push a tag"),
            "Give the job `permissions:` with each grant it needs as `read`, or do the work in a publishing job of the release's workflow.",
        ));
    }
    if let Some(environment) = job.get("environment") {
        let named = environment
            .as_str()
            .or_else(|| environment.get("name").and_then(Value::as_str))
            .filter(|named| !named.contains("${{"));
        match named {
            None => found.push(at(
                path,
                line,
                &format!("The job `{name}` of `{path}` names its environment otherwise than by a plain literal, and every environment is named by one, so that the stage reads which it is"),
                "Name the environment by its literal name, or take `environment` off the job.",
            )),
            Some(_) if !(release && bound(name)) => found.push(at(
                path,
                line,
                &format!("The job `{name}` of `{path}` names an environment, and no job but the release's five publishing jobs and the rehearsal of its tag names one, since a registry's trusted publisher matches the environment"),
                "Take `environment` off the job.",
            )),
            Some(_) => {}
        }
    }
    if job.get("secrets").is_some() {
        found.push(at(
            path,
            line,
            &format!("The job `{name}` of `{path}` hands secrets to the workflow it calls, and no job holds a `secrets` key, since the stage states no secret"),
            "Take `secrets` off the job.",
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::publish_only_in_the_release;

    /// The case's release workflow: a publishing job granted the identity
    /// token and bound to `release`, and `attest` granted its two writes.
    const RELEASE: &str = "permissions: {}\njobs:\n  publish-npm:\n    environment: release\n    permissions:\n      id-token: write\n  attest:\n    permissions:\n      contents: read\n      id-token: write\n      attestations: write\n";

    /// The case's other workflow, which reads, and whose step reads the
    /// outcome of a step whose id is `secrets`, which is no secret.
    const OTHER: &str = "permissions: {}\njobs:\n  test:\n    permissions:\n      contents: read\n    steps:\n      - id: secrets\n        run: make\n      - if: steps.secrets.outcome == 'success' && github.actor != 'secrets'\n        run: echo 'secrets'\n        env:\n          SAID: ${{ steps.secrets.outcome }}\n";

    /// The messages of the findings of the two workflows, the second at
    /// `path` and holding `other`.
    fn said(path: &str, other: &str) -> Vec<String> {
        publish_only_in_the_release(&[
            (
                ".github/workflows/release.yml".to_owned(),
                RELEASE.to_owned(),
            ),
            (path.to_owned(), other.to_owned()),
        ])
        .into_iter()
        .map(|finding| finding.message)
        .collect()
    }

    /// Only the release's stated jobs hold a write, only its publishing jobs
    /// an environment, and no file reaches a secret, in any form.
    ///
    /// Scenario: the release's workflow, whose publishing job is granted the
    /// identity token and bound to `release` and whose `attest` is granted its
    /// two writes, beside another workflow that only reads, one of whose steps
    /// has the id `secrets` and whose others read its outcome and hold the
    /// word in a quoted string; then that other workflow, in turn: its job
    /// granted `contents: write`; its job stating no `permissions`; the
    /// workflow stating none at its top; the whole workflow granted
    /// `write-all`; its job bound to `Release`, to `${{ 'release' }}` and to a
    /// variable; a secret reached by a dot, by an index, in capitals, as a
    /// function's argument, and in a bare `if:`; its job handing on
    /// `secrets: inherit`; and, apart, an action that reaches a secret, the
    /// release's publishing job bound to `${{ 'release' }}`, and the other
    /// workflow with an anchor on its job's grants. What varies is the change.
    ///
    /// Expected behavior:
    /// - the two workflows as they are give no finding, the step whose id is
    ///   `secrets` reaching no secret;
    /// - each change gives exactly one finding, whose message is, whole, the
    ///   one beside it in the table;
    /// - an environment named by an expression is a finding in the release's
    ///   publishing job too: ``The job `publish-npm` … names its environment
    ///   otherwise than by a plain literal, …``;
    /// - the other workflow with an anchor gives one finding, that it is not
    ///   one YAML document that the stage reads, and no other rule judges it.
    #[test]
    fn only_the_release_s_stated_jobs_may_write_or_name_an_environment_and_none_reaches_a_secret() {
        let other = ".github/workflows/extra.yml";
        assert_eq!(said(other, OTHER), Vec::<String>::new());
        let grants = "The job `test` of `.github/workflows/extra.yml` states its `permissions` otherwise than as a mapping of `read` or `none`, and every job states them so but the release's stated jobs, those of the image of `main` and that of the copies of CI's images: a job that states none takes the repository's default, and one that may write can make a release or push a tag.";
        let top = "`.github/workflows/extra.yml` does not state `permissions: {}` at its top, and every workflow does, so that no job takes the repository's default.";
        let environment = "The job `test` of `.github/workflows/extra.yml` names an environment, and no job but the release's five publishing jobs and the rehearsal of its tag names one, since a registry's trusted publisher matches the environment.";
        let literal = "The job `test` of `.github/workflows/extra.yml` names its environment otherwise than by a plain literal, and every environment is named by one, so that the stage reads which it is.";
        let secret = |expression: &str| {
            format!(
                "`.github/workflows/extra.yml` reaches the context `secrets` in `{expression}`, beside the places that `SECRETS` of `tools/xtask/src/release/guarded/minted.rs` states, and no expression reaches a secret elsewhere: a stored secret is a way to publish that the signed approval does not guard."
            )
        };
        let env = |value: &str| {
            OTHER.replace(
                "          SAID: ${{ steps.secrets.outcome }}\n",
                &format!(
                    "          SAID: ${{{{ steps.secrets.outcome }}}}\n          TOKEN: {value}\n"
                ),
            )
        };
        let cases = [
            (OTHER.replace("contents: read", "contents: write"), grants.to_owned()),
            (OTHER.replace("    permissions:\n      contents: read\n", ""), grants.to_owned()),
            (OTHER.replace("permissions: {}\n", ""), top.to_owned()),
            (OTHER.replace("permissions: {}\n", "permissions: write-all\n"), top.to_owned()),
            (OTHER.replace("  test:\n", "  test:\n    environment: Release\n"), environment.to_owned()),
            (OTHER.replace("  test:\n", "  test:\n    environment: ${{ 'release' }}\n"), literal.to_owned()),
            (OTHER.replace("  test:\n", "  test:\n    environment:\n      name: ${{ vars.WHERE }}\n"), literal.to_owned()),
            (env("${{ secrets.NPM_TOKEN }}"), secret("secrets.NPM_TOKEN")),
            (env("${{ secrets['NPM_TOKEN'] }}"), secret("secrets['NPM_TOKEN']")),
            (env("${{ SECRETS.NPM_TOKEN }}"), secret("SECRETS.NPM_TOKEN")),
            (env("${{ toJSON(secrets) }}"), secret("toJSON(secrets)")),
            (OTHER.replace("      - if: steps.secrets.outcome == 'success' && github.actor != 'secrets'\n", "      - if: secrets.NPM_TOKEN != ''\n"), secret("secrets.NPM_TOKEN != ''")),
            (OTHER.replace("  test:\n", "  test:\n    secrets: inherit\n"), "The job `test` of `.github/workflows/extra.yml` hands secrets to the workflow it calls, and no job holds a `secrets` key, since the stage states no secret.".to_owned()),
        ];
        for (text, words) in cases {
            assert_eq!(said(other, &text), std::slice::from_ref(&words), "{words}");
        }
        assert_eq!(
            said(
                ".github/actions/up/action.yml",
                "runs:\n  using: composite\n  steps:\n    - run: echo ${{ secrets.TOKEN }}\n      shell: bash\n"
            ),
            [
                "`.github/actions/up/action.yml` reaches the context `secrets` in `secrets.TOKEN`, beside the places that `SECRETS` of `tools/xtask/src/release/guarded/minted.rs` states, and no expression reaches a secret elsewhere: a stored secret is a way to publish that the signed approval does not guard."
            ]
        );
        assert_eq!(
            said(
                ".github/workflows/release.yml",
                &RELEASE.replace("environment: release", "environment: ${{ 'release' }}")
            ),
            [
                "The job `publish-npm` of `.github/workflows/release.yml` names its environment otherwise than by a plain literal, and every environment is named by one, so that the stage reads which it is."
            ]
        );
        let anchored = said(
            other,
            &OTHER.replace("    permissions:\n", "    permissions: &reads\n"),
        );
        assert_eq!(anchored.len(), 1, "{anchored:?}");
        assert!(
            anchored[0].starts_with(
                "`.github/workflows/extra.yml` is not one YAML document that the stage reads ("
            ),
            "{anchored:?}"
        );
    }

    /// A secret is read only where `SECRETS` states it, as the whole value of
    /// its key, and no workflow is started by a tag or a release.
    ///
    /// Scenario: the release's workflow with a job `publish-github` whose step
    /// `app` takes the App's key as its `private-key`; then that key reached
    /// by an index, and in another step; and, apart, the other workflow
    /// started by `push` alone, by `push` held to branches, by `push` of
    /// tags, alone and beside branches, by `create`, and by `release`.
    ///
    /// Expected behavior:
    /// - the admitted key gives no finding;
    /// - the index and the other step each give one finding that it reaches
    ///   the context `secrets`;
    /// - `push` held to branches gives no finding;
    /// - each other start gives one finding, that the workflow is started by
    ///   it, naming the event.
    #[test]
    fn a_secret_is_read_only_where_stated_and_no_tag_or_release_starts_a_workflow() {
        let job = "  publish-github:\n    permissions:\n      contents: read\n    steps:\n      - id: app\n        uses: actions/create-github-app-token@abc\n        with:\n          private-key: ${{ secrets.RELEASE_APP_PEM }}\n";
        let release = ".github/workflows/release.yml";
        let with = format!("{RELEASE}{job}");
        assert_eq!(said(release, &with), Vec::<String>::new());
        for planted in [
            with.replace(
                "${{ secrets.RELEASE_APP_PEM }}",
                "${{ secrets['RELEASE_APP_PEM'] }}",
            ),
            format!("{with}      - run: echo ${{{{ secrets.RELEASE_APP_PEM }}}}\n"),
        ] {
            let found = said(release, &planted);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(
                found[0].contains("reaches the context `secrets`"),
                "{found:?}"
            );
        }
        let other = ".github/workflows/extra.yml";
        assert_eq!(
            said(
                other,
                &format!("on:\n  push:\n    branches: [main]\n{OTHER}")
            ),
            Vec::<String>::new()
        );
        for (on, event) in [
            ("on: push\n", "push"),
            ("on:\n  push:\n    tags: [v*]\n", "push"),
            (
                "on:\n  push:\n    branches: [main]\n    tags: [v*]\n",
                "push",
            ),
            ("on: [create]\n", "create"),
            ("on:\n  release:\n    types: [published]\n", "release"),
        ] {
            assert_eq!(
                said(other, &format!("{on}{OTHER}")),
                [format!(
                    "`.github/workflows/extra.yml` is started by `{event}`, which a tag's making or deletion, or a release, sets off, and no workflow is, since a tag or a release that the release's App makes starts what its token starts."
                )],
                "{on}"
            );
        }
    }
}
