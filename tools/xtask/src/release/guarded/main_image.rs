// SPDX-License-Identifier: Apache-2.0
//! The image of each push to `main`, `.github/workflows/image.yml`, held
//! whole to the form the stage states in `main_image.yml`, never to a list of
//! refused forms: its triggers (a push to `main` alone, so that no pull
//! request builds an image under the workflow's grants), its permissions,
//! concurrency, defaults and environment, exactly; and its jobs, the stated
//! ones and no other, each step by step ([`super::whole`]). So its one
//! push stays the bytes its own job `image` built twice and compared, to
//! `main-<sha>` alone, refused unless the registry holds that index; and the
//! workflow's grants, to write its package and attest, stay with that job.

use super::whole::{self, Whole};
use crate::finding::Finding;

/// The workflow of the image of `main`, from the root.
pub const IMAGE_WORKFLOW: &str = ".github/workflows/image.yml";

/// The form the stage states for it.
const FORMS: &str = include_str!("main_image.yml");

/// The image's workflow, as the stage holds it whole.
const IMAGE: Whole<'static> = Whole {
    workflow: IMAGE_WORKFLOW,
    forms: FORMS,
    forms_path: "tools/xtask/src/release/guarded/main_image.yml",
    called: "the image's workflow",
    why: "it is started by a push to `main` alone, and grants nothing beside its jobs' own",
};

/// The jobs whose form `main_image.yml` states, by id.
#[must_use]
pub fn names() -> Vec<String> {
    whole::names(FORMS)
}

/// The finding of each part of the image's workflow, among `files`, that is
/// not as the stage states it; none where the tree holds no such workflow.
#[must_use]
pub fn held(files: &[(String, String)]) -> Vec<Finding> {
    whole::held(files, &IMAGE)
}

#[cfg(test)]
mod tests {
    use super::{FORMS, IMAGE, held, names, whole};

    /// The messages of the findings of `text` against the stated form.
    fn said(text: &str) -> Vec<String> {
        whole::held_to(text, &IMAGE)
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
