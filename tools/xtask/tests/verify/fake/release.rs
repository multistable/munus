// SPDX-License-Identifier: Apache-2.0
//! The fake machine's part of the release: the files the stage `release`
//! reads as the tree holds them, at the tree's own version or another, and
//! what the release's scripts answer on a clean machine.

use super::{Answer, ROOT_MANIFEST, exits};

/// The home of the release's names, as the tree holds it.
pub const RELEASE_HOME: (&str, &str) = (
    "/r/packaging/release.toml",
    include_str!("../../../../../packaging/release.toml"),
);

/// The workspace's version, as the root manifest the fake reads states it,
/// so that a version bump moves the fake's release with it.
pub fn release_version() -> String {
    ROOT_MANIFEST
        .1
        .lines()
        .skip_while(|line| line.trim() != "[workspace.package]")
        .find_map(|line| line.strip_prefix("version = \""))
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or_default()
        .to_owned()
}

/// What the producer prints for the stage `release`: a part of the files a
/// release holds, at the version.
pub fn release_listing() -> String {
    release_listing_at(&release_version(), &release_internal())
}

/// The producer's part of the files a release holds, at the program's version
/// `v` and the internal crates' `n`, a wheel's name, and each of the Python
/// client's files, spelling `v` as `PyPI` does.
pub fn release_listing_at(v: &str, n: &str) -> String {
    let p = python(v);
    format!(
        "munus-{v}-aarch64-apple-darwin.tar.gz\nmunus-{p}-py3-none-macosx_11_0_arm64.whl\nmunus-darwin-arm64-{v}.tgz\nmunus-wire-{v}.crate\nmunus-cli-{n}.crate\nmunus-cli-{n}.crate.cdx.json\nmunus-munus-{v}.tgz\nmunus_client-{p}-py3-none-any.whl\nmunus_client-{p}.tar.gz\nmunus_client-{p}.cdx.json\n"
    )
}

/// `version` as `PyPI` spells it, which a wheel's name and its metadata carry:
/// a pre-release `X.Y.Z-alpha.N` as `X.Y.ZaN`.
pub fn python(version: &str) -> String {
    xtask::release::stated::python_spelling(version).unwrap_or_default()
}

/// The internal crates' version, `0.0.N`, as the root manifest the fake
/// reads requires it of `cli`.
pub fn release_internal() -> String {
    ROOT_MANIFEST
        .1
        .lines()
        .find(|line| line.starts_with("cli = "))
        .and_then(|line| line.split("version = \"").nth(1))
        .and_then(|rest| rest.split('"').next())
        .unwrap_or_default()
        .to_owned()
}

/// What the producer's `manifests` print, with one platform, at the version.
pub fn release_manifests() -> String {
    release_manifests_at(&release_version())
}

/// What the producer's `manifests` print, with one platform and the
/// TypeScript client, at `v`, the wheels' metadata and the Python client's
/// spelling it as `PyPI` does.
pub fn release_manifests_at(v: &str) -> String {
    let p = python(v);
    format!(
        r#"{{"packages":[{{"name":"@munus/darwin-arm64","version":"{v}","os":["darwin"],"cpu":["arm64"],"files":["bin/munus","NOTICE"]}},{{"name":"@munus/munus","version":"{v}","files":["bin/munus.js","NOTICE"],"optionalDependencies":{{"@munus/darwin-arm64":"{v}"}}}},{{"name":"@munus/client","version":"{v}","files":["dist","LICENSE","NOTICE"],"engines":{{"node":">=22.24.0"}},"publishConfig":{{"access":"public"}}}}],"metadata":"Metadata-Version: 2.4\nName: munus\nVersion: {p}\n","client":"Name: munus-client\nVersion: {p}\n"}}"#
    )
}

/// What `published.py check` prints of the stage's cases: for each registry,
/// nothing held, the same held, other bytes held.
const PUBLISHED_OUTCOMES: &str =
    "publish\nskip\nstop\npublish\nskip\nstop\npublish\nskip\nstop\npublish\nskip\nstop\n";

/// How many cases the `index`th script of the stage's table holds.
fn release_cases(index: usize) -> usize {
    xtask::release::cases::SCRIPTS
        .get(index)
        .map_or(0, |(_, _, count)| *count)
}

/// What a script of the release prints of its own cases when each of
/// `count` passes.
fn passing(count: usize) -> String {
    "pass: a case\n".repeat(count)
}

/// What the gate prints of an environment that is no gate, for a run no one
/// approved: its four reasons.
const GATE_REFUSES: &str = "gate.py: the environment `release` is no gate: it names no required reviewer.\ngate.py: the environment `release` is no gate: its deployments are not limited to chosen branches.\ngate.py: the environment `release` is no gate: administrators may bypass it.\ngate.py: the environment `release` is no gate: no reviewer approved this run.\n";

/// What the release's scripts answer on a clean machine: the producer's
/// listing and manifests, the gate's two verdicts, and every script's cases.
pub fn answers() -> Vec<(&'static str, Answer)> {
    vec![
        ("package.py files", exits(0, &release_listing())),
        ("package.py manifests", exits(0, &release_manifests())),
        (
            "gate/closed.json",
            exits(0, "gate.py: the environment `release` is a gate.\n"),
        ),
        ("gate/open.json", exits(1, GATE_REFUSES)),
        ("published.py check", exits(0, PUBLISHED_OUTCOMES)),
        ("package.py check", exits(0, &passing(release_cases(0)))),
        ("review.py check", exits(0, &passing(release_cases(1)))),
        ("gate.py check", exits(0, &passing(release_cases(2)))),
        ("published.py cases", exits(0, &passing(release_cases(3)))),
        ("approval.py check", exits(0, &passing(release_cases(4)))),
        (
            "npm/check.js",
            exits(0, &passing(xtask::release::cases::CHOOSER_COUNT)),
        ),
    ]
}
