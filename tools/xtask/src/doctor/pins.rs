// SPDX-License-Identifier: Apache-2.0
//! The second homes of Node's and pnpm's versions, which `doctor` refuses in
//! the manifest of each project that the pinned pnpm installs: the one home of
//! both is `[package.metadata.pins]` of this crate's manifest. A second home is
//! `packageManager` or `devEngines`, from which pnpm fetches and runs the
//! version it names, checked by no checksum of the repository's, and
//! `engines.pnpm`, which stops every install by any other pnpm. `engines.node`
//! is no second home: it is what a published package promises its users.

use serde_json::Value;

/// The manifest of each project that the pinned pnpm installs, from the root.
pub const PROJECTS: [&str; 2] = ["site/package.json", ".perch/package.json"];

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
    use super::{homes, line};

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
}
