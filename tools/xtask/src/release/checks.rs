// SPDX-License-Identifier: Apache-2.0
//! What the producer, `packaging/package.py`, writes, judged against what
//! the homes state: the name of every file a release holds carries the
//! workspace's version, a wheel's name one of the projects, an npm package's
//! the scope, and each of the Python client's files the client's project;
//! every npm package is in the scope, at the version, and carries `NOTICE`; a
//! platform's package is named by Node's words for its `os` and `cpu`; the
//! package that chooses depends on each platform's package at the version;
//! the TypeScript client, one package, depends on nothing, binds nothing and
//! runs from the Node floor (`npm`); and the wheels' `METADATA` names the
//! project at the version, and the Python client's the client's project.
//! Each finding falls on the producer.

use std::ffi::OsStr;
use std::path::Path;

use serde_json::Value;

use crate::finding::Finding;
use crate::release::stated::Stated;
use crate::release::{LINT, PRODUCER};

mod npm;
use npm::{chooser_faults, client_faults, package_faults, platform_fault};

/// Whether `name` is `crate`, a `-`, then a digit: a file of that crate.
fn starts_with_version(name: &str, krate: &str) -> bool {
    name.strip_prefix(krate)
        .and_then(|rest| rest.strip_prefix('-'))
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()))
}

/// The extension of a file's name.
fn extension(name: &str) -> Option<&str> {
    Path::new(name).extension().and_then(OsStr::to_str)
}

/// The finding of a fault of what the producer wrote.
#[must_use]
pub fn at_producer(message: &str, fix: &str) -> Finding {
    Finding::new(LINT, PRODUCER, 1, message, fix)
}

/// The finding of each name in `listing`, one a line, that does not carry
/// what the homes state.
#[must_use]
pub fn names(listing: &str, stated: &Stated, internal: Option<&str>) -> Vec<Finding> {
    let version = &stated.version;
    let wheel = format!("{}-", stated.project.replace('-', "_"));
    let client = format!("{}-", stated.client.replace('-', "_"));
    let npm = format!("{}-", stated.scope.trim_start_matches('@'));
    let mut findings = Vec::new();
    let names: Vec<&str> = listing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    if names.is_empty() {
        findings.push(at_producer(
            "The producer names no artefact of a release",
            "Run the producer's command `files`, and correct what it prints.",
        ));
    }
    let python = stated.python();
    for name in names {
        // An internal crate's package and its bill carry the internal
        // crates' version, and nothing else does.
        let crate_file = Path::new(name.trim_end_matches(".cdx.json"))
            .extension()
            .is_some_and(|extension| extension == "crate");
        if let Some(own) = stated
            .internal
            .iter()
            .find(|own| crate_file && starts_with_version(name, own))
        {
            let wanted = internal.unwrap_or_default();
            if !name.starts_with(&format!("{own}-{wanted}.crate")) {
                findings.push(at_producer(
                    &format!("The internal crate's file `{name}` does not carry the internal crates' version `{wanted}`"),
                    "Name an internal crate's package and bill from its own `0.0.N`, as the producer's `Release` does.",
                ));
            }
            continue;
        }
        if let Some(n) = internal
            .filter(|n| name.contains(&format!("-{n}.")) || name.contains(&format!("-{n}-")))
        {
            findings.push(at_producer(
                &format!("The artefact `{name}` carries the internal crates' version `{n}`, which no artefact but an internal crate's carries"),
                "Take the program's version for every artefact but an internal crate's package and bill.",
            ));
            continue;
        }
        // A wheel, and each file of the Python client, carries the version
        // as PyPI spells it.
        let carried = if extension(name) == Some("whl") || name.starts_with(&client) {
            &python
        } else {
            version
        };
        if !name.contains(&format!("-{carried}-")) && !name.contains(&format!("-{carried}.")) {
            findings.push(at_producer(
                &format!("The artefact `{name}` does not carry the workspace's version `{carried}`"),
                "Take the version from `version` of `[workspace.package]` in the root `Cargo.toml`, as every artefact does.",
            ));
        }
        if extension(name) == Some("whl") && !name.starts_with(&wheel) && !name.starts_with(&client)
        {
            findings.push(at_producer(
                &format!(
                    "The wheel `{name}` is not of the project `{}` nor of `{}` that `packaging/release.toml` states",
                    stated.project, stated.client
                ),
                "Name each wheel from `pypi-project` or `pypi-client-project` of `packaging/release.toml`.",
            ));
        }
        if extension(name) == Some("tgz") && !name.starts_with(&npm) {
            findings.push(at_producer(
                &format!("The npm package `{name}` is not in the scope `{}` that `packaging/release.toml` states", stated.scope),
                "Name each npm package from `npm-scope` of `packaging/release.toml`.",
            ));
        }
    }
    findings
}

/// The finding of each way the producer's `manifests`, as `text`, depart
/// from the scope, the project and the version: each npm package's name,
/// version and `files`; a platform's `os` and `cpu`, which name its package;
/// the optional dependencies of the package that chooses; the TypeScript
/// client's package, known by its name; the wheels' `METADATA`.
#[must_use]
pub fn manifests(text: &str, stated: &Stated) -> Vec<Finding> {
    let Ok(manifests) = serde_json::from_str::<Value>(text) else {
        return vec![fault("The producer's `manifests` are not JSON")];
    };
    let packages: Vec<&Value> = manifests
        .get("packages")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |packages| packages.iter().collect());
    let client = format!("{}/{}", stated.scope, stated.npm_client);
    let (clients, others): (Vec<&Value>, Vec<&Value>) = packages
        .into_iter()
        .partition(|package| text_of(package, "name") == client);
    let (choosers, platforms): (Vec<&Value>, Vec<&Value>) = others
        .into_iter()
        .partition(|package| package.get("optionalDependencies").is_some());
    let mut faults = Vec::new();
    if clients.len() != 1 {
        faults.push(format!(
            "The producer writes {} npm packages `{client}`, and a release has one, the TypeScript client",
            clients.len()
        ));
    }
    for client in &clients {
        faults.extend(client_faults(client, stated));
    }
    if choosers.len() != 1 {
        faults.push(format!(
            "The producer writes {} npm packages that choose, and a release has one",
            choosers.len()
        ));
    }
    for package in platforms.iter().chain(&choosers) {
        faults.extend(package_faults(package, stated));
    }
    for platform in &platforms {
        faults.extend(platform_fault(platform, stated));
    }
    for chooser in &choosers {
        faults.extend(chooser_faults(chooser, &platforms, stated));
    }
    let metadata = text_of(&manifests, "metadata");
    let field = |key: &str| {
        metadata
            .lines()
            .take_while(|line| !line.is_empty())
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or_default()
    };
    if field("Name: ") != stated.project || field("Version: ") != stated.python() {
        faults.push(format!(
            "The wheels' `METADATA` names `{}` at `{}`, and the release is the project `{}` at `{}`",
            field("Name: "),
            field("Version: "),
            stated.project,
            stated.python()
        ));
    }
    let client = text_of(&manifests, "client");
    let named = |key: &str| {
        client
            .lines()
            .find_map(|line| line.strip_prefix(key))
            .unwrap_or_default()
    };
    if named("Name: ") != stated.client || named("Version: ") != stated.python() {
        faults.push(format!(
            "The client's metadata names `{}` at `{}`, and the release is the client's project `{}` at `{}`",
            named("Name: "),
            named("Version: "),
            stated.client,
            stated.python()
        ));
    }
    faults.iter().map(|message| fault(message)).collect()
}

/// The string at `key` of a JSON object, or nothing.
pub(super) fn text_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// The finding of one fault of what the producer writes.
fn fault(message: &str) -> Finding {
    at_producer(
        message,
        "Write each npm package and the wheels' `METADATA` from `packaging/release.toml` and the workspace's version, as the producer's `Release` does, and run its command `manifests` to read them.",
    )
}

#[cfg(test)]
mod tests {
    use super::{manifests, names};
    use crate::release::stated::Stated;

    fn stated() -> Stated {
        Stated::example()
    }

    /// The check of the producer's names finds a name without the version, or
    /// outside what the homes state.
    ///
    /// Scenario: the homes state the version `0.1.0`, the scope `@munus` and
    /// the projects `munus` and `munus-client`; the producer lists eight
    /// files: an archive and a crate as they must be, a wheel at `0.0.9`, an
    /// npm package outside the scope, a wheel of another project, and the
    /// client's wheel, source distribution and bill as they must be; and,
    /// apart, the producer lists nothing.
    ///
    /// Expected behavior:
    /// - the eight give three findings;
    /// - the first message opens with
    ///   ``The artefact `munus-0.0.9-py3-none-macosx_11_0_arm64.whl` does not carry``;
    /// - the second opens with
    ///   ``The npm package `other-darwin-arm64-0.1.0.tgz` is not in the scope `@munus` ``;
    /// - the third opens with
    ///   ``The wheel `munus_x-0.1.0-py3-none-any.whl` is not of the project `munus` ``;
    /// - with a pre-release's version, `0.1.0-alpha.1`, the client's files
    ///   carry `PyPI`'s spelling, `0.1.0a1`, and its source distribution at the
    ///   program's spelling is one finding.
    /// - an empty listing gives one finding.
    #[test]
    fn a_name_without_the_version_or_outside_the_homes_is_a_finding() {
        let listing = "munus-0.1.0-x86_64-apple-darwin.tar.gz\nmunus-wire-0.1.0.crate\nmunus-0.0.9-py3-none-macosx_11_0_arm64.whl\nother-darwin-arm64-0.1.0.tgz\nmunus_x-0.1.0-py3-none-any.whl\nmunus_client-0.1.0-py3-none-any.whl\nmunus_client-0.1.0.tar.gz\nmunus_client-0.1.0.cdx.json\n";

        let found: Vec<String> = names(listing, &stated(), None)
            .iter()
            .map(|f| f.message.clone())
            .collect();

        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found[0].starts_with(
            "The artefact `munus-0.0.9-py3-none-macosx_11_0_arm64.whl` does not carry"
        ));
        assert!(found[1].starts_with(
            "The npm package `other-darwin-arm64-0.1.0.tgz` is not in the scope `@munus`"
        ));
        assert!(found[2].starts_with(
            "The wheel `munus_x-0.1.0-py3-none-any.whl` is not of the project `munus`"
        ));
        assert_eq!(names("", &stated(), None).len(), 1);
        let pre = Stated {
            version: "0.1.0-alpha.1".to_owned(),
            ..stated()
        };
        let spelled = names(
            "munus_client-0.1.0a1-py3-none-any.whl\nmunus_client-0.1.0a1.tar.gz\nmunus_client-0.1.0a1.cdx.json\nmunus_client-0.1.0-alpha.1.tar.gz\n",
            &pre,
            None,
        );
        assert_eq!(spelled.len(), 1, "{spelled:?}");
        assert!(
            spelled[0]
                .message
                .starts_with("The artefact `munus_client-0.1.0-alpha.1.tar.gz` does not carry")
        );
    }

    /// The TypeScript client's manifest as the producer writes it.
    const CLIENT: &str = r#"{"name":"@munus/client","version":"0.1.0","files":["dist","LICENSE","NOTICE"],"engines":{"node":">=22.24.0"},"publishConfig":{"access":"public"}}"#;

    /// What the producer's `manifests` print, with one platform, and the
    /// client named `client`.
    fn printed(chooser_version: &str, os: &str, metadata_version: &str) -> String {
        named(chooser_version, os, metadata_version, "munus-client")
    }

    /// What the producer's `manifests` print, with one platform, and the
    /// client's project `client`.
    fn named(chooser_version: &str, os: &str, metadata_version: &str, client: &str) -> String {
        format!(
            r#"{{"packages":[{{"name":"@munus/darwin-arm64","version":"0.1.0","os":["{os}"],"cpu":["arm64"],"files":["bin/munus","NOTICE"]}},{{"name":"@munus/munus","version":"0.1.0","files":["NOTICE"],"optionalDependencies":{{"@munus/darwin-arm64":"{chooser_version}"}}}},{CLIENT}],"metadata":"Metadata-Version: 2.4\nName: munus\nVersion: {metadata_version}\n\nVersion: 9.9.9\n","client":"Name: {client}\nVersion: 0.1.0\n"}}"#
        )
    }

    /// The check of the producer's manifests finds an npm manifest or the
    /// wheel's metadata without the scope, the project or the version.
    ///
    /// Scenario: the homes state the version `0.1.0`, the scope `@munus` and
    /// the project `munus`; the producer prints the manifests of one platform's
    /// package, `@munus/darwin-arm64`, and of the package that chooses, and the
    /// wheel's `METADATA`, whose body holds a second `Version:` line; then the
    /// same with the package that chooses depending on the platform's at
    /// `^0.1.0`; with the platform's `os` as `macos`; with `METADATA` naming
    /// `0.0.9`; with the client's metadata naming `munus-other`; a package
    /// `@other/x` at `0.2.0` with no files and no optional dependencies, and
    /// no metadata; and a text that is not JSON.
    ///
    /// Expected behavior:
    /// - as printed, no finding;
    /// - the caret gives one finding, whose message holds
    ///   ``depends on `@munus/darwin-arm64` at `^0.1.0` ``;
    /// - `macos` gives a first finding whose message holds
    ///   ``is for `os` `macos` and `cpu` `arm64` ``;
    /// - `0.0.9` gives a first finding whose message holds
    ///   `` `METADATA` names `munus` at `0.0.9` ``;
    /// - `munus-other` gives one finding, whose message holds
    ///   ``The client's metadata names `munus-other` at `0.1.0` ``;
    /// - for the other package, some finding holds
    ///   ``is outside the scope `@munus` ``, some finding holds
    ///   ``is at `0.2.0` ``, some finding holds ``names no `NOTICE` ``, and
    ///   some finding holds `depends on []`;
    /// - the text that is not JSON gives one finding.
    #[test]
    fn every_manifest_and_the_metadata_carry_the_scope_the_project_and_the_version() {
        assert_eq!(
            manifests(&printed("0.1.0", "darwin", "0.1.0"), &stated()),
            Vec::new()
        );
        let found = |text: &str| -> Vec<String> {
            manifests(text, &stated())
                .iter()
                .map(|f| f.message.clone())
                .collect()
        };

        let caret = found(&printed("^0.1.0", "darwin", "0.1.0"));
        assert_eq!(caret.len(), 1, "{caret:?}");
        assert!(caret[0].contains("depends on `@munus/darwin-arm64` at `^0.1.0`"));
        let word = found(&printed("0.1.0", "macos", "0.1.0"));
        assert!(
            word[0].contains("is for `os` `macos` and `cpu` `arm64`"),
            "{word:?}"
        );
        let metadata = found(&printed("0.1.0", "darwin", "0.0.9"));
        assert!(
            metadata[0].contains("`METADATA` names `munus` at `0.0.9`"),
            "{metadata:?}"
        );
        let other = found(&named("0.1.0", "darwin", "0.1.0", "munus-other"));
        assert_eq!(other.len(), 1, "{other:?}");
        assert!(
            other[0].contains("The client's metadata names `munus-other` at `0.1.0`"),
            "{other:?}"
        );
        let bare = found(
            r#"{"packages":[{"name":"@other/x","version":"0.2.0","optionalDependencies":{}}],"metadata":""}"#,
        );
        assert!(
            bare.iter()
                .any(|f| f.contains("is outside the scope `@munus`")),
            "{bare:?}"
        );
        assert!(bare.iter().any(|f| f.contains("is at `0.2.0`")), "{bare:?}");
        assert!(
            bare.iter().any(|f| f.contains("names no `NOTICE`")),
            "{bare:?}"
        );
        assert!(bare.iter().any(|f| f.contains("depends on []")), "{bare:?}");
        assert_eq!(found("not json").len(), 1);
    }

    /// The TypeScript client's package is known by its name, and held to its
    /// scope, its version, its licence files, no dependency and no binding of
    /// any kind, and the Node floor.
    ///
    /// Scenario: the producer's `manifests` as printed, with the TypeScript
    /// client's manifest, `@munus/client`, replaced by one that names a
    /// dependency; a peer; an optional dependency; `bin`; `os`; `engines.node`
    /// `>=20.0.0`; `files` without `NOTICE`; `files` without `LICENSE`; a
    /// version `0.0.0`; and, apart, no client, two clients, and a floor the
    /// pins do not give.
    ///
    /// Expected behavior:
    /// - each replacement gives exactly one finding, which names what is
    ///   wrong: `dependencies`, `peerDependencies`, `optionalDependencies`
    ///   (the client is not taken for the package that chooses), `bin`,
    ///   `os`, `engines.node` `>=20.0.0`, `NOTICE`, `LICENSE`, `0.0.0`;
    /// - no client and two clients each give one finding, which counts them;
    /// - an empty floor gives one finding on `engines.node`.
    #[test]
    fn the_typescript_client_depends_on_nothing_binds_nothing_and_runs_from_the_floor() {
        let as_printed = printed("0.1.0", "darwin", "0.1.0");
        let found = |client: &str| -> Vec<String> {
            manifests(&as_printed.replace(CLIENT, client), &stated())
                .iter()
                .map(|f| f.message.clone())
                .collect()
        };
        let with = |extra: &str| CLIENT.replacen('{', &format!("{{{extra},"), 1);
        for (client, words) in [
            (
                with(r#""dependencies":{"left-pad":"1.3.0"}"#),
                "names `dependencies`",
            ),
            (
                with(r#""peerDependencies":{"x":"1"}"#),
                "names `peerDependencies`",
            ),
            (
                with(r#""optionalDependencies":{"x":"1"}"#),
                "names `optionalDependencies`",
            ),
            (with(r#""bin":{"munus":"x.js"}"#), "names `bin`"),
            (with(r#""os":["linux"]"#), "names `os`"),
            (
                CLIENT.replace(">=22.24.0", ">=20.0.0"),
                "`engines.node` `>=20.0.0`",
            ),
            (CLIENT.replace(r#","NOTICE""#, ""), "names no `NOTICE`"),
            (CLIENT.replace(r#""LICENSE","#, ""), "names no `LICENSE`"),
            (
                CLIENT.replace(r#""version":"0.1.0""#, r#""version":"0.0.0""#),
                "is at `0.0.0`",
            ),
        ] {
            let faults = found(&client);
            assert_eq!(faults.len(), 1, "{client}: {faults:?}");
            assert!(faults[0].contains(words), "{client}: {faults:?}");
        }
        let none = manifests(&as_printed.replace(&format!(",{CLIENT}"), ""), &stated());
        assert_eq!(none.len(), 1, "{none:?}");
        assert!(
            none[0]
                .message
                .contains("writes 0 npm packages `@munus/client`")
        );
        let two = found(&format!("{CLIENT},{CLIENT}"));
        assert_eq!(two.len(), 1, "{two:?}");
        assert!(two[0].contains("writes 2 npm packages `@munus/client`"));
        let unpinned = Stated {
            node_floor: String::new(),
            ..stated()
        };
        let floorless = manifests(&as_printed, &unpinned);
        assert_eq!(floorless.len(), 1, "{floorless:?}");
        assert!(floorless[0].message.contains("`engines.node` `>=22.24.0`"));
    }
}
