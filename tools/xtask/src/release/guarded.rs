// SPDX-License-Identifier: Apache-2.0
//! The steps that guard each upload, held to one exact form. In each
//! publishing job the signed approval's step runs `approval.py gate` over the
//! run's downloaded digests and the files that job uploads, with no `if:`,
//! nothing that lets its failure through, and no other line but
//! `shopt -s nullglob`; between it and the upload stand only the image's
//! check, in its own exact form, and a credential (crates.io's, or the release App's token), which is
//! therefore minted after the approval. The job `approval` checks a run that
//! publishes without `--report`. Nothing uploads outside the publishing
//! jobs. `digests` writes `SHA256SUMS` from the artefacts the run made.
//! `boms` builds its bills twice and compares them, then holds the
//! notices to them; `chooser` makes its bill steady; `publish-npm` checks
//! that its npm can publish by trusted publishing before it publishes. [`stated`] holds the jobs that
//! hold a credential or the sums step by step to the forms the stage
//! states, [`reach`] that every job a stated job reads is stated too,
//! [`subjects`] that a job that downloads the bundles downloads what they
//! attest,
//! [`sums`] that the sums are uploaded once, [`configured`] what
//! configures a credentialed job from beyond `packaging/` and `.github/`,
//! [`main_image`] the workflow of the image of each push to `main`, and
//! [`ci_images`] that of the copies of CI's images, each whole ([`whole`]),
//! and [`login`] that an attestation pushed to a registry follows a login
//! to it in Docker's own file, in every workflow.

pub mod ci_images;
pub mod configured;
pub mod login;
pub mod main_image;
pub mod minted;
pub mod reach;
pub mod stated;
pub mod subjects;
pub mod sums;
pub mod whole;

use serde_json::Value;

use crate::finding::Finding;
use crate::release::publishing::CHAIN;
use crate::release::{LINT, WORKFLOW, parsed};

/// The signed approval's check over the run's downloaded digests, as its line
/// opens.
const APPROVAL: &str = "python3 -I packaging/approval.py gate --sums sums/SHA256SUMS";

/// The image's check, as its one line is.
const IMAGE: &str = "python3 -I packaging/package.py image-digest";

/// The line that may stand beside the approval's: an upload's glob that
/// matches nothing names nothing.
const NULLGLOB: &str = "shopt -s nullglob";

/// The actions that mint a credential: crates.io's, and the release App's
/// token.
const CREDENTIALS: [&str; 2] = [
    "rust-lang/crates-io-auth-action@",
    "actions/create-github-app-token@",
];

/// `PyPI`'s publishing action.
const PYPI_ACTION: &str = "pypa/gh-action-pypi-publish@";

/// The commit's time, from which the bills are dated.
const EPOCH: &str = "export SOURCE_DATE_EPOCH=\"$(git log -1 --format=%ct)\"";

/// Each publishing job, how its upload is known (an executed line that holds
/// the text, or the action it uses), and the files it uploads, as the
/// approval's `--upload` names them.
const UPLOADS: [(&str, &str, &str); 5] = [
    ("publish-npm", "npm publish", "artefacts/*.tgz"),
    ("publish-crates", "cargo publish", "attested/*.crate"),
    ("publish-pypi", PYPI_ACTION, "dists/*.whl dists/*.tar.gz"),
    ("publish-image", "skopeo copy", "image/*"),
    (
        "publish-github",
        "gh release create",
        "artefacts/*.tar.gz artefacts/*.whl artefacts/*.tgz artefacts/*.crate artefacts/*-third-party-notices.txt artefacts/*.cdx.json",
    ),
];

/// What uploads to a registry or a release, wherever it runs.
const UPLOADING: [&str; 13] = [
    "skopeo copy",
    "docker push",
    "docker buildx build --push",
    "--output type=registry",
    "cargo publish",
    "npm publish",
    "npm stage publish",
    "uv publish",
    "twine upload",
    "gh release create",
    "gh release upload",
    "gh release edit",
    PYPI_ACTION,
];

/// Whether a step is the upload that `marker` names.
fn uploads(step: &Value, marker: &str) -> bool {
    parsed::executed(step)
        .iter()
        .any(|line| line.contains(marker) && !line.contains("--dry-run"))
        || uses(step, marker)
}

/// Whether a step uses the action that `prefix` names.
fn uses(step: &Value, prefix: &str) -> bool {
    step.get("uses")
        .and_then(Value::as_str)
        .is_some_and(|uses| uses.starts_with(prefix))
}

/// Whether a step runs `command` in its exact form: no `if:`, no
/// `continue-on-error`, the command's line once, and no other line but
/// `shopt -s nullglob`.
fn exactly(step: &Value, command: &str) -> bool {
    let lines = parsed::executed(step);
    step.get("if").is_none()
        && step.get("continue-on-error").is_none()
        && lines.iter().filter(|line| **line == command).count() == 1
        && lines
            .iter()
            .all(|line| *line == command || *line == NULLGLOB)
}

/// Whether a step downloads the run's digests to `sums`.
fn downloads_digests(step: &Value) -> bool {
    uses(step, "actions/download-artifact@")
        && step.pointer("/with/name").and_then(Value::as_str) == Some("digests")
        && step.pointer("/with/path").and_then(Value::as_str) == Some("sums")
}

/// Whether the job runs each of `texts` in executed lines, in that order.
fn ordered(job: Option<&Value>, texts: &[&str]) -> bool {
    job.is_some_and(|job| {
        let places: Vec<Option<(usize, usize)>> = texts
            .iter()
            .map(|text| parsed::position(job, text))
            .collect();
        places.iter().all(Option::is_some)
            && places
                .windows(2)
                .all(|pair| matches!(pair, [Some(first), Some(then)] if first < then))
    })
}

/// The steps each job must run, in order, with what is wrong without them
/// and how to mend it.
const REQUIRED: [(&str, &[&str], &str, &str); 4] = [
    (
        "digests",
        &["(cd artefacts && sha256sum -- *) > SHA256SUMS"],
        "does not write `SHA256SUMS` from the artefacts this run made",
        "Write it with `(cd artefacts && sha256sum -- *) > SHA256SUMS`, over the artefacts the run downloaded.",
    ),
    (
        "boms",
        &[
            EPOCH,
            "package.py boms --out out",
            "package.py boms --out again",
            "diff -r out again",
            "package.py notices-cover",
        ],
        "does not build the bills twice from the commit's time and compare them, then hold the notices to them",
        "Set `SOURCE_DATE_EPOCH` from `git log -1 --format=%ct`, run `package.py boms --out out` and `--out again`, `diff -r out again`, then `package.py notices-cover`.",
    ),
    (
        "chooser",
        &[EPOCH, "package.py steady-bom", "cmp "],
        "does not make its bill of materials the same bytes on every run of the commit, and compare a second",
        "Set `SOURCE_DATE_EPOCH` from the commit, run `package.py steady-bom` over two bills that `npm sbom` wrote, then `cmp` them.",
    ),
    (
        "publish-npm",
        &["package.py npm-can-publish", "npm publish"],
        "does not check that its npm can publish by trusted publishing before it publishes",
        "Run `python3 -I packaging/package.py npm-can-publish \"$(npm --version)\"` before publishing.",
    ),
];

/// Whether a job's `steps` download the run's digests and run `command`, the
/// approval's check, in its exact form, with only the image's check or
/// a credential (crates.io's, or the App's token) between it and the upload that `marker` names;
/// and whether a credential is minted before that check.
fn approved(steps: &[Value], marker: &str, command: &str) -> (bool, bool) {
    let upload = steps.iter().position(|step| uploads(step, marker));
    let approval = steps.iter().position(|step| exactly(step, command));
    let between = match (approval, upload) {
        (Some(approval), Some(upload)) if approval < upload => steps.get(approval + 1..upload),
        _ => None,
    };
    let admitted = between.is_some_and(|between| {
        between.iter().all(|step| {
            exactly(step, IMAGE) || CREDENTIALS.iter().any(|credential| uses(step, credential))
        })
    }) && steps.iter().any(downloads_digests);
    let early = steps
        .iter()
        .position(|step| CREDENTIALS.iter().any(|credential| uses(step, credential)))
        .is_some_and(|credential| approval.is_none_or(|approval| credential < approval));
    (admitted, early)
}

/// The finding of each rule of the guarded steps that the workflow's `text`
/// breaks. A text with no jobs holds no rule here.
#[must_use]
pub fn guarded(text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let jobs = parsed::jobs(&document);
    if jobs.is_empty() {
        return Vec::new();
    }
    let job = |name: &str| jobs.iter().find(|(id, _)| *id == name).map(|(_, job)| *job);
    let mut found = Vec::new();
    let mut finding = |name: &str, what: &str, fix: &str| {
        found.push(Finding::new(
            LINT,
            WORKFLOW,
            parsed::line_of_job(text, name),
            &format!("The job `{name}` {what}"),
            fix,
        ));
    };
    for (name, marker, files) in UPLOADS {
        let command = format!("{APPROVAL} --upload {files}");
        let (admitted, early) =
            approved(job(name).map_or(&[][..], parsed::steps), marker, &command);
        if !admitted {
            finding(
                name,
                "does not check the signed approval, over the run's downloaded digests and the files it uploads, with no `if:` and nothing that lets its failure through, before its upload",
                &format!(
                    "Download the artefact `digests` to `sums`, and run `{command}` in a step of its own, with no other line but `{NULLGLOB}`; between it and the upload, only the image's check or a credential: crates.io's, or the release App's token."
                ),
            );
        }
        if early {
            finding(
                name,
                "mints its credential before the signed approval is checked",
                "Mint the credential in a step after the approval's check.",
            );
        }
    }
    let approving = job("approval").map_or(&[][..], parsed::steps);
    let checks = approving.iter().any(|step| {
        step.get("if").is_none()
            && step.get("continue-on-error").is_none()
            && parsed::executed(step).contains(&APPROVAL)
    });
    if !checks || !approving.iter().any(downloads_digests) {
        finding(
            "approval",
            "does not check, in a run that publishes, the signed approval over the run's downloaded digests",
            &format!(
                "Download `digests` to `sums`, and run `{APPROVAL}` alone on its line when `publish` is ticked; `--report` only when it is not."
            ),
        );
    }
    for (name, job) in &jobs {
        let uploading = parsed::steps(job)
            .iter()
            .any(|step| UPLOADING.iter().any(|marker| uploads(step, marker)));
        if uploading && !CHAIN.contains(name) {
            finding(
                name,
                "uploads to a registry or a release, and only the publishing jobs upload",
                &format!(
                    "Upload from one of {}, which the signed approval guards.",
                    CHAIN.join(", ")
                ),
            );
        }
    }
    for (name, texts, what, fix) in REQUIRED {
        if !ordered(job(name), texts) {
            finding(name, what, fix);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::guarded;

    const APPROVE: &str = "      - run: |\n          shopt -s nullglob\n          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload FILES\n";
    const DIGESTS: &str = "      - uses: actions/download-artifact@abc\n        with:\n          name: digests\n          path: sums\n";
    const LINE: &str =
        "python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload attested/*.crate";

    fn approve(files: &str) -> String {
        format!("{DIGESTS}{}", APPROVE.replace("FILES", files))
    }

    fn jobs() -> String {
        let epoch = "          export SOURCE_DATE_EPOCH=\"$(git log -1 --format=%ct)\"\n";
        format!(
            "jobs:\n  approval:\n    steps:\n{DIGESTS}      - run: |\n          if [ \"$PUBLISH\" = true ]; then\n            python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n          else\n            python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --report\n          fi\n  boms:\n    steps:\n      - run: |\n{epoch}          python3 -I packaging/package.py boms --out out\n          python3 -I packaging/package.py boms --out again\n          diff -r out again\n          python3 -I packaging/package.py notices-cover --notices n --boms out\n  chooser:\n    steps:\n      - run: |\n{epoch}          python3 -I packaging/package.py steady-bom a b\n          cmp a b\n  digests:\n    steps:\n      - run: (cd artefacts && sha256sum -- *) > SHA256SUMS\n  attest:\n    steps:\n      - run: sign\n  publish-crates:\n    steps:\n{}      - uses: rust-lang/crates-io-auth-action@abc\n      - run: cargo publish --locked --no-verify\n  publish-pypi:\n    steps:\n{}      - run: python3 -I packaging/package.py image-digest\n      - uses: pypa/gh-action-pypi-publish@abc\n  publish-npm:\n    steps:\n{}      - run: |\n          python3 -I packaging/package.py npm-can-publish \"$(npm --version)\"\n          npm publish --provenance x.tgz\n  publish-image:\n    steps:\n{}      - run: skopeo copy --all oci-archive:image/a.tar docker://ghcr.io/a/b:1\n  publish-github:\n    steps:\n{}      - run: gh release create v1 --draft\n",
            approve("attested/*.crate"),
            approve("dists/*.whl dists/*.tar.gz"),
            approve("artefacts/*.tgz"),
            approve("image/*"),
            approve(
                "artefacts/*.tar.gz artefacts/*.whl artefacts/*.tgz artefacts/*.crate artefacts/*-third-party-notices.txt artefacts/*.cdx.json"
            ),
        )
    }

    fn refused(text: &str, words: &str) -> bool {
        guarded(text)
            .iter()
            .any(|finding| finding.message.contains(words))
    }

    const CRATES: &str = "The job `publish-crates` does not check the signed approval";

    /// The rule on guarded steps passes a workflow with each guarded step in
    /// its one form.
    ///
    /// Scenario: a workflow whose five publishing jobs each download the run's
    /// digests to `sums` and check the signed approval over them and the files
    /// the job uploads, in a step of its own, with only the image's check or
    /// crates.io's credential between it and the upload; whose `approval`
    /// checks without `--report` in a run that publishes; whose `boms` builds
    /// the bills twice from the commit's time, compares them and holds the
    /// notices to them; whose `chooser` makes its bill steady and compares a
    /// second; whose `digests` writes `SHA256SUMS` over the artefacts; and
    /// whose `publish-npm` checks that its npm can publish by trusted
    /// publishing before it publishes.
    ///
    /// Expected behavior:
    /// - the workflow gives no finding, the whole list empty.
    #[test]
    fn the_guarded_steps_in_their_one_form_pass() {
        assert_eq!(
            guarded(&jobs())
                .into_iter()
                .map(|finding| finding.message)
                .collect::<Vec<_>>(),
            Vec::<String>::new()
        );
    }

    /// The rule on guarded steps finds an approval guarded, or its failure
    /// swallowed, in each form.
    ///
    /// Scenario: the workflow with `publish-crates`' approval line in turn
    /// followed by `|| true`, `|| :`, `|| exit 0`, `|| echo`, `; true`, `| tee`
    /// or `&`, preceded by `set +e`, or put inside `if false`; what varies is
    /// the form. And copies in which the approval steps of `publish-crates` and
    /// `publish-pypi` carry `if: ${{ false }}`, or `continue-on-error: true`.
    ///
    /// Expected behavior:
    /// - for each of the nine forms, a finding holds
    ///   ``The job `publish-crates` does not check the signed approval``;
    /// - with the steps under `if:`, a finding holds the same words;
    /// - with the steps under `continue-on-error`, a finding holds the same
    ///   words.
    #[test]
    fn an_approval_guarded_or_swallowed_in_each_form_is_found() {
        for form in [
            format!("{LINE} || true"),
            format!("{LINE} || :"),
            format!("{LINE} || exit 0"),
            format!("{LINE} || echo approval skipped"),
            format!("{LINE}; true"),
            format!("set +e\n          {LINE}"),
            format!("if false; then {LINE}; fi"),
            format!("{LINE} | tee out"),
            format!("{LINE} &"),
        ] {
            assert!(refused(&jobs().replacen(LINE, &form, 1), CRATES), "{form}");
        }
        let skipped = jobs().replacen(
            "      - run: |\n          shopt -s nullglob\n",
            "      - if: ${{ false }}\n        run: |\n          shopt -s nullglob\n",
            2,
        );
        assert!(refused(&skipped, CRATES));
        let let_through = jobs().replacen(
            "      - run: |\n          shopt -s nullglob\n",
            "      - continue-on-error: true\n        run: |\n          shopt -s nullglob\n",
            2,
        );
        assert!(refused(&let_through, CRATES));
    }

    /// The rule on guarded steps finds an approval over other sums, or over
    /// other files than the job uploads.
    ///
    /// Scenario: the workflow with `publish-crates`' approval over a committed
    /// sums file; with no `--upload`; with its upload under another folder;
    /// with the digests' download taken out of `approval` and `publish-crates`;
    /// and with `publish-crates` downloading another artefact than `digests`,
    /// or the digests to another folder than `sums`.
    ///
    /// Expected behavior:
    /// - each of the six gives a finding that holds
    ///   ``The job `publish-crates` does not check the signed approval``.
    #[test]
    fn an_approval_over_other_sums_or_other_files_is_found() {
        let committed = jobs().replacen(
            LINE,
            &LINE.replace("sums/SHA256SUMS", "packaging/sums.txt"),
            1,
        );
        assert!(refused(&committed, CRATES));
        let nothing = jobs().replacen(LINE, &LINE.replace(" --upload attested/*.crate", ""), 1);
        assert!(refused(&nothing, CRATES));
        let elsewhere = jobs().replacen(LINE, &LINE.replace("attested/", "other/"), 1);
        assert!(refused(&elsewhere, CRATES));
        let undownloaded = jobs().replacen(DIGESTS, "", 2);
        assert!(refused(&undownloaded, CRATES));
        for (from, to) in [
            ("name: digests", "name: crates"),
            ("path: sums", "path: other"),
        ] {
            let crates = format!("{DIGESTS}{}", APPROVE.replace("FILES", "attested/*.crate"));
            let planted = jobs().replacen(&crates, &crates.replacen(from, to, 1), 1);
            assert!(refused(&planted, CRATES), "{to}");
        }
    }

    /// The rule on guarded steps finds the image's check guarded, or with its
    /// failure swallowed.
    ///
    /// Scenario: the workflow with `publish-pypi`'s check of the action's image
    /// followed by `|| echo stale image`, or by `; true`; and with the check
    /// under `if: ${{ false }}`.
    ///
    /// Expected behavior:
    /// - each of the two swallowed forms gives a finding that holds
    ///   ``The job `publish-pypi` does not check the signed approval``;
    /// - with the check under `if:`, a finding holds the same words.
    #[test]
    fn the_image_check_guarded_or_swallowed_is_found() {
        let image = "      - run: python3 -I packaging/package.py image-digest\n";
        for form in [
            "python3 -I packaging/package.py image-digest || echo stale image",
            "python3 -I packaging/package.py image-digest; true",
        ] {
            let planted = jobs().replace(image, &format!("      - run: {form}\n"));
            assert!(
                refused(
                    &planted,
                    "The job `publish-pypi` does not check the signed approval"
                ),
                "{form}"
            );
        }
        let skipped = jobs().replace(
            image,
            "      - if: ${{ false }}\n        run: python3 -I packaging/package.py image-digest\n",
        );
        assert!(refused(
            &skipped,
            "The job `publish-pypi` does not check the signed approval"
        ));
    }

    /// The rule on guarded steps finds crates.io's credential minted before the
    /// approval.
    ///
    /// Scenario: the workflow with crates.io's credential minted in the step
    /// before `publish-crates`' approval, not after it.
    ///
    /// Expected behavior:
    /// - a finding holds
    ///   ``The job `publish-crates` mints its credential before``.
    #[test]
    fn crates_io_s_credential_before_the_approval_is_found() {
        let credential = "      - uses: rust-lang/crates-io-auth-action@abc\n";
        let approval = APPROVE.replace("FILES", "attested/*.crate");
        let early = jobs().replacen(
            &format!("{approval}{credential}"),
            &format!("{credential}{approval}"),
            1,
        );
        assert!(refused(
            &early,
            "The job `publish-crates` mints its credential before"
        ));
    }

    /// The rule on guarded steps finds a job `approval` that only reports.
    ///
    /// Scenario: the workflow whose job `approval` runs the gate with
    /// `--report` in the branch for a run that publishes too.
    ///
    /// Expected behavior:
    /// - a finding holds ``The job `approval` does not check``.
    #[test]
    fn an_approval_job_that_only_reports_is_found() {
        let report_only = jobs().replace(
            "gate --sums sums/SHA256SUMS\n          else\n",
            "gate --sums sums/SHA256SUMS --report\n          else\n",
        );
        assert!(refused(&report_only, "The job `approval` does not check"));
    }

    /// The rule on guarded steps finds an upload outside the publishing jobs.
    ///
    /// Scenario: the workflow with `PyPI`'s action used in `attest`; and with a
    /// fifth job, `publish-extra`, that uploads with `uv publish`.
    ///
    /// Expected behavior:
    /// - `attest` gives a finding that holds ``The job `attest` uploads``;
    /// - the fifth job gives a finding that holds
    ///   ``The job `publish-extra` uploads``.
    #[test]
    fn an_upload_outside_the_publishing_jobs_is_found() {
        let attest = jobs().replace(
            "      - run: sign\n",
            "      - run: sign\n      - uses: pypa/gh-action-pypi-publish@abc\n",
        );
        assert!(refused(&attest, "The job `attest` uploads"));
        let fifth = format!(
            "{}  publish-extra:\n    steps:\n      - run: uv publish --trusted-publishing always x/*.whl\n",
            jobs()
        );
        assert!(refused(&fifth, "The job `publish-extra` uploads"));
    }

    /// The rule on guarded steps finds a workflow without the bills built
    /// twice, the notices held to them, the sums written from the artefacts, or
    /// npm's version checked.
    ///
    /// Scenario: the workflow with one line taken out at a time: `boms`'
    /// `diff -r` of its two sets of bills, its `notices-cover`, `chooser`'s
    /// `cmp`, `digests`' line that writes `SHA256SUMS`, and `publish-npm`'s
    /// check that its npm can publish; what varies is the line. And, apart,
    /// `boms` without its setting of `SOURCE_DATE_EPOCH`.
    ///
    /// Expected behavior:
    /// - without the `diff -r` or the `notices-cover`, a finding holds
    ///   ``The job `boms` does not build``;
    /// - without the `cmp`, a finding holds
    ///   ``The job `chooser` does not make``;
    /// - without the sums' line, a finding holds
    ///   ``The job `digests` does not write``;
    /// - without npm's check, a finding holds
    ///   ``The job `publish-npm` does not check that its npm can publish``;
    /// - without the commit's time, a finding holds
    ///   ``The job `boms` does not build``.
    #[test]
    fn the_bills_twice_the_notices_and_npm_s_version_are_held() {
        for (gone, words) in [
            (
                "          diff -r out again\n",
                "The job `boms` does not build",
            ),
            (
                "          python3 -I packaging/package.py notices-cover --notices n --boms out\n",
                "The job `boms` does not build",
            ),
            ("          cmp a b\n", "The job `chooser` does not make"),
            (
                "      - run: (cd artefacts && sha256sum -- *) > SHA256SUMS\n",
                "The job `digests` does not write",
            ),
            (
                "          python3 -I packaging/package.py npm-can-publish \"$(npm --version)\"\n",
                "The job `publish-npm` does not check that its npm can publish",
            ),
        ] {
            assert!(refused(&jobs().replace(gone, ""), words), "{gone}");
        }
        let undated = jobs().replacen(
            "          export SOURCE_DATE_EPOCH=\"$(git log -1 --format=%ct)\"\n",
            "",
            1,
        );
        assert!(refused(&undated, "The job `boms` does not build"));
    }
}
