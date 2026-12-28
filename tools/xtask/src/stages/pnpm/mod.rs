// SPDX-License-Identifier: Apache-2.0
//! The stages of the repository's pnpm projects: the portal's build, [`site`], and a TypeScript
//! member's checks, [`typescript`]. Each starts with one install from the project's lock,
//! [`install`], read here for every project alike.
//!
//! A lock that is missing, that does not match the project's `package.json`, or that pnpm wrote
//! under other settings than the project gives, is the change's finding at the lock. A setting
//! that pnpm does not read, which it names in a warning and then installs as if the setting were
//! not there, is a finding at the setting's line. A code by which pnpm says that it worked offline
//! and lacks a package, or the registry's word of one, or that it made no connection to ask for
//! that word, is a stage that could not reach its far side ([`unreached`]). Any other refusal is pnpm's failure, which quotes pnpm's code and its
//! first cause, and whose fix is the install run in the project, where pnpm prints its whole
//! message. pnpm and every tool it runs start without the variables of
//! [`NODE_UNSET`], which would preload a module into each run of Node.
//!
//! Node and pnpm are pinned in `[package.metadata.pins]` of the tool's manifest, their one home,
//! which `cargo xtask doctor` checks; pnpm's own settings for a project stand in its
//! `pnpm-workspace.yaml`.

pub mod site;
pub mod typescript;

use std::path::Path;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::tool::{Tool, at_file};
use crate::stage::unreached;
use crate::stages::NODE_UNSET;
use crate::system::{Invocation, Output, System};

/// How to install the projects' toolchain, as an instruction.
pub const INSTALL: &str = "Install the Node and pnpm that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names; `cargo xtask doctor` shows the versions";

/// pnpm's code for a lockfile that does not match the manifest.
const OUTDATED: &str = "ERR_PNPM_OUTDATED_LOCKFILE";

/// pnpm's code for a lockfile written under other settings than the project gives.
const MISMATCH: &str = "ERR_PNPM_LOCKFILE_CONFIG_MISMATCH";

/// pnpm's code for a project with no lockfile, which a frozen install refuses.
const NO_LOCKFILE: &str = "ERR_PNPM_NO_LOCKFILE";

/// pnpm's code for a package that its store lacks, where it works offline.
const NO_TARBALL: &str = "ERR_PNPM_NO_OFFLINE_TARBALL";

/// pnpm's code for the registry's word of a package that it could not get,
/// for whatever reason it gives.
const NO_META: &str = "ERR_PNPM_META_FETCH_FAIL";

/// The code that opens the reason of [`NO_META`] where pnpm works offline and
/// its cache lacks that word.
const NO_META_KEPT: &str = "ERR_PNPM_NO_OFFLINE_META";

/// The code that opens the reason of [`NO_META`] where asking the registry
/// failed: no connection was made only where [`REFUSED`] stands there too,
/// since a registry that answers with an error earns the same code.
const NO_ANSWER: &str = "ERR_PNPM_RESOLVING_NPM_RESOLVER_NETWORK_ERROR";

/// pnpm's words for a connection that was not made.
const REFUSED: &str = "client error (Connect)";

/// What pnpm says of the settings of a file that it does not know, before it names them.
const UNKNOWN: &str = "are not recognized by this version of pnpm and were ignored:";

/// What pnpm says of the `pnpm` field of `package.json`, which it no longer reads.
const FIELD: &str = "The \"pnpm\" field in package.json is no longer read by pnpm";

/// An invocation of pnpm in `folder`, with colour and the update notice turned off, and without
/// the variables of [`NODE_UNSET`].
#[must_use]
pub fn invocation(args: &[&str], folder: &Path) -> Invocation {
    let invocation = Invocation::new("pnpm", args, folder)
        .with_env("NO_COLOR", "1")
        .with_env("NO_UPDATE_NOTIFIER", "1");
    NODE_UNSET
        .iter()
        .fold(invocation, |invocation, name| invocation.without_env(name))
}

/// The folders under the root that each pnpm project's stage writes, which no checkout holds:
/// those of the portal's build, and each TypeScript member's `node_modules/`.
#[must_use]
pub fn written(context: &Context) -> Vec<String> {
    let mut written: Vec<String> = site::WRITTEN
        .iter()
        .map(|&folder| folder.to_owned())
        .collect();
    written
        .extend((context.node_projects.iter()).map(|project| format!("{project}/node_modules/")));
    written
}

/// A path that a tool run in `project` prints from the project's folder, made a path from the
/// root: each `.` left out, and each `..` taking back the part before it.
#[must_use]
pub fn from_project(project: &str, file: &str) -> String {
    let mut parts: Vec<&str> = project.split('/').collect();
    for part in file.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// Runs `pnpm` with `args`, an install, in the project at `project`, from the root. Returns the
/// findings of the settings that pnpm did not read, once it has installed.
///
/// # Errors
///
/// Returns the outcome that stops the project's stage: pnpm not started, its lock found, or its
/// refusal.
pub fn install(
    context: &Context,
    system: &dyn System,
    project: &str,
    args: &[&str],
) -> Result<Vec<Finding>, Outcome> {
    let folder = context.root.join(project);
    let install = invocation(args, &folder);
    let output = Tool::new("pnpm", INSTALL).launch(system, &install)?;
    if !output.succeeded() {
        return Err(refused(project, &output, &install));
    }
    let printed = format!("{}\n{}", output.stdout, output.stderr);
    let read = |file: &str| system.read(&folder.join(file)).unwrap_or_default();
    Ok(dropped(project, &printed, &read))
}

/// What an install that pnpm refused says: a lock that is missing, or that does not match the
/// manifest or the settings, is the change's finding; what pnpm lacks where it works offline or
/// makes no connection is a far side out of reach; anything else is pnpm's failure, which
/// quotes pnpm's code and its first cause, and whose fix runs the install where pnpm prints its
/// whole message.
fn refused(project: &str, output: &Output, install: &Invocation) -> Outcome {
    let lock = format!("{project}/pnpm-lock.yaml");
    let (error, reason) = said(output);
    let code = error
        .as_deref()
        .and_then(|line| line.split_whitespace().next());
    if code == Some(OUTDATED) {
        return Outcome::found(vec![at_file(
            Staged::Pnpm,
            &lock,
            "The lockfile does not match `package.json`",
            &format!(
                "Run `pnpm install` in `{project}/` and commit `pnpm-lock.yaml` with `package.json`"
            ),
        )]);
    }
    if code == Some(NO_LOCKFILE) {
        return Outcome::found(vec![at_file(
            Staged::Pnpm,
            &lock,
            "The project has no lockfile, from which alone its install runs",
            &format!(
                "Run `pnpm install` in `{project}/` and commit the `pnpm-lock.yaml` it writes with `package.json`"
            ),
        )]);
    }
    if code == Some(MISMATCH) {
        return Outcome::found(vec![at_file(
            Staged::Pnpm,
            &lock,
            &format!(
                "The lockfile was written under other settings than the project gives: {}",
                reason.as_deref().unwrap_or("pnpm names none")
            ),
            &format!(
                "Run `pnpm install` in `{project}/`, which writes the lockfile again under the settings, and commit it with `pnpm-workspace.yaml`"
            ),
        )]);
    }
    if let Some(words) = lacked(code, reason.as_deref()) {
        return Outcome::failed(unreached::said("pnpm", install, words, unreached::AGAIN));
    }
    let ended = output
        .code
        .map_or_else(|| "a signal".to_owned(), |code| format!("code {code}"));
    let said = match (error, reason) {
        (Some(error), Some(reason)) => format!("{error} {reason}"),
        (Some(error), None) => error,
        (None, _) => output.last_words(),
    };
    Outcome::failed(ToolFailure::new(
        "pnpm",
        &format!(
            "`{}` ended with {ended}. It printed: {said}",
            install.short()
        ),
        &format!(
            "Run `{}` in `{project}/` to read pnpm's whole message, and correct what it names",
            install.shown()
        ),
    ))
}

/// pnpm's own words for a far side out of reach, where `code`, its code, and `reason`, its first
/// cause, say so.
fn lacked(code: Option<&str>, reason: Option<&str>) -> Option<&'static [&'static str]> {
    let because = reason.and_then(|line| line.split(':').next());
    match (code, because) {
        (Some(NO_TARBALL), _) => Some(&[NO_TARBALL]),
        (Some(NO_META), Some(NO_META_KEPT)) => Some(&[NO_META_KEPT]),
        (Some(NO_META), Some(NO_ANSWER)) if reason.is_some_and(|line| line.contains(REFUSED)) => {
            Some(&[NO_ANSWER, REFUSED])
        }
        _ => None,
    }
}

/// pnpm's line that opens with its code, `ERR_PNPM_…`, and its reason on a later line, where
/// `output` gives them. pnpm 12 prints its code on standard error as `Error: ERR_PNPM_…`, then
/// its causes, each on a line after `├─▶`, the last after `╰─▶`: the reason is the first, which
/// names what failed, where the last names only the deepest cause. pnpm 10 printed both on the
/// code's line of standard output.
fn said(output: &Output) -> (Option<String>, Option<String>) {
    let mut lines = (output.stdout.lines())
        .chain(output.stderr.lines())
        .map(str::trim);
    let error = lines.find_map(|line| {
        let line = line.strip_prefix("Error:").map_or(line, str::trim_start);
        line.starts_with("ERR_PNPM_").then(|| line.to_owned())
    });
    let reason = error.is_some().then(|| {
        lines.find_map(|line| {
            (line.strip_prefix("├─▶"))
                .or_else(|| line.strip_prefix("╰─▶"))
                .map(|reason| reason.trim().to_owned())
        })
    });
    (error, reason.flatten())
}

/// A finding for each setting that `printed`, what an install printed, says pnpm did not read:
/// at the setting's line of its file in `project`, which `read` gives by its name in the project.
fn dropped(project: &str, printed: &str, read: &dyn Fn(&str) -> String) -> Vec<Finding> {
    let mut found = Vec::new();
    for line in printed.lines().map(str::trim) {
        let line = line.strip_prefix("[WARN]").map_or(line, str::trim_start);
        if let Some((head, names)) = line.split_once(UNKNOWN) {
            // pnpm names the file last: `The following settings in <file> are not recognized…`.
            let file = (head.trim_end().rsplit_once(" in ")).map_or(head.trim(), |(_, file)| file);
            for key in quoted(names) {
                found.push(Finding::new(
                    Staged::Pnpm,
                    &format!("{project}/{file}"),
                    at_key(&read(file), &format!("{key}:")),
                    &format!(
                        "The setting `{key}` is not one pnpm knows, and pnpm installed as if it were not there. It printed: {line}"
                    ),
                    "Name a setting that pnpm reads, as its line says, or remove the line",
                ));
            }
        } else if line.starts_with(FIELD) {
            found.push(Finding::new(
                Staged::Pnpm,
                &format!("{project}/package.json"),
                at_key(&read("package.json"), "\"pnpm\":"),
                &format!(
                    "The `pnpm` field of `package.json` is no longer read by pnpm, which installed as if it were not there. It printed: {line}"
                ),
                "Move each of its settings into `pnpm-workspace.yaml`, where pnpm reads them, and remove the field",
            ));
        }
    }
    found
}

/// The names that `names` quotes, but the one each `did you mean` offers.
fn quoted(names: &str) -> Vec<&str> {
    let parts: Vec<&str> = names.split('"').collect();
    (parts.chunks(2))
        .filter_map(|pair| match pair {
            [before, name] if !before.trim_end().ends_with("did you mean") => Some(*name),
            _ => None,
        })
        .collect()
}

/// The line of `text` that starts with `key`, its leading space aside; 1 where none does.
fn at_key(text: &str, key: &str) -> u32 {
    (text
        .lines()
        .position(|line| line.trim_start().starts_with(key)))
    .and_then(|at| u32::try_from(at + 1).ok())
    .unwrap_or(1)
}
