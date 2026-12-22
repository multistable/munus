// SPDX-License-Identifier: Apache-2.0
//! The second homes of Node's and pnpm's versions, which `doctor` refuses in
//! the manifest of each project that the pinned pnpm installs: the one home of
//! both is `[package.metadata.pins]` of this crate's manifest. A second home is
//! `packageManager` or `devEngines`, from which pnpm fetches and runs the
//! version it names, checked by no checksum of the repository's, and
//! `engines.pnpm`, which stops every install by any other pnpm. `engines.node`
//! is no second home: it is the range of Node that a published package
//! promises its users, and each published project's, one not `private`, must
//! state the oldest Node its suite is run on, `>=` the pin `node-floor`.

use serde_json::Value;

/// The manifest of each project that the pinned pnpm installs, from the root.
pub const PROJECTS: [&str; 3] = [
    "site/package.json",
    ".perch/package.json",
    "sdk/typescript/package.json",
];

/// The pin of the oldest Node that a published project's suite is run on.
pub const FLOOR: &str = "node-floor";

/// Each key of a manifest that is a second home, with the key inside it that
/// makes it one, where only that key does.
const HOMES: [(&str, Option<&str>); 3] = [
    ("packageManager", None),
    ("devEngines", None),
    ("engines", Some("pnpm")),
];

/// Returns each second home that the manifest's text states, named as its
/// path of keys, such as `engines.pnpm`, with its line; none when the text is
/// not JSON.
#[must_use]
pub fn homes(text: &str) -> Vec<(String, u32)> {
    let Ok(manifest) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    HOMES
        .into_iter()
        .filter_map(|(key, inner)| {
            let value = manifest.get(key)?;
            Some(match inner {
                Some(inner) => {
                    value.get(inner)?;
                    (format!("{key}.{inner}"), line(text, inner, Some(key)))
                }
                None => (key.to_owned(), line(text, key, None)),
            })
        })
        .collect()
}

/// Returns what is wrong with the range of Node that a published manifest
/// promises, against `floor`, the version of the pin [`FLOOR`], with its line:
/// none for a manifest that is `private`, or not JSON, or whose
/// `engines.node` is `>=` the floor; a word for any other range, or for none
/// stated.
#[must_use]
pub fn promised(text: &str, floor: &str) -> Option<(String, u32)> {
    let manifest = serde_json::from_str::<Value>(text).ok()?;
    if manifest.get("private").and_then(Value::as_bool) == Some(true) {
        return None;
    }
    let Some(range) = (manifest.get("engines"))
        .and_then(|engines| engines.get("node"))
        .and_then(Value::as_str)
    else {
        return Some((
            "is published and states no `engines.node`, the range of Node it promises its users"
                .to_owned(),
            line(text, "engines", None),
        ));
    };
    if range == format!(">={floor}") {
        return None;
    }
    Some((
        format!(
            "promises Node `{range}` in `engines.node`, where the oldest Node its suite is run on is {floor}"
        ),
        line(text, "node", Some("engines")),
    ))
}

/// Returns the line of the manifest's text that sets `key`, inside the
/// object `within` when it is given: the line of `within` when the key is
/// not in it, and 1 when neither is there.
#[must_use]
pub fn line(text: &str, key: &str, within: Option<&str>) -> u32 {
    let lines: Vec<&str> = text.lines().collect();
    let sets = |line: &&str, name: &str| line.trim_start().starts_with(&format!("\"{name}\":"));
    let start = match within {
        Some(object) => {
            let Some(start) = lines.iter().position(|line| sets(line, object)) else {
                return 1;
            };
            start
        }
        None => 0,
    };
    let found = lines
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, line)| sets(line, key))
        .map_or(start, |(index, _)| index);
    u32::try_from(found + 1).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::{homes, line, promised};

    /// A manifest that states every second home, and `engines.node` beside
    /// `engines.pnpm`.
    const MANIFEST: &str = "{\n  \"name\": \"munus-site\",\n  \"private\": true,\n  \"packageManager\": \"pnpm@12.26.0\",\n  \"devEngines\": {\n    \"packageManager\": {\"name\": \"pnpm\"}\n  },\n  \"engines\": {\n    \"node\": \">=22\",\n    \"pnpm\": \"12.26.0\"\n  }\n}\n";

    /// Each second home of a manifest is read with its line, and a key is
    /// found at its line inside its object.
    ///
    /// Scenario: a manifest whose `packageManager` is at line 4, whose
    /// `devEngines` is at line 5, and whose `engines`, at line 8, states `node`
    /// at line 9 and `pnpm` at line 10; the same with no `pnpm` in `engines`;
    /// an empty object; and text that is not JSON.
    ///
    /// Expected behavior:
    /// - the homes are `packageManager` at line 4, `devEngines` at line 5 and
    ///   `engines.pnpm` at line 10, in that order;
    /// - with no `pnpm` in `engines`, `engines` is no home;
    /// - the empty object and the text that is not JSON hold none;
    /// - `deno`, which `engines` does not state, is at the line of `engines`,
    ///   8, and in the empty object `node` is at line 1.
    #[test]
    fn each_second_home_is_read_with_its_line() {
        assert_eq!(
            homes(MANIFEST),
            [
                ("packageManager".to_owned(), 4),
                ("devEngines".to_owned(), 5),
                ("engines.pnpm".to_owned(), 10),
            ]
        );
        let node_alone = MANIFEST.replace(",\n    \"pnpm\": \"12.26.0\"", "");
        assert_eq!(
            homes(&node_alone),
            [
                ("packageManager".to_owned(), 4),
                ("devEngines".to_owned(), 5)
            ]
        );
        assert_eq!(homes("{}"), Vec::<(String, u32)>::new());
        assert_eq!(homes("not json"), Vec::<(String, u32)>::new());
        assert_eq!(line(MANIFEST, "deno", Some("engines")), 8);
        assert_eq!(line("{}", "node", Some("engines")), 1);
    }

    /// A published manifest promises Node from the floor, and a private one
    /// promises none.
    ///
    /// Scenario: the floor is `22.24.0`; a published manifest whose
    /// `engines.node`, at line 4, is `>=22.24.0`, then `>=22.12.0`, then
    /// `>=24.0.0`, then `^22.24.0`; one that states no `engines`, whose `name`
    /// is at line 2; and a private manifest that states none.
    ///
    /// Expected behavior:
    /// - `>=22.24.0` is promised from the floor: nothing is wrong;
    /// - each other range is wrong at line 4, naming the range and the floor;
    /// - the published manifest with no `engines` is wrong at line 1, where no
    ///   key `engines` is; the private one is not.
    #[test]
    fn a_published_manifest_promises_node_from_the_floor() {
        let published = |range: &str| {
            format!(
                "{{\n  \"name\": \"x\",\n  \"engines\": {{\n    \"node\": \"{range}\"\n  }}\n}}\n"
            )
        };
        assert_eq!(promised(&published(">=22.24.0"), "22.24.0"), None);
        for range in [">=22.12.0", ">=24.0.0", "^22.24.0"] {
            let (said, at) = promised(&published(range), "22.24.0").unwrap_or_default();
            assert_eq!(at, 4, "{range}");
            assert!(
                said.contains(&format!("`{range}`")) && said.ends_with(" is 22.24.0"),
                "{said}"
            );
        }
        let (said, at) = promised("{\n  \"name\": \"x\"\n}\n", "22.24.0").unwrap_or_default();
        assert_eq!(at, 1);
        assert!(said.contains("states no `engines.node`"), "{said}");
        assert_eq!(promised("{\"private\": true}", "22.24.0"), None);
    }
}
