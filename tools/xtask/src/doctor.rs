// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask doctor`: every pinned tool against the version in use.
//!
//! The compiler's pin lives in `rust-toolchain.toml`, its one home, which
//! rustup also reads. Every other pin lives in `[package.metadata.pins]` of
//! this crate's manifest, Node's exact version and pnpm's among them, and a
//! project's `package.json` that names a package manager or a version of
//! pnpm is a finding of `PIN-001` at that line ([`pins`]). A tool whose version differs from its
//! pin is a finding of `PIN-001`, with the fix; a tool that cannot say its
//! version has failed. Each target that `targets` of `rust-toolchain.toml`
//! names is pinned there too, and one that the compiler in use has not
//! installed is a finding of `PIN-001` at that line.
//!
//! A tool that only the release runs, such as `cargo-cyclonedx`, is pinned in
//! the same table and checked where the release runs: `doctor --release`
//! checks those tools alone, and `doctor` all the others. `doctor --release`
//! checks the container image's base too, against its registry ([`base`]).
//!
//! A program that a command runs and no pin fixes is [`programs`]'s:
//! `doctor --land` checks that `gh`, which `cargo xtask land` runs, starts
//! and says a version, and checks no pin.
//!
//! `Cargo.lock`, the pin of every dependency, is [`lockfile`]'s: `verify`
//! asserts it before any stage starts.

use crate::context::Context;
use crate::finding::lints::House;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::system::{Invocation, System};

pub mod base;
mod fix;
pub mod lockfile;
mod named;
pub mod pins;
pub mod programs;
pub mod toolchain;
mod version;

use version::unpinned;

pub use version::{channel, version};
pub(crate) use version::{entry, line_of};

/// The id of every finding of `doctor`: the pins and the tools in use agree.
pub const LINT: House = House::Pin001;

/// The file that pins the compiler, from the repository's root.
pub const TOOLCHAIN: &str = "rust-toolchain.toml";

/// The table of the manifest that holds the pins.
const TABLE: &str = "[package.metadata.pins]";

/// The table of the toolchain file that holds the compiler's pin.
pub(crate) const TOOLCHAIN_TABLE: &str = "[toolchain]";

/// The key of the toolchain file that holds the compiler's pin.
const CHANNEL: &str = "channel";

/// Returns the package that `uvx` runs `reuse` from, at `version`. The extra
/// spares the tool the system library `libmagic`, which it asks for otherwise.
#[must_use]
pub fn package(version: &str) -> String {
    format!("reuse[charset-normalizer]=={version}")
}

/// Names each tool that `doctor` checks against its pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pinned {
    /// The Rust compiler, which fixes cargo, rustfmt, Clippy and rustdoc.
    Rustc,
    /// The test runner.
    Nextest,
    /// The Python project manager that runs the models' tests and `uvx`.
    Uv,
    /// The licence checker, run through `uvx`.
    Reuse,
    /// The structural linter, which runs the rules of `xtask/src/rules/ast-grep`.
    AstGrep,
    /// The dependency policy's checker, which reads `deny.toml`.
    Deny,
    /// The finder of a dependency that nothing uses.
    Shear,
    /// The finder of code written twice.
    Jscpd,
    /// The runtime of the portal's build and of perch.
    Node,
    /// The package manager that installs the portal and perch, and builds
    /// the portal.
    Pnpm,
    /// The oldest Node that the repository's code for Node runs on: known
    /// to `doctor` as a pin, and checked by no run of it; `ci floor` runs
    /// the TypeScript client's suite on it, and refuses any other Node.
    NodeFloor,
    /// The workflows' linter, which the job `verify` of CI runs.
    Zizmor,
    /// The secret scanner, which the job `verify` of CI runs.
    Betterleaks,
    /// The chart's renderer and linter, which the stage `chart` runs.
    Helm,
    /// The writer of each artefact's bill of materials, which the release
    /// alone runs.
    Cyclonedx,
    /// The writer of the third-party notices that each artefact holds, which
    /// the release alone runs.
    About,
    /// The checker of a wheel's metadata, run through `uvx` by the release.
    Twine,
    /// The checker of a wheel's contents, run through `uvx` by the release.
    CheckWheelContents,
    /// The unpacker that checks each file of a wheel against its `RECORD`,
    /// run through `uvx` by the release.
    Wheel,
    /// The verifier of `PyPI`'s attestations, run through `uvx` by the release.
    PypiAttestations,
}

/// Names the tools that one run of `doctor` checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tools {
    /// Every tool that `verify` runs: `doctor`.
    Verify,
    /// Every tool that the release alone runs: `doctor --release`.
    Release,
    /// The programs that `cargo xtask land` runs and no pin fixes:
    /// `doctor --land`.
    Land,
}

/// Names the file that holds a tool's pin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PinFile {
    /// `[package.metadata.pins]` of this crate's manifest.
    Manifest,
    /// `channel` of `rust-toolchain.toml`.
    Toolchain,
}

impl Pinned {
    /// Every tool that only the release runs, which `doctor --release` checks.
    pub const RELEASE: [Self; 6] = [
        Self::Cyclonedx,
        Self::About,
        Self::Twine,
        Self::CheckWheelContents,
        Self::Wheel,
        Self::PypiAttestations,
    ];

    /// Every tool that `verify` or CI's job `verify` runs, which `doctor` checks.
    pub const ALL: [Self; 13] = [
        Self::Rustc,
        Self::Nextest,
        Self::Uv,
        Self::Reuse,
        Self::AstGrep,
        Self::Deny,
        Self::Shear,
        Self::Jscpd,
        Self::Node,
        Self::Pnpm,
        Self::Zizmor,
        Self::Betterleaks,
        Self::Helm,
    ];

    /// Returns the tool's name, as its pin spells it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rustc => "rustc",
            Self::Nextest => "cargo-nextest",
            Self::Uv => "uv",
            Self::Reuse => "reuse",
            Self::AstGrep => "ast-grep",
            Self::Deny => "cargo-deny",
            Self::Shear => "cargo-shear",
            Self::Jscpd => "jscpd",
            Self::Node => "node",
            Self::Pnpm => "pnpm",
            Self::NodeFloor => "node-floor",
            Self::Zizmor => "zizmor",
            Self::Betterleaks => "betterleaks",
            Self::Helm => "helm",
            Self::Cyclonedx => "cargo-cyclonedx",
            Self::About => "cargo-about",
            Self::Twine => "twine",
            Self::CheckWheelContents => "check-wheel-contents",
            Self::Wheel => "wheel",
            Self::PypiAttestations => "pypi-attestations",
        }
    }

    /// Returns the file that holds the tool's pin.
    #[must_use]
    pub const fn pin_file(self) -> PinFile {
        match self {
            Self::Rustc => PinFile::Toolchain,
            Self::Nextest
            | Self::Uv
            | Self::Reuse
            | Self::AstGrep
            | Self::Deny
            | Self::Shear
            | Self::Jscpd
            | Self::Cyclonedx
            | Self::About
            | Self::Twine
            | Self::CheckWheelContents
            | Self::Wheel
            | Self::PypiAttestations
            | Self::Zizmor
            | Self::Betterleaks
            | Self::Helm
            | Self::Node
            | Self::Pnpm
            | Self::NodeFloor => PinFile::Manifest,
        }
    }

    /// Returns the command that prints the version in use.
    #[must_use]
    pub fn asks(self, context: &Context, system: &dyn System, pin: &str) -> Invocation {
        let root = &context.root;
        match self {
            Self::Rustc => {
                let rustc = system.var("RUSTC").unwrap_or_else(|| "rustc".to_owned());
                Invocation::new(&rustc, &["--version"], root)
            }
            Self::Nextest => Invocation::new(&context.cargo, &["nextest", "--version"], root),
            Self::Uv => Invocation::new("uv", &["--version"], root),
            Self::Reuse => Invocation::new(
                "uvx",
                &["--from", &package(pin), "reuse", "--version"],
                root,
            ),
            Self::AstGrep => Invocation::new("ast-grep", &["--version"], root),
            Self::Deny => Invocation::new(&context.cargo, &["deny", "--version"], root),
            Self::Shear => Invocation::new(&context.cargo, &["shear", "--version"], root),
            Self::Jscpd => Invocation::new("jscpd", &["--version"], root),
            Self::Node | Self::NodeFloor => Invocation::new("node", &["--version"], root),
            Self::Pnpm => Invocation::new("pnpm", &["--version"], root),
            Self::Zizmor => Invocation::new("zizmor", &["--version"], root),
            Self::Betterleaks => Invocation::new("betterleaks", &["version"], root),
            Self::Helm => Invocation::new("helm", &["version", "--template", "{{.Version}}"], root),
            Self::Cyclonedx => Invocation::new(&context.cargo, &["cyclonedx", "--version"], root),
            Self::About => Invocation::new(&context.cargo, &["about", "--version"], root),
            Self::Twine | Self::CheckWheelContents | Self::PypiAttestations => Invocation::new(
                "uvx",
                &[
                    "--from",
                    &format!("{}=={pin}", self.name()),
                    self.name(),
                    "--version",
                ],
                root,
            ),
            Self::Wheel => Invocation::new(
                "uvx",
                &["--from", &format!("wheel=={pin}"), "wheel", "version"],
                root,
            ),
        }
    }

    /// Returns the line of `pins` that sets this tool's pin, or the line of
    /// its table when the pin is not there.
    fn line(self, pins: &Pins) -> u32 {
        let name = self.name();
        match self.pin_file() {
            PinFile::Manifest => line_of(&pins.text, TABLE, Some(name)),
            PinFile::Toolchain => line_of(&pins.text, TOOLCHAIN_TABLE, Some(CHANNEL)),
        }
    }
}

/// Holds one file of pins: its path from the root, and its text.
struct Pins {
    path: String,
    text: String,
}

/// Checks each pinned tool of `tools` against the version in use.
#[must_use]
pub fn check(context: &Context, system: &dyn System, tools: Tools) -> Outcome {
    let checked: &[Pinned] = match tools {
        Tools::Verify => &Pinned::ALL,
        Tools::Release => &Pinned::RELEASE,
        Tools::Land => return programs::check(context, system),
    };
    // A file that cannot be read costs the findings only their line, and each
    // falls on line 1; cargo read the manifest to find the pins, and a
    // toolchain file that cannot be read holds no pin, which is a finding.
    let read = |path: String| Pins {
        text: system.read(&context.root.join(&path)).unwrap_or_default(),
        path,
    };
    let manifest = read(context.manifest());
    let toolchain = read(TOOLCHAIN.to_owned());
    let mut outcome = Outcome::default();
    for &tool in checked {
        let (pins, pin) = match tool.pin_file() {
            PinFile::Manifest => (&manifest, context.pin(tool.name()).map(str::to_owned)),
            PinFile::Toolchain => (&toolchain, channel(&toolchain.text)),
        };
        match pin {
            Some(pin) => outcome.absorb(compare(tool, &pin, context, system, pins)),
            None => outcome.findings.push(unpinned(tool, pins)),
        }
    }
    if tools == Tools::Verify {
        let floor = context.pin(pins::FLOOR).unwrap_or_default();
        for project in pins::PROJECTS {
            let project = read(project.to_owned());
            outcome
                .findings
                .extend(second_homes(&project, &manifest.path));
            outcome
                .findings
                .extend(promise(&project, floor, &manifest.path));
        }
        outcome.findings.extend(toolchain::unnamed(&toolchain.text));
        for target in toolchain::targets(&toolchain.text) {
            outcome.absorb(toolchain::installed(
                &target,
                context,
                system,
                &toolchain.text,
            ));
        }
    }
    // Node's floor is a known pin, though no run of `doctor` checks it.
    let every = || {
        (Pinned::ALL.iter())
            .chain(Pinned::RELEASE.iter())
            .chain(std::iter::once(&Pinned::NodeFloor))
    };
    for pin in &context.pins {
        let homed = |tool: &Pinned| tool.name() == pin.tool;
        if every().any(|tool| homed(tool) && tool.pin_file() == PinFile::Manifest) {
            continue;
        }
        let fix = if every().any(homed) {
            format!("Remove the pin: the compiler's pin is `{CHANNEL}` in `{TOOLCHAIN}`.")
        } else {
            "Remove the pin, or add the tool to `Pinned` in `tools/xtask/src/doctor.rs`.".to_owned()
        };
        outcome.findings.push(Finding::new(
            LINT,
            &manifest.path,
            line_of(&manifest.text, TABLE, Some(&pin.tool)),
            &format!(
                "The pin `{}` names no tool that `doctor` reads from `{TABLE}`.",
                pin.tool
            ),
            &fix,
        ));
    }
    if tools == Tools::Release {
        outcome.absorb(base::check(context, system));
        outcome.absorb(named::check(context, system));
    }
    outcome.settle();
    outcome
}

fn compare(
    tool: Pinned,
    pin: &str,
    context: &Context,
    system: &dyn System,
    pins: &Pins,
) -> Outcome {
    let name = tool.name();
    let invocation = tool.asks(context, system, pin);
    let output = match system.run(&invocation) {
        Ok(output) => output,
        Err(error) => {
            let message = error.sentence(&invocation.program);
            return Outcome::failed(ToolFailure::new(name, &message, &tool.install(pin)));
        }
    };
    let Some(found) = output
        .succeeded()
        .then(|| version(&output.stdout))
        .flatten()
    else {
        let message = format!(
            "`{}` reported no version. It printed: {}",
            invocation.shown(),
            output.last_words()
        );
        return Outcome::failed(ToolFailure::new(name, &message, &tool.install(pin)));
    };
    if found == pin {
        return Outcome::default();
    }
    Outcome::found(vec![Finding::new(
        LINT,
        &pins.path,
        tool.line(pins),
        &format!(
            "`{}` reports {found}, and the pin is {pin}.",
            invocation.shown()
        ),
        &format!("{} {}", tool.install(pin), tool.moved(&found)),
    )])
}

/// The finding of a range of Node that the published project, `project`,
/// promises other than `>=` the pin of the oldest Node its suite is run on,
/// `floor`, of `manifest`; or of none stated.
fn promise(project: &Pins, floor: &str, manifest: &str) -> Option<Finding> {
    let (said, line) = pins::promised(&project.text, floor)?;
    Some(Finding::new(
        LINT,
        &project.path,
        line,
        &format!("`{}` {said}.", project.path),
        &format!(
            "Set `engines.node` to `>={floor}`, from the pin `{}` of `{TABLE}` of `{manifest}`; move both together.",
            pins::FLOOR
        ),
    ))
}

/// The finding of each second home of Node's or pnpm's version that the
/// project's manifest, `project`, states beside the pins of `manifest`.
fn second_homes(project: &Pins, manifest: &str) -> Vec<Finding> {
    pins::homes(&project.text)
        .into_iter()
        .map(|(key, line)| {
            Finding::new(
                LINT,
                &project.path,
                line,
                &format!(
                    "`{key}` in `{}` names a version of pnpm or of Node beside their one home, `{TABLE}` of `{manifest}`.",
                    project.path
                ),
                &format!("Remove `{key}`, and move a version by changing its pin."),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{TABLE, TOOLCHAIN_TABLE, channel, line_of, version};

    const MANIFEST: &str = "[package]\nname = \"xtask\"\n\n[package.metadata.pins]\nast-grep = \"0.51.3\"\nuv = \"0.13.6\"\n\n[other]\nuv = \"9\"\n";

    const TOOLCHAIN: &str =
        "# a comment\n[toolchain]\nchannel = \"1.100.0\"\ncomponents = [\"clippy\"]\n";

    /// A tool's version is read from the first line of what it prints.
    ///
    /// Scenario: what each pinned tool prints when asked its version: `rustc`
    /// and `cargo-nextest` with a commit and a date after it, `cargo-nextest`
    /// with a second line; `reuse` after a comma; `uv` with a platform;
    /// `ast-grep` and `cargo-deny` bare; one after `Version:`; one after a `v`;
    /// one alone; and a line that holds no version.
    ///
    /// Expected behavior:
    /// - the versions read are, in that order, 1.100.0, 0.9.152, 6.3.0, 0.13.6,
    ///   0.51.3, 0.21.0, 1.14.0, 26.11.1 and 10.15.1;
    /// - the line with no version gives none.
    #[test]
    fn a_version_is_read_from_each_tool_s_first_line() {
        assert_eq!(
            version("rustc 1.100.0 (0ef1bc386 2026-11-09)\n"),
            Some("1.100.0".to_owned())
        );
        assert_eq!(
            version("cargo-nextest 0.9.152 (26ebeda79 2026-11-13)\nrelease: 0.9.152\n"),
            Some("0.9.152".to_owned())
        );
        assert_eq!(version("reuse, version 6.3.0\n"), Some("6.3.0".to_owned()));
        assert_eq!(
            version("uv 0.13.6 (329bf9448 2026-10-26 aarch64-apple-darwin)"),
            Some("0.13.6".to_owned())
        );
        assert_eq!(version("ast-grep 0.51.3\n"), Some("0.51.3".to_owned()));
        assert_eq!(version("cargo-deny 0.21.0\n"), Some("0.21.0".to_owned()));
        assert_eq!(version("Version: 1.14.0\n\n"), Some("1.14.0".to_owned()));
        assert_eq!(version("v26.11.1\n"), Some("26.11.1".to_owned()));
        assert_eq!(version("10.15.1\n"), Some("10.15.1".to_owned()));
        assert_eq!(version("no version here"), None);
    }

    /// A pin is found at its own line inside the table of pins, and else at the
    /// table's line.
    ///
    /// Scenario: a manifest whose table `[package.metadata.pins]`, at line 4,
    /// pins `ast-grep` and `uv`, the pin of `uv` at line 6, and whose later
    /// table `[other]` gives `uv` again; and a manifest with no table of pins.
    ///
    /// Expected behavior:
    /// - the pin of `uv` is at line 6, not at the line of `[other]`;
    /// - `reuse`, which the table does not pin, is at the table's line 4;
    /// - the table itself is at line 4;
    /// - in the manifest with no table, `uv` is at line 1.
    #[test]
    fn a_pin_is_found_on_its_own_line_inside_the_table() {
        assert_eq!(line_of(MANIFEST, TABLE, Some("uv")), 6);
        assert_eq!(line_of(MANIFEST, TABLE, Some("reuse")), 4);
        assert_eq!(line_of(MANIFEST, TABLE, None), 4);
        assert_eq!(line_of("[package]\n", TABLE, Some("uv")), 1);
    }

    /// The compiler's pin is the channel of the toolchain's file.
    ///
    /// Scenario: a toolchain's file whose table `[toolchain]` states the
    /// channel 1.100.0 at line 3 under a comment; a file whose table states no
    /// channel; a file whose channel is outside the table; and an empty file.
    ///
    /// Expected behavior:
    /// - the pin read is 1.100.0, at line 3;
    /// - the file with no channel, the file whose channel is outside the table,
    ///   and the empty file give no pin.
    #[test]
    fn the_compiler_s_pin_is_the_toolchain_file_s_channel() {
        assert_eq!(channel(TOOLCHAIN), Some("1.100.0".to_owned()));
        assert_eq!(line_of(TOOLCHAIN, TOOLCHAIN_TABLE, Some("channel")), 3);
        assert_eq!(channel("[toolchain]\ncomponents = []\n"), None);
        assert_eq!(channel("channel = \"1.100.0\"\n"), None);
        assert_eq!(channel(""), None);
    }
}
