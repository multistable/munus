// SPDX-License-Identifier: Apache-2.0
//! `doctor --release`'s check of the container image's base, which
//! `packaging/release.toml` pins under `[image]`: the pin names its image by
//! a SHA-256 digest, and the registry holds at that digest an image index of
//! `linux/amd64` and `linux/arm64`, the two platforms the image is built for.
//! The registry is asked through `docker buildx imagetools inspect --raw`,
//! which fetches the reference by its digest and refuses bytes that are not
//! that digest's, so the fetch itself holds the digest.

use serde_json::Value;

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::system::{Invocation, System};

use super::LINT;

/// The release's one home, from the root.
pub const HOME: &str = "packaging/release.toml";

/// The architectures the image is built for, each on Linux.
const ARCHITECTURES: [&str; 2] = ["amd64", "arm64"];

/// How to make the check run, as an instruction.
const INSTALL: &str = "Install Docker with `buildx`, as GitHub's Linux runners hold them, and run `cargo xtask doctor --release` again.";

/// The image's base that `text`, the release's home, pins under `[image]`,
/// and its line, counted from 1.
fn pinned(text: &str) -> Option<(String, u32)> {
    let mut within = false;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('[') {
            within = line == "[image]";
        } else if within && let Some(value) = line.strip_prefix("base = \"") {
            let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
            return value
                .strip_suffix('"')
                .map(|base| (base.to_owned(), number));
        }
    }
    None
}

/// Whether `base` names its image by a SHA-256 digest.
fn digested(base: &str) -> bool {
    base.rsplit_once("@sha256:").is_some_and(|(_, digest)| {
        digest.len() == 64
            && digest
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
    })
}

/// The Linux architectures that `index`, an image index as JSON, names.
fn architectures(index: &str) -> Vec<String> {
    let parsed: Value = serde_json::from_str(index).unwrap_or_default();
    parsed
        .get("manifests")
        .and_then(Value::as_array)
        .map_or_default(|manifests| {
            manifests
                .iter()
                .filter_map(|manifest| manifest.get("platform"))
                .filter(|platform| platform.get("os").and_then(Value::as_str) == Some("linux"))
                .filter_map(|platform| platform.get("architecture").and_then(Value::as_str))
                .map(str::to_owned)
                .collect()
        })
}

/// Checks the image's base against its registry.
#[must_use]
pub fn check(context: &Context, system: &dyn System) -> Outcome {
    let text = system.read(&context.root.join(HOME)).unwrap_or_default();
    let finding = |line: u32, message: &str, fix: &str| {
        Outcome::found(vec![Finding::new(LINT, HOME, line, message, fix)])
    };
    let Some((base, line)) = pinned(&text).filter(|(base, _)| digested(base)) else {
        return finding(
            pinned(&text).map_or(1, |(_, line)| line),
            "The image's base is not pinned by its SHA-256 digest under `[image]`, and a build takes the base it names.",
            "Pin `base` under `[image]` as `<image>:<tag>@sha256:<digest>`, the digest of the index its registry holds.",
        );
    };
    let invocation = Invocation::new(
        "docker",
        &["buildx", "imagetools", "inspect", "--raw", &base],
        &context.root,
    );
    let ran = system.run(&invocation);
    let Ok(output) = ran else {
        let why = ran.err().map_or_default(|error| error.sentence("docker"));
        return Outcome::failed(ToolFailure::new("docker", &why, INSTALL));
    };
    if !output.succeeded() {
        return finding(
            line,
            &format!(
                "The registry holds no image at the base's pin, `{base}`. `{}` printed: {}",
                invocation.shown(),
                output.last_words()
            ),
            "Pin the base at the digest of the index its registry holds today, after reading what moved.",
        );
    }
    let held = architectures(&output.stdout);
    if ARCHITECTURES
        .iter()
        .all(|wanted| held.iter().any(|one| one == wanted))
    {
        return Outcome::default();
    }
    finding(
        line,
        &format!(
            "The base's pin, `{base}`, is an index of the Linux platforms {held:?}, and the image is built for `linux/amd64` and `linux/arm64`."
        ),
        "Pin the base at an index of both platforms.",
    )
}

#[cfg(test)]
mod tests {
    use super::{architectures, digested, pinned};

    /// The base is read from `[image]` alone, held to a digest, and its index
    /// read for its Linux platforms.
    ///
    /// Scenario: a home whose `[image]` pins a base by digest, beside a `base`
    /// of another table; a base by tag alone, and one with a short digest; and
    /// an index of `linux/amd64`, `linux/arm64` and `windows/amd64`.
    ///
    /// Expected behavior:
    /// - the base read is `[image]`'s, at its line, 4;
    /// - the digest passes, and the tag and the short digest do not;
    /// - the index names `amd64` and `arm64`, its Windows image left out.
    #[test]
    fn the_base_is_read_from_its_table_held_to_a_digest_and_its_platforms_read() {
        let digest = "0".repeat(64);
        let home = format!("[other]\nbase = \"no\"\n[image]\nbase = \"r/i:t@sha256:{digest}\"\n");
        let index = r#"{"manifests":[{"platform":{"os":"linux","architecture":"amd64"}},{"platform":{"os":"linux","architecture":"arm64","variant":"v8"}},{"platform":{"os":"windows","architecture":"amd64"}}]}"#;

        assert_eq!(pinned(&home), Some((format!("r/i:t@sha256:{digest}"), 4)));
        assert_eq!(
            [
                digested(&format!("r/i:t@sha256:{digest}")),
                digested("r/i:t"),
                digested("r/i@sha256:abc")
            ],
            [true, false, false]
        );
        assert_eq!(architectures(index), ["amd64", "arm64"]);
    }
}
