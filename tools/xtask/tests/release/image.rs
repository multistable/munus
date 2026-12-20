// SPDX-License-Identifier: Apache-2.0
//! The container image, as the stage holds it on the tree's own workflows:
//! built twice from the release's archives alone and compared, pushed only
//! behind the gate and the signed approval, and refused unless the registry
//! holds the signed index; and the image of `main` started by a push to
//! `main` alone.

use crate::forms::{in_job, planted};
use crate::{found, tree};

/// The workflow of the image of `main`, as the tree holds it.
pub(crate) const IMAGE: (&str, &str) = (
    "/r/.github/workflows/image.yml",
    include_str!("../../../../.github/workflows/image.yml"),
);

/// Whether some finding of `lines` holds every one of `words`: of the
/// image's findings, and of the copies' (`copies.rs`).
pub(crate) fn holds(lines: &[String], words: &[&str]) -> bool {
    lines
        .iter()
        .any(|line| words.iter().all(|word| line.contains(word)))
}

/// The image is built twice from the release's archives alone, and the two
/// builds compared: a build without the comparison, or from a program the
/// job builds itself in place of the archives the sums name, is a finding.
///
/// Scenario: the tree's release workflow with the job `image`'s comparison
/// of its two builds taken out; then with its context written from a
/// program it builds with cargo, in place of the downloaded archives.
///
/// Expected behavior:
/// - each gives a finding at the job `image` that names a step the stage
///   states otherwise.
#[test]
fn the_image_is_built_twice_from_the_archives_alone_and_compared() {
    let uncompared = found(&planted(&in_job(
        "image",
        "          diff -r image-1 image-2\n",
        "",
    )));
    let rebuilt = found(&planted(&in_job(
        "image",
        "          python3 -I packaging/package.py image-context --archives archives --out context\n",
        "          cargo build --release --locked -p munus\n          python3 -I packaging/package.py image-context --archives target --out context\n",
    )));

    assert!(
        holds(&uncompared, &["The job `image`", "the stage states"]),
        "{uncompared:?}"
    );
    assert!(
        holds(&rebuilt, &["The job `image`", "the stage states"]),
        "{rebuilt:?}"
    );
}

/// The image is pushed only behind the gate: a `publish-image` whose gate is
/// taken out, or that pushes before the signed approval is checked, is a
/// finding.
///
/// Scenario: the tree's release workflow with `publish-image`'s step that
/// runs `packaging/gate.py` taken out; then with its push moved before the
/// approval's check.
///
/// Expected behavior:
/// - the first gives a finding at `publish-image` that holds ``does not run
///   `packaging/gate.py` ``;
/// - the second gives a finding at `publish-image` that holds `does not check
///   the signed approval`.
#[test]
fn the_image_is_pushed_only_behind_the_gate_and_the_signed_approval() {
    let gate = "      - name: Refuse unless the environment `release` is a gate\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run: python3 -I packaging/gate.py\n";
    let ungated = found(&planted(&in_job("publish-image", gate, "")));
    let approval = "      - name: Check the signed approval, and what this job pushes against the signed sums\n        env:\n          APPROVAL: ${{ inputs.approval }}\n          EXPIRES: ${{ inputs.expires }}\n        run: |\n          shopt -s nullglob\n          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload image/*\n";
    let early = found(&planted(&in_job("publish-image", approval, "")));

    assert!(
        holds(
            &ungated,
            &[
                "The job `publish-image`",
                "does not run `packaging/gate.py`"
            ]
        ),
        "{ungated:?}"
    );
    assert!(
        holds(
            &early,
            &[
                "The job `publish-image`",
                "does not check the signed approval"
            ]
        ),
        "{early:?}"
    );
}

/// The push is refused unless the registry holds the index the sums name: a
/// `publish-image` that pushes and does not read the registry's index back
/// through `package.py image-pushed` is a finding.
///
/// Scenario: the tree's release workflow with the line of `publish-image`'s
/// push that reads the registry's index back taken out.
///
/// Expected behavior:
/// - a finding at `publish-image` names its push as a step the stage states
///   otherwise.
#[test]
fn a_push_is_refused_unless_the_registry_holds_the_signed_index() {
    let unchecked = found(&planted(&in_job(
        "publish-image",
        "          skopeo inspect --raw --authfile \"$HOME/.docker/config.json\" \"docker://$name:$VERSION\" | python3 -I packaging/package.py image-pushed --index \"$index\"\n",
        "",
    )));

    assert!(
        holds(&unchecked, &["The job `publish-image`", "the stage states"]),
        "{unchecked:?}"
    );
}

/// The image of `main` is started by a push to `main` alone: started by a
/// pull request too, its workflow is a finding.
///
/// Scenario: the tree with `.github/workflows/image.yml` started by
/// `pull_request` beside `push`.
///
/// Expected behavior:
/// - a finding at that workflow holds ``holds `on` ``.
#[test]
fn the_image_of_main_is_started_by_a_push_to_main_alone() {
    let pulled = IMAGE
        .1
        .replace("on:\n  push:\n", "on:\n  pull_request:\n  push:\n");
    let found = found(&tree().with_file(IMAGE.0, &pulled));

    assert!(
        holds(
            &found,
            &["[release] .github/workflows/image.yml:1", "holds `on`"]
        ),
        "{found:?}"
    );
}

/// An attestation pushed beside the image follows a login to its registry
/// in Docker's own file, the one `actions/attest` reads: the tree's
/// workflows, each with its login in skopeo's own file, as the first run of
/// the image of `main` had it, are findings in both.
///
/// Scenario: the tree with the login of `publish-image` written without
/// `--authfile "$HOME/.docker/config.json"`; then the tree with the login of
/// `.github/workflows/image.yml` written so.
///
/// Expected behavior:
/// - each gives a finding at its workflow's job that holds ``to `ghcr.io`
///   with no login to `ghcr.io` before it``, beside the stated form's own.
#[test]
fn an_attestation_pushed_to_the_registry_follows_a_login_in_docker_s_file() {
    let login = "skopeo login --authfile \"$HOME/.docker/config.json\" ghcr.io";
    let release = found(&planted(&in_job(
        "publish-image",
        login,
        "skopeo login ghcr.io",
    )));
    let main = found(&tree().with_file(IMAGE.0, &IMAGE.1.replace(login, "skopeo login ghcr.io")));
    let missing = "to `ghcr.io` with no login to `ghcr.io` before it";

    assert!(
        holds(
            &release,
            &[
                "[release] .github/workflows/release.yml:",
                "The job `publish-image`",
                missing
            ]
        ),
        "{release:?}"
    );
    assert!(
        holds(
            &main,
            &[
                "[release] .github/workflows/image.yml:",
                "The job `publish`",
                missing
            ]
        ),
        "{main:?}"
    );
}
