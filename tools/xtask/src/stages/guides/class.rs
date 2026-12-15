// SPDX-License-Identifier: Apache-2.0
//! The five classes of hub, their allowances, and the list that gives a hub
//! its class, kept with the lint; and the rule that computes where a hub is
//! required: every crate, every folder between a crate and the root, and
//! every member.
//!
//! A crate under `tools/` is spoken for by the `tools` hub, so it has no hub
//! of its own; a folder inside a crate is a map hub where its crate names it.

use std::collections::BTreeSet;

/// The most tokens that the allowances of the hubs along one chain add up to.
pub const CHAIN_TOKENS: usize = 7_800;

/// The most bytes that the hubs along one chain may hold: 32 KiB, where a
/// reader that adds hubs up stops adding them.
pub const CHAIN_BYTES: usize = 32 * 1024;

/// Names a class of hub.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// The root hub.
    Root,
    /// The workspace hub, `crates/`.
    Workspace,
    /// A row, a member or a crate with no words of its own.
    Hub,
    /// A folder that only groups, or a folder inside a crate.
    MapHub,
    /// A context, or a row, a member or a crate with words of its own.
    LanguageHub,
}

impl Class {
    /// Returns the class as a hub's finding names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Root => "the root hub",
            Self::Workspace => "the workspace hub",
            Self::Hub => "a hub",
            Self::MapHub => "a map hub",
            Self::LanguageHub => "a language hub",
        }
    }

    /// Returns the most lines a hub of this class holds.
    #[must_use]
    pub const fn lines(self) -> usize {
        match self {
            Self::Root => 100,
            Self::Workspace => 80,
            Self::Hub => 60,
            Self::MapHub => 30,
            Self::LanguageHub => 200,
        }
    }

    /// Returns the most tokens a hub of this class holds.
    #[must_use]
    pub const fn tokens(self) -> usize {
        match self {
            Self::Root => 1_200,
            Self::Workspace => 800,
            Self::Hub => 600,
            Self::MapHub => 250,
            Self::LanguageHub => 2_400,
        }
    }

    /// Returns whether a hub of this class carries `## Language`: the
    /// workspace hub and a language hub always, the others never.
    #[must_use]
    pub const fn speaks(self) -> bool {
        match self {
            Self::Workspace | Self::LanguageHub => true,
            Self::Root | Self::Hub | Self::MapHub => false,
        }
    }
}

/// The members, the folders outside `crates/` that each have a hub.
pub const MEMBERS: [&str; 10] = [
    "sdk/python",
    "sdk/typescript",
    "models",
    "docs",
    "chart",
    "tools",
    "site",
    "harness",
    "examples",
    "runbooks",
];

/// The crates with a language of their own, by name, which is their folder's.
const SPEAKING_CRATES: [&str; 9] = [
    "wire", "cel", "kernel", "machine", "store", "door", "callouts", "api-http", "api-a2a",
];

/// The class of each folder that is not a crate, as a path from the root in
/// which `*` stands for any one folder. The first entry that matches wins.
const LISTED: [(&str, Class); 20] = [
    ("crates", Class::Workspace),
    ("crates/contexts", Class::MapHub),
    ("crates/mechanisms", Class::MapHub),
    ("crates/contexts/*", Class::LanguageHub),
    ("crates/contexts/*/*", Class::MapHub),
    ("crates/cli", Class::LanguageHub),
    ("crates/connectors", Class::LanguageHub),
    ("crates/hosts", Class::Hub),
    ("crates/utils", Class::Hub),
    ("sdk", Class::MapHub),
    ("sdk/python", Class::LanguageHub),
    ("sdk/typescript", Class::LanguageHub),
    ("models", Class::LanguageHub),
    ("docs", Class::LanguageHub),
    ("chart", Class::LanguageHub),
    ("tools", Class::LanguageHub),
    ("site", Class::Hub),
    ("harness", Class::Hub),
    ("examples", Class::Hub),
    ("runbooks", Class::Hub),
];

/// The folder that the tools' crates sit in, spoken for by its own hub.
const TOOLS: &str = "tools/";

/// Returns the class of the hub in `folder`, a path from the root (`""` for
/// the root), given the folders of the workspace's crates; `None` where no
/// hub belongs.
#[must_use]
pub fn class(folder: &str, crates: &[String]) -> Option<Class> {
    if folder.is_empty() {
        return Some(Class::Root);
    }
    if let Some(home) = crates.iter().find(|home| within(folder, home)) {
        return if home.starts_with(TOOLS) {
            None
        } else if folder != home.as_str() {
            Some(Class::MapHub)
        } else if SPEAKING_CRATES.contains(&leaf(home)) {
            Some(Class::LanguageHub)
        } else {
            Some(Class::Hub)
        };
    }
    LISTED
        .iter()
        .find(|(pattern, _)| matches(pattern, folder))
        .map(|(_, class)| *class)
}

/// Returns every folder where the rule requires a hub: the root, each crate
/// outside `tools/` and each member on disk, with every folder between it
/// and the root. `folders` holds every folder on disk.
#[must_use]
pub fn required(crates: &[String], folders: &BTreeSet<String>) -> BTreeSet<String> {
    let mut wanted = BTreeSet::from([String::new()]);
    let units = crates
        .iter()
        .filter(|home| !home.starts_with(TOOLS))
        .map(String::as_str)
        .chain(
            MEMBERS
                .iter()
                .copied()
                .filter(|member| folders.contains(*member)),
        );
    for unit in units {
        let mut folder = unit;
        loop {
            wanted.insert(folder.to_owned());
            match folder.rsplit_once('/') {
                Some((above, _)) => folder = above,
                None => break,
            }
        }
    }
    wanted
}

/// Returns whether `folder` is `home` or lies inside it.
#[must_use]
pub fn within(folder: &str, home: &str) -> bool {
    folder == home
        || folder
            .strip_prefix(home)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// The last folder of a path.
fn leaf(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Whether `folder` matches `pattern`, folder by folder.
fn matches(pattern: &str, folder: &str) -> bool {
    let wanted: Vec<&str> = pattern.split('/').collect();
    let parts: Vec<&str> = folder.split('/').collect();
    wanted.len() == parts.len()
        && wanted
            .iter()
            .zip(&parts)
            .all(|(want, part)| *want == "*" || want == part)
}

#[cfg(test)]
mod tests {
    use super::{Class, class, required};
    use std::collections::BTreeSet;

    fn crates() -> Vec<String> {
        [
            "crates/wire",
            "crates/cli/cli",
            "crates/contexts/plane/domain/kernel",
            "crates/utils/egress",
            "tools/xtask",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// Each place has the class of the list, and a crate the class of its
    /// words.
    ///
    /// Scenario: a workspace of five crates, `wire`, `cli`, `kernel`, `egress`
    /// under `utils` and the tool `xtask`, and a table of folders, each with
    /// the class its hub has: the root, the workspace hub, rows, a context and
    /// its layer, crates with words of their own and without, a folder inside a
    /// crate, members, and folders where no hub belongs. What varies is the
    /// folder.
    ///
    /// Expected behavior:
    /// - each folder of the table has the class beside it, and none where no
    ///   hub belongs.
    #[test]
    fn each_place_has_the_class_of_the_list_and_a_crate_by_its_words() {
        let crates = crates();
        let cases = [
            ("", Some(Class::Root)),
            ("crates", Some(Class::Workspace)),
            ("crates/contexts", Some(Class::MapHub)),
            ("crates/contexts/plane", Some(Class::LanguageHub)),
            ("crates/contexts/plane/domain", Some(Class::MapHub)),
            (
                "crates/contexts/plane/domain/kernel",
                Some(Class::LanguageHub),
            ),
            (
                "crates/contexts/plane/domain/kernel/src/s4",
                Some(Class::MapHub),
            ),
            ("crates/wire", Some(Class::LanguageHub)),
            ("crates/cli", Some(Class::LanguageHub)),
            ("crates/cli/cli", Some(Class::Hub)),
            ("crates/utils", Some(Class::Hub)),
            ("crates/utils/egress", Some(Class::Hub)),
            ("tools", Some(Class::LanguageHub)),
            ("tools/xtask", None),
            ("site", Some(Class::Hub)),
            ("sdk", Some(Class::MapHub)),
            ("models/reference", None),
            ("LICENSES", None),
        ];
        for (folder, expected) in cases {
            assert_eq!(class(folder, &crates), expected, "{folder}");
        }
    }

    /// A hub is required at each crate, each folder above it, and each member
    /// on disk.
    ///
    /// Scenario: the same five crates, and the folders on disk `docs`, `tools`,
    /// `sdk`, `sdk/python` and `LICENSES`.
    ///
    /// Expected behavior:
    /// - the hubs required are, in order, the root, `crates`, `crates/cli`,
    ///   `crates/cli/cli`, `crates/contexts` and each folder down to the
    ///   kernel, `crates/utils`, `crates/utils/egress`, `crates/wire`, `docs`,
    ///   `sdk`, `sdk/python` and `tools`, and no other: not `tools/xtask` and
    ///   not `LICENSES`.
    #[test]
    fn a_hub_is_required_at_each_crate_each_folder_above_it_and_each_member_on_disk() {
        let folders: BTreeSet<String> = ["docs", "tools", "sdk", "sdk/python", "LICENSES"]
            .map(str::to_owned)
            .into();

        let wanted: Vec<String> = required(&crates(), &folders).into_iter().collect();

        assert_eq!(
            wanted,
            [
                "",
                "crates",
                "crates/cli",
                "crates/cli/cli",
                "crates/contexts",
                "crates/contexts/plane",
                "crates/contexts/plane/domain",
                "crates/contexts/plane/domain/kernel",
                "crates/utils",
                "crates/utils/egress",
                "crates/wire",
                "docs",
                "sdk",
                "sdk/python",
                "tools",
            ]
        );
    }
}
