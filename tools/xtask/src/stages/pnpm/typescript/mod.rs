// SPDX-License-Identifier: Apache-2.0
//! A TypeScript member's checks, as a stage named by the member's folder's last word: its
//! install from its lock, then the compiler, the linter, the formatter and the package's check,
//! each read into findings by [`report`].
//!
//! It runs when the change touches the member's folder. The install is every pnpm project's
//! ([`super::install`]), with each package's scripts off and the member's `.pnpmfile.mjs`, which
//! pnpm would run at the install, unread; pnpm does nothing else. Each tool is the member's own,
//! launched by its path in the member's install, `node_modules/.bin/<tool>`, in the member's
//! folder, so that no program elsewhere is run in its place, and given its configuration by
//! path, so that no file elsewhere is read in its place: `tsc` with the member's
//! `tsconfig.json`, checking alone; oxlint with its `.oxlintrc.json`, its type-aware rules on,
//! and its type-aware linter named by its path in the install too, which oxlint would otherwise
//! look up for itself, on `PATH` where the install has none; Prettier with its
//! `.prettierrc.json` and no `.editorconfig` of the folder or above it, listing each file it
//! would format. Before each tool runs, the stage looks for each program it needs in the install,
//! to name the package that brings a missing one. A tool that cannot start, one whose program the
//! install did not link, one that ends with the code by which it says it could not do its work, or
//! one that fails with nothing it reports as a fault, is a failed tool.
//!
//! The package's check is the member's own script, `check.ts`, run by Node, the pinned one on
//! `PATH`, in the member's folder and without the variables of [`NODE_UNSET`]: it judges the
//! package as a consumer gets it, packed, with the member's own publint, attw and compiler, and
//! prints each fault at its file and line. It ends with [`report::STOPPED`] where a step of its
//! own could not run, which is a failed tool, whatever else it printed.

pub mod report;

use std::path::Path;

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::{Decision, Kind, Stage};
use crate::stages::NODE_UNSET;
use crate::system::System;
use crate::system::{Invocation, LINKED, Output, RunError};

/// The arguments of the member's install: from its lock alone, with no package's script, and
/// with no `.pnpmfile.mjs` of the member's run.
pub const INSTALL: [&str; 5] = [
    "install",
    "--frozen-lockfile",
    "--prefer-offline",
    "--ignore-scripts",
    "--ignore-pnpmfile",
];

/// The compiler's configuration, in the member's folder.
pub const TSCONFIG: &str = "tsconfig.json";

/// The linter's configuration, in the member's folder.
pub const OXLINT: &str = ".oxlintrc.json";

/// The formatter's configuration, in the member's folder.
pub const PRETTIER: &str = ".prettierrc.json";

/// The package's check, the member's script that Node runs in its folder.
pub const CHECK: &str = "check.ts";

/// How a check's tool starts.
#[derive(Clone, Copy, Debug)]
enum Launch {
    /// By its program's path in the member's install, `node_modules/.bin/<tool>`.
    Linked,
    /// By Node, given the member's script `<tool>`, whose programs the script finds for itself.
    Node,
}

impl Launch {
    /// The program that starts `tool`, and the script it is given, as a person types them in the
    /// member's folder.
    fn program(self, tool: &str) -> String {
        match self {
            Self::Linked => format!("{LINKED}/{tool}"),
            Self::Node => format!("node {tool}"),
        }
    }
}

/// A program of the member's install that a check needs.
struct Program {
    /// Its name in [`LINKED`].
    name: &'static str,
    /// The package that brings it, which the member's `devDependencies` name.
    package: &'static str,
    /// The variable by which the stage names its path to the tool that starts it, where the
    /// tool does not start it itself; none for the tool's own program.
    named_by: Option<&'static str>,
}

/// One check of a member: its tool, how it starts, the programs of the install it needs, the
/// arguments after its name given the member's folder, and the reader of what it prints, given
/// the member's folder from the root.
struct Check {
    /// The tool's name: its program in [`LINKED`], or the member's script that Node runs.
    tool: &'static str,
    /// How it starts.
    launch: Launch,
    /// The programs of the install it needs, its own first where it is one.
    programs: &'static [Program],
    /// The arguments after the tool's name.
    args: fn(&Path) -> Vec<String>,
    /// Reads what it printed into findings.
    read: fn(&Output, &str) -> Vec<Finding>,
    /// The code by which it ends when it could not do its work, whatever else it printed.
    broken: Option<i32>,
}

/// The checks, in the order they run.
const CHECKS: [Check; 4] = [
    Check {
        tool: "tsc",
        launch: Launch::Linked,
        programs: &[Program {
            name: "tsc",
            package: "typescript",
            named_by: None,
        }],
        args: |folder| {
            let config = folder.join(TSCONFIG).to_string_lossy().into_owned();
            ["--project", &config, "--noEmit", "--pretty", "false"]
                .map(str::to_owned)
                .to_vec()
        },
        read: report::tsc,
        broken: None,
    },
    Check {
        tool: "oxlint",
        launch: Launch::Linked,
        programs: &[
            Program {
                name: "oxlint",
                package: "oxlint",
                named_by: None,
            },
            Program {
                name: "tsgolint",
                package: "oxlint-tsgolint",
                named_by: Some("OXLINT_TSGOLINT_PATH"),
            },
        ],
        args: |folder| {
            let config = folder.join(OXLINT).to_string_lossy().into_owned();
            [
                "--config",
                &config,
                "--type-aware",
                "--format",
                "json",
                "--deny-warnings",
                ".",
            ]
            .map(str::to_owned)
            .to_vec()
        },
        read: report::oxlint,
        broken: None,
    },
    Check {
        tool: "prettier",
        launch: Launch::Linked,
        programs: &[Program {
            name: "prettier",
            package: "prettier",
            named_by: None,
        }],
        args: |folder| {
            let config = folder.join(PRETTIER).to_string_lossy().into_owned();
            [
                "--config",
                &config,
                "--no-editorconfig",
                "--list-different",
                ".",
            ]
            .map(str::to_owned)
            .to_vec()
        },
        read: report::prettier,
        broken: Some(report::BROKEN),
    },
    Check {
        tool: CHECK,
        launch: Launch::Node,
        programs: &[],
        args: |_| Vec::new(),
        read: report::package,
        broken: Some(report::STOPPED),
    },
];

/// The command line that the stage runs for `tool` in the member's folder, as a person types it
/// there: the program by its path in the install, or Node and the member's script, each file by
/// its name in the folder.
#[must_use]
pub fn ran(tool: &str) -> String {
    let check = CHECKS.iter().find(|check| check.tool == tool);
    let args = check.map_or_default(|check| (check.args)(Path::new("")));
    let launch = check.map_or(Launch::Linked, |check| check.launch);
    std::iter::once(launch.program(tool))
        .chain(args)
        .collect::<Vec<_>>()
        .join(" ")
}

/// A TypeScript member's checks.
#[derive(Clone, Debug)]
pub struct TypeScript {
    /// The member's folder, from the root.
    project: String,
}

impl TypeScript {
    /// The checks of the member at `project`, from the root.
    #[must_use]
    pub fn new(project: &str) -> Self {
        Self {
            project: project.to_owned(),
        }
    }

    /// Runs `check` in `folder`, the member's, by the path of its program in the install, with
    /// each other program it needs named by its path too, or by Node; `node` names the Node
    /// version pinned, for a Node that cannot start.
    fn checked(&self, system: &dyn System, folder: &Path, check: &Check, node: &str) -> Outcome {
        let links = folder.join(LINKED);
        let listed = system.list(&links);
        let unlinked =
            (check.programs.iter()).find(|program| !listed.contains(&links.join(program.name)));
        if let Some(program) = unlinked {
            let message = format!(
                "The install of `{}` linked no `{LINKED}/{}`: it did not bring `{}`, and no program of that name elsewhere is run in its place.",
                self.project, program.name, program.package
            );
            let fix = format!(
                "Name `{}` in the `devDependencies` of `{}/package.json`, run `pnpm install` there, and keep the lock in the change",
                program.package, self.project
            );
            return Outcome::failed(ToolFailure::new(check.tool, &message, &fix));
        }
        let args = (check.args)(folder);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let started = match check.launch {
            Launch::Linked => Invocation::linked(check.tool, &args, folder),
            Launch::Node => {
                let script: Vec<&str> = std::iter::once(check.tool).chain(args).collect();
                Invocation::new("node", &script, folder)
            }
        };
        let invocation = (check.programs.iter())
            .filter_map(|program| Some((program.named_by?, links.join(program.name))))
            .fold(
                started.with_env("NO_COLOR", "1"),
                |invocation, (name, path)| invocation.with_env(name, &path.to_string_lossy()),
            );
        let invocation = NODE_UNSET
            .iter()
            .fold(invocation, |invocation, name| invocation.without_env(name));
        let output = match system.run(&invocation) {
            Ok(output) => output,
            Err(error) => return unstarted(&self.project, check, &error, node),
        };
        let findings = (check.read)(&output, &self.project);
        match check.broken {
            Some(code) if output.code == Some(code) => {
                let mut outcome = Outcome::found(findings);
                outcome.absorb(broken(check, &output));
                outcome
            }
            _ => failed(check, &output, findings),
        }
    }
}

/// The failure of `check`, whose program could not start: an entry of the install of `project`
/// that names nothing, a folder, or a file the system will not run; or Node, version `node`,
/// which is not on `PATH`.
fn unstarted(project: &str, check: &Check, error: &RunError, node: &str) -> Outcome {
    let why = match error {
        RunError::NotFound => "it names no file".to_owned(),
        RunError::Refused(why) => why.clone(),
    };
    let (message, fix) = match check.launch {
        Launch::Linked => (
            format!(
                "The program `{LINKED}/{}` of `{project}`'s install could not start: {why}",
                check.tool
            ),
            format!("Run `pnpm install` in `{project}` again, which links each program afresh"),
        ),
        Launch::Node => (
            format!(
                "`node` could not start for `{project}`'s `{}`: {why}",
                check.tool
            ),
            format!(
                "Install Node {node} and put it on `PATH`; `cargo xtask doctor` shows the version."
            ),
        ),
    };
    Outcome::failed(ToolFailure::new(check.tool, &message, &fix))
}

/// The outcome of `check`, which ended as `output` with `findings` read from it: the findings,
/// or the tool's failure where it failed and reported none.
fn failed(check: &Check, output: &Output, findings: Vec<Finding>) -> Outcome {
    if !findings.is_empty() || output.succeeded() {
        return Outcome::found(findings);
    }
    let code = output
        .code
        .map_or_else(|| "a signal".to_owned(), |code| format!("code {code}"));
    Outcome::failed(ToolFailure::new(
        check.tool,
        &format!(
            "`{}` ended with {code} and reported no finding. It printed: {}",
            check.launch.program(check.tool),
            output.last_words()
        ),
        &format!(
            "Run `{}` in the member alone to read the whole of its output, and correct what stops it",
            ran(check.tool)
        ),
    ))
}

/// The failure of `check`, which ended as `output` with the code by which it says it could not
/// do its work: it quotes the first line that the tool marked an error, else its last words.
fn broken(check: &Check, output: &Output) -> Outcome {
    let said = (output.stderr.lines())
        .filter_map(|line| line.strip_prefix("[error]").map(str::trim))
        .find(|line| !line.is_empty())
        .map_or_else(|| output.last_words(), str::to_owned);
    let code = output
        .code
        .map_or_else(String::new, |code| code.to_string());
    Outcome::failed(ToolFailure::new(
        check.tool,
        &format!(
            "`{}` ended with code {code}, by which it says it could not do its work. It printed: {said}",
            check.launch.program(check.tool)
        ),
        &format!(
            "Run `{}` in the member to read the whole of its output, and correct what stops it",
            ran(check.tool)
        ),
    ))
}

impl Stage for TypeScript {
    fn name(&self) -> &str {
        self.project.rsplit('/').next().unwrap_or(&self.project)
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        if context.change.touches(&format!("{}/", self.project)) {
            Decision::Run
        } else {
            let nothing = format!("nothing under `{}/`", self.project);
            Decision::Skip(context.change.untouched(&nothing))
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = match super::install(context, system, &self.project, &INSTALL) {
            Ok(dropped) => Outcome::found(dropped),
            Err(stopped) => return stopped,
        };
        let folder = context.root.join(&self.project);
        let node = context.pin("node").unwrap_or("its pinned version");
        for check in &CHECKS {
            outcome.absorb(self.checked(system, &folder, check, node));
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::ran;
    use crate::args::explain::answer;
    use crate::finding::lints::{Lint, Staged};

    /// Each command line an agent is told to run is the one the stage runs.
    ///
    /// Scenario: the commands the stage runs, as [`ran`] gives them, beside the four texts that
    /// tell an agent to run one: the `oxlint` entry's fix, the `prettier` entry's fix, the
    /// `package` entry's fix, and `explain`'s answer for a code of the compiler's, `TS2322`.
    ///
    /// Expected behavior:
    /// - the `oxlint` entry's fix holds oxlint's command whole;
    /// - the `prettier` entry's fix holds Prettier's command whole, `--write` in place of
    ///   `--list-different`;
    /// - the `package` entry's fix holds the package's check's command whole, `node check.ts`;
    /// - `explain`'s answer for `TS2322` holds the compiler's command whole.
    #[test]
    fn each_command_an_agent_is_told_to_run_is_the_one_the_stage_runs() {
        let fix = |lint: Staged| Lint::Staged(lint).entry().fix.text();
        let quoted = |command: &str| format!("`{command}`");
        let compiler = answer("TS2322").map_err(|refused| refused.to_string());

        assert!(
            fix(Staged::Oxlint).contains(&quoted(&ran("oxlint"))),
            "{}",
            fix(Staged::Oxlint)
        );
        let write = ran("prettier").replace("--list-different", "--write");
        assert!(
            fix(Staged::Prettier).contains(&quoted(&write)),
            "{}",
            fix(Staged::Prettier)
        );
        assert!(
            fix(Staged::Package).contains(&quoted(&ran(super::CHECK))),
            "{}",
            fix(Staged::Package)
        );
        assert_eq!(ran(super::CHECK), "node check.ts");
        assert!(
            compiler
                .as_ref()
                .is_err_and(|line| line.contains(&quoted(&ran("tsc")))),
            "{compiler:?}"
        );
    }
}
