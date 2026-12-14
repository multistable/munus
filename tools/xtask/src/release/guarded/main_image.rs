// SPDX-License-Identifier: Apache-2.0
//! The image of each push to `main`, `.github/workflows/image.yml`, held
//! whole to the form the stage states in `main_image.yml`, never to a list of
//! refused forms: its triggers (a push to `main` alone, so that no pull
//! request builds an image under the workflow's grants), its permissions,
//! concurrency, defaults and environment, exactly; and its jobs, the stated
//! ones and no other, each held as the release's stated jobs are
//! ([`super::stated`]): a job's keys as stated, its steps one by
//! one, a step's `name` free and an action compared up to its `@`. So its one
//! push stays the bytes its own job `image` built twice and compared, to
//! `main-<sha>` alone, refused unless the registry holds that index; and the
//! workflow's grants, to write its package and attest, stay with that job.

use super::stated::{job_names, keys, shown, steps};
use crate::finding::Finding;
use crate::release::{LINT, parsed};

/// The workflow of the image of `main`, from the root.
pub const IMAGE_WORKFLOW: &str = ".github/workflows/image.yml";

/// The form the stage states for it.
const FORMS: &str = include_str!("main_image.yml");

/// Where that form lives, from the root.
const FORMS_PATH: &str = "tools/xtask/src/release/guarded/main_image.yml";

/// The workflow's own keys, each held exactly.
const WORKFLOW_KEYS: [&str; 5] = ["on", "permissions", "concurrency", "defaults", "env"];

/// The jobs whose form `main_image.yml` states, by id.
#[must_use]
pub fn names() -> Vec<String> {
    job_names(FORMS)
}

/// The finding of each part of the image's workflow, among `files`, that is
/// not as the stage states it; none where the tree holds no such workflow.
#[must_use]
pub fn held(files: &[(String, String)]) -> Vec<Finding> {
    files
        .iter()
        .find(|(path, _)| path == IMAGE_WORKFLOW)
        .map_or_default(|(_, text)| held_to(text, FORMS))
}

/// The findings of the image's workflow, whose text is `text`, held to the
/// form `stated`.
fn held_to(text: &str, stated: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let Ok(forms) = parsed::document(stated) else {
        return Vec::new();
    };
    let fix = |what: &str| {
        format!(
            "{what}, as `{FORMS_PATH}` states it; a change meant there changes that file in the same change."
        )
    };
    let mut found = Vec::new();
    let mut finding = |line: u32, what: String, how: &str| {
        found.push(Finding::new(LINT, IMAGE_WORKFLOW, line, &what, &fix(how)));
    };
    for key in WORKFLOW_KEYS {
        if document.get(key) != forms.get(key) {
            finding(
                1,
                format!(
                    "The image's workflow holds `{key}` as `{}`, and the stage states `{}`: it is started by a push to `main` alone, and grants nothing beside its jobs' own",
                    shown(document.get(key)),
                    shown(forms.get(key))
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
                format!(
                    "The image's workflow runs the job `{name}`, which the stage does not state"
                ),
                &format!("Take the job `{name}` out"),
            );
        }
    }
    for (name, stated_job) in &stated {
        let Some((_, job)) = held.iter().find(|(id, _)| id == name) else {
            finding(
                1,
                format!("The image's workflow lacks the stated job `{name}`"),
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
                format!("The job `{name}` of the image's workflow {what}"),
                &how,
            );
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::{FORMS, held, held_to, names};

    /// The messages of the findings of `text` against the stated form.
    fn said(text: &str) -> Vec<String> {
        held_to(text, FORMS)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    /// The stated form passes as it is; started by a pull request, granting a
    /// write at its top, running a job more, or pushing without the check of
    /// the registry's digest, it is refused, naming what moved.
    ///
    /// Scenario: the stated form itself; then the same with `pull_request`
    /// beside `push`; with `permissions: write-all` at its top; with a job
    /// `extra` beside the stated ones; and with the push's step running
    /// `skopeo copy` but not the check of the registry's index.
    ///
    /// Expected behavior:
    /// - the stated form gives no finding, and its jobs are `build`, `image`
    ///   and `publish`;
    /// - the pull request names `on`; the write names `permissions`; the job
    ///   more names `extra`; the push names the step of `publish` that is not
    ///   stated.
    #[test]
    fn the_image_of_main_is_held_to_its_stated_form() {
        let pulled = FORMS.replace("on:\n  push:\n", "on:\n  pull_request:\n  push:\n");
        let granted = FORMS.replace("permissions: {}\n", "permissions: write-all\n");
        let extra = format!(
            "{FORMS}\n  extra:\n    runs-on: ubuntu-24.04\n    steps:\n      - run: make\n"
        );
        let unchecked = FORMS.replace(
            "          skopeo inspect --raw --authfile \"$HOME/.docker/config.json\" \"docker://$name:main-$REVISION\" | python3 -I packaging/package.py image-pushed --index \"$index\"\n",
            "",
        );

        assert_eq!(said(FORMS), Vec::<String>::new());
        assert_eq!(names(), ["build", "image", "publish"]);
        assert!(
            said(&pulled).iter().any(|said| said.contains("holds `on`")),
            "{:?}",
            said(&pulled)
        );
        assert!(
            said(&granted)
                .iter()
                .any(|said| said.contains("holds `permissions`"))
        );
        assert!(
            said(&extra)
                .iter()
                .any(|said| said.contains("runs the job `extra`"))
        );
        assert!(
            said(&unchecked)
                .iter()
                .any(|said| said.contains("The job `publish`")),
            "{:?}",
            said(&unchecked)
        );
        assert_eq!(
            held(&[(".github/workflows/ci.yml".to_owned(), pulled)]).len(),
            0
        );
    }
}
