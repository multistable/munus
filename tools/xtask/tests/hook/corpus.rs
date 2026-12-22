// SPDX-License-Identifier: Apache-2.0
//! Every command line that the hubs, the skills and the pages for
//! contributors give, run through the guard: none is refused. The guides
//! are read from the tree itself, as the test of the tool's order reads the
//! tool's sources.

use std::path::Path;

use xtask::args::hook::shell::refusal;
use xtask::system::{OsSystem, System};

use crate::{Machine, root};

/// The pages for contributors, beside the hubs and the skills.
const PAGES: [&str; 9] = [
    "CONTRIBUTING.md",
    "GOVERNANCE.md",
    "README.md",
    "SECURITY.md",
    "docs/review.md",
    "docs/versioning.md",
    "docs/release.md",
    "docs/kit.md",
    ".github/pull_request_template.md",
];

/// The folders that hold no guide: build output, packages, git's own.
const PASSED_OVER: [&str; 5] = ["target", "node_modules", ".git", ".venv", "__pycache__"];

/// Adds to `found` every hub under `folder`, and every file of the skills.
fn guides(folder: &Path, found: &mut Vec<String>) {
    for entry in OsSystem::default().list(folder) {
        let name = entry
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        let from = entry
            .strip_prefix(root())
            .map_or_default(|from| from.to_string_lossy().into_owned());
        if name == "AGENTS.md"
            || (from.starts_with(".agents/skills/")
                && Path::new(&name)
                    .extension()
                    .is_some_and(|kind| kind == "md"))
        {
            found.push(from);
        } else if !PASSED_OVER.contains(&name.as_str()) && name != ".claude" {
            guides(&entry, found);
        }
    }
}

/// The command lines that `text` gives: each line of a fenced `sh` block,
/// without the comment after it, and each code span that opens with `git`
/// or `gh`.
fn commands(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    for line in text.lines().map(str::trim) {
        if let Some(opened) = line.strip_prefix("```") {
            fence = if fence.is_some() {
                None
            } else {
                Some(opened.trim())
            };
        } else if fence == Some("sh") {
            let command = line.split("  # ").next().unwrap_or(line).trim();
            found.push(
                command
                    .split(" # ")
                    .next()
                    .unwrap_or(command)
                    .trim()
                    .to_owned(),
            );
        } else if fence.is_none() {
            found.extend(
                line.split('`')
                    .skip(1)
                    .step_by(2)
                    .filter(|span| span.starts_with("git ") || span.starts_with("gh "))
                    .map(str::to_owned),
            );
        }
    }
    found.retain(|command| !command.is_empty());
    found
}

/// The guard refuses no command line that the guides give.
///
/// Scenario: the tree as the repository holds it: every hub, every file of
/// the skills and the pages for contributors; each line of a fenced `sh`
/// block and each code span that opens with `git` or `gh` is typed in the
/// checkout's root, on a branch that is not `main`, whose remote is this
/// repository.
///
/// Expected behavior:
/// - no line is refused;
/// - the lines read hold those nearest a refusal, so that a reader that
///   finds nothing fails: a plain push, a push that sets the upstream, the
///   switch to `main`, the pull request against `main`, the record's
///   comment, the workflow started on `main`, and the smoke test's script.
#[test]
fn the_guard_refuses_no_command_line_that_the_guides_give() {
    let top = root();
    let mut files: Vec<String> = PAGES.iter().map(|page| (*page).to_owned()).collect();
    guides(Path::new(&top), &mut files);
    let lines: Vec<(String, String)> = files
        .iter()
        .flat_map(|file| {
            let text = OsSystem::default()
                .read(&Path::new(&top).join(file))
                .unwrap_or_default();
            commands(&text)
                .into_iter()
                .map(move |command| (file.clone(), command))
        })
        .collect();
    let machine = Machine::on_branch("");

    let refused: Vec<String> = lines
        .iter()
        .filter_map(|(file, command)| {
            refusal(&machine, Path::new(&top), Path::new(&top), command)
                .map(|reason| format!("{file}: {reason}"))
        })
        .collect();

    assert_eq!(refused, Vec::<String>::new());
    for given in [
        "git push",
        "git push -u origin <branch>",
        "git switch main",
        "gh pr create --draft --base main --title '<the commit's title>' --body-file <file>",
        "gh pr comment <n> --body-file <file>",
        "gh workflow run ci.yml --ref main",
        ".github/ci-smoke.sh",
    ] {
        assert!(lines.iter().any(|(_, command)| command == given), "{given}");
    }
}
