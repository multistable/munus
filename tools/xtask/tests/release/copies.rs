// SPDX-License-Identifier: Apache-2.0
//! The workflow that copies CI's images, `.github/workflows/ci-images.yml`,
//! as the stage holds it on the tree: the third workflow that may write,
//! held whole, so that each way of loosening it is a finding, and its grant
//! admitted for it alone.

use crate::{found, tree};

/// The workflow that copies CI's images, as the tree holds it.
pub(crate) const COPIES: (&str, &str) = (
    "/r/.github/workflows/ci-images.yml",
    include_str!("../../../../.github/workflows/ci-images.yml"),
);

/// The findings of the tree with the copies' workflow `old` replaced by
/// `new`, once.
fn planted(old: &str, new: &str) -> Vec<String> {
    assert_eq!(COPIES.1.matches(old).count(), 1, "{old}");
    found(&tree().with_file(COPIES.0, &COPIES.1.replacen(old, new, 1)))
}

/// Whether some finding of `lines` holds every one of `words`.
fn holds(lines: &[String], words: &[&str]) -> bool {
    lines
        .iter()
        .any(|line| words.iter().all(|word| line.contains(word)))
}

/// The copies' workflow is held whole: no other trigger, no grant beyond
/// its job's two, no job but its one, no step but its two, and its job run on
/// `main` alone.
///
/// Scenario: the tree's copies' workflow with one change at a time: started
/// by a pull request too; on a schedule too; granting a write at its top;
/// its job granted `id-token: write` beside its two; its job's `if:` taken
/// out; a second job; a step after its two; and the script given another
/// list.
///
/// Expected behavior:
/// - the pull request and the schedule each give a finding at line 1 that
///   holds ``holds `on` ``;
/// - the write at its top, one that holds ``holds `permissions` ``;
/// - the third grant, one at the job `copy` that holds
///   ``holds `permissions` ``;
/// - the `if:` taken out, one at the job `copy` that holds ``holds `if` ``;
/// - the second job, one that holds ``runs the job `extra` ``;
/// - the step after, one that holds ``runs a step that the stage does not
///   state``;
/// - the other list, one that names step 2 of `copy`.
#[test]
fn each_way_of_loosening_the_copies_of_ci_s_images_is_a_finding() {
    let at_top = "[release] .github/workflows/ci-images.yml:1";
    let at_job = "The job `copy` of the workflow that copies CI's images";
    let pulled = planted("on:\n  push:\n", "on:\n  pull_request:\n  push:\n");
    let scheduled = planted(
        "  workflow_dispatch:\n",
        "  workflow_dispatch:\n  schedule:\n    - cron: '0 0 * * *'\n",
    );
    let top = planted("permissions: {}\n", "permissions: write-all\n");
    let granted = planted(
        "      packages: write # to push each copy to the organisation's packages\n",
        "      packages: write\n      id-token: write\n",
    );
    let anywhere = planted("    if: github.ref == 'refs/heads/main'\n", "");
    let extra = planted(
        "jobs:\n",
        "jobs:\n  extra:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    permissions:\n      contents: read\n    steps:\n      - run: make\n",
    );
    let stepped = planted(
        "        run: bash .github/ci-images.sh .github/ci-images.txt\n",
        "        run: bash .github/ci-images.sh .github/ci-images.txt\n      - run: make\n",
    );
    let other = planted(
        "        run: bash .github/ci-images.sh .github/ci-images.txt\n",
        "        run: bash .github/ci-images.sh .github/other.txt\n",
    );

    assert!(holds(&pulled, &[at_top, "holds `on`"]), "{pulled:?}");
    assert!(holds(&scheduled, &[at_top, "holds `on`"]), "{scheduled:?}");
    assert!(holds(&top, &[at_top, "holds `permissions`"]), "{top:?}");
    assert!(
        holds(&granted, &[at_job, "holds `permissions`"]),
        "{granted:?}"
    );
    assert!(holds(&anywhere, &[at_job, "holds `if`"]), "{anywhere:?}");
    assert!(holds(&extra, &["runs the job `extra`"]), "{extra:?}");
    assert!(
        holds(
            &stepped,
            &[at_job, "runs a step that the stage does not state"]
        ),
        "{stepped:?}"
    );
    assert!(holds(&other, &[at_job, "step 2"]), "{other:?}");
}

/// The grant to write packages is admitted to the copies' job in its own
/// workflow alone: the same job in another workflow is refused its grants.
///
/// Scenario: the tree with `.github/workflows/other.yml`, the copies'
/// workflow word for word.
///
/// Expected behavior:
/// - a finding at that workflow says its job `copy` states its
///   `permissions` otherwise than as a mapping of `read` or `none`.
#[test]
fn the_grant_to_write_packages_is_admitted_in_the_copies_workflow_alone() {
    let found = found(&tree().with_file("/r/.github/workflows/other.yml", COPIES.1));

    assert!(
        holds(
            &found,
            &[
                "[release] .github/workflows/other.yml:",
                "The job `copy` of `.github/workflows/other.yml` states its `permissions` otherwise than as a mapping of `read` or `none`"
            ]
        ),
        "{found:?}"
    );
}
