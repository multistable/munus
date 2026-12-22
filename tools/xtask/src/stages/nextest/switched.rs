// SPDX-License-Identifier: Apache-2.0
//! A key of a crate's manifest that switches its tests off, which is
//! refused. The other configuration that could switch a test or a lint off
//! is held where it is read: a configuration of Clippy or of rustfmt below
//! the root by [`crate::stages::nested`], the repository's own nextest
//! configuration by [`crate::stages::nextest`], which never reads it, and
//! pytest's by [`crate::known::configured`] and the count of
//! [`crate::stages::suites::pytest`].
//!
//! A manifest's `autotests = false`, and `test = false`, `harness = false`
//! or `doctest = false` on any of its targets, leaves tests out of every run,
//! `verify`'s among them. Each is refused by the stage whose tests it leaves
//! out, unless [`ADMITTED`] lists it: this file is held, so admitting one
//! needs its owner.

use toml::de::{DeTable, DeValue};

use crate::affected::{self, Scope};
use crate::context::Context;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::map::table::line_of;
use crate::system::System;

/// The manifests' keys that the owner admits, each the manifest from the
/// root and the key. None is admitted.
pub const ADMITTED: [(&str, &str); 0] = [];

/// This file, from the root, where [`ADMITTED`] is kept.
const HELD: &str = "tools/xtask/src/stages/nextest/switched.rs";

/// The keys of a target that leave its tests out, and what each does.
pub const TARGET_KEYS: [(&str, &str); 3] = [
    ("test", "leaves the target's tests out of every run"),
    (
        "harness",
        "runs the target without the test harness, so that its tests are not run as tests",
    ),
    (
        "doctest",
        "leaves the examples in the target's documentation untested",
    ),
];

/// The tables of a manifest that describe one target, or a list of them.
const TARGETS: [&str; 5] = ["lib", "bin", "test", "example", "bench"];

/// Returns a finding, under `lint`, for each of `keys` set to `false` in the
/// manifest of a crate that the change affects, unless [`ADMITTED`] lists it.
/// `autotests` is read in `[package]`, the others in each target. A manifest
/// that cannot be read or parsed is cargo's to refuse, and gives none here.
#[must_use]
pub fn manifest_keys(
    context: &Context,
    system: &dyn System,
    lint: Staged,
    keys: &[&str],
) -> Vec<Finding> {
    refused(context, system, lint, keys, &ADMITTED)
}

/// Returns what [`manifest_keys`] finds when `admitted` lists the manifests'
/// keys that the owner admits, each the manifest from the root and the key.
#[must_use]
pub fn refused(
    context: &Context,
    system: &dyn System,
    lint: Staged,
    keys: &[&str],
    admitted: &[(&str, &str)],
) -> Vec<Finding> {
    let chosen: Vec<&str> = match affected::scope(context) {
        Scope::Nothing => Vec::new(),
        Scope::Workspace => context
            .packages
            .iter()
            .map(|package| package.name.as_str())
            .collect(),
        Scope::Crates(crates) => context
            .packages
            .iter()
            .filter(|package| crates.iter().any(|found| found.package == package.name))
            .map(|package| package.name.as_str())
            .collect(),
    };
    context
        .packages
        .iter()
        .filter(|package| chosen.contains(&package.name.as_str()))
        .flat_map(|package| {
            let text = system
                .read(&context.root.join(&package.manifest))
                .unwrap_or_default();
            switched_off(&text, keys)
                .into_iter()
                .filter(|(key, _, _)| !admitted.contains(&(package.manifest.as_str(), key)))
                .map(|(key, table, at)| {
                    finding(lint, &package.manifest, line_of(&text, at), key, &table)
                })
                .collect::<Vec<Finding>>()
        })
        .collect()
}

/// Returns each of `keys` that `manifest` sets to `false`, with the table
/// that holds it and the byte where the key starts.
#[must_use]
pub fn switched_off<'k>(manifest: &str, keys: &[&'k str]) -> Vec<(&'k str, String, usize)> {
    let Ok(document) = DeTable::parse(manifest) else {
        return Vec::new();
    };
    let top = document.get_ref();
    let mut tables: Vec<(String, &DeTable<'_>)> = Vec::new();
    if let Some(DeValue::Table(package)) = top.get("package").map(toml::Spanned::get_ref) {
        tables.push(("[package]".to_owned(), package));
    }
    for target in TARGETS {
        match top.get(target).map(toml::Spanned::get_ref) {
            Some(DeValue::Table(table)) => tables.push((format!("[{target}]"), table)),
            Some(DeValue::Array(list)) => tables.extend(list.iter().filter_map(|entry| {
                entry
                    .get_ref()
                    .as_table()
                    .map(|table| (format!("[[{target}]]"), table))
            })),
            Some(_) | None => {}
        }
    }
    let mut found = Vec::new();
    for (name, table) in tables {
        let package = name == "[package]";
        for (key, value) in table {
            let Some(asked) = keys.iter().find(|asked| **asked == key.get_ref().as_ref()) else {
                continue;
            };
            let read_here = if package {
                *asked == "autotests"
            } else {
                *asked != "autotests"
            };
            if read_here && matches!(value.get_ref(), DeValue::Boolean(false)) {
                found.push((*asked, name.clone(), key.span().start));
            }
        }
    }
    found
}

fn finding(id: Staged, manifest: &str, line: u32, key: &str, table: &str) -> Finding {
    let does = if key == "autotests" {
        "leaves the files under `tests/` out of the crate's tests"
    } else {
        TARGET_KEYS
            .iter()
            .find(|(name, _)| *name == key)
            .map_or("leaves tests out", |(_, does)| *does)
    };
    Finding::new(
        id,
        manifest,
        line,
        &format!(
            "The manifest sets `{key} = false` in `{table}`, which {does}, in `verify` as everywhere"
        ),
        &format!(
            "Remove the key so that the tests run; a crate whose tests must run another way is listed with the key in `ADMITTED` of `{HELD}`, which its owner reviews"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::switched_off;

    /// Each key that switches tests off, set `false` in a table where it does
    /// so, is read, and nothing else is.
    ///
    /// Scenario: a manifest that sets `false`: `autotests` and `test` under
    /// `[package]`, at lines 3 and 4; `doctest` under `[lib]`, at line 7,
    /// beside `test = true`; `harness` under a `[[test]]`, at line 12;
    /// `harness` and `autotests` under a `[[bench]]`, at lines 16 and 17; and
    /// `test` under `[dependencies]`. And a text that is not TOML.
    ///
    /// Expected behavior:
    /// - the keys read are, in order, `autotests` of `[package]` at line 3,
    ///   `doctest` of `[lib]` at line 7, `harness` of `[[test]]` at line 12 and
    ///   `harness` of `[[bench]]` at line 16, and no other;
    /// - the text that is not TOML gives none.
    #[test]
    fn each_key_set_false_is_read_in_its_table_and_nothing_else_is() {
        let manifest = "[package]\nname = \"a\"\nautotests = false\ntest = false\n\n[lib]\ndoctest = false\ntest = true\n\n[[test]]\nname = \"t\"\nharness = false\n\n[[bench]]\nname = \"b\"\nharness = false\nautotests = false\n\n[dependencies]\ntest = false\n";
        let keys = ["autotests", "test", "harness", "doctest"];

        let found: Vec<(&str, String, u32)> = switched_off(manifest, &keys)
            .into_iter()
            .map(|(key, table, at)| (key, table, crate::map::table::line_of(manifest, at)))
            .collect();

        assert_eq!(
            found,
            [
                ("autotests", "[package]".to_owned(), 3),
                ("doctest", "[lib]".to_owned(), 7),
                ("harness", "[[test]]".to_owned(), 12),
                ("harness", "[[bench]]".to_owned(), 16),
            ]
        );
        assert_eq!(switched_off("not toml [", &keys), []);
    }
}
