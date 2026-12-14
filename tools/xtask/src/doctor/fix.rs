// SPDX-License-Identifier: Apache-2.0
//! What a finding of `doctor` tells to do: install the tool at its pin, or
//! move the pin, by the file that holds it.

use super::{CHANNEL, PinFile, Pinned, TOOLCHAIN};
use crate::doctor::package;
use crate::doctor::pins::{self, ENGINES, PACKAGE_MANAGER};

impl Pinned {
    /// Returns how to install the tool at `version`, as an instruction.
    #[must_use]
    pub fn install(self, version: &str) -> String {
        match self {
            Self::Rustc => format!(
                "Run without a toolchain override, such as `cargo +<toolchain>`, `RUSTUP_TOOLCHAIN` or `rustup override`, so that rustup runs the toolchain that `{TOOLCHAIN}` names; install it with `rustup toolchain install {version}` if it is missing."
            ),
            Self::Nextest => format!(
                "Install it with `cargo install --locked cargo-nextest --version {version}`."
            ),
            Self::Uv => format!("Install `uv` {version}, and put it on `PATH`."),
            Self::Reuse => format!(
                "Run `uvx --from '{}' reuse --version` alone to read why it does not start.",
                package(version)
            ),
            Self::AstGrep
            | Self::Deny
            | Self::Shear
            | Self::Jscpd
            | Self::Cyclonedx
            | Self::Zizmor => format!(
                "Install it with `cargo install --locked {} --version {version}`.",
                self.name()
            ),
            Self::About => format!(
                "Install it with `cargo install --locked --features cli cargo-about --version {version}`."
            ),
            Self::Twine | Self::CheckWheelContents | Self::PypiAttestations => format!(
                "Run `uvx --from '{}=={version}' {} --version` alone to read why it does not start.",
                self.name(),
                self.name()
            ),
            Self::Wheel => format!(
                "Run `uvx --from 'wheel=={version}' wheel version` alone to read why it does not start."
            ),
            Self::Node => format!("Install a Node that `{version}` admits, and put it on `PATH`."),
            Self::Pnpm => format!("Install pnpm {version}, and put it on `PATH`."),
            Self::Betterleaks | Self::Helm => format!(
                "Install {} {version} from its release, and put it on `PATH`.",
                self.name()
            ),
        }
    }

    /// Returns how to move the pin instead, as an instruction, by the file
    /// that holds it.
    pub(super) fn moved(self, found: &str) -> String {
        match self.pin_file() {
            PinFile::Toolchain => format!(
                "Or set `{CHANNEL}` in `{TOOLCHAIN}` to {found} in the change that moves the toolchain to it."
            ),
            PinFile::Manifest => {
                format!("Or set the pin to {found} in the change that moves the tool to it.")
            }
            PinFile::Site if self == Self::Node => format!(
                "Or set `{ENGINES}.node` in `{}` to a range that admits {found} in the change that moves the tool to it.",
                pins::MANIFEST
            ),
            PinFile::Site => format!(
                "Or set `{ENGINES}.pnpm` and `{PACKAGE_MANAGER}` to {found} in the change that moves the tool to it."
            ),
        }
    }
}
