// SPDX-License-Identifier: Apache-2.0
//! The release's two numbers, and every place a bump writes them.
//!
//! The program's version is `version` of `[workspace.package]` in the root
//! `Cargo.toml`, in a form all three registries read alike (`X.Y.Z`, or
//! `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, never `+build`); the program and each
//! stable crate inherit it. Each internal crate states its own `0.0.N`, one N
//! for all, raised by one at every release. `packaging/release.toml` lists
//! every published crate as stable or as internal, and no crate outside
//! `crates/`. The places: each internal crate's manifest; the `version` of
//! each entry of `[workspace.dependencies]` that names a `path`; each
//! published crate's entry in `Cargo.lock`. A place that disagrees is a
//! finding at its line, and so is a change that moves one number and not the
//! other against the base; every fix names all the places.

use toml::de::{DeTable, DeValue};

use crate::context::{Change, Context};
use crate::finding::Finding;
use crate::known::branch;
use crate::map::table::line_of;
use crate::release::stated::{Stated, number, order, python_spelling};
use crate::release::{HOME, LINT};
use crate::system::System;

/// What a bump changes, in one change; every finding's fix.
pub const BUMP: &str = "A release's bump moves both numbers in one change: the program's version, `version` of `[workspace.package]` in the root `Cargo.toml`, which the program and each stable crate inherit; and the internal crates' `0.0.N`, by one, in each internal crate's manifest. With them move the `version` of each entry of `[workspace.dependencies]` that names a `path` (the program's for a stable crate, `0.0.N` for an internal one) and the published crates' entries in `Cargo.lock`, which `cargo update --workspace` rewrites. `packaging/release.toml` lists which crates are stable and which internal.";

/// N of an internal crate's version `0.0.N`, N at least 1; `None` for any
/// other form.
#[must_use]
pub fn internal_number(version: &str) -> Option<u64> {
    let rest = version.strip_prefix("0.0.")?;
    if !number(rest) {
        return None;
    }
    rest.parse().ok().filter(|n| *n >= 1)
}

/// What the places hold: the findings, and the internal crates' version
/// when one place states it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Held {
    /// Each place that disagrees.
    pub findings: Vec<Finding>,
    /// The internal crates' `0.0.N`, as their first place states it.
    pub internal: Option<String>,
}

/// One place of a version: its file, its line, the crate, what it states.
struct Place {
    file: String,
    line: u32,
    crate_name: String,
    version: String,
}

/// Holds both numbers in every place.
#[must_use]
pub fn held(context: &Context, system: &dyn System, stated: &Stated) -> Held {
    let mut findings = membership(context, stated);
    let root = system
        .read(&context.root.join("Cargo.toml"))
        .unwrap_or_default();
    if python_spelling(&stated.version).is_none() {
        findings.push(finding(
            "Cargo.toml",
            version_line(&root),
            &format!("The program's version `{}` is not `X.Y.Z` or `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, the forms that crates.io, PyPI and npm read and order alike", stated.version),
        ));
    }
    let mut places = manifests(context, system, stated, &mut findings);
    places.extend(dependencies(&root));
    places.extend(locked(context, system));
    let internal = places
        .iter()
        .find(|place| stated.internal.contains(&place.crate_name))
        .map(|place| place.version.clone());
    if let Some(n) = internal.as_deref().filter(|n| internal_number(n).is_none()) {
        findings.push(finding(
            "Cargo.toml",
            1,
            &format!("The internal crates are at `{n}`, and an internal crate's version is `0.0.N`, N at least 1"),
        ));
    }
    for place in &places {
        let is_internal = stated.internal.contains(&place.crate_name);
        let (wanted, kind) = if is_internal {
            (
                internal.as_deref().unwrap_or_default(),
                "the internal crates are at",
            )
        } else {
            (stated.version.as_str(), "the program is at")
        };
        if place.version != wanted {
            findings.push(finding(
                &place.file,
                place.line,
                &format!(
                    "`{}` states `{}` at `{}`, and {kind} `{wanted}`",
                    place.file, place.crate_name, place.version
                ),
            ));
        }
    }
    findings.extend(moved(context, system, stated, &root, internal.as_deref()));
    Held { findings, internal }
}

fn finding(path: &str, line: u32, message: &str) -> Finding {
    Finding::new(LINT, path, line, message, BUMP)
}

/// The line of `version` in `[workspace.package]` of the root manifest.
fn version_line(root: &str) -> u32 {
    crate::doctor::line_of(root, "[workspace.package]", Some("version"))
}

/// The finding of each published crate in neither list, or in both, and of
/// each crate outside `crates/` in either.
fn membership(context: &Context, stated: &Stated) -> Vec<Finding> {
    let mut found = Vec::new();
    for member in &context.packages {
        let stable = stated.stable.contains(&member.name);
        let internal = stated.internal.contains(&member.name);
        if (stable || internal) && !member.manifest.starts_with("crates/") {
            found.push(Finding::new(
                LINT,
                HOME,
                1,
                &format!("`{HOME}` lists `{}`, a member outside `crates/`, which is never published", member.name),
                "Take the crate out of `stable-crates` and `internal-crates`; only a crate under `crates/` is published.",
            ));
        } else if member.published.is_some()
            && member.manifest.starts_with("crates/")
            && stable == internal
        {
            let said = if stable {
                "in both `stable-crates` and `internal-crates`"
            } else {
                "in neither `stable-crates` nor `internal-crates`"
            };
            found.push(Finding::new(
                LINT,
                &member.manifest,
                1,
                &format!("The published crate `{}` is {said} of `{HOME}`, so its version is not known", member.name),
                &format!("Name `{}` in one of the two lists of `{HOME}`: `stable-crates` when it promises a stable interface, else `internal-crates`.", member.name),
            ));
        }
    }
    found
}

/// Each published crate's own version: a finding where a stable crate states
/// one of its own or an internal crate inherits the program's; the place of
/// each internal crate's own.
fn manifests(
    context: &Context,
    system: &dyn System,
    stated: &Stated,
    findings: &mut Vec<Finding>,
) -> Vec<Place> {
    let mut places = Vec::new();
    for member in context
        .packages
        .iter()
        .filter(|member| member.published.is_some())
    {
        let Ok(text) = system.read(&context.root.join(&member.manifest)) else {
            continue;
        };
        let Ok(document) = DeTable::parse(&text) else {
            continue;
        };
        let Some(package) = document
            .get_ref()
            .get("package")
            .and_then(|value| value.get_ref().as_table())
        else {
            continue;
        };
        let Some((key, value)) = package.get_key_value("version") else {
            continue;
        };
        let line = line_of(&text, key.span().start);
        let inherits = value
            .get_ref()
            .as_table()
            .and_then(|table| table.get("workspace"))
            .is_some_and(|workspace| matches!(workspace.get_ref(), DeValue::Boolean(true)));
        let internal = stated.internal.contains(&member.name);
        match (internal, value.get_ref().as_str()) {
            (true, Some(version)) => places.push(Place {
                file: member.manifest.clone(),
                line,
                crate_name: member.name.clone(),
                version: version.to_owned(),
            }),
            (true, None) => findings.push(finding(
                &member.manifest,
                line,
                &format!("The internal crate `{}` inherits the program's version, and an internal crate states its own `0.0.N`", member.name),
            )),
            (false, _) if !inherits => findings.push(finding(
                &member.manifest,
                line,
                &format!("The published crate `{}` states a version of its own, and the program and a stable crate inherit the program's", member.name),
            )),
            (false, _) => {}
        }
    }
    places
}

/// The `version` of each entry of `[workspace.dependencies]` that names a
/// `path`, by the crate it names.
fn dependencies(root: &str) -> Vec<Place> {
    let Ok(document) = DeTable::parse(root) else {
        return Vec::new();
    };
    let entries = document
        .get_ref()
        .get("workspace")
        .and_then(|value| value.get_ref().as_table())
        .and_then(|table| table.get("dependencies"))
        .and_then(|value| value.get_ref().as_table());
    entries
        .into_iter()
        .flatten()
        .filter_map(|(name, entry)| {
            let entry = entry.get_ref().as_table()?;
            entry.get("path")?;
            let crate_name = entry
                .get("package")
                .and_then(|value| value.get_ref().as_str())
                .map_or_else(|| name.get_ref().to_string(), str::to_owned);
            let required = entry.get_key_value("version");
            let line = required.map_or_else(
                || line_of(root, name.span().start),
                |(key, _)| line_of(root, key.span().start),
            );
            let version = required
                .and_then(|(_, value)| value.get_ref().as_str())
                .unwrap_or_default()
                .to_owned();
            Some(Place {
                file: "Cargo.toml".to_owned(),
                line,
                crate_name,
                version,
            })
        })
        .collect()
}

/// Each published crate's entry in `Cargo.lock`.
fn locked(context: &Context, system: &dyn System) -> Vec<Place> {
    let Ok(text) = system.read(&context.root.join("Cargo.lock")) else {
        return Vec::new();
    };
    let Ok(document) = DeTable::parse(&text) else {
        return Vec::new();
    };
    let published: Vec<&str> = context
        .packages
        .iter()
        .filter(|member| member.published.is_some())
        .map(|member| member.name.as_str())
        .collect();
    let Some(DeValue::Array(packages)) = document
        .get_ref()
        .get("package")
        .map(toml::Spanned::get_ref)
    else {
        return Vec::new();
    };
    packages
        .iter()
        .filter_map(|package| package.get_ref().as_table())
        .filter(|package| package.get("source").is_none())
        .filter_map(|package| {
            let name = package.get("name")?.get_ref().as_str()?;
            let (key, version) = package.get_key_value("version")?;
            published.contains(&name).then(|| Place {
                file: "Cargo.lock".to_owned(),
                line: line_of(&text, key.span().start),
                crate_name: name.to_owned(),
                version: version.get_ref().as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// The finding of a change that moves one number and not the other against
/// the base, or moves N by other than one. Nothing when the base cannot be
/// read, or did not yet number its internal crates `0.0.N`; nor for a change
/// that moves the program's version to one that orders before the base's, N
/// unmoved: a released version is followed by a later one, so the base's was
/// never released, and the change renames the release to come, as the first
/// release names itself a pre-release. The change is the one against the
/// base, which `--all` keeps aside ([`Context::against`]).
fn moved(
    context: &Context,
    system: &dyn System,
    stated: &Stated,
    root: &str,
    internal: Option<&str>,
) -> Option<Finding> {
    let Change::Known { from, .. } = context.against() else {
        return None;
    };
    let texts = branch::at_base(system, &context.root, from, &["Cargo.toml"]).ok()?;
    let (_, base) = texts.first()?;
    let document = DeTable::parse(base).ok()?;
    let program = document
        .get_ref()
        .get("workspace")?
        .get_ref()
        .as_table()?
        .get("package")?
        .get_ref()
        .as_table()?
        .get("version")?
        .get_ref()
        .as_str()?
        .to_owned();
    let before = dependencies(base)
        .into_iter()
        .find(|place| stated.internal.contains(&place.crate_name))
        .map(|place| place.version)?;
    let (was, now) = (internal_number(&before)?, internal_number(internal?)?);
    let program_moved = program != stated.version;
    let earlier = order(&stated.version)
        .zip(order(&program))
        .is_some_and(|(version, base)| version < base);
    if program_moved && was == now && earlier {
        return None;
    }
    let message = if program_moved != (was != now) {
        format!(
            "The change moves the program's version from `{program}` to `{}` and the internal crates' from `0.0.{was}` to `0.0.{now}`: a release moves both, the internal crates' by one",
            stated.version
        )
    } else if program_moved && now != was + 1 {
        format!(
            "The change moves the internal crates from `0.0.{was}` to `0.0.{now}`, and a release moves them by one, to `0.0.{}`",
            was + 1
        )
    } else {
        return None;
    };
    Some(finding("Cargo.toml", version_line(root), &message))
}

#[cfg(test)]
mod tests {
    use super::internal_number;
    use crate::release::stated::{order, python_spelling};

    /// The release's forms are ordered as their registries order them: by the
    /// three numbers, then a pre-release before its release, `alpha` before
    /// `beta` before `rc`, then by the pre-release's number.
    ///
    /// Scenario: pairs of versions, the first ordering before the second; and a
    /// version in no form of a release.
    ///
    /// Expected behavior:
    /// - the first of each pair orders before the second;
    /// - a version in no form of a release has no place in the order.
    #[test]
    fn the_release_s_forms_are_ordered_as_their_registries_order_them() {
        for (earlier, later) in [
            ("0.1.0-alpha.1", "0.1.0"),
            ("0.1.0-alpha.1", "0.1.0-alpha.2"),
            ("0.1.0-alpha.9", "0.1.0-beta.1"),
            ("0.1.0-rc.2", "0.1.0"),
            ("0.1.0", "0.1.1-alpha.1"),
            ("0.9.9", "0.10.0"),
        ] {
            assert!(order(earlier) < order(later), "{earlier} {later}");
            assert!(order(earlier).is_some(), "{earlier}");
        }
        assert_eq!(order("0.1.0+build"), None);
    }

    /// A version takes the release's forms, and `PyPI` spells a pre-release its
    /// own way.
    ///
    /// Scenario: a table of versions in the release's forms, plain and with
    /// each pre-release (`alpha`, `beta`, `rc`), each beside its spelling for
    /// `PyPI`; and a table of versions in no form of a release: two parts,
    /// four, a leading zero, build metadata, a pre-release with no number, with
    /// a number that has a leading zero or under another word, a pre-release
    /// with build metadata, a leading `v`, and the empty string. What varies is
    /// the version.
    ///
    /// Expected behavior:
    /// - each version of the first table is spelt for `PyPI` as beside it;
    /// - no version of the second table has a spelling for `PyPI`.
    #[test]
    fn a_version_takes_the_release_s_forms_and_pypi_spells_a_pre_release_its_way() {
        for (version, spelt) in [
            ("0.1.0", "0.1.0"),
            ("10.20.30", "10.20.30"),
            ("1.2.3-alpha.1", "1.2.3a1"),
            ("1.2.3-beta.0", "1.2.3b0"),
            ("1.2.3-rc.10", "1.2.3rc10"),
        ] {
            assert_eq!(
                python_spelling(version).as_deref(),
                Some(spelt),
                "{version}"
            );
        }
        for bad in [
            "1.0",
            "1.0.0.0",
            "01.0.0",
            "1.0.0+build",
            "1.0.0-alpha",
            "1.0.0-alpha.01",
            "1.0.0-pre.1",
            "1.0.0-rc.1+build",
            "v1.0.0",
            "",
        ] {
            assert_eq!(python_spelling(bad), None, "{bad}");
        }
    }

    /// An internal crate is numbered `0.0.N`, from one.
    ///
    /// Scenario: the versions `0.0.1` and `0.0.12`, and versions in no such
    /// form: `0.0.0`, `0.1.0`, `0.0.01`, `0.0.1-rc.1`, `1.0.0` and the empty
    /// string.
    ///
    /// Expected behavior:
    /// - `0.0.1` is the internal number 1;
    /// - `0.0.12` is the internal number 12;
    /// - none of the others is an internal number.
    #[test]
    fn an_internal_crate_is_numbered_zero_zero_n_from_one() {
        assert_eq!(internal_number("0.0.1"), Some(1));
        assert_eq!(internal_number("0.0.12"), Some(12));
        for bad in ["0.0.0", "0.1.0", "0.0.01", "0.0.1-rc.1", "1.0.0", ""] {
            assert_eq!(internal_number(bad), None, "{bad}");
        }
    }
}
