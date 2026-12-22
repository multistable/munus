// SPDX-License-Identifier: Apache-2.0
//! The faults of each npm package the producer writes, by its kind: every
//! package's name, version and `files`; a platform's `os` and `cpu`, which
//! name its package; and the package that chooses, which depends on each
//! platform's package at the version.

use serde_json::Value;

use super::text_of;
use crate::release::stated::Stated;

/// Node's words for a system and a processor, as `process.platform` and
/// `process.arch` give them, which the launcher joins to find a platform's
/// package.
const NODE_SYSTEMS: [&str; 7] = [
    "aix", "darwin", "freebsd", "linux", "openbsd", "sunos", "win32",
];
const NODE_CPUS: [&str; 10] = [
    "arm", "arm64", "ia32", "loong64", "mips", "mipsel", "ppc64", "riscv64", "s390x", "x64",
];

/// The faults of one npm package's name, version and `files`.
pub(super) fn package_faults(package: &Value, stated: &Stated) -> Vec<String> {
    let name = text_of(package, "name");
    let mut faults = Vec::new();
    if !name.starts_with(&format!("{}/", stated.scope)) {
        faults.push(format!(
            "The npm package `{name}` is outside the scope `{}`",
            stated.scope
        ));
    }
    let version = text_of(package, "version");
    if version != stated.version {
        faults.push(format!(
            "The npm package `{name}` is at `{version}`, and the release is at `{}`",
            stated.version
        ));
    }
    let files = package.get("files").and_then(Value::as_array);
    if !files.is_some_and(|files| files.iter().any(|file| file.as_str() == Some("NOTICE"))) {
        faults.push(format!("The npm package `{name}` names no `NOTICE` in `files`, so the licence's notice does not travel with it"));
    }
    faults
}

/// The fault of a platform's package whose `os` and `cpu` are not one word
/// each of Node's, or whose name is not `<scope>/<os>-<cpu>`.
pub(super) fn platform_fault(platform: &Value, stated: &Stated) -> Option<String> {
    let name = text_of(platform, "name");
    let one = |key: &str| match platform
        .get(key)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    {
        Some([word]) => word.as_str().unwrap_or_default(),
        Some(_) | None => "",
    };
    let (system, cpu) = (one("os"), one("cpu"));
    let known = NODE_SYSTEMS.contains(&system) && NODE_CPUS.contains(&cpu);
    (!known || name != format!("{}/{system}-{cpu}", stated.scope)).then(|| {
        format!("The npm package `{name}` is for `os` `{system}` and `cpu` `{cpu}`, and a platform's package is `<scope>/<os>-<cpu>` in Node's words, one each, which the launcher looks up")
    })
}

/// The faults of the package that chooses: it depends on each platform's
/// package, and on no other, at the version.
pub(super) fn chooser_faults(chooser: &Value, platforms: &[&Value], stated: &Stated) -> Vec<String> {
    let optional = chooser
        .get("optionalDependencies")
        .and_then(Value::as_object);
    let mut wanted: Vec<&str> = optional
        .into_iter()
        .flatten()
        .map(|(name, _)| name.as_str())
        .collect();
    let mut have: Vec<&str> = platforms
        .iter()
        .map(|platform| text_of(platform, "name"))
        .collect();
    wanted.sort_unstable();
    have.sort_unstable();
    let mut faults = Vec::new();
    if wanted.is_empty() || wanted != have {
        faults.push(format!("The npm package that chooses depends on {wanted:?}, and the platforms' packages are {have:?}"));
    }
    for (dependency, version) in optional.into_iter().flatten() {
        let version = version.as_str().unwrap_or_default();
        if version != stated.version {
            faults.push(format!(
                "The npm package that chooses depends on `{dependency}` at `{version}`, and the release is at `{}`",
                stated.version
            ));
        }
    }
    faults
}
