// SPDX-License-Identifier: Apache-2.0
//! What the publishing jobs hold besides the gate, each on the workflow's
//! job. `prove` checks the wheel against the one list of what a wheel may
//! hold and `PyPI`'s tag rule (`package.py check-wheel`), and `publish-pypi`
//! does again before it uploads; `publish-pypi` uploads with `PyPI`'s own
//! publishing action and leaves its attestations on; `publish-npm` hands npm
//! the packages in the producer's order (`package.py npm-order`), every
//! platform's first and the package that chooses last; the publishing jobs
//! form one chain ([`CHAIN`]), npm first and the release on GitHub last. No job lets a failure through, installs from an index without a
//! lock's hashes, runs cargo without `--locked`, or compiles crates beside the
//! credential; a stored secret is read where `guarded/minted.rs` states it alone (`workflows.rs`). Every rule reads the
//! parsed workflow, never its text.
//! `build` installs hatchling and what it needs from `packaging/wheel/build.txt`
//! with every hash required, and checks their licences before it packs; and
//! every `pip install` of the workflow installs a lock of `packaging/` with
//! every hash required, as `prove-musl` installs `uv`.
//! The step that checks the signed approval before each upload is held by
//! [`super::guarded`].
//! A dry run publishes nothing: each publishing job runs only when `publish`
//! is ticked, which [`super::shape`] holds, so it makes no attestation.

pub mod npm;
use serde_json::Value;

use crate::finding::Finding;
use crate::release::{LINT, WORKFLOW, parsed};

/// The producer's check of a wheel, as a step runs it.
const CHECK_WHEEL: &str = "packaging/package.py check-wheel";

/// The producer's order of npm's packages, as a step runs it.
const NPM_ORDER: &str = "packaging/package.py npm-order";

/// How `publish-npm` reads the version's dist-tag, a pre-release's word or `latest`.
const NPM_TAG: &str = "tag=$(python3 -I packaging/package.py npm-tag)";

/// npm's publishing, as a step runs it, and the tag it needs for a pre-release.
const NPM_PUBLISH: (&str, &str) = ("npm publish", "--tag \"$tag\"");

/// The draft on GitHub, as a step runs it, its mark of a pre-release, and
/// where the mark comes from: the plan's word on the version.
const GITHUB_RELEASE: (&str, &str, &str) = (
    "gh release create",
    "--prerelease=\"$PRERELEASE\"",
    "${{ fromJSON(needs.plan.outputs.names).prerelease }}",
);

/// `PyPI`'s own publishing action, which attests each file it uploads.
const PYPI_ACTION: &str = "pypa/gh-action-pypi-publish@";

/// How `build` installs what writes the wheel: the lock, every hash required.
const BUILD_INSTALL: &str = "--require-hashes --only-binary :all: -r packaging/wheel/build.txt";

/// The check of the build tools' licences, as a step runs it.
const BUILD_LICENCES: &str = "packaging/package.py build-licences";

/// The producer's packing of a platform, as a step runs it.
const PLATFORM: &str = "packaging/package.py platform";

/// The publishing jobs, in the order they run, each after the one before it and
/// the first after every proof: npm first, whose trusted publishing a package's
/// settings can refuse, so that a refusal there stops the run before the rest
/// publish; then crates.io, `PyPI` and the image on GHCR; GitHub's release last.
pub const CHAIN: [&str; 5] = [
    "publish-npm",
    "publish-crates",
    "publish-pypi",
    "publish-image",
    "publish-github",
];

/// What the first publishing job waits on: every proof, the review and the
/// signed approval.
const PROOFS: [&str; 5] = ["review", "attest", "prove", "prove-musl", "approval"];

/// Words of an executed line that let its failure through.
const SWALLOWED: [&str; 6] = [
    "|| true",
    "|| :",
    "|| exit 0",
    "|| echo",
    "set +e",
    "; true",
];

/// The finding of each publishing rule that the workflow's `text` breaks.
/// A text with no jobs, as when the workflow cannot be read, holds no rule
/// here: [`super::shape::shape`] finds a text that cannot be parsed.
#[must_use]
pub fn publishing(text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let all = parsed::jobs(&document);
    if all.is_empty() {
        return Vec::new();
    }
    let job = |name: &str| all.iter().find(|(id, _)| *id == name).map(|(_, job)| *job);
    let mut found = Vec::new();
    let mut need =
        |name: &str, what: &str, fix: &str, holds: &dyn Fn(&Value) -> bool| match job(name) {
            Some(job) if holds(job) => {}
            Some(_) => found.push(at(
                parsed::line_of_job(text, name),
                &format!("The job `{name}` {what}"),
                fix,
            )),
            None => found.push(at(
                1,
                &format!("The workflow has no job `{name}`, which {what}"),
                fix,
            )),
        };
    need(
        "build",
        "does not install what writes the wheel from its lock with every hash required, and check their licences, before it packs",
        &format!(
            "Install with `uv pip install --no-config --python wheel-env {BUILD_INSTALL}`, then run `wheel-env/bin/python -I {BUILD_LICENCES}`, before `{PLATFORM}`, each in a step of its own."
        ),
        &|job| in_order(job, &[BUILD_INSTALL, BUILD_LICENCES, PLATFORM]),
    );
    need(
        "prove",
        "does not check the wheel against the one list of what it may hold",
        &format!("Run `python3 -I {CHECK_WHEEL} \"artefacts/$WHEEL\"` before the validators."),
        &|job| parsed::step_running(job, CHECK_WHEEL).is_some(),
    );
    need(
        "publish-pypi",
        "does not check each wheel and source distribution against its list, and each wheel against PyPI's tag rule, before it uploads",
        &format!("Run `python3 -I {CHECK_WHEEL} dists/*` in a step before the upload."),
        &|job| matches!((parsed::step_running(job, CHECK_WHEEL), uses(job, PYPI_ACTION)), (Some(check), Some(upload)) if check < upload),
    );
    need(
        "publish-pypi",
        "does not upload with PyPI's own publishing action, attestations on",
        "Upload with `pypa/gh-action-pypi-publish`, pinned by its commit, and set no `attestations: false`.",
        &|job| {
            uses(job, PYPI_ACTION)
                .and_then(|index| parsed::steps(job).get(index))
                .is_some_and(|step| {
                    step.pointer("/with/attestations").is_none_or(|value| {
                        !matches!(value, Value::Bool(false))
                            && value
                                .as_str()
                                .is_none_or(|text| !text.trim().eq_ignore_ascii_case("false"))
                    })
                })
        },
    );
    need(
        "publish-npm",
        "does not hand npm the packages in the producer's order, the platforms' first and the package that chooses last",
        &format!("Read the order from `python3 -I {NPM_ORDER} --within artefacts`."),
        &|job| parsed::step_running(job, NPM_ORDER).is_some(),
    );
    need(
        "publish-npm",
        "does not publish each package under the dist-tag of its version, and npm publishes no pre-release without one",
        &format!(
            "Read the tag with `{NPM_TAG}`, then publish each package with `{} --provenance {} \"$file\"`.",
            NPM_PUBLISH.0, NPM_PUBLISH.1
        ),
        &|job| {
            let published = running(job, NPM_PUBLISH.0);
            in_order(job, &[NPM_TAG, NPM_PUBLISH.0])
                && published.iter().all(|l| l.contains(NPM_PUBLISH.1))
        },
    );
    need(
        "publish-github",
        "does not mark a pre-release's release on GitHub as a pre-release, from the version",
        &format!(
            "Give the step `PRERELEASE: {}` in its `env`, and make the draft with `{} \"$TAG\" --draft {}`.",
            GITHUB_RELEASE.2, GITHUB_RELEASE.0, GITHUB_RELEASE.1
        ),
        &|job| {
            let made = parsed::step_running(job, GITHUB_RELEASE.0)
                .and_then(|index| parsed::steps(job).get(index));
            made.is_some_and(|step| {
                step.pointer("/env/PRERELEASE").and_then(Value::as_str) == Some(GITHUB_RELEASE.2)
            }) && running(job, GITHUB_RELEASE.0)
                .iter()
                .all(|line| line.contains(GITHUB_RELEASE.1))
        },
    );
    for (index, name) in CHAIN.iter().enumerate() {
        let before: Vec<&str> = index
            .checked_sub(1)
            .and_then(|previous| CHAIN.get(previous))
            .map_or_else(|| PROOFS.to_vec(), |previous| vec![*previous]);
        need(
            name,
            &format!(
                "does not wait on {}, and the publishing jobs run one after the other: {}",
                before.join(", "),
                CHAIN.join(", then ")
            ),
            &format!(
                "Give the job `needs:` holding {}, and no other publishing job.",
                before.join(", ")
            ),
            &|job| {
                let needs = parsed::names(job.get("needs"));
                before.iter().all(|wanted| needs.contains(wanted))
                    && CHAIN.iter().filter(|other| needs.contains(*other)).count()
                        == usize::from(index > 0)
            },
        );
    }
    for (id, job) in &all {
        let line = parsed::line_of_job(text, id);
        for step in parsed::steps(job) {
            for executed in parsed::executed(step) {
                if SWALLOWED.iter().any(|words| executed.contains(words)) {
                    found.push(at(
                        line,
                        &format!("The job `{id}` lets a failure through: `{executed}`"),
                        "Let the command fail the step: take out what swallows its failure.",
                    ));
                }
                let installs = [
                    "pip install",
                    "pip3 install",
                    "uv pip install",
                    "uv tool install",
                    "pipx install",
                ]
                .iter()
                .any(|words| executed.contains(words));
                if installs
                    && !(executed.contains("--require-hashes")
                        && executed.contains(" -r ")
                        && executed.contains("packaging/"))
                {
                    found.push(at(line, &format!("The job `{id}` installs from an index without a lock's hashes: `{executed}`"), "Install a lock of `packaging/` with `--require-hashes`, which names each package at one version with its hashes."));
                }
                let cargo = [
                    "cargo build",
                    "cargo package",
                    "cargo publish",
                    "cargo install",
                ]
                .iter()
                .any(|words| executed.contains(words));
                if cargo && !executed.contains("--locked") {
                    found.push(at(
                        line,
                        &format!("The job `{id}` runs cargo without its lockfile: `{executed}`"),
                        "Give the command `--locked`, so that it builds what `Cargo.lock` names.",
                    ));
                }
                if executed.contains("cargo publish") && !executed.contains("--no-verify") {
                    found.push(at(line, &format!("The job `{id}` compiles the crates beside its credential: `{executed}`"), "Publish with `--no-verify`: the job `crates` built each crate from its package, and the bytes are checked equal."));
                }
            }
        }
    }
    found
}

/// Whether the job runs each of `texts` in executed lines, in that order:
/// each in a later step than the one before it, or later in the same step.
fn in_order(job: &Value, texts: &[&str]) -> bool {
    let at: Vec<Option<(usize, usize)>> = texts
        .iter()
        .map(|text| parsed::position(job, text))
        .collect();
    at.iter().all(Option::is_some)
        && at
            .windows(2)
            .all(|pair| matches!(pair, [Some(first), Some(then)] if first < then))
}

/// Every line the job executes that holds `text`, in its steps' order.
fn running<'a>(job: &'a Value, text: &str) -> Vec<&'a str> {
    parsed::steps(job)
        .iter()
        .flat_map(parsed::executed)
        .filter(|line| line.contains(text))
        .collect()
}

/// The index of the job's first step that uses the action `prefix` names.
fn uses(job: &Value, prefix: &str) -> Option<usize> {
    parsed::steps(job).iter().position(|step| {
        step.get("uses")
            .and_then(Value::as_str)
            .is_some_and(|uses| uses.starts_with(prefix))
    })
}

fn at(line: u32, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, WORKFLOW, line, message, fix)
}

#[cfg(test)]
mod tests {
    use super::publishing;

    const JOBS: &str = "jobs:\n  build:\n    steps:\n      - run: |\n          uv pip install --no-config --python wheel-env --require-hashes --only-binary :all: -r packaging/wheel/build.txt\n      - run: wheel-env/bin/python -I packaging/package.py build-licences\n      - run: |\n          cargo build --release --locked -p munus\n          wheel-env/bin/python -I packaging/package.py platform --target x\n  prove-musl:\n    steps:\n      - run: |\n          pip install --quiet --require-hashes --only-binary :all: -r /w/packaging/musl/uv.txt\n  prove:\n    steps:\n      - run: python3 -I packaging/package.py check-wheel \"artefacts/$WHEEL\"\n  approval:\n    steps:\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n  publish-npm:\n    needs: [review, attest, prove, prove-musl, approval]\n    steps:\n      - run: order=$(python3 -I packaging/package.py npm-order --within artefacts)\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - run: |\n          tag=$(python3 -I packaging/package.py npm-tag)\n          npm publish --provenance --tag \"$tag\" ./x.tgz\n  publish-crates:\n    needs: [publish-npm]\n    steps:\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - run: cargo publish --locked --no-verify \"${args[@]}\"\n  publish-pypi:\n    needs: [publish-crates]\n    steps:\n      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n        with:\n          packages-dir: wheels/\n  publish-image:\n    needs: [plan, publish-pypi]\n    steps:\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - run: skopeo copy --all --preserve-digests oci-archive:image/a.tar docker://ghcr.io/a/b:1\n  publish-github:\n    needs: [plan, publish-image]\n    steps:\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - env:\n          PRERELEASE: ${{ fromJSON(needs.plan.outputs.names).prerelease }}\n        run: gh release create v1 --draft --prerelease=\"$PRERELEASE\"\n";

    fn said(text: &str) -> Vec<String> {
        publishing(text)
            .into_iter()
            .map(|finding| finding.message)
            .collect()
    }

    fn holds(found: &[String], words: &str) -> bool {
        found.iter().any(|message| message.contains(words))
    }

    /// The publishing rules pass a workflow with the publishing order, the
    /// checks before an upload and `PyPI`'s attestations, and find each copy
    /// without one of them.
    ///
    /// Scenario: a workflow whose `build` installs the wheel's tools from their
    /// lock, checks their licences and packs; whose `prove` checks the wheel;
    /// whose publishing jobs wait one on another from `publish-npm` to
    /// `publish-github`; and whose `publish-pypi` checks the wheels, then the
    /// signed approval, then uploads with `PyPI`'s action. Then copies of it:
    /// the action's attestations turned off, quoted and unquoted; the wheels'
    /// check after the upload; that check left in a comment alone; npm's order
    /// not read from the producer; `publish-image` not waiting on
    /// `publish-pypi`; `publish-pypi` waiting on the proofs and not on
    /// `publish-crates`; `prove` not checking the wheel; and `publish-npm`
    /// renamed.
    ///
    /// Expected behavior:
    /// - the workflow is read as one YAML document, and gives no finding;
    /// - with attestations off, quoted or not, a finding holds
    ///   `attestations on`;
    /// - with the check after the upload, or in a comment, a finding holds
    ///   `before it uploads`;
    /// - without npm's order, a finding holds `in the producer's order`;
    /// - without that wait, a finding holds
    ///   ``The job `publish-image` does not wait on publish-pypi``;
    /// - waiting on the proofs, a finding holds
    ///   ``The job `publish-pypi` does not wait on publish-crates``;
    /// - without the wheel's check, a finding holds
    ///   ``The job `prove` does not check the wheel``;
    /// - renamed, a finding holds ``has no job `publish-npm` ``.
    #[test]
    fn the_order_the_checks_before_upload_and_the_attestations_hold() {
        assert!(super::parsed::document(JOBS).is_ok());
        assert_eq!(said(JOBS), Vec::<String>::new());
        let off = said(&JOBS.replace(
            "packages-dir: wheels/",
            "packages-dir: wheels/\n          attestations: 'false'",
        ));
        assert!(holds(&off, "attestations on"), "{off:?}");
        let off_unquoted = said(&JOBS.replace(
            "packages-dir: wheels/",
            "packages-dir: wheels/\n          attestations: false",
        ));
        assert!(holds(&off_unquoted, "attestations on"), "{off_unquoted:?}");
        let late = said(&JOBS.replace(
            "      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n",
            "      - run: python3 -I packaging/approval.py gate --sums sums/SHA256SUMS\n      - uses: pypa/gh-action-pypi-publish@abc # v1\n      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n",
        ));
        assert!(holds(&late, "before it uploads"), "{late:?}");
        let commented = said(&JOBS.replace(
            "      - run: python3 -I packaging/package.py check-wheel wheels/*.whl\n",
            "      - run: |\n          # python3 -I packaging/package.py check-wheel wheels/*.whl\n          true\n",
        ));
        assert!(holds(&commented, "before it uploads"), "{commented:?}");
        let unordered = said(&JOBS.replace("package.py npm-order --within", "x"));
        assert!(holds(&unordered, "in the producer's order"));
        let early = said(&JOBS.replace("    needs: [plan, publish-pypi]\n", "    needs: [plan]\n"));
        assert!(
            holds(
                &early,
                "The job `publish-image` does not wait on publish-pypi"
            ),
            "{early:?}"
        );
        let parallel = said(&JOBS.replace(
            "    needs: [publish-crates]\n",
            "    needs: [review, attest, prove, prove-musl]\n",
        ));
        assert!(
            holds(
                &parallel,
                "The job `publish-pypi` does not wait on publish-crates"
            ),
            "{parallel:?}"
        );
        let unchecked = said(&JOBS.replace(" check-wheel \"artefacts", " other \"artefacts"));
        assert!(holds(
            &unchecked,
            "The job `prove` does not check the wheel"
        ));
        let gone = said(&JOBS.replace("  publish-npm:", "  publish-npm-later:"));
        assert!(holds(&gone, "has no job `publish-npm`"));
    }

    /// The publishing rules find a pre-release that npm would be asked to
    /// publish with no dist-tag, or that GitHub would show as a release.
    ///
    /// Scenario: the workflow above, whose `publish-npm` reads the tag from the
    /// producer and publishes under it, and whose `publish-github` makes the
    /// draft marked as a pre-release from the plan; then copies of it: npm's
    /// publishing with no `--tag`; the tag not read from the producer; the
    /// draft made with no `--prerelease`; and the mark's variable set to
    /// `true`, not from the plan.
    ///
    /// Expected behavior:
    /// - published with no tag, or with the tag not read, a finding holds
    ///   ``The job `publish-npm` does not publish each package under the dist-tag of its version``;
    /// - made with no mark, or with the mark not from the plan, a finding holds
    ///   ``The job `publish-github` does not mark a pre-release's release on GitHub as a pre-release``.
    #[test]
    fn a_pre_release_is_published_under_its_dist_tag_and_marked_on_github() {
        let npm =
            "The job `publish-npm` does not publish each package under the dist-tag of its version";
        let github = "The job `publish-github` does not mark a pre-release's release on GitHub as a pre-release";
        let untagged = said(&JOBS.replace(" --tag \"$tag\"", ""));
        let unread = said(&JOBS.replace("package.py npm-tag", "package.py version"));
        let unmarked = said(&JOBS.replace(" --prerelease=\"$PRERELEASE\"", ""));
        let fixed = said(&JOBS.replace(
            "PRERELEASE: ${{ fromJSON(needs.plan.outputs.names).prerelease }}",
            "PRERELEASE: 'true'",
        ));

        assert!(holds(&untagged, npm), "{untagged:?}");
        assert!(holds(&unread, npm), "{unread:?}");
        assert!(holds(&unmarked, github), "{unmarked:?}");
        assert!(holds(&fixed, github), "{fixed:?}");
    }

    /// The publishing rules find a workflow that installs what builds the
    /// wheel, or `uv`, other than from a lock by hash, or checks the build's
    /// licences late or not at all.
    ///
    /// Scenario: the workflow with `build` installing hatchling by its version
    /// and not from its lock; with the licence check taken out; with the
    /// licence check after the packing; and with `prove-musl` installing `uv`
    /// by its version.
    ///
    /// Expected behavior:
    /// - hatchling by its version gives a finding that holds
    ///   ``The job `build` does not install``, and a finding that holds
    ///   `installs from an index without a lock's hashes`;
    /// - without the licence check, a finding holds `check their licences`;
    /// - with the licence check after the packing, a finding holds
    ///   `before it packs`;
    /// - `uv` by its version gives a finding that holds
    ///   ``The job `prove-musl` installs from an index``.
    #[test]
    fn what_builds_the_wheel_and_uv_come_from_their_locks_by_hash() {
        let unhashed = said(&JOBS.replace(
            "--require-hashes --only-binary :all: -r packaging/wheel/build.txt",
            "hatchling==1.33.0",
        ));
        assert!(
            holds(&unhashed, "The job `build` does not install"),
            "{unhashed:?}"
        );
        assert!(
            holds(&unhashed, "installs from an index without a lock's hashes"),
            "{unhashed:?}"
        );
        let unchecked = said(&JOBS.replace(" build-licences", " other"));
        assert!(holds(&unchecked, "check their licences"), "{unchecked:?}");
        let late = said(&JOBS.replace(
            "      - run: wheel-env/bin/python -I packaging/package.py build-licences\n      - run: |\n          cargo build --release --locked -p munus\n          wheel-env/bin/python -I packaging/package.py platform --target x\n",
            "      - run: |\n          cargo build --release --locked -p munus\n          wheel-env/bin/python -I packaging/package.py platform --target x\n      - run: wheel-env/bin/python -I packaging/package.py build-licences\n",
        ));
        assert!(holds(&late, "before it packs"), "{late:?}");
        let uv = said(&JOBS.replace(
            "pip install --quiet --require-hashes --only-binary :all: -r /w/packaging/musl/uv.txt",
            "pip3 install --quiet uv==0.13.6",
        ));
        assert!(
            holds(&uv, "The job `prove-musl` installs from an index"),
            "{uv:?}"
        );
    }

    /// The publishing rules find a failure let through, cargo without its
    /// lockfile, and a publish that compiles.
    ///
    /// Scenario: the workflow with the licence check followed by `|| true`;
    /// with `cargo build` without `--locked`; and with `cargo publish` without
    /// `--no-verify`.
    ///
    /// Expected behavior:
    /// - `|| true` gives a finding that holds `lets a failure through`;
    /// - without `--locked`, a finding holds `runs cargo without its lockfile`;
    /// - without `--no-verify`, a finding holds
    ///   `compiles the crates beside its credential`.
    #[test]
    fn a_failure_let_through_cargo_unlocked_and_a_compiling_publish_are_found() {
        let swallowed = said(&JOBS.replace("build-licences\n", "build-licences || true\n"));
        assert!(holds(&swallowed, "lets a failure through"), "{swallowed:?}");
        let unlocked = said(&JOBS.replace(
            "cargo build --release --locked -p munus",
            "cargo build --release -p munus",
        ));
        assert!(
            holds(&unlocked, "runs cargo without its lockfile"),
            "{unlocked:?}"
        );
        let verifying = said(&JOBS.replace(
            "cargo publish --locked --no-verify",
            "cargo publish --locked",
        ));
        assert!(
            holds(&verifying, "compiles the crates beside its credential"),
            "{verifying:?}"
        );
    }

    /// The publishing rules find a publishing job that does not wait on the one
    /// before it, or that waits on another publishing job.
    ///
    /// Scenario: the workflow with `publish-npm` not waiting on `approval`;
    /// with `publish-image` waiting on `publish-crates` beside `publish-pypi`;
    /// and with `publish-npm` waiting on `publish-github` beside every proof.
    ///
    /// Expected behavior:
    /// - without `approval`, a finding holds
    ///   ``The job `publish-npm` does not wait on review, attest, prove, prove-musl, approval``;
    /// - with a second publishing job in its `needs`, a finding holds
    ///   ``The job `publish-image` does not wait on publish-pypi``;
    /// - the first job waiting on a publishing job gives a finding that holds
    ///   ``The job `publish-npm` does not wait on review``.
    #[test]
    fn the_chain_waits_on_one_job_before_it_and_no_other_publishing_job() {
        let skipped = said(&JOBS.replace(
            "    needs: [review, attest, prove, prove-musl, approval]\n",
            "    needs: [review, attest, prove, prove-musl]\n",
        ));
        assert!(
            holds(
                &skipped,
                "The job `publish-npm` does not wait on review, attest, prove, prove-musl, approval"
            ),
            "{skipped:?}"
        );
        let second = said(&JOBS.replace(
            "    needs: [plan, publish-pypi]\n",
            "    needs: [plan, publish-pypi, publish-crates]\n",
        ));
        assert!(
            holds(
                &second,
                "The job `publish-image` does not wait on publish-pypi"
            ),
            "{second:?}"
        );
        let first = said(&JOBS.replace(
            "    needs: [review, attest, prove, prove-musl, approval]\n",
            "    needs: [review, attest, prove, prove-musl, approval, publish-github]\n",
        ));
        assert!(
            holds(&first, "The job `publish-npm` does not wait on review"),
            "{first:?}"
        );
    }

    /// The publishing rules find each form that lets a failure through.
    ///
    /// Scenario: the workflow with the licence check followed, in turn, by each
    /// form that lets its failure through: `|| true`, `|| :`, `|| exit 0`,
    /// `|| echo skipped` and `; true`; and with `set +e` on the line before it.
    /// What varies is the form.
    ///
    /// Expected behavior:
    /// - for each of the five forms, a finding holds `lets a failure through:`
    ///   and then, in backticks, the check's line with the form;
    /// - `set +e` gives a finding that holds
    ///   ``lets a failure through: `set +e` ``.
    #[test]
    fn each_form_that_lets_a_failure_through_is_found() {
        for form in ["|| true", "|| :", "|| exit 0", "|| echo skipped", "; true"] {
            let swallowed = said(&JOBS.replace(
                "      - run: wheel-env/bin/python -I packaging/package.py build-licences\n",
                &format!("      - run: |\n          wheel-env/bin/python -I packaging/package.py build-licences {form}\n"),
            ));
            assert!(
                holds(
                    &swallowed,
                    &format!(
                        "lets a failure through: `wheel-env/bin/python -I packaging/package.py build-licences {form}`"
                    )
                ),
                "{form}: {swallowed:?}"
            );
        }
        let unset = said(&JOBS.replace(
            "      - run: wheel-env/bin/python -I packaging/package.py build-licences\n",
            "      - run: |\n          set +e\n          wheel-env/bin/python -I packaging/package.py build-licences\n",
        ));
        assert!(
            holds(&unset, "lets a failure through: `set +e`"),
            "{unset:?}"
        );
    }
}
