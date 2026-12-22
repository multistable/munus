// SPDX-License-Identifier: Apache-2.0
//! The faults of each npm package the producer writes, by its kind: every
//! package's name, version and `files`; a platform's `os` and `cpu`, which
//! name its package; the package that chooses, which depends on each
//! platform's package at the version; and the TypeScript client, which
//! depends on nothing, binds nothing and runs from the Node floor.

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

/// The fields that make an install fetch another package, in each spelling
/// npm reads: the TypeScript client depends on nothing, a peer neither.
const DEPENDING: [&str; 5] = [
    "dependencies",
    "optionalDependencies",
    "peerDependencies",
    "bundleDependencies",
    "bundledDependencies",
];

/// The fields that bind a package to a system or a processor, or put a
/// program on `PATH`.
const BINDING: [&str; 3] = ["os", "cpu", "bin"];

/// What the TypeScript client's `publishConfig` is, whole: the package is
/// public. Where it goes, under which tag and with what provenance are the
/// release's to say, never its file's.
const PUBLISH_CONFIG: &str = r#"{"access":"public"}"#;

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
pub(super) fn chooser_faults(
    chooser: &Value,
    platforms: &[&Value],
    stated: &Stated,
) -> Vec<String> {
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

/// The faults of the TypeScript client's package: those of every package;
/// `LICENSE` beside `NOTICE` in its `files`; no field of a dependency, of any
/// kind, and none that binds it; `engines.node` at `>=` the pin
/// `node-floor`; and `publishConfig` the access alone.
pub(super) fn client_faults(client: &Value, stated: &Stated) -> Vec<String> {
    let name = text_of(client, "name");
    let mut faults = package_faults(client, stated);
    let files = client.get("files").and_then(Value::as_array);
    if !files.is_some_and(|files| files.iter().any(|file| file.as_str() == Some("LICENSE"))) {
        faults.push(format!(
            "The npm package `{name}` names no `LICENSE` in `files`, so the licence does not travel with it"
        ));
    }
    for key in DEPENDING.iter().filter(|key| client.get(**key).is_some()) {
        faults.push(format!(
            "The npm package `{name}` names `{key}`, and the TypeScript client depends on nothing"
        ));
    }
    for key in BINDING.iter().filter(|key| client.get(**key).is_some()) {
        faults.push(format!(
            "The npm package `{name}` names `{key}`, and the TypeScript client binds no system, processor or program"
        ));
    }
    let engines = client
        .get("engines")
        .and_then(|engines| engines.get("node"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let floor = format!(">={}", stated.node_floor);
    if stated.node_floor.is_empty() || engines != floor {
        faults.push(format!(
            "The npm package `{name}` runs on `engines.node` `{engines}`, and the TypeScript client on `{floor}`, the pin `node-floor` of `tools/xtask/Cargo.toml`"
        ));
    }
    let publish = client.get("publishConfig").unwrap_or(&Value::Null);
    if *publish != serde_json::from_str::<Value>(PUBLISH_CONFIG).unwrap_or_default() {
        faults.push(format!(
            "The npm package `{name}` states `publishConfig` `{publish}`, and the TypeScript client's is `{PUBLISH_CONFIG}` alone: where the package goes, under which tag and with what provenance are the release's to say, never its file's"
        ));
    }
    faults
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::client_faults;
    use crate::release::stated::Stated;

    /// The TypeScript client's `publishConfig` is `{"access":"public"}`
    /// alone: the release says where the package goes, under which tag and
    /// with what provenance.
    ///
    /// Scenario: the client's manifest as the producer writes it, its
    /// `publishConfig` `{"access":"public"}`; then holding beside `access` a
    /// `registry`; a `tag`; `provenance` false; and, apart, with no
    /// `publishConfig`.
    ///
    /// Expected behavior:
    /// - the first has no fault;
    /// - each other has exactly one, which names `publishConfig` and what it
    ///   states, `null` where it states none.
    #[test]
    fn the_typescript_client_publishes_where_and_as_the_release_says() {
        let client = |publish: Value| {
            let mut manifest = json!({
                "name": "@munus/client",
                "version": "0.1.0",
                "files": ["dist", "LICENSE", "NOTICE"],
                "engines": {"node": ">=22.24.0"},
            });
            if !publish.is_null() {
                manifest["publishConfig"] = publish;
            }
            manifest
        };
        let stated = Stated::example();

        let good = client_faults(&client(json!({"access": "public"})), &stated);
        let found: Vec<Vec<String>> = [
            json!({"access": "public", "registry": "https://registry.example.invalid/"}),
            json!({"access": "public", "tag": "latest"}),
            json!({"access": "public", "provenance": false}),
            Value::Null,
        ]
        .into_iter()
        .map(|publish| client_faults(&client(publish), &stated))
        .collect();

        assert_eq!(good, Vec::<String>::new());
        for (faults, words) in found.iter().zip([
            r#""registry""#,
            r#""tag""#,
            r#""provenance""#,
            "`publishConfig` `null`",
        ]) {
            assert_eq!(faults.len(), 1, "{faults:?}");
            assert!(faults[0].contains("states `publishConfig`"), "{faults:?}");
            assert!(faults[0].contains(words), "{faults:?}");
        }
    }
}
