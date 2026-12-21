// SPDX-License-Identifier: Apache-2.0
//! The release's part of the tool, over the fake machine of `verify`'s tests:
//! the stage `release`, on the release's own files as the tree holds them,
//! with one fault planted in each case beside the tree's clean run, and a
//! version bump that must pass; the workflow under the shape that
//! `cargo xtask ci shape` asks of every workflow; and, in `doctor.rs`, `doctor --release`,
//! which checks the tools that only the release runs.

#[expect(
    dead_code,
    reason = "the fake machine serves three test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

mod all;
mod copies;
mod doctor;
mod forms;
mod image;
mod listed;
mod numbers;
mod signers;
mod tag;

use xtask::ci::shape;
use xtask::context::Context;
use xtask::release::Release;
use xtask::stage::{Decision, Stage};

use copies::COPIES;
use fake::release::{
    python, release_internal, release_listing, release_listing_at, release_manifests,
    release_manifests_at, release_version,
};
use fake::{Fake, ROOT_MANIFEST, exits, metadata};
use image::IMAGE;

const WORKFLOW: (&str, &str) = (
    "/r/.github/workflows/release.yml",
    include_str!("../../../../.github/workflows/release.yml"),
);
const PRODUCER: (&str, &str) = (
    "/r/packaging/package.py",
    include_str!("../../../../packaging/package.py"),
);
const PUBLISHED: (&str, &str) = (
    "/r/packaging/published.py",
    include_str!("../../../../packaging/published.py"),
);
const LAUNCHER: (&str, &str) = (
    "/r/packaging/npm/munus.js",
    include_str!("../../../../packaging/npm/munus.js"),
);
/// The locks that the stage's record holds, as the tree holds them.
const LOCKS: [(&str, &str); 2] = [
    (
        "/r/packaging/wheel/build.txt",
        include_str!("../../../../packaging/wheel/build.txt"),
    ),
    (
        "/r/packaging/musl/uv.txt",
        include_str!("../../../../packaging/musl/uv.txt"),
    ),
];

/// The internal crates' version `by` releases after the tree's own: `0.0.(N + by)`.
pub(crate) fn release_internal_after(by: u64) -> String {
    let n = release_internal();
    let number = n
        .trim_start_matches("0.0.")
        .parse::<u64>()
        .unwrap_or_default();
    format!("0.0.{}", number + by)
}

/// The program's version one minor release after the tree's own, `X.(Y + 1).0`,
/// with `suffix` after it (`""`, or a pre-release such as `-rc.1`).
pub(crate) fn release_next_minor(suffix: &str) -> String {
    let now = release_version();
    let mut parts = now
        .split('.')
        .map(|part| part.parse::<u64>().unwrap_or_default());
    let (major, minor) = (
        parts.next().unwrap_or_default(),
        parts.next().unwrap_or_default(),
    );
    format!("{major}.{}.0{suffix}", minor + 1)
}

/// The fake machine with the release's files as the tree holds them.
fn tree() -> Fake {
    Fake::clean()
        .with_file(WORKFLOW.0, WORKFLOW.1)
        .with_file(IMAGE.0, IMAGE.1)
        .with_file(COPIES.0, COPIES.1)
        .with_file(PRODUCER.0, PRODUCER.1)
        .with_file(PUBLISHED.0, PUBLISHED.1)
        .with_file(LAUNCHER.0, LAUNCHER.1)
        .with_file(LOCKS[0].0, LOCKS[0].1)
        .with_file(LOCKS[1].0, LOCKS[1].1)
}

/// The stage's findings on `fake`, one line each.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, which fails the test that calls it"
)]
fn found(fake: &Fake) -> Vec<String> {
    let context = Context::load(fake).expect("the fake answers cargo metadata");
    let mut outcome = Release.run(&context, fake);
    outcome.settle();
    assert_eq!(outcome.failures, Vec::new());
    outcome.findings.iter().map(ToString::to_string).collect()
}

/// The head of each line: `[id] path:line`.
fn heads(lines: &[String]) -> Vec<&str> {
    lines
        .iter()
        .filter_map(|line| line.split_once(": ").map(|(head, _)| head))
        .collect()
}

/// The line of `text` that starts with `start`, counted from 1.
fn line_of(text: &str, start: &str) -> usize {
    text.lines()
        .position(|line| line.starts_with(start))
        .map_or(0, |index| index + 1)
}

/// The stage finds nothing in the release's files as the tree holds them.
///
/// Scenario: the fake machine with the release's workflow, the workflows of
/// the image of `main` and of the copies of CI's images, its producer, the
/// script that asks the registries, the npm launcher and the two locks as the
/// tree holds them, and every program answering as on a clean tree.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives no finding;
/// - it runs `uv` five times, then once for each script's cases in the order
///   the stage lists them, each of these as the whole line
///   `uv run --no-project <script> <command>`;
/// - one of its runs holds `node packaging/npm/check.js`;
/// - its first two runs of `uv` are the whole lines
///   `uv run --no-project packaging/package.py files` and
///   `uv run --no-project packaging/package.py manifests`;
/// - its third ends with the closed environment's, the policies' and the
///   approved run's files under `/r/target/xtask/release/gate/`, and its fourth
///   with the open environment's, the policies' and the unapproved run's.
#[test]
fn the_release_s_files_as_the_tree_holds_them_are_clean() {
    let fake = tree();

    assert_eq!(found(&fake), Vec::<String>::new());
    let ran = fake.lines("uv run");
    let cases = xtask::release::cases::SCRIPTS;
    assert_eq!(ran.len(), 5 + cases.len(), "{ran:?}");
    for (index, (path, argument, _)) in cases.iter().enumerate() {
        assert_eq!(
            ran[5 + index],
            format!("uv run --no-project {path} {argument}")
        );
    }
    assert!(fake.ran("node packaging/npm/check.js"));
    assert_eq!(ran[0], "uv run --no-project packaging/package.py files");
    assert_eq!(ran[1], "uv run --no-project packaging/package.py manifests");
    assert!(ran[2].ends_with("gate/closed.json /r/target/xtask/release/gate/policies.json /r/target/xtask/release/gate/approved.json"));
    assert!(ran[3].ends_with("gate/open.json /r/target/xtask/release/gate/policies.json /r/target/xtask/release/gate/unapproved.json"));
}

/// The rules of `cargo xtask ci shape` find nothing in the release's workflow
/// as held, and find a download by a braced pattern.
///
/// Scenario: the release's workflow as the tree holds it, judged by the shape
/// that `cargo xtask ci shape` judges a workflow by; and a copy of it that
/// downloads the platforms' artefacts and the chooser's by one braced pattern.
///
/// Expected behavior:
/// - the workflow as held gives no finding;
/// - the braced pattern gives a finding that holds
///   `fetches the run's artefacts by name`.
#[test]
fn the_workflow_holds_the_shape_that_ci_asks_of_every_workflow() {
    let path = ".github/workflows/release.yml";
    let one = "pattern: platform-${{ matrix.target }}";
    let braced = WORKFLOW.1.replacen(
        one,
        "pattern: \"{platform-${{ matrix.target }},chooser}\"",
        1,
    );

    assert_eq!(shape::findings(path, WORKFLOW.1), Vec::new());
    let found = shape::findings(path, &braced);
    assert!(
        found.iter().any(|finding| finding
            .message
            .contains("fetches the run's artefacts by name")),
        "{found:?}"
    );
}

/// The stage passes a plain version bump that moves every place.
///
/// Scenario: the tree's release files with each quoted version of the root
/// `Cargo.toml` equal to the program's, the workspace's version and the wire's
/// requirement, at the next minor version, and the producer's files and
/// manifests with every mention of the version moved to it.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives no finding.
#[test]
fn a_plain_version_bump_moves_every_place_and_passes() {
    let now = release_version();
    let next = release_next_minor("");
    let next = next.as_str();
    let fake = tree()
        .with_file(
            ROOT_MANIFEST.0,
            &ROOT_MANIFEST
                .1
                .replace(&format!("\"{now}\""), &format!("\"{next}\"")),
        )
        .answering(
            "package.py files",
            exits(0, &release_listing_at(next, &release_internal())),
        )
        .answering(
            "package.py manifests",
            exits(0, &release_manifests_at(next)),
        );

    assert_eq!(found(&fake), Vec::<String>::new());
}

/// The stage passes a pre-release with the wheels in `PyPI`'s spelling, and
/// finds them in the version's own.
///
/// Scenario: the tree's release files with each quoted version of the root
/// `Cargo.toml` equal to the program's, the workspace's version and the wire's
/// requirement, at the next minor's first release candidate, `-rc.1`, and the
/// producer's files and manifests with every mention of the version moved to
/// it, the wheels' names and the metadata's `Version:` spelt as `PyPI` spells
/// it (`rc1`); then the producer listing every file, the wheels among them, in
/// the version's own spelling.
///
/// Expected behavior:
/// - with the wheels in `PyPI`'s spelling, the stage runs with no tool failure
///   and gives no finding;
/// - with them in the version's own spelling, the stage runs with no tool
///   failure and gives one finding, whose message holds one run of words: the
///   `darwin-arm64` wheel's name at that spelling, in backticks, then
///   `does not carry the workspace's version`, then the version as `PyPI`
///   spells it, in backticks.
#[test]
fn a_pre_release_passes_with_the_wheels_in_pypi_s_spelling_and_not_in_semver_s() {
    let now = release_version();
    let next = release_next_minor("-rc.1");
    let next = next.as_str();
    let pypi = release_next_minor("rc1");
    let listing = release_listing_at(next, &release_internal());
    let fake = tree()
        .with_file(
            ROOT_MANIFEST.0,
            &ROOT_MANIFEST
                .1
                .replace(&format!("\"{now}\""), &format!("\"{next}\"")),
        )
        .answering("package.py files", exits(0, &listing))
        .answering(
            "package.py manifests",
            exits(0, &release_manifests_at(next)),
        );

    assert_eq!(found(&fake), Vec::<String>::new());
    let semver = listing.replace(&format!("munus-{pypi}-py3"), &format!("munus-{next}-py3"));
    let found = found(&fake.answering("package.py files", exits(0, &semver)));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains(&format!("`munus-{next}-py3-none-macosx_11_0_arm64.whl` does not carry the workspace's version `{pypi}`")));
}

/// The stage finds a version in no form of a release, and does not run the
/// producer.
///
/// Scenario: the tree's release files with each quoted version of the root
/// `Cargo.toml` equal to the program's, the workspace's version and the wire's
/// requirement, set to `0.2.0+build.1`, a version with build metadata.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives one finding, at the line of
///   `Cargo.toml` that opens with `version = `;
/// - its message holds `` `0.2.0+build.1` is not `X.Y.Z` or `X.Y.Z-alpha.N` ``;
/// - no run holds `package.py`.
#[test]
fn a_version_in_no_form_of_a_release_is_a_finding_and_the_producer_is_not_asked() {
    let now = release_version();
    let fake = tree().with_file(
        ROOT_MANIFEST.0,
        &ROOT_MANIFEST
            .1
            .replace(&format!("\"{now}\""), "\"0.2.0+build.1\""),
    );

    let found = found(&fake);

    assert_eq!(
        heads(&found),
        [format!(
            "[release] Cargo.toml:{}",
            line_of(ROOT_MANIFEST.1, "version = ")
        )]
    );
    assert!(found[0].contains("`0.2.0+build.1` is not `X.Y.Z` or `X.Y.Z-alpha.N`"));
    assert!(!fake.ran("package.py"));
}

/// The stage finds a workspace dependency and the lockfile at another version,
/// each finding naming every place.
///
/// Scenario: a workspace with the published crate `munus-wire`, which inherits
/// the workspace's version; the root `Cargo.toml` with a requirement by path of
/// a crate `munus-extra` at the workspace's version as its first requirement,
/// and its requirement of the wire, the one that names `crates/wire`, at
/// `0.0.9`; and a `Cargo.lock` that states the wire at `0.0.9`.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives two findings, at line 5 of
///   `Cargo.lock` and at the line of `Cargo.toml` that opens with `wire = `, in
///   that order;
/// - the first holds
///   `` `Cargo.lock` states `munus-wire` at `0.0.9`, and the program is at ``
///   and the workspace's version;
/// - the second holds the same words for `Cargo.toml`;
/// - both hold `` `[workspace.dependencies]` `` and `` `Cargo.lock` ``.
#[test]
fn a_workspace_dependency_and_the_lockfile_at_another_version_are_findings_that_name_every_place() {
    let now = release_version();
    // A crate required at the program's version before the wire, so that the
    // replace must find the wire's own requirement.
    let manifest = ROOT_MANIFEST
        .1
        .replace(
            "[workspace.dependencies]\n",
            &format!("[workspace.dependencies]\nextra = {{ package = \"munus-extra\", path = \"crates/extra\", version = \"{now}\" }}\n"),
        )
        .replacen(
            &format!("path = \"crates/wire\", version = \"{now}\""),
            "path = \"crates/wire\", version = \"0.0.9\"",
            1,
        );
    let lock = "version = 4\n\n[[package]]\nname = \"munus-wire\"\nversion = \"0.0.9\"\n";
    let fake = tree()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
        )
        .with_file(ROOT_MANIFEST.0, &manifest)
        .with_file("/r/Cargo.lock", lock);

    let found = found(&fake);

    assert_eq!(
        heads(&found),
        [
            "[release] Cargo.lock:5".to_owned(),
            format!("[release] Cargo.toml:{}", line_of(&manifest, "wire = ")),
        ]
    );
    assert!(found[0].contains(&format!(
        "`Cargo.lock` states `munus-wire` at `0.0.9`, and the program is at `{now}`"
    )));
    assert!(found[1].contains(&format!(
        "`Cargo.toml` states `munus-wire` at `0.0.9`, and the program is at `{now}`"
    )));
    assert!(
        found.iter().all(
            |line| line.contains("`[workspace.dependencies]`") && line.contains("`Cargo.lock`")
        )
    );
}

/// The stage finds a line that spells the version or the scope, at that line.
///
/// Scenario: the tree's release files with a comment naming a folder at the
/// workspace's version added as the workflow's last line, and a line that sets
/// the scope `@munus` added to the script that asks the registries.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives two findings, at the
///   workflow's last line and at the script's line, in that order;
/// - the first holds
///   ``spells the version `<the version>`, which `Cargo.toml` states once``;
/// - the second holds
///   ``spells the scope `@munus`, which `packaging/release.toml` states once``.
#[test]
fn a_line_that_spells_the_version_or_the_scope_is_a_finding_at_that_line() {
    let workflow = format!(
        "{}      # see artefacts/{}/\n",
        WORKFLOW.1,
        release_version()
    );
    let published = PUBLISHED
        .1
        .replacen("import base64", "SCOPE = '@munus'\nimport base64", 1);
    let fake = tree()
        .with_file(WORKFLOW.0, &workflow)
        .with_file(PUBLISHED.0, &published);

    let found = found(&fake);

    assert_eq!(
        heads(&found),
        [
            format!(
                "[release] .github/workflows/release.yml:{}",
                workflow.lines().count()
            ),
            format!(
                "[release] packaging/published.py:{}",
                line_of(&published, "SCOPE = ")
            ),
        ]
    );
    assert!(found[0].contains(&format!(
        "spells the version `{}`, which `Cargo.toml` states once",
        release_version()
    )));
    assert!(
        found[1].contains("spells the scope `@munus`, which `packaging/release.toml` states once")
    );
}

/// The stage finds a home that states no scope, at the home, and judges nothing
/// else.
///
/// Scenario: the tree's release files with `npm-scope` taken out of
/// `packaging/release.toml`.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives one finding, at
///   `packaging/release.toml:1`;
/// - its message holds ``states no `npm-scope` ``;
/// - no run holds `package.py`.
#[test]
fn a_home_that_states_no_scope_is_a_finding_at_the_home_and_nothing_else_is_judged() {
    let home = fake::release::RELEASE_HOME
        .1
        .replace("npm-scope = \"@munus\"", "");
    let fake = tree().with_file(fake::release::RELEASE_HOME.0, &home);

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/release.toml:1"]);
    assert!(found[0].contains("states no `npm-scope`"));
    assert!(!fake.ran("package.py"));
}

/// The stage finds an artefact that the producer names at another version.
///
/// Scenario: the producer lists its files with the `darwin-arm64` npm package
/// at `0.0.9`, and every other file at its version as the tree holds it.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives one finding, at
///   `packaging/package.py:1`;
/// - its message holds
///   `` `munus-darwin-arm64-0.0.9.tgz` does not carry the workspace's version``.
#[test]
fn an_artefact_the_producer_names_at_another_version_is_a_finding() {
    let listing = release_listing().replace(
        &format!("munus-darwin-arm64-{}.tgz", release_version()),
        "munus-darwin-arm64-0.0.9.tgz",
    );
    let fake = tree().answering("package.py files", exits(0, &listing));

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/package.py:1"]);
    assert!(
        found[0].contains("`munus-darwin-arm64-0.0.9.tgz` does not carry the workspace's version")
    );
}

/// The stage finds a platform's package, or the wheel's metadata, at another
/// version.
///
/// Scenario: the producer's manifests with the version of the first platform's
/// npm package, and no other, at `0.0.9`; and, apart, with the wheel's
/// `METADATA` naming `0.0.9` in its one `Version:` line, the client's
/// metadata at the version.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the package gives one finding, at `packaging/package.py:1`, whose message
///   holds ``The npm package `@munus/darwin-arm64` is at `0.0.9` ``;
/// - the metadata gives one finding, at the same place, whose message holds
///   `` `METADATA` names `munus` at `0.0.9` ``.
#[test]
fn a_platform_s_package_or_the_metadata_at_another_version_is_a_finding() {
    let now = release_version();
    let platform = release_manifests().replacen(
        &format!("\"version\":\"{now}\""),
        "\"version\":\"0.0.9\"",
        1,
    );
    let held = format!("Name: munus\\nVersion: {}", python(&now));
    let metadata = release_manifests().replace(&held, "Name: munus\\nVersion: 0.0.9");

    let first = found(&tree().answering("package.py manifests", exits(0, &platform)));
    let second = found(&tree().answering("package.py manifests", exits(0, &metadata)));

    assert_eq!(heads(&first), ["[release] packaging/package.py:1"]);
    assert!(first[0].contains("The npm package `@munus/darwin-arm64` is at `0.0.9`"));
    assert_eq!(heads(&second), ["[release] packaging/package.py:1"]);
    assert!(second[0].contains("`METADATA` names `munus` at `0.0.9`"));
}

/// The stage finds a publishing job outside the gate, at the job.
///
/// Scenario: the tree's workflow, held against the stage's record of the held
/// jobs as the tree holds it, with every publishing job's gate run with
/// `--report`.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives eighteen findings;
/// - six of them hold
///   ``differs from what `tools/xtask/src/release/held.yml` holds``;
/// - six of them hold `which is not the step the stage states there`, one
///   for each gate of a job bound to the environment;
/// - six of them hold ``does not run `packaging/gate.py` ``, and they are
///   paired in turn with `publish-crates`, `publish-pypi`, `publish-npm`,
///   `publish-image`, `publish-github` and `rehearse-tag`: each one paired opens at its job's
///   line of the workflow
///   and holds
///   ``does not run `packaging/gate.py` as its first step after the checkout``.
#[test]
fn a_publishing_job_outside_the_gate_is_a_finding_at_the_job() {
    let workflow = WORKFLOW.1.replace(
        "        run: python3 -I packaging/gate.py\n",
        "        run: python3 -I packaging/gate.py --report\n",
    );
    let fake = tree().with_file(WORKFLOW.0, &workflow);

    let found = found(&fake);
    let gate: Vec<&String> = found
        .iter()
        .filter(|line| line.contains("does not run `packaging/gate.py`"))
        .collect();
    let recorded: Vec<&String> = found
        .iter()
        .filter(|line| line.contains("differs from what `tools/xtask/src/release/held.yml` holds"))
        .collect();

    let stated: Vec<&String> = found
        .iter()
        .filter(|line| line.contains("which is not the step the stage states there"))
        .collect();

    assert_eq!(found.len(), 18, "{found:?}");
    assert_eq!(recorded.len(), 6, "{found:?}");
    assert_eq!(stated.len(), 6, "{found:?}");
    assert_eq!(gate.len(), 6, "{found:?}");
    for (line, job) in gate.iter().zip([
        "publish-crates",
        "publish-pypi",
        "publish-npm",
        "publish-image",
        "publish-github",
        "rehearse-tag",
    ]) {
        assert!(
            line.starts_with(&format!(
                "[release] .github/workflows/release.yml:{}",
                line_of(&workflow, &format!("  {job}:"))
            )),
            "{line}"
        );
        assert!(
            line.contains("does not run `packaging/gate.py` as its first step after the checkout")
        );
    }
}

/// The stage finds a gate whose answer passes the open environment.
///
/// Scenario: the gate's answer for the open environment's unapproved run is
/// written to pass, printing `gate.py: passes`; every other program answers as
/// on a clean tree.
///
/// Expected behavior:
/// - the stage runs with no tool failure and gives one finding, at
///   `packaging/gate.py:1`;
/// - its message holds `The gate gives 0 refusals of four, and passes: true`.
#[test]
fn a_gate_that_lets_an_open_environment_through_is_a_finding() {
    let fake = tree().answering("gate/open.json", exits(0, "gate.py: passes\n"));

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] packaging/gate.py:1"]);
    assert!(found[0].contains("The gate gives 0 refusals of four, and passes: true"));
}

/// The fake's workspace with a published crate, `munus-wire`, beside `xtask`.
fn with_a_published_crate() -> String {
    metadata("0.13.6").replace(
        r#"{"packages":["#,
        r#"{"packages":[{"name":"munus-wire","manifest_path":"/r/crates/wire/Cargo.toml","publish":null,"description":"The wire.","license":"Apache-2.0","repository":"https://example.invalid/munus","readme":"README.md","dependencies":[],"targets":[{"name":"munus_wire","kind":["lib"]}]},"#,
    )
}

/// The stage finds a published crate that states its own version, at that line.
///
/// Scenario: a workspace with the published crate `munus-wire`, whose manifest
/// states the workspace's version as its own; and then the same crate
/// inheriting the workspace's version.
///
/// Expected behavior:
/// - the stage runs with no tool failure each time;
/// - the crate that states its own gives one finding, at line 3 of its
///   manifest, whose message holds
///   `` `munus-wire` states a version of its own``;
/// - the crate that inherits gives no finding.
#[test]
fn a_published_crate_that_states_its_own_version_is_a_finding_at_that_line() {
    let fake = tree()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            &format!(
                "[package]\nname = \"munus-wire\"\nversion = \"{}\"\n",
                release_version()
            ),
        );

    let found = found(&fake);

    assert_eq!(heads(&found), ["[release] crates/wire/Cargo.toml:3"]);
    assert!(found[0].contains("`munus-wire` states a version of its own"));
    let fake = tree()
        .answering("cargo metadata", exits(0, &with_a_published_crate()))
        .with_file(
            "/r/crates/wire/Cargo.toml",
            "[package]\nname = \"munus-wire\"\nversion.workspace = true\n",
        );
    assert_eq!(self::found(&fake), Vec::<String>::new());
}

/// The stage runs for a file of the release or the root manifest, and for
/// nothing else.
///
/// Scenario: a workspace with the published crate `munus-wire`, and a change of
/// one file at a time: `packaging/release.toml`, the release's workflow, the
/// root `Cargo.toml`, the crate's manifest and the Python client's project;
/// then the crate's source and `Cargo.lock`. What varies is the changed file.
///
/// Expected behavior:
/// - each of the first five runs the stage;
/// - each of the last two skips it.
#[test]
fn the_stage_runs_for_a_file_of_the_release_or_the_root_manifest_and_for_nothing_else() {
    let decide = |tracked: &str| {
        let fake = tree()
            .answering("cargo metadata", exits(0, &with_a_published_crate()))
            .in_git(tracked, "");
        let mut context = Context::load(&fake).expect("the fake answers cargo metadata");
        context.change = xtask::changed::read(&fake, &context.root, &xtask::changed::Base::Default)
            .expect("the fake answers git");
        Release.decide(&context)
    };

    for path in [
        "M\0packaging/release.toml\0",
        "M\0.github/workflows/release.yml\0",
        "M\0Cargo.toml\0",
        "M\0crates/wire/Cargo.toml\0",
        "M\0sdk/python/pyproject.toml\0",
    ] {
        assert_eq!(decide(path), Decision::Run, "{path}");
    }
    // A version bump changes the root manifest beside the lockfile, and a
    // change to the lockfile alone runs no script (`changes.rs`).
    for path in ["M\0crates/wire/src/lib.rs\0", "M\0Cargo.lock\0"] {
        assert!(matches!(decide(path), Decision::Skip(_)), "{path}");
    }
}
