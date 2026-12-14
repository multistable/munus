// SPDX-License-Identifier: Apache-2.0
//! `doctor --release`: the tools that only the release runs, each at its pin
//! in `[package.metadata.pins]`, checked where the release runs and nowhere
//! else.

use xtask::finding::Exit;

use crate::fake::{Answer, Fake, MANIFEST, exits, manifest, metadata, run};

/// The release's tools and their pins, as the fake's manifest pins them.
const PINS: [(&str, &str); 6] = [
    ("cargo-cyclonedx", "0.5.10"),
    ("cargo-about", "0.9.3"),
    ("twine", "7.0.0"),
    ("check-wheel-contents", "0.6.3"),
    ("wheel", "0.48.0"),
    ("pypi-attestations", "0.0.31"),
];

/// The fake machine with the release's tools pinned, and each reporting its
/// pin but `cargo-cyclonedx`, which reports `found`.
fn with_release_tools(found: &str) -> Fake {
    let listed: Vec<String> = PINS
        .iter()
        .map(|(tool, pin)| format!(r#""{tool}":"{pin}""#))
        .collect();
    let lines = PINS
        .iter()
        .map(|(tool, pin)| format!("{tool} = \"{pin}\""))
        .collect::<Vec<_>>()
        .join("\n")
        + "\n";
    Fake::clean()
        .answering(
            "cargo metadata",
            exits(
                0,
                &metadata("0.13.6").replace(
                    r#""jscpd":"5.4.3""#,
                    &format!(r#""jscpd":"5.4.3",{}"#, listed.join(",")),
                ),
            ),
        )
        .with_file(MANIFEST, &format!("{}{lines}", manifest("0.13.6")))
        .answering(
            "cyclonedx --version",
            exits(0, &format!("cargo-cyclonedx {found}\n")),
        )
        .answering("about --version", exits(0, "cargo-about 0.9.3\n"))
        .answering(
            "twine --version",
            exits(0, "twine version 7.0.0 (readme-renderer: 46.0)\n"),
        )
        .answering(
            "check-wheel-contents --version",
            exits(0, "check-wheel-contents 0.6.3\n"),
        )
        .answering("wheel version", exits(0, "wheel 0.48.0\n"))
        .answering(
            "pypi-attestations --version",
            exits(0, "pypi-attestations 0.0.31\n"),
        )
        .with_file(RELEASE_HOME, &format!("[image]\nbase = \"{BASE}\"\n"))
        .answering(
            "imagetools inspect --raw",
            exits(0, &index(&["amd64", "arm64"])),
        )
}

/// The release's home, as the fake holds it.
const RELEASE_HOME: &str = "/r/packaging/release.toml";

/// The base the fake's home pins, by a digest.
const BASE: &str = "gcr.io/distroless/static-debian12:nonroot@sha256:afa5c872c891853ca7fcf1f12c3edb23f7eeef36189728842dd51042ff57f7ab";

/// An image index of Linux images of `architectures`.
fn index(architectures: &[&str]) -> String {
    let manifests: Vec<String> = architectures
        .iter()
        .map(|architecture| {
            format!(r#"{{"platform":{{"os":"linux","architecture":"{architecture}"}}}}"#)
        })
        .collect();
    format!(r#"{{"manifests":[{}]}}"#, manifests.join(","))
}

/// `doctor --release` checks the release's tools, and `doctor` alone does not.
///
/// Scenario: the fake machine with the release's six tools pinned in
/// `[package.metadata.pins]`, each reporting its pin; and, apart, another such
/// machine.
///
/// Expected behavior:
/// - `doctor --release` exits 0;
/// - its runs hold `cargo cyclonedx --version` and `cargo about --version`;
/// - they hold `uvx --from twine==7.0.0 twine --version`,
///   `uvx --from check-wheel-contents==0.6.3 check-wheel-contents --version`,
///   `uvx --from wheel==0.48.0 wheel version` and
///   `uvx --from pypi-attestations==0.0.31 pypi-attestations --version`;
/// - no run holds `nextest --version`, nor `rustc --version`;
/// - `doctor` on the other machine exits 0, and no run of it holds
///   `cyclonedx --version`, nor `twine`.
#[test]
fn doctor_release_checks_the_release_s_tools_alone() {
    let fake = with_release_tools("0.5.10");

    let checked = run("doctor --release", &fake);

    assert_eq!(checked.exit, Exit::Clean, "{:?}", checked.out);
    assert!(fake.ran("cargo cyclonedx --version"));
    assert!(fake.ran("cargo about --version"));
    assert!(fake.ran("uvx --from twine==7.0.0 twine --version"));
    assert!(fake.ran("uvx --from check-wheel-contents==0.6.3 check-wheel-contents --version"));
    assert!(fake.ran("uvx --from wheel==0.48.0 wheel version"));
    assert!(fake.ran("uvx --from pypi-attestations==0.0.31 pypi-attestations --version"));
    assert!(fake.ran(&format!("docker buildx imagetools inspect --raw {BASE}")));
    assert!(!fake.ran("nextest --version") && !fake.ran("rustc --version"));
    let fake = with_release_tools("0.5.10");
    assert_eq!(run("doctor", &fake).exit, Exit::Clean);
    assert!(!fake.ran("cyclonedx --version") && !fake.ran("twine"));
}

/// `doctor --release` finds a release tool at another version, at its pin.
///
/// Scenario: the release's six tools pinned, each reporting its pin but
/// `cargo-cyclonedx`, which reports `0.5.9` where its pin is `0.5.10`.
///
/// Expected behavior:
/// - `doctor --release` exits with findings;
/// - it prints one line, the whole `PIN-001` finding at line 15 of
///   `tools/xtask/Cargo.toml`: the version reported against the pin, with
///   installing the pinned version, or moving the pin, as its fix.
#[test]
fn doctor_release_finds_the_release_s_tool_at_another_version_at_its_pin() {
    let checked = run("doctor --release", &with_release_tools("0.5.9"));

    assert_eq!(checked.exit, Exit::Findings);
    assert_eq!(
        checked.out,
        [
            "[PIN-001] tools/xtask/Cargo.toml:15: `cargo cyclonedx --version` reports 0.5.9, and the pin is 0.5.10. — fix: Install it with `cargo install --locked cargo-cyclonedx --version 0.5.10`. Or set the pin to 0.5.9 in the change that moves the tool to it."
        ]
    );
}

/// `doctor --release` finds the release's tools unpinned, and fails as a tool
/// when one is missing.
///
/// Scenario: a clean machine whose manifest pins none of the release's six
/// tools; and a machine with the six pinned, each reporting its pin, where
/// `cargo cyclonedx` is not installed, and answers that there is no such
/// command.
///
/// Expected behavior:
/// - with no pins, `doctor --release` exits with findings, seven lines;
/// - some line holds ``The tool `cargo-cyclonedx` has no pin.``, and some line
///   holds ``The tool `cargo-about` has no pin.``; and one line is at
///   `packaging/release.toml`, of the image's base, which the clean machine's
///   registry does not answer;
/// - with `cargo cyclonedx` missing, it exits as a tool that failed.
#[test]
fn doctor_release_finds_the_release_s_tools_unpinned_and_fails_when_one_is_missing() {
    let unpinned = run("doctor --release", &Fake::clean());

    assert_eq!(unpinned.exit, Exit::Findings);
    assert_eq!(unpinned.out.len(), 7, "{:?}", unpinned.out);
    assert!(
        unpinned
            .out
            .iter()
            .any(|line| line.starts_with("[PIN-001] packaging/release.toml:")),
        "{:?}",
        unpinned.out
    );
    for tool in ["cargo-cyclonedx", "cargo-about"] {
        assert!(
            unpinned
                .out
                .iter()
                .any(|line| line.contains(&format!("The tool `{tool}` has no pin."))),
            "{:?}",
            unpinned.out
        );
    }
    let missing = run(
        "doctor --release",
        &with_release_tools("0.5.10").answering(
            "cyclonedx --version",
            Answer::Exits(
                101,
                String::new(),
                "error: no such command: `cyclonedx`\n".to_owned(),
            ),
        ),
    );
    assert_eq!(missing.exit, Exit::ToolFailed);
}

/// `doctor --release` holds the image's base to an index of both platforms at
/// its pinned digest, as the registry holds it.
///
/// Scenario: the release's tools at their pins, and the base pinned by its
/// digest, the registry answering in turn: an index of `linux/amd64` and
/// `linux/arm64`; one of `linux/amd64` alone; and no image at that digest.
///
/// Expected behavior:
/// - with both platforms, `doctor --release` exits 0;
/// - with one, it exits with one finding at line 2 of
///   `packaging/release.toml` naming the platforms held;
/// - with none, it exits with one finding there that holds `The registry
///   holds no image at the base's pin`.
#[test]
fn doctor_release_holds_the_image_s_base_to_both_platforms_at_its_digest() {
    let both = run("doctor --release", &with_release_tools("0.5.10"));
    let one = run(
        "doctor --release",
        &with_release_tools("0.5.10")
            .answering("imagetools inspect --raw", exits(0, &index(&["amd64"]))),
    );
    let none = run(
        "doctor --release",
        &with_release_tools("0.5.10")
            .answering("imagetools inspect --raw", exits(1, "ERROR: not found\n")),
    );

    assert_eq!(both.exit, Exit::Clean, "{:?}", both.out);
    assert_eq!(
        (one.exit, one.out.len()),
        (Exit::Findings, 1),
        "{:?}",
        one.out
    );
    assert!(
        one.out[0].starts_with("[PIN-001] packaging/release.toml:2:")
            && one.out[0].contains(r#"["amd64"]"#),
        "{:?}",
        one.out
    );
    assert_eq!(
        (none.exit, none.out.len()),
        (Exit::Findings, 1),
        "{:?}",
        none.out
    );
    assert!(none.out[0].contains("The registry holds no image at the base's pin"));
}
