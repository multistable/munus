// SPDX-License-Identifier: Apache-2.0
//! The licence check: `reuse lint`, at the version pinned in this crate's
//! manifest, run through `uvx` so that nothing is installed.
//!
//! It reads a copy of the tree, never the tree itself, because `reuse` walks
//! all of the folder it is given, whichever files it is asked about: it asks
//! git once, at its start, what git ignores, and then reads every file of any
//! folder that appeared since. A stage beside it, such as the portal's install
//! in `site/`, would so put files under its walk, and one gone before it was
//! read would stop it. No other stage writes into the copy, and it holds the
//! files of a checkout ([`files`]), so the verdict is a checkout's in git and
//! outside it.
//!
//! uv says of a package with an extra only that no version of it is there,
//! whether it was told to work offline and kept none or there is none. So
//! where it says that, it is asked again, in the same conditions, for the
//! package without its extra: of that one it says when it was told to work
//! offline, and the stage then could not reach its far side. The question
//! gives uv no switch of its own, under which uv would say so of a version
//! that does not exist too.

use std::path::Path;

use crate::changed::tracked;
use crate::context::Context;
use crate::doctor::package;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure, relative};
use crate::stage::tool::{Tool, at_file};
use crate::stage::unreached;
use crate::stage::{Kind, Stage};
use crate::stages::pnpm;
use crate::system::{Invocation, Output, System};

/// The variable that names git's own folder to every git that a program runs.
const GIT_DIR: &str = "GIT_DIR";

/// The variable, and its value, under which uv prints no colour: it would put
/// one inside the words that are read ([`unreached`]).
const NO_COLOR: (&str, &str) = ("NO_COLOR", "1");

/// uv's words where it resolved no version of what it was asked to run.
const UNRESOLVED: &str = "No solution found when resolving tool dependencies";

/// The licence check.
#[derive(Clone, Copy, Debug)]
pub struct Reuse;

impl Stage for Reuse {
    fn name(&self) -> &'static str {
        "reuse"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let Some(version) = context.pin("reuse") else {
            return Outcome::failed(ToolFailure::new(
                "reuse",
                "The tool `reuse` has no pin, so its version is unknown.",
                &format!(
                    "Add `reuse = \"<version>\"` under `[package.metadata.pins]` in `{}`.",
                    context.manifest()
                ),
            ));
        };
        let uv = context.pin("uv").unwrap_or("its pinned version");
        let starter = Tool::new(
            "uv",
            &format!("Install `uv` {uv}, which brings `uvx`, and put it on `PATH`."),
        );
        let copy = context.scratch("reuse");
        let held = match system.copy(&context.root, &files(context, system), &copy) {
            Ok(held) => held,
            Err(why) => return uncopied(&why),
        };
        let package = package(version);
        let args = [
            "--from", &package, "reuse", "--root", ".", "lint", "--lines",
        ];
        // The copy lies in the tree's own repository, whose git would answer for the tree, or fail
        // in a folder it ignores: with no repository to ask, `reuse` reads every file of the copy.
        // Git alone is hidden. In a checkout that is a Jujutsu one too, with `jj` on `PATH`, `reuse`
        // finds the `.jj` above the copy and takes every file for ignored: the stage then reports
        // each licence text as unused, and no file without a licence.
        let invocation = Invocation::new("uvx", &args, &copy)
            .with_env(GIT_DIR, &copy.join(".git").to_string_lossy())
            .with_env(NO_COLOR.0, NO_COLOR.1);
        let launched = starter.launch(system, &invocation);
        drop(held);
        match launched {
            Ok(output) => absent(&output, version, &copy, system).map_or_else(
                || Tool::new("reuse", "").judge(&invocation, &output, findings(&output.stdout)),
                Outcome::failed,
            ),
            Err(failed) => failed,
        }
    }
}

/// The stage as one that could not reach its far side, where `output` is uv's
/// that it resolved no version, and uv, asked in the same conditions, in the
/// folder `copy` too, for `reuse` at `version` without its extra, says that it
/// lacked the network.
fn absent(output: &Output, version: &str, copy: &Path, system: &dyn System) -> Option<ToolFailure> {
    if !output.stderr.contains(UNRESOLVED) {
        return None;
    }
    let plain = format!("reuse=={version}");
    let args = ["--from", &plain, "reuse", "--version"];
    let asked = Invocation::new("uvx", &args, copy).with_env(NO_COLOR.0, NO_COLOR.1);
    let said = system.run(&asked).ok()?;
    unreached::read("reuse", &asked, &said)
}

/// Returns every file a checkout would hold, from the root: in git, what git
/// tracks or would track; outside git, the tree less the build folder and the
/// folders that the stages of the pnpm projects write ([`pnpm::written`]). A tree of which git lists nothing lies
/// in a folder that another repository ignores, and so outside git too.
#[must_use]
pub fn files(context: &Context, system: &dyn System) -> Vec<String> {
    let inside = context.target.strip_prefix(&context.root).ok();
    let build = inside.map(|folder| format!("{}/", folder.to_string_lossy().replace('\\', "/")));
    let written = pnpm::written(context);
    let checkout = |mut listed: Vec<String>| {
        listed.retain(|path| kept(path, build.as_deref(), &written));
        listed
    };
    let in_git = tracked(context, system).map(checkout);
    in_git
        .filter(|listed| !listed.is_empty())
        .unwrap_or_else(|| checkout(walked(context, system)))
}

/// Whether a path is one a checkout would hold: under neither the build folder,
/// where the tree holds it, nor a folder of `written`, which a stage writes,
/// nor git's own.
fn kept(path: &str, build: Option<&str>, written: &[String]) -> bool {
    !build.is_some_and(|build| path.starts_with(build))
        && !written
            .iter()
            .any(|folder| path.starts_with(folder.as_str()))
        && !path.split('/').any(|part| part == ".git")
}

/// Every file under the root, from the root, found by walking it; a folder
/// with nothing in it is listed as itself, which a copy leaves out.
fn walked(context: &Context, system: &dyn System) -> Vec<String> {
    let mut files = Vec::new();
    let mut pending = vec![context.root.clone()];
    while let Some(folder) = pending.pop() {
        for entry in system.list(&folder) {
            let path = relative(&entry.to_string_lossy(), &context.root);
            if path.split('/').any(|part| part == ".git") {
                continue;
            }
            if system.list(&entry).is_empty() {
                files.push(path);
            } else {
                pending.push(entry);
            }
        }
    }
    files.sort();
    files
}

/// The failure of a tree that could not be copied.
fn uncopied(why: &str) -> Outcome {
    Outcome::failed(ToolFailure::new(
        "xtask",
        &format!(
            "The files that `reuse` reads could not be copied under the target directory: {why}"
        ),
        "Make the target directory writable, and each file of the tree readable and named in UTF-8, and run `cargo xtask verify` again.",
    ))
}

/// The fix for a file with no licence. The tag is written in two parts, as
/// `reuse` reads the whole tag anywhere in a file as that file's own licence.
const LICENCE_FIX: &str = concat!(
    "Put `SPDX-",
    "License-Identifier: Apache-2.0` in a comment on the file's first line, or license the file in `REUSE.toml`."
);

/// The fix for a file with no copyright, its tag split for the same reason.
const COPYRIGHT_FIX: &str = concat!(
    "Cover the file in `REUSE.toml`, which gives every path its `SPDX-",
    "FileCopyrightText`."
);

/// Returns a finding for each line of `reuse --root . lint --lines`, which names
/// each path from the root: `path: reason`.
#[must_use]
pub fn findings(stdout: &str) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|line| line.split_once(": "))
        .map(|(path, reason)| {
            let fix = if reason.contains("license") {
                LICENCE_FIX
            } else if reason.contains("copyright") {
                COPYRIGHT_FIX
            } else {
                "Run `reuse lint` to read its whole report, and follow its advice."
            };
            at_file(
                Staged::Reuse,
                path,
                &format!("`reuse lint` reports: {reason}"),
                fix,
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{COPYRIGHT_FIX, LICENCE_FIX, findings, kept, package};

    /// Each line of `reuse lint`'s report is a finding.
    ///
    /// Scenario: what `reuse lint` printed of two files under the root: a
    /// model's source with no licence identifier, and a page with no copyright
    /// notice.
    ///
    /// Expected behavior:
    /// - the findings are, in order, each asserted whole: `[reuse]` at line 1
    ///   of `models/a.py`, saying that `reuse lint` reports no license
    ///   identifier, with the fix of a licence; and `[reuse]` at line 1 of
    ///   `x.md`, saying that it reports no copyright notice, with the fix of a
    ///   copyright;
    /// - the fix of a licence names the SPDX line of `Apache-2.0`.
    #[test]
    fn each_line_of_the_report_is_a_finding() {
        let stdout = "models/a.py: no license identifier\nx.md: no copyright notice\n";

        let lines: Vec<String> = findings(stdout).iter().map(ToString::to_string).collect();

        assert_eq!(
            lines,
            [
                format!(
                    "[reuse] models/a.py:1: `reuse lint` reports: no license identifier. — fix: {LICENCE_FIX}"
                ),
                format!(
                    "[reuse] x.md:1: `reuse lint` reports: no copyright notice. — fix: {COPYRIGHT_FIX}"
                ),
            ]
        );
        assert!(LICENCE_FIX.contains(concat!("`SPDX-", "License-Identifier: Apache-2.0`")));
    }

    /// The package that runs `reuse` names its pinned version.
    ///
    /// Scenario: the pin 6.3.0 of `reuse`.
    ///
    /// Expected behavior:
    /// - the package is `reuse[charset-normalizer]==6.3.0`.
    #[test]
    fn the_package_names_the_pinned_version() {
        assert_eq!(package("6.3.0"), "reuse[charset-normalizer]==6.3.0");
    }

    /// A path under the build folder, a folder a stage writes or git's own folder is not read,
    /// and any other is.
    ///
    /// Scenario: the build folder `target/`, and the folders the pnpm projects' stages write:
    /// the site's packages and its build cache, and a TypeScript member's packages; paths under
    /// each, and under a folder of git's own; then a source of the wire, a page whose name begins
    /// with `target`, the site's manifest and the member's source; and, where the build folder
    /// lies outside the tree, a path under a folder of the tree's own named `target`.
    ///
    /// Expected behavior:
    /// - none of the first five is read;
    /// - the next four are each read, and so is the last.
    #[test]
    fn a_path_under_the_build_folder_the_site_s_output_or_git_s_own_is_not_read() {
        let written = [
            "site/node_modules/".to_owned(),
            "site/.docusaurus/".to_owned(),
            "sdk/typescript/node_modules/".to_owned(),
        ];
        for path in [
            "target/debug/a.d",
            "site/node_modules/x/index.js",
            "site/.docusaurus/a.json",
            "sdk/typescript/node_modules/.bin/tsc",
            "crates/.git/HEAD",
        ] {
            assert!(!kept(path, Some("target/"), &written), "{path}");
        }
        for path in [
            "crates/wire/src/lib.rs",
            "targets.md",
            "site/package.json",
            "sdk/typescript/src/index.ts",
        ] {
            assert!(kept(path, Some("target/"), &written), "{path}");
        }
        assert!(kept("target/a.md", None, &written));
    }
}
