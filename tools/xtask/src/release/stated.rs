// SPDX-License-Identifier: Apache-2.0
//! The two homes of what a release states, and the files that may not state
//! it again. The version is `version` of `[workspace.package]` in the root
//! `Cargo.toml`, which every published crate inherits; the scope on npm, the
//! TypeScript client's word there, and the projects on `PyPI`, the program's
//! and the Python client's, are `npm-scope`, `npm-client`, `pypi-project` and
//! `pypi-client-project` of `packaging/release.toml`. A line of the workflow, or of a file under
//! `packaging/` other than the home, that spells the scope or the version is a
//! finding at that line: that file is to read it from its home. Where else the
//! version must be is `places`.

use std::path::{Path, PathBuf};

use toml::de::{DeTable, DeValue};

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::release::{HOME, LINT, WORKFLOW};
use crate::system::System;

/// Whether `part` is a number with no leading zero.
pub(super) fn number(part: &str) -> bool {
    !part.is_empty()
        && part.bytes().all(|byte| byte.is_ascii_digit())
        && (part == "0" || !part.starts_with('0'))
}

/// The version as `PyPI` spells it, when it takes one of the release's forms:
/// `1.2.3` stays, and `1.2.3-alpha.1`, `1.2.3-beta.1`, `1.2.3-rc.1` are
/// `1.2.3a1`, `1.2.3b1`, `1.2.3rc1`; `None` for any other form. The producer
/// spells it the same way.
#[must_use]
pub fn python_spelling(version: &str) -> Option<String> {
    let (release, pre) = match version.split_once('-') {
        Some((release, pre)) => (release, Some(pre)),
        None => (version, None),
    };
    let parts: Vec<&str> = release.split('.').collect();
    if parts.len() != 3 || !parts.iter().all(|part| number(part)) {
        return None;
    }
    let Some(pre) = pre else {
        return Some(release.to_owned());
    };
    let (kind, count) = pre.split_once('.')?;
    let short = match kind {
        "alpha" => "a",
        "beta" => "b",
        "rc" => "rc",
        _ => return None,
    };
    number(count).then(|| format!("{release}{short}{count}"))
}

/// Returns where `version` stands in the order of the release's forms: its
/// three numbers, then its pre-release, `alpha` before `beta` before `rc`
/// before none, then the pre-release's number; none for a version in no form
/// of a release.
#[must_use]
pub fn order(version: &str) -> Option<[u64; 5]> {
    python_spelling(version)?;
    let (release, pre) = match version.split_once('-') {
        Some((release, pre)) => (release, Some(pre)),
        None => (version, None),
    };
    let mut numbers = release.split('.').map(|part| part.parse::<u64>().ok());
    let (major, minor, patch) = (numbers.next()??, numbers.next()??, numbers.next()??);
    let (rank, count) = match pre {
        None => (3, 0),
        Some(pre) => {
            let (kind, count) = pre.split_once('.')?;
            let rank = match kind {
                "alpha" => 0,
                "beta" => 1,
                "rc" => 2,
                _ => return None,
            };
            (rank, count.parse().ok()?)
        }
    };
    Some([major, minor, patch, rank, count])
}

/// What a release states, each read from its one home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stated {
    /// The program's version, which the program and each stable crate
    /// inherit.
    pub version: String,
    /// The scope on npm, such as `@munus`.
    pub scope: String,
    /// The program's project on `PyPI`.
    pub project: String,
    /// The Python client's project on `PyPI`.
    pub client: String,
    /// The TypeScript client's word on npm: the package `<scope>/<word>`.
    pub npm_client: String,
    /// The oldest Node the TypeScript client runs on, the pin `node-floor`
    /// of `tools/xtask/Cargo.toml`; empty where it pins none.
    pub node_floor: String,
    /// The published crates that promise a stable interface.
    pub stable: Vec<String>,
    /// The published crates that promise nothing, each at `0.0.N`.
    pub internal: Vec<String>,
}

impl Stated {
    /// Reads the version from the root `Cargo.toml`, the scope, the
    /// projects and the TypeScript client's word from
    /// `packaging/release.toml`, and the Node floor from the pins.
    ///
    /// # Errors
    ///
    /// Returns the outcome of a root `Cargo.toml` that cannot be read, which
    /// is this tool's failure, as the map lint's; or the finding at a home
    /// that lacks its key, or at `packaging/release.toml` when it cannot be
    /// read.
    pub fn read(context: &Context, system: &dyn System) -> Result<Self, Outcome> {
        let root = system
            .read(&context.root.join("Cargo.toml"))
            .map_err(|why| {
                Outcome::failed(ToolFailure::new(
                    "xtask",
                    &format!("The root `Cargo.toml` cannot be read: {why}"),
                    "Make the root `Cargo.toml` readable TOML, and run `cargo xtask verify` again.",
                ))
            })?;
        let home = system.read(&context.root.join(HOME)).unwrap_or_default();
        let found = |finding: Box<Finding>| Outcome::found(vec![*finding]);
        Ok(Self {
            version: key(&root, "Cargo.toml", &["workspace", "package", "version"])
                .map_err(found)?,
            scope: key(&home, HOME, &["npm-scope"]).map_err(found)?,
            project: key(&home, HOME, &["pypi-project"]).map_err(found)?,
            client: key(&home, HOME, &["pypi-client-project"]).map_err(found)?,
            npm_client: key(&home, HOME, &["npm-client"]).map_err(found)?,
            node_floor: context.pin("node-floor").unwrap_or_default().to_owned(),
            stable: list(&home, "stable-crates").map_err(found)?,
            internal: list(&home, "internal-crates").map_err(found)?,
        })
    }

    /// The version as `PyPI` spells it, which a wheel's name and metadata
    /// carry; the version itself when it takes none of the release's forms.
    #[must_use]
    pub fn python(&self) -> String {
        python_spelling(&self.version).unwrap_or_else(|| self.version.clone())
    }
}

#[cfg(test)]
impl Stated {
    /// What the tree states, for the tests of the stage's modules.
    pub(crate) fn example() -> Self {
        Self {
            version: "0.1.0".to_owned(),
            scope: "@munus".to_owned(),
            project: "munus".to_owned(),
            client: "munus-client".to_owned(),
            npm_client: "client".to_owned(),
            node_floor: "22.24.0".to_owned(),
            stable: vec!["munus".to_owned(), "munus-wire".to_owned()],
            internal: vec!["munus-cli".to_owned()],
        }
    }
}

/// The list of strings at `name` of the home's TOML `text`.
fn list(text: &str, name: &str) -> Result<Vec<String>, Box<Finding>> {
    let missing = || {
        Box::new(Finding::new(
            LINT,
            HOME,
            1,
            &format!(
                "`{HOME}` states no `{name}`, a list of the crates' names, and every published crate is in `stable-crates` or `internal-crates`"
            ),
            &format!("Give `{name}` as a list of crates' names in `{HOME}`."),
        ))
    };
    let document = DeTable::parse(text).map_err(|_| missing())?;
    let Some(DeValue::Array(names)) = document.get_ref().get(name).map(toml::Spanned::get_ref)
    else {
        return Err(missing());
    };
    names
        .iter()
        .map(|entry| {
            entry
                .get_ref()
                .as_str()
                .map(str::to_owned)
                .ok_or_else(missing)
        })
        .collect()
}

/// The string at `path` of the TOML `text` of the file `file`.
fn key(text: &str, file: &str, path: &[&str]) -> Result<String, Box<Finding>> {
    let named = path.join(".");
    let missing = || {
        Box::new(Finding::new(
            LINT,
            file,
            1,
            &format!(
                "`{file}` states no `{named}` that can be read, and every artefact of a release takes it from there"
            ),
            &format!("Give `{named}` as a string in `{file}`."),
        ))
    };
    let document = DeTable::parse(text).map_err(|_| missing())?;
    let (last, tables) = path.split_last().ok_or_else(missing)?;
    let mut table = document.get_ref();
    for name in tables {
        table = table
            .get(*name)
            .and_then(|value| value.get_ref().as_table())
            .ok_or_else(missing)?;
    }
    match table.get(*last).map(toml::Spanned::get_ref) {
        Some(DeValue::String(value)) if !value.is_empty() => Ok(value.to_string()),
        Some(_) | None => Err(missing()),
    }
}

/// The finding of each line of the workflow, or of a file under `packaging/`
/// other than the home, that spells the scope or the version.
#[must_use]
pub fn elsewhere(context: &Context, system: &dyn System, stated: &Stated) -> Vec<Finding> {
    let mut files = vec![context.root.join(WORKFLOW)];
    files.extend(under(system, &context.root.join("packaging")));
    files
        .iter()
        .filter(|path| !path.ends_with(HOME))
        .filter_map(|path| Some((path, system.read(path).ok()?)))
        .flat_map(|(path, text)| {
            let shown = crate::finding::relative(&path.display().to_string(), &context.root);
            spelled(&text, stated)
                .into_iter()
                .map(move |(line, what)| {
                    let (word, home) = (what.word(), what.home());
                    Finding::new(
                        LINT,
                        &shown,
                        line,
                        &format!("The line spells the {word} `{}`, which `{home}` states once", what.value(stated)),
                        &format!("Read the {word} from `{home}` instead, so that a change to it is one line."),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Names what a line may spell that has its home elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spelled {
    /// The scope on npm.
    Scope,
    /// The workspace's version.
    Version,
}

impl Spelled {
    /// The word a finding uses for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Scope => "scope",
            Self::Version => "version",
        }
    }

    /// The file that states it once.
    #[must_use]
    pub const fn home(self) -> &'static str {
        match self {
            Self::Scope => HOME,
            Self::Version => "Cargo.toml",
        }
    }

    /// Its value, as stated.
    #[must_use]
    pub fn value(self, stated: &Stated) -> &str {
        match self {
            Self::Scope => &stated.scope,
            Self::Version => &stated.version,
        }
    }
}

/// Every file under `folder`, at any depth.
pub(crate) fn under(system: &dyn System, folder: &Path) -> Vec<PathBuf> {
    system
        .list(folder)
        .into_iter()
        .flat_map(|entry| {
            let inner = under(system, &entry);
            if inner.is_empty() { vec![entry] } else { inner }
        })
        .collect()
}

/// Each line of `text` that spells the scope, as a name of its own: before
/// no letter, digit, `-` or `_`, so that `@munus` is found in `@munus/x`,
/// `"@munus"` and `'@munus'` and not in `@munusx`; or the version, as a value
/// of its own: after no digit or dot, and before no digit and no dot with a
/// digit after it, so that `0.1.0` is found in `-0.1.0.tgz`, `/0.1.0/` and
/// `v0.1.0`, and not in `10.1.0` or `0.1.0.1`, nor on the line of an
/// action's reference, `uses:`, whose comment is the action's version.
#[must_use]
pub fn spelled(text: &str, stated: &Stated) -> Vec<(u32, Spelled)> {
    let mut found = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let number = u32::try_from(index + 1).unwrap_or(u32::MAX);
        if has_scope(line, &stated.scope) {
            found.push((number, Spelled::Scope));
        }
        // An action's reference names the action's own version.
        if !line.trim_start().starts_with("uses:")
            && !line.trim_start().starts_with("- uses:")
            && has_version(line, &stated.version)
        {
            found.push((number, Spelled::Version));
        }
    }
    found
}

/// Whether `line` holds `scope` as a name of its own.
fn has_scope(line: &str, scope: &str) -> bool {
    line.match_indices(scope).any(|(at, _)| {
        let after = line
            .get(at + scope.len()..)
            .and_then(|tail| tail.chars().next());
        !after.is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

/// Whether `line` holds `version` as a value of its own.
fn has_version(line: &str, version: &str) -> bool {
    line.match_indices(version).any(|(at, _)| {
        let before = line.get(..at).and_then(|head| head.chars().next_back());
        let mut after = line.get(at + version.len()..).unwrap_or_default().chars();
        let longer = match after.next() {
            Some('.') => after.next().is_some_and(|c| c.is_ascii_digit()),
            Some(c) => c.is_ascii_digit(),
            None => false,
        };
        !before.is_some_and(|c| c.is_ascii_digit() || c == '.') && !longer
    })
}

#[cfg(test)]
mod tests {
    use super::{Spelled, Stated, has_version, key, spelled};

    fn stated() -> Stated {
        Stated::example()
    }

    /// The version is found as a value of its own, and not inside another.
    ///
    /// Scenario: the version `0.1.0` against lines that hold it as a value (a
    /// TOML string, an npm package's file name, a pin `uv==0.1.0`, after a `v`,
    /// in a folder's path) and lines that hold it inside another number
    /// (`v10.1.0` in an action's comment, `0.1.0.1`, `1.0.1.0`).
    ///
    /// Expected behavior:
    /// - each line that holds it as a value holds the version;
    /// - no line that holds it inside another number holds the version.
    #[test]
    fn the_version_is_found_as_a_value_and_not_inside_another() {
        assert!(has_version("version = \"0.1.0\"", "0.1.0"));
        assert!(has_version("npm pack munus-linux-x64-0.1.0.tgz", "0.1.0"));
        assert!(has_version("uv==0.1.0", "0.1.0"));
        assert!(!has_version("uses: x@abc # v10.1.0", "0.1.0"));
        assert!(!has_version("cargo-cyclonedx 0.1.0.1", "0.1.0"));
        assert!(has_version("v0.1.0", "0.1.0"));
        assert!(has_version("# see artefacts/0.1.0/", "0.1.0"));
        assert!(!has_version("1.0.1.0", "0.1.0"));
    }

    /// The scope is found as a name's scope or as a value.
    ///
    /// Scenario: the scope `@munus` against six lines: one without it, a
    /// package's name `@munus/munus`, the scope as a double-quoted value,
    /// `@munusx`, the scope as a single-quoted value, and `@munus-x`.
    ///
    /// Expected behavior:
    /// - the scope is found on lines 2, 3 and 5, and on no other, the whole
    ///   list.
    #[test]
    fn the_scope_is_found_as_a_name_s_scope_or_a_value() {
        let found = spelled(
            "a\nname: \"@munus/munus\"\nscope=\"@munus\"\n@munusx\nSCOPE = '@munus'\n@munus-x\n",
            &stated(),
        );

        assert_eq!(
            found,
            [
                (2, Spelled::Scope),
                (3, Spelled::Scope),
                (5, Spelled::Scope)
            ]
        );
    }

    /// A home without its key names the key.
    ///
    /// Scenario: a `Cargo.toml` that holds `[workspace]` and no
    /// `workspace.package.version`; and a `packaging/release.toml` that states
    /// `npm-scope`.
    ///
    /// Expected behavior:
    /// - reading the version from `Cargo.toml` gives a finding, not a value;
    /// - the finding's message opens with
    ///   `` `Cargo.toml` states no `workspace.package.version` ``;
    /// - reading `npm-scope` gives `@munus`.
    #[test]
    fn a_home_without_its_key_names_the_key() {
        let missing = key(
            "[workspace]\n",
            "Cargo.toml",
            &["workspace", "package", "version"],
        )
        .expect_err("no version");

        assert!(
            missing
                .message
                .starts_with("`Cargo.toml` states no `workspace.package.version`")
        );
        assert_eq!(
            key(
                "npm-scope = \"@munus\"\n",
                "packaging/release.toml",
                &["npm-scope"]
            )
            .ok(),
            Some("@munus".to_owned())
        );
    }
}
