// SPDX-License-Identifier: Apache-2.0
//! A TypeScript member's checks, as a stage named by the member's folder's last word: its
//! install from its lock, then the compiler, the linter and the formatter, each read into
//! findings by [`report`].
//!
//! It runs when the change touches the member's folder. The install is every pnpm project's
//! ([`super::install`]), with each package's scripts off and the member's `.pnpmfile.mjs`, which
//! pnpm would run at the install, unread. Each tool is the member's own, run by `pnpm exec` in the
//! member's folder and given its configuration by path, so that no file elsewhere is read in its
//! place: `tsc` with the member's `tsconfig.json`, checking alone; oxlint with its
//! `.oxlintrc.json`, its type-aware rules on; Prettier with its `.prettierrc.json`, listing each
//! file it would format. A tool runs only where the install linked the member's own, at
//! `node_modules/.bin/<tool>`: where it did not, `pnpm exec` would run any program of that name
//! on `PATH`, another version or another program, and the stage would judge what it printed as
//! the member's tool's. A tool that cannot start, one that the install did not link, one that ends
//! with the code by which it says it could not do its work, or one that fails with nothing it
//! reports as a fault, is a failed tool.
//!
//! The package checks, publint and attw, are not run here: `check.ts` of the member runs both,
//! and is read where it is added.

pub mod report;

use std::path::Path;

use crate::context::Context;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::stage::tool::Tool;
use crate::stage::{Decision, Kind, Stage};
use crate::system::System;
use crate::system::{Invocation, Output};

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

/// One check of a member: its tool, the arguments after its name given the member's folder,
/// and the reader of what it prints, given the member's folder from the root.
struct Check {
    /// The tool's name, which `pnpm exec` runs.
    tool: &'static str,
    /// The package that brings it, which the member's `devDependencies` name.
    package: &'static str,
    /// The arguments after the tool's name.
    args: fn(&Path) -> Vec<String>,
    /// Reads what it printed into findings.
    read: fn(&Output, &str) -> Vec<Finding>,
    /// The code by which it ends when it could not do its work, whatever else it printed.
    broken: Option<i32>,
}

/// The checks, in the order they run.
const CHECKS: [Check; 3] = [
    Check {
        tool: "tsc",
        package: "typescript",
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
        package: "oxlint",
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
        package: "prettier",
        args: |folder| {
            let config = folder.join(PRETTIER).to_string_lossy().into_owned();
            ["--config", &config, "--list-different", "."]
                .map(str::to_owned)
                .to_vec()
        },
        read: report::prettier,
        broken: Some(report::BROKEN),
    },
];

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

    /// Runs `check` in `folder`, the member's, where the install linked its tool.
    fn checked(&self, system: &dyn System, folder: &Path, check: &Check) -> Outcome {
        let links = folder.join("node_modules").join(".bin");
        if !system.list(&links).contains(&links.join(check.tool)) {
            let message = format!(
                "The install of `{}` linked no `node_modules/.bin/{}`: it did not bring `{}`, and no program of that name elsewhere is run in its place.",
                self.project, check.tool, check.package
            );
            let fix = format!(
                "Name `{}` in the `devDependencies` of `{}/package.json`, run `pnpm install` there, and keep the lock in the change",
                check.package, self.project
            );
            return Outcome::failed(ToolFailure::new(check.tool, &message, &fix));
        }
        let mut args = vec!["exec".to_owned(), check.tool.to_owned()];
        args.extend((check.args)(folder));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let invocation = super::invocation(&args, folder);
        let tool = Tool::new(check.tool, super::INSTALL);
        match tool.launch(system, &invocation) {
            Ok(output) => {
                let findings = (check.read)(&output, &self.project);
                match check.broken {
                    Some(code) if output.code == Some(code) => {
                        let mut outcome = Outcome::found(findings);
                        outcome.absorb(broken(check.tool, &invocation, &output));
                        outcome
                    }
                    _ => tool.judge(&invocation, &output, findings),
                }
            }
            Err(failed) => failed,
        }
    }
}

/// The failure of `tool`, which ended by `invocation` with the code by which it says it could not
/// do its work: it quotes the first line that the tool marked an error, else its last words.
fn broken(tool: &str, invocation: &Invocation, output: &Output) -> Outcome {
    let said = (output.stderr.lines())
        .filter_map(|line| line.strip_prefix("[error]").map(str::trim))
        .find(|line| !line.is_empty())
        .map_or_else(|| output.last_words(), str::to_owned);
    let code = output
        .code
        .map_or_else(String::new, |code| code.to_string());
    Outcome::failed(ToolFailure::new(
        tool,
        &format!(
            "`{}` ended with code {code}, by which it says it could not do its work. It printed: {said}",
            invocation.short()
        ),
        &format!(
            "Run `{}` in the member to read the whole of its output, and correct what stops it",
            invocation.shown()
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
        for check in &CHECKS {
            outcome.absorb(self.checked(system, &folder, check));
        }
        outcome
    }
}
