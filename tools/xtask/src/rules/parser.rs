// SPDX-License-Identifier: Apache-2.0
//! What would change what ast-grep reads, which the stage `ast-grep` finds
//! under its own id. The tool starts ast-grep one way alone,
//! [`Invocation::parser`](crate::system::Invocation::parser). Two things of
//! the tree could still change what it reads, and each is a finding.
//!
//! - **A configuration of ast-grep beside the tool's own:** a file of
//!   [`NAMES`] anywhere in the tree but the tool's `sgconfig.yml`. No scan
//!   of the tool reads it, but ast-grep run by hand in its folder or below
//!   does, and reads the tree otherwise than `verify`: one at the root that
//!   read `*.rs` as another language once blinded three scans. It is judged
//!   over the change's paths, and over every tracked file when the change is
//!   unknown, as under `--all`.
//! - **A tracked file that git's ignore rules match:** ast-grep's walk obeys
//!   them, as it must to read the tree as git holds it, so it passes over
//!   such a file in every scan of its folder while git tracks it and cargo
//!   builds it, and the pattern that hides it reads as harmless in a
//!   review. Git names each file (`git ls-files --cached --ignored
//!   --exclude-standard`, over the sources the walk obeys: each
//!   `.gitignore`, `.git/info/exclude` and git's global file) and the
//!   pattern that matches it (`git check-ignore --no-index -v`). It is
//!   judged over every tracked file, since a pattern changed in one file
//!   hides files that the change does not touch.

use std::path::Path;

use crate::changed::judged;
use crate::context::{Change, Context};
use crate::doctor::Pinned;
use crate::finding::Finding;
use crate::finding::lints::Staged;
use crate::rules::node_folders;
use crate::stage::Decision;
use crate::stage::tool::{Tool, rust_decision};
use crate::system::{Invocation, PARSER_FOLDER, System};

/// The id of the stage `ast-grep`'s own findings.
pub const LINT: Staged = Staged::AstGrep;

/// Returns ast-grep as the tool that a scan launches: its name as its pin
/// spells it, and how to install it at that pin.
#[must_use]
pub fn tool(context: &Context) -> Tool {
    let name = Pinned::AstGrep.name();
    let version = context.pin(name).unwrap_or("its pinned version");
    Tool::new(
        name,
        &format!("Install it with `cargo install --locked {name} --version {version}`."),
    )
}

/// The names of a file that ast-grep reads as its configuration.
pub const NAMES: [&str; 2] = ["sgconfig.yml", "sgconfig.yaml"];

/// The ignore file whose change the stage judges, though it touches no crate.
const IGNORE: &str = ".gitignore";

/// What the stage adds to its note when the change touches no crate.
pub const ALONE: &str = "It read no crate, since the change touches none, and judged what would change what ast-grep reads.";

/// Returns whether the stage runs: when the change affects a crate, or
/// touches a file of [`NAMES`] or a `.gitignore`.
#[must_use]
pub fn decide(context: &Context) -> Decision {
    match rust_decision(context) {
        Decision::Run => Decision::Run,
        Decision::Skip(_) if touches(context) || !node_folders(context).is_empty() => {
            Decision::Run
        }
        Decision::Skip(_) => Decision::Skip(context.change.untouched(
            "no Rust crate, no TypeScript member, no file of the workspace's build, no configuration of ast-grep and no `.gitignore`",
        )),
    }
}

/// Returns whether a path of the change is a file of [`NAMES`] or a
/// `.gitignore`; true when the changed set is unknown.
fn touches(context: &Context) -> bool {
    let Change::Known { paths, .. } = &context.change else {
        return true;
    };
    paths
        .iter()
        .any(|changed| named(&changed.path, &NAMES) || named(&changed.path, &[IGNORE]))
}

/// Returns whether the file at `path` is named one of `names`.
fn named(path: &str, names: &[&str]) -> bool {
    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| names.contains(&name))
}

/// Returns the findings of what would change what ast-grep reads: each
/// configuration beside the tool's own, and each tracked file that git's
/// ignore rules hide.
#[must_use]
pub fn findings(context: &Context, system: &dyn System) -> Vec<Finding> {
    let mut found = strays(&context.home, &judged(context, system));
    let ignored = git(
        context,
        system,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--ignored",
            "--exclude-standard",
        ],
    );
    let files: Vec<&str> = ignored
        .split('\0')
        .filter(|file| !file.is_empty())
        .collect();
    if !files.is_empty() {
        let mut args = vec!["check-ignore", "--no-index", "-v", "--"];
        args.extend(files);
        found.extend(hidden(&git(context, system, &args)));
    }
    found
}

/// Returns what git printed at the root, when it answered; nothing outside
/// a git repository. `git check-ignore` exits 1 when it matches nothing.
fn git(context: &Context, system: &dyn System, args: &[&str]) -> String {
    system
        .run(&Invocation::git(args, &context.root))
        .ok()
        .filter(|output| matches!(output.code, Some(0 | 1)))
        .map_or_default(|output| output.stdout)
}

/// Returns a finding for each of `paths` that is a configuration of ast-grep
/// other than the tool's own, `home` being the tool's folder.
#[must_use]
pub fn strays(home: &str, paths: &[String]) -> Vec<Finding> {
    let folder = format!("{home}/{PARSER_FOLDER}");
    let own = format!("{folder}/sgconfig.yml");
    paths
        .iter()
        .filter(|path| **path != own && named(path, &NAMES))
        .map(|path| {
            Finding::new(
                LINT,
                path,
                1,
                &format!(
                    "`{path}` is a configuration that ast-grep reads, and the tool reads the tree under its own alone, `{own}`, so ast-grep run in its folder or below reads the tree otherwise than `verify` does"
                ),
                &format!(
                    "Remove the file; a structural rule goes in `{folder}/rules/`, with its cases in `{folder}/tests/`"
                ),
            )
        })
        .collect()
}

/// Returns a finding for each tracked file that `git check-ignore --no-index
/// -v` printed as matched, a line each: the ignore file, the pattern's line
/// and the pattern, each after a `:`, then a tab and the file. A pattern that
/// opens with `!` keeps the file, and is no finding.
#[must_use]
pub fn hidden(stdout: &str) -> Vec<Finding> {
    stdout
        .lines()
        .filter_map(|line| {
            let (matched, path) = line.split_once('\t')?;
            let mut parts = matched.splitn(3, ':');
            let (source, at, pattern) = (parts.next()?, parts.next()?, parts.next()?);
            (!pattern.starts_with('!')).then_some((source, at, pattern, path))
        })
        .map(|(source, line, pattern, path)| {
            Finding::new(
                LINT,
                path,
                1,
                &format!(
                    "`{path}` is tracked, and the pattern `{pattern}` of `{source}`, at its line {line}, tells git to ignore it, so ast-grep, which obeys git's ignore rules, passes over the file in every scan of its folder"
                ),
                &format!(
                    "Take the pattern out of `{source}`, or stop tracking the file with `git rm --cached {path}`"
                ),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{hidden, strays};

    /// A configuration of ast-grep is a finding under any of its names and
    /// anywhere in the tree, but the tool's own.
    ///
    /// Scenario: the tool in `tools/xtask`, and the paths `sgconfig.yml`,
    /// `crates/wire/sgconfig.yaml`, the tool's own
    /// `tools/xtask/src/rules/ast-grep/sgconfig.yml`, beside it
    /// `sgconfig.yaml`, in its folder `rules/` below it `sgconfig.yml`, a
    /// file named `sgconfig.yml.bak` and `docs/sgconfig.md`.
    ///
    /// Expected behavior:
    /// - the findings are at `sgconfig.yml:1`, `crates/wire/sgconfig.yaml:1`,
    ///   and the two in the tool's own folder, under `ast-grep`, and no
    ///   other;
    /// - the first reads, whole, as the stage prints it.
    #[test]
    fn a_configuration_of_ast_grep_is_a_finding_under_either_name_anywhere_but_the_tool_s_own() {
        let paths = [
            "sgconfig.yml",
            "crates/wire/sgconfig.yaml",
            "tools/xtask/src/rules/ast-grep/sgconfig.yml",
            "tools/xtask/src/rules/ast-grep/sgconfig.yaml",
            "tools/xtask/src/rules/ast-grep/rules/sgconfig.yml",
            "sgconfig.yml.bak",
            "docs/sgconfig.md",
        ]
        .map(str::to_owned);

        let found = strays("tools/xtask", &paths);

        assert_eq!(
            found
                .iter()
                .map(|finding| format!("[{}] {}:{}", finding.lint, finding.path, finding.line))
                .collect::<Vec<_>>(),
            [
                "[ast-grep] sgconfig.yml:1",
                "[ast-grep] crates/wire/sgconfig.yaml:1",
                "[ast-grep] tools/xtask/src/rules/ast-grep/sgconfig.yaml:1",
                "[ast-grep] tools/xtask/src/rules/ast-grep/rules/sgconfig.yml:1"
            ]
        );
        assert_eq!(
            found[0].to_string(),
            "[ast-grep] sgconfig.yml:1: `sgconfig.yml` is a configuration that ast-grep reads, and the tool reads the tree under its own alone, `tools/xtask/src/rules/ast-grep/sgconfig.yml`, so ast-grep run in its folder or below reads the tree otherwise than `verify` does. — fix: Remove the file; a structural rule goes in `tools/xtask/src/rules/ast-grep/rules/`, with its cases in `tools/xtask/src/rules/ast-grep/tests/`."
        );
    }

    /// Each tracked file that git's ignore rules match is a finding that names
    /// the pattern, and a pattern that keeps a file is none.
    ///
    /// Scenario: what `git check-ignore --no-index -v` prints for three
    /// tracked files: `tools/xtask/src/hidden.rs`, matched by `hidden.rs` at
    /// line 2 of `tools/xtask/.gitignore`; `crates/wire/src/a.rs`, matched by
    /// `src/` at line 7 of `.gitignore`; and `kept.rs`, whose last match is
    /// the pattern `!kept.rs`.
    ///
    /// Expected behavior:
    /// - the findings are at `tools/xtask/src/hidden.rs:1` and
    ///   `crates/wire/src/a.rs:1`, and none for `kept.rs`;
    /// - the first reads, whole, as the stage prints it.
    #[test]
    fn a_tracked_file_that_an_ignore_pattern_matches_is_a_finding_that_names_the_pattern() {
        let printed = "tools/xtask/.gitignore:2:hidden.rs\ttools/xtask/src/hidden.rs\n.gitignore:7:src/\tcrates/wire/src/a.rs\n.gitignore:9:!kept.rs\tkept.rs\n";

        let found = hidden(printed);

        assert_eq!(
            found
                .iter()
                .map(|finding| format!("{}:{}", finding.path, finding.line))
                .collect::<Vec<_>>(),
            ["tools/xtask/src/hidden.rs:1", "crates/wire/src/a.rs:1"]
        );
        assert_eq!(
            found[0].to_string(),
            "[ast-grep] tools/xtask/src/hidden.rs:1: `tools/xtask/src/hidden.rs` is tracked, and the pattern `hidden.rs` of `tools/xtask/.gitignore`, at its line 2, tells git to ignore it, so ast-grep, which obeys git's ignore rules, passes over the file in every scan of its folder. — fix: Take the pattern out of `tools/xtask/.gitignore`, or stop tracking the file with `git rm --cached tools/xtask/src/hidden.rs`."
        );
    }
}
