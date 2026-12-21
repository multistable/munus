// SPDX-License-Identifier: Apache-2.0
//! The copies of CI's images, `.github/workflows/ci-images.yml`, held whole
//! to the form the stage states in `ci_images.yml` ([`super::whole`]): its
//! triggers, a push to `main` and a dispatch, never a pull request nor a
//! schedule; its one job, run on `main` alone, granted to read the
//! repository and to write packages and nothing else; and that job's two
//! steps, the checkout and `.github/ci-images.sh` over
//! `.github/ci-images.txt`, which copies each image whose copy does not read
//! with no login. So the third workflow that may write writes the copies of
//! the list on `main`, and nothing else.

use super::whole::{self, Whole};
use crate::finding::Finding;

/// The workflow that copies CI's images, from the root.
pub const COPIES_WORKFLOW: &str = ".github/workflows/ci-images.yml";

/// The form the stage states for it.
const FORMS: &str = include_str!("ci_images.yml");

/// The workflow, as the stage holds it whole.
const COPIES: Whole<'static> = Whole {
    workflow: COPIES_WORKFLOW,
    forms: FORMS,
    forms_path: "tools/xtask/src/release/guarded/ci_images.yml",
    called: "the workflow that copies CI's images",
    why: "it is started by a push to `main` and by a dispatch alone, and grants nothing beside its job's own",
};

/// The jobs whose form `ci_images.yml` states, by id.
#[must_use]
pub fn names() -> Vec<String> {
    whole::names(FORMS)
}

/// The finding of each part of the workflow that copies CI's images, among
/// `files`, that is not as the stage states it; none where the tree holds no
/// such workflow.
#[must_use]
pub fn held(files: &[(String, String)]) -> Vec<Finding> {
    whole::held(files, &COPIES)
}
