// SPDX-License-Identifier: Apache-2.0
//! A workflow beside the release's that may write, held whole to the form
//! the stage states for it, never to a list of refused forms: its own keys
//! (`on`, `permissions`, `concurrency`, `defaults`, `env`), exactly; and its
//! jobs, the stated ones and no other, each held as the release's stated
//! jobs are ([`super::stated`]): a job's keys as stated, its steps one by
//! one, a step's `name` free and an action compared up to its `@`. The image
//! of `main` ([`super::main_image`]) and the copies of CI's images
//! ([`super::ci_images`]) are each held so.

use super::stated::{job_names, keys, steps};
use crate::finding::Finding;
use crate::release::{LINT, parsed};

/// The workflow's own keys, each held exactly.
const WORKFLOW_KEYS: [&str; 5] = ["on", "permissions", "concurrency", "defaults", "env"];

/// Holds one workflow that the stage holds whole, and the words its
/// findings say it by.
#[derive(Clone, Copy, Debug)]
pub struct Whole<'a> {
    /// The workflow, from the root.
    pub workflow: &'a str,
    /// The form the stage states for it.
    pub forms: &'a str,
    /// Where that form lives, from the root.
    pub forms_path: &'a str,
    /// What a finding calls the workflow inside a sentence, such as "the
    /// image's workflow".
    pub called: &'a str,
    /// Why its own keys are held, after a colon: what starts it and what it
    /// grants.
    pub why: &'a str,
}

/// The jobs whose form `forms` states, by id.
#[must_use]
pub fn names(forms: &str) -> Vec<String> {
    job_names(forms)
}

/// The finding of each part of `whole`'s workflow, among `files`, that is
/// not as the stage states it; none where the tree holds no such workflow.
#[must_use]
pub fn held(files: &[(String, String)], whole: &Whole<'_>) -> Vec<Finding> {
    files
        .iter()
        .find(|(path, _)| path == whole.workflow)
        .map_or_default(|(_, text)| held_to(text, whole))
}

/// Returns `called` with its first letter a capital, to open a sentence.
fn opening(called: &str) -> String {
    let mut letters = called.chars();
    letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect())
}

/// The findings of `whole`'s workflow, whose text is `text`, held to its
/// stated form.
#[must_use]
pub fn held_to(text: &str, whole: &Whole<'_>) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let Ok(forms) = parsed::document(whole.forms) else {
        return Vec::new();
    };
    let (called, opened) = (whole.called, opening(whole.called));
    let fix = |what: &str| {
        format!(
            "{what}, as `{}` states it; a change meant there changes that file in the same change.",
            whole.forms_path
        )
    };
    let mut found = Vec::new();
    let mut finding = |line: u32, what: String, how: &str| {
        found.push(Finding::new(LINT, whole.workflow, line, &what, &fix(how)));
    };
    for key in WORKFLOW_KEYS {
        if document.get(key) != forms.get(key) {
            finding(
                1,
                format!(
                    "{opened} holds `{key}` as `{}`, and the stage states `{}`: {}",
                    super::stated::shown(document.get(key)),
                    super::stated::shown(forms.get(key)),
                    whole.why
                ),
                &format!("Hold `{key}` as the stage states it"),
            );
        }
    }
    let held = parsed::jobs(&document);
    let stated = parsed::jobs(&forms);
    for (name, _) in &held {
        if !stated.iter().any(|(id, _)| id == name) {
            finding(
                parsed::line_of_job(text, name),
                format!("{opened} runs the job `{name}`, which the stage does not state"),
                &format!("Take the job `{name}` out"),
            );
        }
    }
    for (name, stated_job) in &stated {
        let Some((_, job)) = held.iter().find(|(id, _)| id == name) else {
            finding(
                1,
                format!("{opened} lacks the stated job `{name}`"),
                &format!("Give the workflow its stated job `{name}`"),
            );
            continue;
        };
        for (what, how) in keys(job, stated_job)
            .into_iter()
            .chain(steps(name, job, stated_job))
        {
            finding(
                parsed::line_of_job(text, name),
                format!("The job `{name}` of {called} {what}"),
                &how,
            );
        }
    }
    found
}
