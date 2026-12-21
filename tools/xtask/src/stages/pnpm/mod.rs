// SPDX-License-Identifier: Apache-2.0
//! The stages of the repository's pnpm projects: the portal's build, [`site`], and a TypeScript
//! member's checks, [`typescript`]. Each starts with one install from the project's lock,
//! [`install`], read here for every project alike.
//!
//! A lock that does not match the project's `package.json`, or that pnpm wrote under other
//! settings than the project gives, is the change's finding at the lock. A setting that pnpm does
//! not read, which it names in a warning and then installs as if the setting were not there, is a
//! finding at the setting's line. Any other refusal is pnpm's failure, which quotes pnpm's code
//! and its reason.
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
use crate::system::{Invocation, Output, System};

/// How to install the projects' toolchain, as an instruction.
pub const INSTALL: &str = "Install the Node and pnpm that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names; `cargo xtask doctor` shows the versions";

/// pnpm's code for a lockfile that does not match the manifest.
const OUTDATED: &str = "ERR_PNPM_OUTDATED_LOCKFILE";

/// pnpm's code for a lockfile written under other settings than the project gives.
const MISMATCH: &str = "ERR_PNPM_LOCKFILE_CONFIG_MISMATCH";

/// What pnpm says of the settings of a file that it does not know, before it names them.
const UNKNOWN: &str = "are not recognized by this version of pnpm and were ignored:";

/// What pnpm says of the `pnpm` field of `package.json`, which it no longer reads.
const FIELD: &str = "The \"pnpm\" field in package.json is no longer read by pnpm";

/// An invocation of pnpm in `folder`, with colour and the update notice turned off.
#[must_use]
pub fn invocation(args: &[&str], folder: &Path) -> Invocation {
    Invocation::new("pnpm", args, folder)
        .with_env("NO_COLOR", "1")
        .with_env("NO_UPDATE_NOTIFIER", "1")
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

/// What an install that pnpm refused says: a lock that does not match the manifest or the
/// settings is the change's finding; anything else is pnpm's failure, which quotes pnpm's code
/// and its reason.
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
        INSTALL,
    ))
}

/// pnpm's line that opens with its code, `ERR_PNPM_…`, and its reason on a later line, where
/// `output` gives them. pnpm 12 prints its code on standard error as `Error: ERR_PNPM_…`, and its
/// reason on a later line after `╰─▶`; pnpm 10 printed both on the code's line of standard output.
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
            line.strip_prefix("╰─▶")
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
