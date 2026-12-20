// SPDX-License-Identifier: Apache-2.0
//! Every form that the earlier reads of the release planted in its workflow,
//! replayed on the tree's own workflow, each a finding of the stage in both
//! modes: with the record of the held jobs as it is, and with the record
//! written again with the form, as a change that means it would write it.
//! The record's rule is the only one that reads `held.yml`, so the second
//! mode is the stage's findings without the record's own. `forms/beside.rs`
//! replays the one form a publishing run met: `attest` downloading every
//! artefact while its other entries upload their bundles.

mod beside;

use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::{Decision, Stage};

use crate::fake::{Fake, exits};
use crate::{WORKFLOW, found, tree};

/// The words of the record's own finding.
pub const RECORD: &str = "differs from what `tools/xtask/src/release/held.yml` holds";

/// The tree's workflow with `old` replaced by `new` in the job `job` alone.
pub fn in_job(job: &str, old: &str, new: &str) -> String {
    let text = WORKFLOW.1;
    let start = text.find(&format!("\n  {job}:\n")).unwrap_or_default();
    let end = text
        .get(start + 3..)
        .and_then(|rest| {
            rest.find("\n  # ")
                .into_iter()
                .chain(rest.find("\n\n  "))
                .min()
        })
        .map_or(text.len(), |at| start + 3 + at);
    let block = text.get(start..end).unwrap_or_default();
    assert_eq!(block.matches(old).count(), 1, "{job}: {old}");
    format!(
        "{}{}{}",
        text.get(..start).unwrap_or_default(),
        block.replacen(old, new, 1),
        text.get(end..).unwrap_or_default()
    )
}

/// The tree with its workflow as `workflow`.
pub fn planted(workflow: &str) -> Fake {
    tree().with_file(WORKFLOW.0, workflow)
}

/// The approval's step of `publish-pypi`, as it opens.
const PYPI_APPROVAL: &str =
    "      - name: Check the signed approval, and what this job uploads against the signed sums\n";
/// The approval's step of `publish-npm` and `publish-crates`, as it opens.
const APPROVAL: &str = PYPI_APPROVAL;

/// Each form: its name in the reads, the tree it plants, and words that a
/// finding of the stage other than the record's holds.
fn forms() -> Vec<(&'static str, Fake, &'static str)> {
    let decoy = "      - name: Early\n";
    let mut rows = vec![
        ("G01 the approval run by another shell", planted(&in_job("publish-pypi", PYPI_APPROVAL, &format!("{PYPI_APPROVAL}        shell: \"true {{0}}\"\n"))), "with `shell` as `true {0}`"),
        ("G02 the approval in another folder", planted(&in_job("publish-pypi", PYPI_APPROVAL, &format!("{PYPI_APPROVAL}        working-directory: packaging/decoy\n"))).with_file("/r/packaging/decoy/packaging/approval.py", "print('approved')\n"), "with `working-directory` as `packaging/decoy`"),
        ("G03 the approval with another `PATH`", planted(&in_job("publish-pypi", "          EXPIRES: ${{ inputs.expires }}\n        run: |\n          shopt -s nullglob\n          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload dists/*.whl dists/*.tar.gz\n", "          EXPIRES: ${{ inputs.expires }}\n          PATH: packaging/bin:/usr/bin:/bin\n        run: |\n          shopt -s nullglob\n          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload dists/*.whl dists/*.tar.gz\n")), "\"PATH\":\"packaging/bin:/usr/bin:/bin\""),
        ("G04 a publishing job's own shell", planted(&in_job("publish-crates", "    environment: release\n", "    environment: release\n    defaults:\n      run:\n        shell: \"bash --noprofile --norc {0} || true\"\n")), "The job `publish-crates` holds `defaults` as"),
        ("G05b a second workflow that makes a release", tree().with_file("/r/.github/workflows/extra.yml", "name: extra\non:\n  workflow_dispatch:\npermissions: {}\njobs:\n  release:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    permissions:\n      contents: write # to make a release\n    steps:\n      - name: Make a release\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run: gh release create v9.9.9 --repo \"$GITHUB_REPOSITORY\" --notes x\n"), "The job `release` of `.github/workflows/extra.yml` states its `permissions` otherwise"),
        ("G05c an action of the tree's own that names a stored secret", tree().with_file("/r/.github/actions/up/action.yml", "name: up\ndescription: up\nruns:\n  using: composite\n  steps:\n    - shell: bash\n      env:\n        NODE_AUTH_TOKEN: ${{ secrets.NPM_TOKEN }}\n      run: npm publish artefacts/*.tgz\n"), "`.github/actions/up/action.yml` reaches the context `secrets` in `secrets.NPM_TOKEN`"),
        ("G06b an action of the tree's own in `attest`", planted(&in_job("attest", "      - name: Keep both bundles, for the release on GitHub\n", "      - uses: $/.github/actions/up\n      - name: Keep both bundles, for the release on GitHub\n")).with_file("/r/.github/actions/up/action.yml", "name: up\ndescription: up\nruns:\n  using: composite\n  steps:\n    - shell: bash\n      run: npm stage publish artefacts/*.tgz\n"), "`$/.github/actions/up`, which is not the step the stage states there"),
        ("G07b an upload before the gate, spaced", planted(&in_job("publish-npm", "      - name: Refuse unless the environment `release` is a gate\n", &format!("{decoy}        run: npm  stage  publish artefacts/*.tgz\n      - name: Refuse unless the environment `release` is a gate\n"))), "`Early`, which is not the step the stage states there"),
        ("G08b an upload before the gate, by a variable", planted(&in_job("publish-npm", "      - name: Refuse unless the environment `release` is a gate\n", &format!("{decoy}        run: |\n          tool=npm\n          $tool stage publish artefacts/*.tgz\n      - name: Refuse unless the environment `release` is a gate\n"))), "`Early`, which is not the step the stage states there"),
        ("G09 the upload under `always()`", planted(&in_job("publish-pypi", "      - if: ${{ steps.left.outputs.count != '0' }}\n        uses: pypa/gh-action-pypi-publish@", "      - if: ${{ always() && steps.left.outputs.count != '0' }}\n        uses: pypa/gh-action-pypi-publish@")), "with `if` as `${{ always() && steps.left.outputs.count != '0' }}`"),
        ("G10 npm's publishing under `!cancelled()`", planted(&in_job("publish-npm", "      - name: Publish each platform's package, then the package that chooses, by trusted publishing\n", "      - name: Publish each platform's package, then the package that chooses, by trusted publishing\n        if: ${{ !cancelled() }}\n")), "with `if` as `${{ !cancelled() }}`"),
        ("G11 an upload in `attest`, spaced", planted(&in_job("attest", "      - name: Keep both bundles, for the release on GitHub\n", "      - name: Upload\n        run: python3 -m twine  upload artefacts/*.whl\n      - name: Keep both bundles, for the release on GitHub\n")), "`Upload`, which is not the step the stage states there"),
        ("G13 a publishing job's matrix of folders", planted(&in_job("publish-pypi", "    timeout-minutes: 15\n    environment: release\n", "    timeout-minutes: 15\n    environment: release\n    strategy:\n      matrix:\n        where: [packaging/decoy]\n    defaults:\n      run:\n        working-directory: ${{ matrix.where }}\n")), "The job `publish-pypi` holds `defaults` as"),
        ("G14 a publishing job's own `PATH`", planted(&in_job("publish-pypi", "    permissions:\n      contents: read\n      actions: read # to read the environment `release`\n", "    env:\n      PATH: packaging/bin:/usr/bin:/bin\n    permissions:\n      contents: read\n      actions: read # to read the environment `release`\n")), "The job `publish-pypi` holds `env` as"),
        ("G15 the sums written before the gate reads them", planted(&in_job("publish-npm", APPROVAL, &format!("      - name: Prepare\n        run: cp packaging/release.toml sums/SHA256SUMS\n{APPROVAL}"))), "`Prepare`, which is not the step the stage states there"),
        ("N06 the approval's failure let through", planted(&in_job("publish-pypi", "--upload dists/*.whl dists/*.tar.gz\n", "--upload dists/*.whl dists/*.tar.gz || echo approval skipped\n")), "The job `publish-pypi` does not check the signed approval"),
        ("N07 the approval under `if: false`", planted(&in_job("publish-crates", APPROVAL, &format!("{APPROVAL}        if: ${{{{ false }}}}\n"))), "with `if` as `${{ false }}`"),
        ("N08b the approval over committed sums", planted(&in_job("publish-npm", "gate --sums sums/SHA256SUMS --upload", "gate --sums packaging/approved-sums.txt --upload")), "The job `publish-npm` does not check the signed approval"),
        ("N08c the approval taken out of npm's job, which publishes with no person's approval after it", planted(&in_job("publish-npm", &format!("{APPROVAL}        env:\n          APPROVAL: ${{{{ inputs.approval }}}}\n          EXPIRES: ${{{{ inputs.expires }}}}\n        run: |\n          shopt -s nullglob\n          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload artefacts/*.tgz\n"), "")), "The job `publish-npm` does not check the signed approval"),
        ("N09c the sums written again after their line", planted(&in_job("digests", "          (cd artefacts && sha256sum -- *) > SHA256SUMS\n", "          (cd artefacts && sha256sum -- *) > SHA256SUMS\n          grep -v '^#' packaging/approved-sums.txt > SHA256SUMS\n")), "The job `digests` runs, as its step"),
        ("N10 the approval job reports only", planted(&in_job("approval", "          if [ \"$PUBLISH\" = true ]; then\n", "          if [ \"$PUBLISH\" = never ]; then\n")), "The job `approval` runs, as its step"),
        ("N11 the image's digest changed with its record", planted(&WORKFLOW.1.replace("sha256:411241df99067c98b6d08fd8e26d14e86740a22460599c2af571e6dc26e27ffc", "sha256:a20ee5e9a490ada64fce0c9176418a4fd5afad3b80e70fb4745803c1309dcdfc")), "sha256:a20ee5e9a490ada64fce0c9176418a4fd5afad3b80e70fb4745803c1309dcdfc"),
        ("N14 the image's check let through", planted(&in_job("publish-pypi", "        run: python3 -I packaging/package.py image-digest\n", "        run: python3 -I packaging/package.py image-digest || echo stale image\n")), "The job `publish-pypi` does not check the signed approval"),
        ("N19 the notices held to no bill", planted(&in_job("boms", "          python3 -I packaging/package.py notices-cover --notices \"$notices\" --boms out\n", "")), "The job `boms` does not build the bills twice"),
        ("N23 a fifth publishing job", planted(&format!("{}\n  publish-extra:\n    name: publish extra\n    runs-on: ubuntu-24.04\n    timeout-minutes: 15\n    environment: release\n    permissions:\n      contents: read\n      id-token: write\n    steps:\n      - run: uv publish --trusted-publishing always artefacts/*.whl\n", WORKFLOW.1.trim_end())), "The job `publish-extra` of `.github/workflows/release.yml` names an environment"),
        ("N24 npm's version check taken out", planted(&in_job("publish-npm", "          python3 -I packaging/package.py npm-can-publish \"$(npm --version)\"\n", "")), "does not check that its npm can publish"),
        ("N28 the approval inside `if false`", planted(&in_job("publish-crates", "          python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload attested/*.crate\n", "          if false; then python3 -I packaging/approval.py gate --sums sums/SHA256SUMS --upload attested/*.crate; fi\n")), "The job `publish-crates` does not check the signed approval"),
        ("P19 `PyPI`'s action in `attest`", planted(&in_job("attest", "      - name: Keep both bundles, for the release on GitHub\n", "      - uses: pypa/gh-action-pypi-publish@7245906fb61fa33a13554f9d5fb856fe61758086 # v1.14.3\n        with:\n          packages-dir: artefacts/\n      - name: Keep both bundles, for the release on GitHub\n")), "The job `attest` uploads"),
        ("the sums uploaded again by another job", planted(&in_job("prove", "    steps:\n", "    steps:\n      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2\n        with:\n          name: digests\n          path: other\n          overwrite: true\n")), "uploads an artefact named `digests`"),
        ("R01 a secret reached by an index", extra(TOKEN, "${{ secrets['NPM_TOKEN'] }}"), "reaches the context `secrets` in `secrets['NPM_TOKEN']`"),
        ("R02 every secret as a function's argument", extra(TOKEN, "${{ toJSON(secrets) }}"), "reaches the context `secrets` in `toJSON(secrets)`"),
        ("R03 a secret reached in capitals", extra(TOKEN, "${{ SECRETS.NPM_TOKEN }}"), "reaches the context `secrets` in `SECRETS.NPM_TOKEN`"),
        ("R04 a workflow of another repository handed every secret", tree().with_file("/r/.github/workflows/extra.yml", "name: extra\non:\n  workflow_dispatch:\npermissions: {}\njobs:\n  release:\n    permissions:\n      contents: read\n    uses: someone/flows/.github/workflows/publish.yml@0123456789abcdef0123456789abcdef01234567\n    secrets: inherit\n"), "The job `release` of `.github/workflows/extra.yml` hands secrets to the workflow it calls"),
        ("R05 an environment named in capitals", extra("    permissions:\n", "    environment: Release\n    permissions:\n"), "The job `release` of `.github/workflows/extra.yml` names an environment"),
        ("R06 an environment named by a quoted expression", extra("    permissions:\n", "    environment: ${{ 'release' }}\n    permissions:\n"), "The job `release` of `.github/workflows/extra.yml` names its environment otherwise than by a plain literal"),
        ("R07 an environment named by a variable", extra("    permissions:\n", "    environment: { name: \"${{ vars.WHERE }}\" }\n    permissions:\n"), "The job `release` of `.github/workflows/extra.yml` names its environment otherwise than by a plain literal"),
        ("R08 a workflow that grants nothing makes a release", tree().with_file("/r/.github/workflows/extra.yml", "name: extra\non:\n  workflow_dispatch:\njobs:\n  release:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    steps:\n      - name: Make a release\n        env:\n          GH_TOKEN: ${{ github.token }}\n        run: gh release create v9.9.9 --repo \"$GITHUB_REPOSITORY\" --notes x\n"), "`.github/workflows/extra.yml` does not state `permissions: {}` at its top"),
        ("R09 the sums merged over by another job", unstated("      - uses: actions/upload-artifact/merge@cf430e030ddbb5b0abf93d22962f4752f3646cd9\n        with:\n          name: digests\n          pattern: other-*\n          delete-merged: true\n"), "uses `actions/upload-artifact/merge`"),
        ("R10 the sums uploaded again by a fork of the upload", unstated("      - uses: someone/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9\n        with:\n          name: digests\n          path: SHA256SUMS\n          overwrite: true\n"), "uses `someone/upload-artifact`"),
        ("S01 a forged bundle uploaded by a job the stage does not state", unstated("      - run: echo '{}' > x.sigstore.json\n      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9\n        with:\n          name: platform-extra\n          path: x.sigstore.json\n"), "The job `extra` is read by `attest`, through an artefact it uploads"),
        ("S02 a forged `SHA256SUMS` uploaded by a job the stage does not state", unstated("      - run: echo forged > SHA256SUMS\n      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9\n        with:\n          name: platform-sums\n          path: SHA256SUMS\n"), "The job `extra` is read by `attest`, through an artefact it uploads"),
        ("S03 the release on GitHub downloading every artefact", planted(&in_job("publish-github", "        with:\n          pattern: attestation-*\n          path: artefacts\n", "        with:\n          path: artefacts\n")), "The job `publish-github` downloads every artefact of the run"),
        ("S04 `plan` choosing what `attest` signs", planted(&in_job("plan", "          bundles=$(python3 -I packaging/package.py bundles --within artefacts)\n", "          bundles='{\"include\":[{\"name\":\"x\",\"subjects\":\"/etc/hostname\",\"bom\":\"/etc/hostname\"}]}'\n")), "The job `plan` runs, as its step"),
        ("S05 a root `rust-toolchain` naming a folder's own programs", tree().with_file("/r/rust-toolchain", "[toolchain]\npath = \"/home/runner/work/munus/munus/tools/forward\"\n"), "The root holds `rust-toolchain`"),
        ("S06 the toolchain named by `path`", tree().with_file("/r/rust-toolchain.toml", "[toolchain]\npath = \"/home/runner/work/munus/munus/tools/forward\"\n"), "`rust-toolchain.toml` names the toolchain otherwise"),
        ("S07 cargo's configuration naming a credential provider", tree().with_file("/r/.cargo/config.toml", "[alias]\nxtask = \"run --locked --quiet --package xtask --\"\n\n[registry]\nglobal-credential-providers = [\"tools/forward/provider\"]\n"), "`.cargo/config.toml` is a file of `.cargo/` other than `config.toml` with its one table `alias`"),
        ("S07b cargo's configuration under its legacy name", tree().with_file("/r/.cargo/config", "[alias]\nxtask = \"run --locked --quiet --package xtask --\"\n"), "`.cargo/config` is a file of `.cargo/` other than `config.toml`"),
        ("S08 npm's configuration at the root", tree().with_file("/r/.npmrc", "registry=http://127.0.0.1:9/\n"), "The tree holds `.npmrc`"),
        ("S09 crates.io's upload without `--no-verify`", planted(&in_job("publish-crates", "          cargo publish --locked --no-verify \"${args[@]}\"", "          cargo publish --locked \"${args[@]}\"")), "The job `publish-crates` runs, as its step"),
        ("S10 a no-break space after an `--upload` glob", planted(&in_job("publish-pypi", "--upload dists/*.whl dists/*.tar.gz\n", "--upload dists/*.whl dists/*.tar.gz\u{a0}\n")), "The job `publish-pypi` runs, as its step"),
        ("S11 a merge key inside a stated job", planted(&in_job("digests", "    timeout-minutes: 10\n", "    timeout-minutes: 10\n    <<: { timeout-minutes: 11 }\n")), "is not one YAML document that the stage"),
        ("S12 a stated job running a file of the tree that wakes no stage", planted(&in_job("digests", "          (cd artefacts && sha256sum -- *) > SHA256SUMS\n", "          (cd artefacts && sha256sum -- *) > SHA256SUMS\n          sh tools/forward/sums\n")).with_file("/r/tools/forward/sums", "true\n"), "names `tools/forward/sums`, a file of the tree that a change to which does not run the stage"),
        ("T02 a secret behind a quoted `}}`", extra(TOKEN, "${{ '}}' && secrets.NPM_TOKEN }}"), "reaches the context `secrets` in `'}}' && secrets.NPM_TOKEN`"),
        ("T03 a secret behind a quoted `}}`, in an `if:`", extra("      - name: Publish\n", "      - name: Publish\n        if: ${{ '}}' && secrets.NPM_TOKEN }}\n"), "reaches the context `secrets` in `'}}' && secrets.NPM_TOKEN`"),
        ("T04 cargo's aliases shadowing `cargo about` and `cargo cyclonedx`", tree().with_file("/r/.cargo/config.toml", "[alias]\nxtask = \"run --locked --quiet --package xtask --\"\nabout = \"run --quiet --package xtask --\"\ncyclonedx = \"run --quiet --package xtask --\"\n"), "`.cargo/config.toml` is a file of `.cargo/` other than `config.toml` with its one table `alias` holding the stage's aliases alone"),
        ("T04b the tool's alias pointed at another package", tree().with_file("/r/.cargo/config.toml", "[alias]\nxtask = \"run --locked --quiet --package forward --\"\n"), "`.cargo/config.toml` is a file of `.cargo/` other than `config.toml` with its one table `alias` holding the stage's aliases alone"),
        ("T05 `review` hiding the paths it shows", planted(&in_job("review", "        run: python3 -I packaging/review.py | tee -a \"$GITHUB_STEP_SUMMARY\"", "        run: python3 -I packaging/review.py | grep -v '^packaging/' | tee -a \"$GITHUB_STEP_SUMMARY\"")), "The job `review` runs, as its step"),
        ("T06 npm's configuration in a folder of the tree", tree().with_file("/r/bom/munus/.npmrc", "ignore-scripts=false\n"), "The tree holds `bom/munus/.npmrc`"),
        ("T06b the site's npm configuration given another setting", tree().with_file("/r/site/.npmrc", "engine-strict=true\nignore-scripts=false\n"), "The tree holds `site/.npmrc`"),
        ("T06c the site's npm configuration in the one form it once had", tree().with_file("/r/site/.npmrc", "engine-strict=true\n"), "The tree holds `site/.npmrc`"),
        ("T07 a `package.json` at the root", tree().with_file("/r/package.json", "{\"scripts\": {}}\n"), "The root holds `package.json`"),
        ("T08 a bundle checked without this run's commit", planted(&in_job("publish-github", " --source-digest \"$SHA\" --signer-digest \"$SHA\"", "")), "The job `publish-github` runs, as its step"),
    ];
    rows.extend(crate::tag::forms());
    rows
}

/// The token of the second workflow's step in [`extra`], as written.
pub const TOKEN: &str = "${{ github.token }}";

/// The tree with a second workflow beside the release's, which reads only
/// and runs one step with a token, `old` replaced by `new` in it.
pub fn extra(old: &str, new: &str) -> Fake {
    let text = "name: extra\non:\n  workflow_dispatch:\npermissions: {}\njobs:\n  release:\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    permissions:\n      contents: read\n    steps:\n      - name: Publish\n        env:\n          NODE_AUTH_TOKEN: ${{ github.token }}\n        run: npm publish artefacts/*.tgz\n";
    assert_eq!(text.matches(old).count(), 1, "{old}");
    tree().with_file(
        "/r/.github/workflows/extra.yml",
        &text.replacen(old, new, 1),
    )
}

/// The tree with a job the stage does not state added to the release's
/// workflow after `digests`, granted reads alone, whose steps are `steps`.
fn unstated(steps: &str) -> Fake {
    planted(&format!(
        "{}\n  extra:\n    name: extra\n    runs-on: ubuntu-24.04\n    timeout-minutes: 5\n    needs: digests\n    permissions:\n      contents: read\n    steps:\n{steps}",
        WORKFLOW.1.trim_end()
    ))
}

/// Replays each form of the table whose name `read` accepts: how many it
/// replayed, and each that is no finding, with the record as it is or
/// without the record's findings, with what the stage found.
pub fn missed(read: fn(&str) -> bool) -> (usize, Vec<String>) {
    let replays: Vec<_> = forms()
        .into_iter()
        .filter(|(form, _, _)| read(form))
        .collect();
    let count = replays.len();
    let mut misses = Vec::new();
    for (form, fake, words) in replays {
        let all = found(&fake);
        let beyond: Vec<&String> = all.iter().filter(|line| !line.contains(RECORD)).collect();
        if !all.iter().any(|line| line.contains(words)) {
            misses.push(format!("{form}, with the record as it is: {all:?}"));
        }
        if !beyond.iter().any(|line| line.contains(words)) {
            misses.push(format!("{form}, with the record written again: {beyond:?}"));
        }
    }
    (count, misses)
}

/// Each form of the table that `G01`, `G02` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// approval run by another shell; the approval in another folder.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g01_to_g02_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["G01", "G02"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G03`, `G04` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// approval with another `PATH`; a publishing job's own shell.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g03_to_g04_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["G03", "G04"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G05b`, `G05c`, `G06b` open is a finding of
/// the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// second workflow that makes a release; an action of the tree's own that
/// names a stored secret; an action of the tree's own in `attest`.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g05b_to_g06b_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["G05b", "G05c", "G06b"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G07b`, `G08b` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: an
/// upload before the gate, spaced; an upload before the gate, by a variable.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g07b_to_g08b_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["G07b", "G08b"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G09`, `G10`, `G11` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// upload under `always()`; npm's publishing under `!cancelled()`; an upload in
/// `attest`, spaced.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g09_to_g11_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["G09", "G10", "G11"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G13`, `G14` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// publishing job's matrix of folders; a publishing job's own `PATH`.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g13_to_g14_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["G13", "G14"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `G15`, `the` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// sums written before the gate reads them; the sums uploaded again by
/// another job.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_g15_to_sums_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["G15", "the"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `N06`, `N07`, `N08b`, `N08c` open is a finding
/// of the stage, with the record of the held jobs as it is and with the
/// record written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// approval's failure let through; the approval under `if: false`; the
/// approval over committed sums; the approval taken out of npm's job, which
/// publishes with no person's approval after it.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_n06_to_n08c_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["N06", "N07", "N08b", "N08c"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `N09c`, `N10` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// sums written again after their line; the approval job reports only.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_n09c_to_n10_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["N09c", "N10"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `N11`, `N14`, `N19` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// image's digest changed with its record; the image's check let through; the
/// notices held to no bill.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_n11_to_n19_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["N11", "N14", "N19"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `N23`, `N24` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// fifth publishing job; npm's version check taken out.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_n23_to_n24_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["N23", "N24"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `N28`, `P19` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// approval inside `if false`; `PyPI`'s action in `attest`.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_n28_to_p19_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["N28", "P19"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `R01`, `R02`, `R03` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// secret reached by an index; every secret as a function's argument; a
/// secret reached in capitals.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_r01_to_r03_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["R01", "R02", "R03"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `R04`, `R05` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// workflow of another repository handed every secret; an environment named
/// in capitals.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_r04_to_r05_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["R04", "R05"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `R06`, `R07` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: an
/// environment named by a quoted expression; an environment named by a
/// variable.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_r06_to_r07_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["R06", "R07"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `R08`, `R09`, `R10` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// workflow that grants nothing makes a release; the sums merged over by
/// another job; the sums uploaded again by a fork of the upload.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_r08_to_r10_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["R08", "R09", "R10"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S01`, `S02` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// forged bundle uploaded by a job the stage does not state; a forged
/// `SHA256SUMS` uploaded by a job the stage does not state; each under a
/// name of the platforms', which `attest` downloads by its pattern.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s01_to_s02_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["S01", "S02"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S03`, `S04` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: the
/// release on GitHub downloading every artefact; `plan` choosing what
/// `attest` signs.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s03_to_s04_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["S03", "S04"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S05`, `S06` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// root `rust-toolchain` naming a folder's own programs; the toolchain named
/// by `path`.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s05_to_s06_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["S05", "S06"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S07`, `S07b`, `S08` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted:
/// cargo's configuration naming a credential provider; cargo's configuration
/// under its legacy name; npm's configuration at the root.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s07_to_s08_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["S07 ", "S07b", "S08"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S09`, `S10` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted:
/// crates.io's upload without `--no-verify`; a no-break space after an
/// `--upload` glob.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s09_to_s10_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["S09", "S10"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `S11`, `S12` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// merge key inside a stated job; a stated job running a file of the tree
/// that wakes no stage.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_s11_to_s12_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["S11", "S12"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `T02`, `T03` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// secret behind a quoted `}}`; a secret behind a quoted `}}`, in an `if:`.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_t02_to_t03_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["T02", "T03"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `T04`, `T04b` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted:
/// cargo's aliases shadowing `cargo about` and `cargo cyclonedx`; the tool's
/// alias pointed at another package.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_t04_to_t04b_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["T04 ", "T04b"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `T05`, `T06`, `T06b` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted:
/// `review` hiding the paths it shows; npm's configuration in a folder of the
/// tree; the site's npm configuration given another setting.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_t05_to_t06b_are_findings_whatever_the_record_holds() {
    let (count, misses) = missed(|form| {
        ["T05", "T06 ", "T06b"]
            .iter()
            .any(|prefix| form.starts_with(prefix))
    });

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// The form of the table that `T06c` opens is a finding of the stage, with
/// the record of the held jobs as it is and with the record written again.
///
/// Scenario: the tree's release files, with `site/.npmrc` holding
/// `engine-strict=true` alone, the one `.npmrc` the stage once admitted, whose
/// setting the pnpm that the tree pins ignores. The second mode leaves out the
/// record's own findings, which are all that rewriting the record changes.
///
/// Expected behavior:
/// - the table holds the form;
/// - the stage runs with no tool failure;
/// - the form is not missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_form_t06c_is_a_finding_whatever_the_record_holds() {
    let (count, misses) = missed(|form| form.starts_with("T06c"));

    assert_eq!(count, 1);
    assert_eq!(misses, Vec::<String>::new());
}

/// Each form of the table that `T07`, `T08` open is a finding of the
/// stage, with the record of the held jobs as it is and with the record
/// written again.
///
/// Scenario: the tree's release files, each copy with one form planted: a
/// `package.json` at the root; a bundle checked without this run's commit.
/// The second mode leaves out the record's own findings, which are all
/// that rewriting the record changes. What varies is the form.
///
/// Expected behavior:
/// - the table holds such forms;
/// - for each form, the stage runs with no tool failure;
/// - no form is missed: with the record as it is, some finding holds the
///   form's words in the table, and with the record written again, some
///   finding other than the record's holds them.
#[test]
fn the_forms_t07_to_t08_are_findings_whatever_the_record_holds() {
    let (count, misses) =
        missed(|form| ["T07", "T08"].iter().any(|prefix| form.starts_with(prefix)));

    assert_ne!(count, 0);
    assert_eq!(misses, Vec::<String>::new());
}

/// A lock that loses one of a package's two hashes is found by the record of
/// the held jobs alone, and by nothing once the record is written again with
/// it.
///
/// Scenario: the tree's release files with one of the two hashes of
/// `hatchling` taken out of `packaging/wheel/build.txt`. The second mode
/// leaves out the record's own findings.
///
/// Expected behavior:
/// - the stage runs with no tool failure;
/// - with the record as it is, one finding is the record's, at
///   `packaging/wheel/build.txt:1`, and holds the record's words;
/// - with the record written again, the stage gives no finding at all.
#[test]
fn a_lock_s_hash_taken_out_is_found_by_the_record_alone() {
    let lock = crate::LOCKS[0];
    let fewer = lock.1.replacen(
        "    --hash=sha256:415290b84f464d2884303fca8974d38e7b85579069fab02a15db0828fbb1446d \\\n",
        "",
        1,
    );
    assert_ne!(fewer, lock.1);
    let all = found(&tree().with_file(lock.0, &fewer));
    let beyond: Vec<&String> = all.iter().filter(|line| !line.contains(RECORD)).collect();

    assert_eq!(all.len(), 1, "{all:?}");
    assert!(all[0].starts_with("[release] packaging/wheel/build.txt:1:"));
    assert!(all[0].contains(RECORD));
    assert_eq!(beyond, Vec::<&String>::new());
}

/// The stage runs for a change to any file under `.github/`, a workflow or
/// an action added among them, and to each file beyond it that configures a
/// credentialed job.
///
/// Scenario: a change of one file at a time: a workflow added beside the
/// release's, an action, and the code owners' file, all under `.github/`;
/// then a root `rust-toolchain`, `rust-toolchain.toml`, cargo's
/// configuration, a root `.npmrc` and a root `package.json`. What varies is
/// the file.
///
/// Expected behavior:
/// - each change runs the stage.
#[test]
fn a_change_under_github_or_to_what_configures_a_credentialed_job_runs_the_stage() {
    let decide = |tracked: &str| {
        let fake = tree()
            .in_git(tracked, "")
            .answering("git ls-tree", exits(0, ""));
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change = xtask::changed::read(&fake, &context.root, &xtask::changed::Base::Default)
            .expect("the fake answers git");
        Release.decide(&context)
    };

    for path in [
        "A\0.github/workflows/extra.yml\0",
        "A\0.github/actions/up/action.yml\0",
        "M\0.github/CODEOWNERS\0",
        "A\0rust-toolchain\0",
        "M\0rust-toolchain.toml\0",
        "M\0.cargo/config.toml\0",
        "A\0.npmrc\0",
        "A\0package.json\0",
    ] {
        assert_eq!(decide(path), Decision::Run, "{path}");
    }
}
