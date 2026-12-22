// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask ci`: what the workflow `.github/workflows/ci.yml` asks of the
//! tool, so that each of its decisions is code with tests and no YAML.
//!
//! - `ci pins` prints each tool's pin as `<tool>=<version>`, and the SHA-256
//!   committed for each archive the workflow downloads as
//!   `<tool>-sha256=<hex>`, one a line, for the workflow to install and to
//!   key its caches by; nothing in the workflow states a version.
//! - `ci plan --event EVENT [--ref REF] [--base BASE]` prints `due=<jobs>`:
//!   the jobs that the run is due ([`plan`]); `--ref` is the ref the run
//!   started on, which a run started by hand needs. A `--base` that is empty,
//!   or all zeros as a push that makes a branch gives it, is no base, so the
//!   workflow passes it as GitHub gives it, in one exact line. When `verify` is due it
//!   also prints `against=<base>`, what `verify` judges the change against:
//!   a pull request's base, and `HEAD` on `main`, where a change judged on
//!   its pull request is not judged again.
//! - `ci shape` holds every workflow and action under `.github/` to the shape
//!   of [`shape`], and `.github/CODEOWNERS` to the held paths of [`held`].
//! - `ci verdict --due JOBS --jobs FILE` reads the run's own list of jobs, as
//!   GitHub's API gives it, and answers once for the job `ci-ok`
//!   ([`verdict`]). It reads no manifest, so the job that runs it needs no
//!   toolchain.
//! - `ci rules --rules FILE` holds the rules that GitHub applies to `main`, as
//!   its API gives them, to what the repository expects ([`rules`]).
//! - `ci kept --base DIR --change DIR --against REF` holds that every test
//!   the base's runners run, by their own lists in `DIR`, is one that the
//!   change's run ([`kept`]).
//! - `ci floor` runs the TypeScript client's suite on the Node that `node`
//!   names, and refuses any other Node than the pin `node-floor` ([`floor`]).

pub mod floor;
pub mod held;
pub mod kept;
pub mod plan;
pub mod rules;
pub mod shape;
pub mod verdict;

use std::path::{Path, PathBuf};

use crate::changed::Base;
use crate::context::Context;
use crate::doctor::{PinFile, Pinned, entry};
use crate::finding::{Outcome, ToolFailure};
use crate::system::System;

/// The workflow whose jobs these commands serve, from the repository's root.
pub const WORKFLOW: &str = ".github/workflows/ci.yml";

/// The one job that the repository requires, which answers for the run.
pub const CHECK: &str = "ci-ok";

/// Where `ci-ok` and `rules` keep the tool that `plan` built, once checked
/// against its SHA-256: the one path from which a job runs it.
pub const JUDGE: &str = "$RUNNER_TEMP/judge";

/// The name of the artefact that `plan` uploads the tool as, the judge that
/// `ci-ok` and `rules` fetch.
pub const ARTEFACT: &str = "xtask";

/// The table of the tool's manifest that holds the archives' checksums.
const CHECKSUMS: &str = "[package.metadata.checksums]";

/// Names what `cargo xtask ci` is asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Print each tool's pin.
    Pins,
    /// Print the jobs that the run is due.
    Plan {
        /// The event that started the run, as GitHub names it.
        event: String,
        /// The ref the run started on, such as `refs/heads/main`.
        reference: Option<String>,
        /// What a change is measured against.
        base: Base,
    },
    /// Hold the workflows and actions to their shape.
    Shape,
    /// Answer for the run from its list of jobs.
    Verdict {
        /// The jobs that the run is due, by name.
        due: Vec<String>,
        /// The file that holds the run's list of jobs.
        jobs: PathBuf,
    },
    /// Hold the live rules of `main` to what the repository expects.
    Rules {
        /// The file that holds the rules, as the API gave them.
        rules: PathBuf,
    },
    /// Find each test that the base's runners run and the change's do not.
    Kept {
        /// The folder of the base's lists.
        base: PathBuf,
        /// The folder of the change's lists.
        change: PathBuf,
        /// The commit the base was listed at.
        against: String,
    },
    /// Run the TypeScript client's suite on the oldest Node it promises.
    Floor,
}

impl Ask {
    /// Returns whether the command reads the workspace, which needs `cargo`.
    #[must_use]
    pub const fn reads_workspace(&self) -> bool {
        match self {
            Self::Pins | Self::Plan { .. } | Self::Floor => true,
            Self::Shape | Self::Verdict { .. } | Self::Rules { .. } | Self::Kept { .. } => false,
        }
    }
}

/// The instruction that every refused `ci` command line gets.
const USAGE: &str = "Run `cargo xtask ci pins`, `ci plan --event EVENT [--ref REF] [--base BASE]`, `ci shape`, `ci verdict --due JOBS --jobs FILE`, `ci rules --rules FILE`, `ci kept --base DIR --change DIR --against REF` or `ci floor`.";

/// Reads the arguments that follow `cargo xtask ci`.
///
/// # Errors
///
/// Returns a [`ToolFailure`] of `xtask` that names what it cannot read.
pub fn parse(args: &[String]) -> Result<Ask, ToolFailure> {
    let Some((what, rest)) = args.split_first() else {
        return Err(refused("`ci` is given no command."));
    };
    let mut given: Vec<(&str, String)> = Vec::new();
    let mut words = rest.iter();
    while let Some(word) = words.next() {
        let value = match words.next() {
            Some(value) if !value.starts_with("--") => value.clone(),
            Some(_) | None => return Err(refused(&format!("`{word}` is given no value."))),
        };
        let known = matches!(
            (what.as_str(), word.as_str()),
            ("plan", "--event" | "--ref" | "--base")
                | ("verdict", "--due" | "--jobs")
                | ("rules", "--rules")
                | ("kept", "--base" | "--change" | "--against")
        );
        if !known {
            return Err(refused(&format!("`ci {what}` takes no argument `{word}`.")));
        }
        given.push((word.as_str(), value));
    }
    let value = |name: &str| {
        given
            .iter()
            .find(|(word, _)| *word == name)
            .map(|(_, value)| value.clone())
    };
    let needed =
        |name: &str| value(name).ok_or_else(|| refused(&format!("`ci {what}` needs `{name}`.")));
    match what.as_str() {
        "pins" => Ok(Ask::Pins),
        "shape" => Ok(Ask::Shape),
        "floor" => Ok(Ask::Floor),
        "plan" => Ok(Ask::Plan {
            event: needed("--event")?,
            reference: value("--ref"),
            base: value("--base")
                .filter(|base| base.chars().any(|c| c != '0'))
                .map_or(Base::Default, Base::Given),
        }),
        "verdict" => Ok(Ask::Verdict {
            due: needed("--due")?
                .split_whitespace()
                .map(str::to_owned)
                .collect(),
            jobs: PathBuf::from(needed("--jobs")?),
        }),
        "rules" => Ok(Ask::Rules {
            rules: PathBuf::from(needed("--rules")?),
        }),
        "kept" => Ok(Ask::Kept {
            base: PathBuf::from(needed("--base")?),
            change: PathBuf::from(needed("--change")?),
            against: needed("--against")?,
        }),
        other => Err(refused(&format!(
            "`ci {other}` names no command of `cargo xtask ci`."
        ))),
    }
}

fn refused(message: &str) -> ToolFailure {
    ToolFailure::new("xtask", message, USAGE)
}

/// Runs a command that reads no workspace, from the current directory.
#[must_use]
pub fn answer(ask: &Ask, system: &dyn System) -> Outcome {
    match ask {
        Ask::Shape => shaped(system),
        Ask::Verdict { due, jobs } => {
            let workflow = system.read(Path::new(WORKFLOW)).unwrap_or_default();
            match read(system, jobs, "the run's list of jobs") {
                Ok(listed) => verdict::judge(due, &listed, &workflow),
                Err(failed) => failed,
            }
        }
        Ask::Rules { rules } => match read(system, rules, "the rules of `main`") {
            Ok(text) => rules::judge(&text),
            Err(failed) => failed,
        },
        Ask::Kept {
            base,
            change,
            against,
        } => kept::judge(system, base, change, against),
        Ask::Pins | Ask::Plan { .. } | Ask::Floor => {
            Outcome::failed(refused("This command reads the workspace."))
        }
    }
}

/// Reads a file that the workflow wrote for the tool.
fn read(system: &dyn System, path: &Path, what: &str) -> Result<String, Outcome> {
    system.read(path).map_err(|why| {
        Outcome::failed(ToolFailure::new(
            "xtask",
            &format!(
                "The file `{}`, {what}, cannot be read: {why}",
                path.display()
            ),
            &format!("Write {what} from GitHub's API to that file first, as `{WORKFLOW}` does."),
        ))
    })
}

/// Every workflow and every action under `.github/`, held to its shape, and
/// the code-owners file held to the held paths.
fn shaped(system: &dyn System) -> Outcome {
    let workflows = system.list(Path::new(".github/workflows"));
    let actions = system
        .list(Path::new(".github/actions"))
        .into_iter()
        .map(|folder| folder.join("action.yml"));
    let files: Vec<PathBuf> = workflows
        .into_iter()
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "yml" || extension == "yaml")
        })
        .chain(actions)
        .collect();
    if files.is_empty() {
        return Outcome::failed(ToolFailure::new(
            "xtask",
            "No workflow was found under `.github/workflows`.",
            "Run `cargo xtask ci shape` from the repository's root.",
        ));
    }
    let mut outcome = Outcome::default();
    let mut workflows = Vec::new();
    for path in files {
        let shown = path.to_string_lossy().replace('\\', "/");
        match system.read(&path) {
            Ok(text) => {
                outcome.findings.extend(shape::findings(&shown, &text));
                if !shown.ends_with("action.yml") {
                    workflows.push((shown, text));
                }
            }
            Err(why) => outcome.failures.push(ToolFailure::new(
                "xtask",
                &format!("The file `{shown}` cannot be read: {why}"),
                "Give each folder under `.github/actions` its `action.yml`.",
            )),
        }
    }
    outcome.findings.extend(shape::across(&workflows));
    match system.read(Path::new(held::OWNERS)) {
        Ok(text) => outcome.findings.extend(held::findings(&text)),
        Err(why) => outcome.findings.push(held::unread(&why)),
    }
    outcome.settle();
    outcome
}

/// Returns the lines that a command that reads the workspace prints, or what
/// it found when it cannot answer.
///
/// # Errors
///
/// Returns the outcome to print instead: the failure that stopped it.
pub fn lines(ask: &Ask, context: &Context, system: &dyn System) -> Result<Vec<String>, Outcome> {
    match ask {
        Ask::Pins => Ok(pinned(context, system)),
        Ask::Plan {
            event,
            reference,
            base,
        } => {
            let change =
                crate::changed::read(system, &context.root, base).map_err(Outcome::failed)?;
            let due = plan::due(event, reference.as_deref(), &change)
                .map_err(|why| Outcome::failed(refused(&why)))?;
            let against =
                plan::against(event, base).map_err(|why| Outcome::failed(refused(&why)))?;
            Ok(std::iter::once(format!("due={}", due.join(" ")))
                .chain(against.map(|against| format!("against={against}")))
                .collect())
        }
        Ask::Shape | Ask::Verdict { .. } | Ask::Rules { .. } | Ask::Kept { .. } | Ask::Floor => {
            Err(answer(ask, system))
        }
    }
}

/// Every pin of the tool's table that `verify` or CI's job `verify` reads,
/// `<tool>=<version>`, in the order of [`Pinned::ALL`] and then Node's floor,
/// then each archive's checksum, `<tool>-sha256=<hex>`. The compiler's pin is
/// left out: rustup reads its own home.
fn pinned(context: &Context, system: &dyn System) -> Vec<String> {
    let manifest = system
        .read(&context.root.join(context.manifest()))
        .unwrap_or_default();
    let tools = || Pinned::ALL.into_iter().chain([Pinned::NodeFloor]);
    let versions = tools().filter_map(|tool| match tool.pin_file() {
        PinFile::Manifest => Some(format!("{}={}", tool.name(), context.pin(tool.name())?)),
        PinFile::Toolchain => None,
    });
    let sums = tools().filter_map(|tool| {
        let (_, value) = entry(&manifest, CHECKSUMS, tool.name())?;
        let sum = value.trim().trim_matches('"');
        Some(format!(
            "{}-sha256={}",
            tool.name(),
            sum.trim_start_matches("sha256:")
        ))
    });
    versions.chain(sums).collect()
}
