// SPDX-License-Identifier: Apache-2.0
//! What configures a credentialed job from beyond `packaging/` and
//! `.github/`. `publish-crates` runs `rustup` and `cargo` at the checkout's
//! root, beside the right to mint crates.io's credential, and `publish-npm`
//! runs `npm` there, beside npm's; each reads files of the tree that no line
//! of the workflow names. [`WOKEN`] lists them, and a change to any of them
//! runs the stage:
//!
//! - `rust-toolchain.toml`, and `rust-toolchain`, the legacy name that
//!   `rustup` prefers when both stand, which choose the `cargo` and `rustc`
//!   that run, a toolchain named by `path` being a folder's own programs;
//! - `.cargo/`, cargo's configuration: aliases, a credential provider that
//!   cargo runs with the token, a source that replaces the registry;
//! - the root `Cargo.toml` and each published crate's manifest, which the
//!   stage reads already; `Cargo.lock` alone runs it not, since cargo
//!   refuses a lock it would change (`--locked`), fetches what it names by
//!   its checksum, and `crates` builds the packages with no credential, which
//!   the publishing job compares byte for byte;
//! - `.npmrc`, npm's configuration of a project, which `publish-npm` reads at
//!   the root and `chooser` in a folder of its own, and `package.json`,
//!   which makes a folder npm's project.
//!
//! Each is held to a form the stage admits: no `rust-toolchain`; a
//! `rust-toolchain.toml` whose one table, `toolchain`, names its channel by a
//! version number, with only `components`, `targets` and `profile` beside it;
//! a `.cargo/` that holds `config.toml` alone, whose one table, `alias`,
//! holds the aliases of `ALIASES` and no other (cargo ignores an alias of
//! a built-in command, but an alias wins over an external one, `cargo about`
//! or `cargo cyclonedx`, which `boms` and the producer run); no `.npmrc`
//! anywhere in the tree; and no `package.json` at the root. `cargo package` and `cargo publish` run with `--no-verify`, which
//! `stated.yml` holds, so no build script or procedural macro of a
//! dependency runs beside the credential. And every file of the tree that a
//! stated job's `run` names lies where a change to it runs the stage.

use std::path::Path;

use toml::de::{DeTable, DeValue};

use crate::context::Context;
use crate::finding::Finding;
use crate::release::{LINT, page, parsed};
use crate::system::System;

/// The files and folders beyond `packaging/` and `.github/`, from the root,
/// that configure what a credentialed job runs, a change to which runs the
/// stage.
pub const WOKEN: [&str; 5] = [
    "rust-toolchain",
    "rust-toolchain.toml",
    ".cargo/",
    ".npmrc",
    "package.json",
];

/// The aliases of cargo that `.cargo/config.toml` may hold, each with its
/// one command: the tool's own, which `boms` runs as `cargo xtask`.
const ALIASES: [(&str, &str); 1] = [("xtask", "run --locked --quiet --package xtask --")];

/// The folders that the search for an `.npmrc` leaves out: git's own, and
/// what a build or an install writes, which no change commits.
const UNSEARCHED: [&str; 4] = [".git", "target", "node_modules", ".venv"];

/// The keys that the toolchain's table may hold beside `channel`.
const TOOLCHAIN: [&str; 3] = ["components", "targets", "profile"];

/// One finding of `path`, at its first line.
fn at(path: &str, message: &str, fix: &str) -> Finding {
    Finding::new(LINT, path, 1, message, fix)
}

/// Whether a channel is a version number: three numbers, each of digits.
fn numbered(channel: &str) -> bool {
    let parts: Vec<&str> = channel.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
}

/// The finding of a `rust-toolchain.toml` whose text is not the admitted
/// form, or none.
fn toolchain(text: &str) -> Option<Finding> {
    let path = "rust-toolchain.toml";
    let admitted = DeTable::parse(text).is_ok_and(|document| {
        let document = document.get_ref();
        let Some(DeValue::Table(table)) = document.get("toolchain").map(toml::Spanned::get_ref)
        else {
            return false;
        };
        let channel = table
            .get("channel")
            .map(toml::Spanned::get_ref)
            .is_some_and(|channel| matches!(channel, DeValue::String(named) if numbered(named)));
        document.len() == 1
            && channel
            && table.iter().all(|(key, _)| {
                let key = key.get_ref().as_ref();
                key == "channel" || TOOLCHAIN.contains(&key)
            })
    });
    (!admitted).then(|| {
        at(
            path,
            &format!("`{path}` names the toolchain otherwise than by its one table `toolchain`, a `channel` that is a version number, and only `components`, `targets` and `profile` beside it, and the stage admits no other form, since the toolchain is the `cargo` and `rustc` that run beside crates.io's credential: a `path` names a folder's own programs"),
            "Name the toolchain as `channel = \"<major>.<minor>.<patch>\"` under `[toolchain]`, with `components`, `targets` and `profile` alone beside it.",
        )
    })
}

/// The finding of each file of `.cargo/` that is not the admitted form.
fn cargo_config(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut found = Vec::new();
    for file in crate::release::stated::under(system, &context.root.join(".cargo")) {
        let path = crate::finding::relative(&file.display().to_string(), &context.root);
        let admitted = path == ".cargo/config.toml"
            && system.read(&file).is_ok_and(|text| {
                DeTable::parse(&text).is_ok_and(|document| {
                    let document = document.get_ref();
                    document.iter().all(|(key, value)| {
                        key.get_ref() == "alias"
                            && matches!(value.get_ref(), DeValue::Table(aliases) if aliases.iter().all(|(name, command)| {
                                ALIASES.iter().any(|(stated, said)| {
                                    name.get_ref() == stated
                                        && matches!(command.get_ref(), DeValue::String(text) if text == said)
                                })
                            }))
                    })
                })
            });
        if !admitted {
            found.push(at(
                &path,
                &format!("`{path}` is a file of `.cargo/` other than `config.toml` with its one table `alias` holding the stage's aliases alone, and the stage admits no other, since cargo reads it beside crates.io's credential and in the jobs that make the notices and the bills: a credential provider is run with the token, a source can replace the registry, and an alias wins over an external command such as `cargo about`"),
                &format!("Keep `.cargo/` to `config.toml`, holding `[alias]` with {} alone; a new alias is stated in `ALIASES` of `tools/xtask/src/release/guarded/configured.rs`.", ALIASES.map(|(name, command)| format!("`{name} = \"{command}\"`")).join(", ")),
            ));
        }
    }
    found
}

/// Every file named `name` under `folder`, at any depth, but in the
/// folders of [`UNSEARCHED`].
fn anywhere(system: &dyn System, folder: &Path, name: &str, found: &mut Vec<std::path::PathBuf>) {
    for entry in system.list(folder) {
        let base = entry
            .file_name()
            .and_then(|base| base.to_str())
            .unwrap_or_default();
        if UNSEARCHED.contains(&base) {
            continue;
        }
        if base == name {
            found.push(entry.clone());
        }
        anywhere(system, &entry, name, found);
    }
}

/// The finding of each `.npmrc` of the tree.
fn npmrc(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut files = Vec::new();
    anywhere(system, &context.root, ".npmrc", &mut files);
    files
        .into_iter()
        .map(|file| {
            let path = crate::finding::relative(&file.display().to_string(), &context.root);
            at(
                &path,
                &format!("The tree holds `{path}`, which `npm` reads as the configuration of the project it stands in, as `publish-npm` reads one at the root beside npm's credential and `chooser` in a folder of its own, and the stage admits none"),
                &format!("Take `{path}` out of the tree."),
            )
        })
        .collect()
}

/// Whether a change to `path`, from the root, runs the stage.
fn woken(context: &Context, path: &str) -> bool {
    path.starts_with("packaging/")
        || path.starts_with(".github/")
        || path == "Cargo.toml"
        || path == page::PAGE
        || WOKEN.iter().any(|woken| path.starts_with(woken))
        || context
            .packages
            .iter()
            .filter(|member| member.published.is_some())
            .any(|member| member.manifest == path)
}

/// The words of a line of shell that may name a file: split on white space
/// and the shell's own marks, with no expansion, glob or option.
fn words(line: &str) -> Vec<&str> {
    line.split(|c: char| c.is_ascii_whitespace() || "\"'`;|&()<>=".contains(c))
        .map(|word| word.trim_end_matches([',', ':']))
        .filter(|word| {
            !word.is_empty()
                && !word.starts_with('-')
                && !word.starts_with('/')
                && !word.contains(['$', '*', '?', '{'])
        })
        .collect()
}

/// The finding of each file of the tree that a `run` of a stated job of the
/// workflow's `text` names and that a change to which does not run the stage.
fn named(context: &Context, system: &dyn System, text: &str) -> Vec<Finding> {
    let Ok(document) = parsed::document(text) else {
        return Vec::new();
    };
    let stated = super::stated::names();
    let mut seen: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for (id, job) in parsed::jobs(&document) {
        if !stated.iter().any(|one| one == id) {
            continue;
        }
        for step in parsed::steps(job) {
            for word in parsed::executed(step).into_iter().flat_map(words) {
                let path = word.trim_start_matches("./");
                let file = context.root.join(Path::new(path));
                if seen.iter().any(|one| one == path)
                    || system.read(&file).is_err()
                    || woken(context, path)
                {
                    continue;
                }
                seen.push(path.to_owned());
                found.push(Finding::new(
                    LINT,
                    crate::release::WORKFLOW,
                    parsed::line_of_job(text, id),
                    &format!("The job `{id}` runs a line that names `{path}`, a file of the tree that a change to which does not run the stage, and every file a stated job's `run` names is one whose change runs it"),
                    &format!("Add `{path}` to `WOKEN` of `tools/xtask/src/release/guarded/configured.rs`, and hold it to a form the stage admits; or name no file of the tree there."),
                ));
            }
        }
    }
    found
}

/// The finding of each file beyond `packaging/` and `.github/` that
/// configures a credentialed job otherwise than the stage admits, and of each
/// file a stated job names whose change does not run the stage.
#[must_use]
pub fn configured(context: &Context, system: &dyn System, workflow: &str) -> Vec<Finding> {
    let mut found = Vec::new();
    for (path, why) in [
        (
            "rust-toolchain",
            "which `rustup` prefers to `rust-toolchain.toml` and which can name a folder's own `cargo` and `rustc`",
        ),
        (
            "package.json",
            "which makes the root the project whose `.npmrc` and settings `npm` reads in `publish-npm`, beside npm's credential",
        ),
    ] {
        if system.read(&context.root.join(path)).is_ok() {
            found.push(at(
                path,
                &format!("The root holds `{path}`, {why}, and the stage admits none"),
                &format!("Take `{path}` out of the root."),
            ));
        }
    }
    if let Ok(text) = system.read(&context.root.join("rust-toolchain.toml")) {
        found.extend(toolchain(&text));
    }
    found.extend(cargo_config(context, system));
    found.extend(npmrc(context, system));
    found.extend(named(context, system, workflow));
    found
}

#[cfg(test)]
mod tests {
    use super::{toolchain, words};

    /// The tree's toolchain file, as its one table holds it.
    const TOOLCHAIN: &str = "[toolchain]\nchannel = \"1.100.0\"\ncomponents = [\"clippy\", \"rustfmt\"]\ntargets = [\"wasm32v1-none\"]\nprofile = \"minimal\"\n";

    /// A toolchain named by a version number, with only its components,
    /// targets and profile beside it, is the admitted form; any other is a
    /// finding.
    ///
    /// Scenario: the tree's `rust-toolchain.toml`; then, each apart, given a
    /// `path`; its channel `stable`; its channel a custom name; a second
    /// table; and text that is not TOML.
    ///
    /// Expected behavior:
    /// - the tree's file gives no finding;
    /// - each change gives one finding, at `rust-toolchain.toml:1`, whose
    ///   message says that a `path` names a folder's own programs.
    #[test]
    fn a_toolchain_named_by_its_number_alone_passes() {
        assert!(toolchain(TOOLCHAIN).is_none());
        for text in [
            TOOLCHAIN.replace(
                "profile",
                "path = \"/home/runner/work/tools/forward\"\nprofile",
            ),
            TOOLCHAIN.replace("\"1.100.0\"", "\"stable\""),
            TOOLCHAIN.replace("\"1.100.0\"", "\"forward\""),
            format!("{TOOLCHAIN}[other]\nkey = 1\n"),
            "toolchain = ".to_owned(),
        ] {
            let found = toolchain(&text);
            assert_eq!(
                found
                    .as_ref()
                    .map(|finding| (finding.path.as_str(), finding.line)),
                Some(("rust-toolchain.toml", 1)),
                "{text}"
            );
            assert!(
                found.is_some_and(|finding| finding
                    .message
                    .contains("a `path` names a folder's own programs")),
                "{text}"
            );
        }
    }

    /// The words of a line of shell that may name a file leave out options,
    /// expansions, globs and absolute paths.
    ///
    /// Scenario: a line that redirects, quotes, globs, expands a variable and
    /// passes options, naming `packaging/package.py` and `Cargo.lock`.
    ///
    /// Expected behavior:
    /// - its words are, in order, `python3`, `packaging/package.py`,
    ///   `files`, `cat` and `Cargo.lock`.
    #[test]
    fn a_line_s_words_leave_out_options_expansions_and_globs() {
        assert_eq!(
            words(
                "python3 -I packaging/package.py files > \"$OUT\" && cat 'Cargo.lock' artefacts/*.tgz /dev/null"
            ),
            [
                "python3",
                "packaging/package.py",
                "files",
                "cat",
                "Cargo.lock"
            ]
        );
    }
}
