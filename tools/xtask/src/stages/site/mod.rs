// SPDX-License-Identifier: Apache-2.0
//! The portal's build, as a stage: `pnpm install` from the lockfile, then the
//! member's own build, `pnpm run build`, in `site/`, with each fault it
//! prints read as a finding at its document and line by [`report`].
//!
//! It runs when the change touches `docs/` or `site/`, and for no other
//! change; neither is a crate, so such a change runs no Rust stage. The
//! built site goes under `<target>/xtask/site`. The install and the build
//! write `site/node_modules/` and `site/.docusaurus/` ([`WRITTEN`]), which
//! `site/.gitignore` keeps out of the changed set; nothing else is written
//! into the tree. Outside a git repository nothing keeps them out of it, so the
//! licence check leaves them out itself.
//!
//! Node and pnpm are pinned in `[package.metadata.pins]` of the tool's
//! manifest, their one home, which `cargo xtask doctor` checks; pnpm's own
//! settings for the portal stand in `site/pnpm-workspace.yaml`.

pub mod report;

use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Outcome, ToolFailure};
use crate::stage::tool::{Tool, at_file};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, Output, System};

/// The member's folder, from the root.
pub const FOLDER: &str = "site";

/// The folders, from the root, that the install and the build write into the
/// tree: the packages and the generator's own files, none of them ours.
pub const WRITTEN: [&str; 2] = ["site/node_modules/", "site/.docusaurus/"];

/// The list of pages that the build leaves, from the member's folder.
pub const PAGES: &str = ".docusaurus/for-agents/pages.json";

/// How to install the member's toolchain, as an instruction.
pub const INSTALL: &str = "Install the Node and pnpm that `[package.metadata.pins]` of `tools/xtask/Cargo.toml` names; `cargo xtask doctor` shows the versions";

/// pnpm's code for a lockfile that does not match the manifest.
const OUTDATED: &str = "ERR_PNPM_OUTDATED_LOCKFILE";

/// The shell's exit for a program it did not find. pnpm 12 is one program
/// that needs no Node, so the build's script, `node build.mjs`, is where a
/// missing Node is first met.
const MISSING: i32 = 127;

/// The portal's build.
#[derive(Clone, Copy, Debug)]
pub struct Site;

impl Stage for Site {
    fn name(&self) -> &'static str {
        "site"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        if context.change.touches("docs/") || context.change.touches("site/") {
            Decision::Run
        } else {
            Decision::Skip(context.change.untouched("nothing under `docs/` or `site/`"))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let folder = context.root.join(FOLDER);
        let pnpm = Tool::new("pnpm", INSTALL);
        let install = invocation(
            &["install", "--frozen-lockfile", "--prefer-offline"],
            &folder,
        );
        let output = match pnpm.launch(system, &install) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if !output.succeeded() {
            return refused(&output, &install);
        }
        let out = context.scratch(FOLDER);
        let build = invocation(&["run", "build", &out.to_string_lossy()], &folder);
        let output = match pnpm.launch(system, &build) {
            Ok(output) => output,
            Err(failed) => return failed,
        };
        if output.code == Some(MISSING) {
            return missing(&output, &build);
        }
        let list = system
            .read(&folder.join(PAGES))
            .map_or_default(|text| report::List::read(&text, &context.root));
        let read = |path: &str| system.read(&context.root.join(path)).ok();
        let printed = format!("{}\n{}", output.stdout, output.stderr);
        let findings = report::findings(&printed, &list, &context.root, &read);
        Tool::new("docusaurus", INSTALL).judge(&build, &output, findings)
    }

    fn detail(&self, _context: &Context) -> Option<String> {
        Some(format!(
            "It audits no package of `{FOLDER}/pnpm-lock.yaml` against the advisories, which needs the network: the job `advisories` of `.github/workflows/ci.yml` does."
        ))
    }
}

/// An invocation of pnpm in the member's folder, with colour and the update
/// notice turned off.
fn invocation(args: &[&str], folder: &std::path::Path) -> Invocation {
    Invocation::new("pnpm", args, folder)
        .with_env("NO_COLOR", "1")
        .with_env("NO_UPDATE_NOTIFIER", "1")
}

/// The failure of a build whose shell found no program to run: Node's, with
/// the pins' fix, quoting the shell's own line where it printed one.
fn missing(output: &Output, build: &Invocation) -> Outcome {
    let said = (output.stderr.lines().map(str::trim))
        .find(|line| line.ends_with("not found"))
        .map_or_else(|| output.last_words(), str::to_owned);
    let what = format!(
        "`{}` ended with code {MISSING}, the shell's code for a program it did not find. It printed: {said}",
        build.short()
    );
    Outcome::failed(ToolFailure::new("node", &what, INSTALL))
}

/// What an install that pnpm refused says: a lockfile that does not match is
/// the change's finding; anything else, a setting that pnpm stops on among
/// it, is pnpm's failure, which quotes pnpm's code and its reason.
fn refused(output: &Output, install: &Invocation) -> Outcome {
    if output.stdout.contains(OUTDATED) || output.stderr.contains(OUTDATED) {
        return Outcome::found(vec![at_file(
            Staged::Pnpm,
            &format!("{FOLDER}/pnpm-lock.yaml"),
            "The lockfile does not match `package.json`",
            "Run `pnpm install` in `site/` and commit `pnpm-lock.yaml` with `package.json`",
        )]);
    }
    let code = output
        .code
        .map_or_else(|| "a signal".to_owned(), |code| format!("code {code}"));
    // pnpm 12 prints its code on standard error as `Error: ERR_PNPM_…`, and
    // its reason on a later line after `╰─▶`; pnpm 10 printed both on one line
    // of standard output.
    let mut lines = output
        .stdout
        .lines()
        .chain(output.stderr.lines())
        .map(str::trim);
    let error = lines.find_map(|line| {
        let line = line.strip_prefix("Error:").map_or(line, str::trim_start);
        line.starts_with("ERR_PNPM_").then_some(line)
    });
    let said = error.map_or_else(
        || output.last_words(),
        |error| match lines.find_map(|line| line.strip_prefix("╰─▶")) {
            Some(reason) => format!("{error} {}", reason.trim()),
            None => error.to_owned(),
        },
    );
    Outcome::failed(ToolFailure::new(
        "pnpm",
        &format!(
            "`{}` ended with {code}. It printed: {said}",
            install.short()
        ),
        INSTALL,
    ))
}
