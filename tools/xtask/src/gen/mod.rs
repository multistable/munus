// SPDX-License-Identifier: Apache-2.0
//! The generated files: `cargo xtask gen`, which writes every one of them,
//! `cargo xtask gen --check`, which writes nothing and finds each stale one
//! ([`command`]), and the stage `gen` of `verify` ([`Gen`]).
//!
//! A generator is one entry of [`GENERATORS`]: an example of a crate of the
//! workspace that writes files the repository commits, run at the root as
//! `cargo run -p <crate> --example <example> -- <mode>`. Its contract:
//!
//! - with no mode it writes its files, or it refuses a change that it judges
//!   a break and writes nothing;
//! - with `--check` it writes nothing;
//! - with `--base <folder>` it writes nothing, and judges each file it
//!   generates, as the tree holds it, against its copy at `<folder>/<path>`
//!   where there is one, by its own rules;
//! - it prints on standard output one line for each file it wrote or found,
//!   `wrote <path>`, `stale <path>` or `break <path>: <how>`, each path from
//!   the root, and exits 1 when it printed `stale` or `break`, else 0.
//!
//! | Id | Rule |
//! |---|---|
//! | `[gen]` | a generated file is what its generator writes from the sources as they stand |
//! | `OUT-003` | an output only grows: a generator refuses a change that an older client could not read, and a file of its `held` that the change rewrites is judged against its copy at the base |
//!
//! The stage runs for a change that touches a generator's `watches` or the
//! workspace's build. It runs each such generator with `--check`, then, for
//! the files of its `held` that the change rewrites or removes, writes the
//! base's copies under `<target>/xtask/gen/` ([`base`]) and runs it with
//! `--base`. So a file rewritten by hand after a break, which the crate's own
//! tests cannot see, is a finding. What the stage cannot compare, it says in
//! its note: outside a git repository and in one with no commit, no file is
//! held against a base; on a base of `HEAD`, only the uncommitted change is.
//! A base that git cannot read is git's failure, naming what was not held.
//!
//! A generator starts without `--locked`, as every command whose words hold
//! `--` does (`stage::tool::cargo`). The early assertion covers the stage
//! `gen`: `verify` asserted the lockfile before any stage started
//! (`doctor::lockfile`), so it meets a fitting one and cannot write
//! `Cargo.lock`. The command `gen` asserts nothing of its own: `cargo xtask`
//! starts it with `--locked`.

pub mod base;
pub mod command;
pub mod copies;
pub mod report;

use crate::affected::WORKSPACE_FILES;
use crate::context::{Change, Context, NO_COMMIT};
use crate::finding::Outcome;
use crate::finding::lints::{House, Staged};
use crate::stage::tool::{CARGO_INSTALL, Tool, cargo};
use crate::stage::{Decision, Kind, Stage};
use crate::system::{Invocation, System};

/// The id of a stale generated file.
pub const STALE: Staged = Staged::Gen;

/// The id of a change that an older client could not read.
pub const OUT_003: House = House::Out003;

/// Holds one generator: what runs it, what concerns it, and which of its
/// files a change is held to against the base.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Generator {
    /// The crate whose example it is, which also names it in notes
    /// ([`Generator::name`]).
    pub package: &'static str,
    /// The example of that crate that writes the files.
    pub example: &'static str,
    /// The paths from the root whose change concerns it, beside the
    /// workspace's build: its sources and its files. A folder ends with `/`.
    pub watches: &'static [&'static str],
    /// The paths from the root of the files it holds against their copy at
    /// the base with `--base`; empty when it has no rule for a change.
    pub held: &'static [&'static str],
    /// What to do when it judges a change a break, as an instruction.
    pub mend: &'static str,
}

/// Every generator of the repository. A later one is one more entry.
pub const GENERATORS: &[Generator] = &[
    Generator {
        package: "munus-wire",
        example: "schemas",
        watches: &["crates/wire/"],
        held: &["crates/wire/schemas/", "crates/wire/registry.v1.json"],
        mend: "Undo the change to the types that an older client cannot read, then run `cargo xtask gen`. Where the change alters no value, teach the rule with a case in `crates/wire/tests/wire/breaks.rs`",
    },
    Generator {
        package: "munus-wire",
        example: "reasons",
        watches: &[
            "crates/wire/",
            "docs/reasons/",
            "docs/reasons.md",
            "docs/spec/kernel.md",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes each reason's page, `docs/reasons/<reason>.md`, and their index, `docs/reasons.md`, from the registry of reasons, each citation a link to its heading of `docs/spec/kernel.md`, and removes a file of no reason, and commit what it writes",
    },
    Generator {
        package: "munus-api-a2a",
        example: "extensions",
        watches: &["crates/contexts/plane/api/api-a2a/", "docs/a2a/"],
        held: &["docs/a2a/"],
        mend: "Undo the change to an extension's schema that a reader of its released address cannot read, or give the change a new address, its next version, then run `cargo xtask gen`, which writes the schemas under `docs/a2a/` from `munus_api_a2a::schemas`, and commit what it writes",
    },
    Generator {
        package: "munus-api-a2a",
        example: "tables",
        watches: &[
            "crates/contexts/plane/api/api-a2a/",
            "crates/wire/",
            "docs/a2a.md",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes the tables of states, operations and errors of `docs/a2a.md`, each between its markers, from the edge's own tables (`munus_api_a2a::tables`), and commit what it writes",
    },
    Generator {
        package: "munus-cli",
        example: "words",
        watches: &[
            "docs/spec/kernel.md",
            "crates/cli/cli/",
            "docs/settings.md",
            "docs/events.md",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes `crates/cli/cli/src/words.rs` from the specification's table of words, the settings' schema and reference page, `crates/cli/cli/schemas/settings.v1.json` and `docs/settings.md`, from the settings' table, and the page of the log's events, `docs/events.md`, from the log's registry, and commit what it writes",
    },
    Generator {
        package: "replay",
        example: "schema",
        watches: &["tools/replay/"],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes `tools/replay/schemas/` from the types of `replay::form`, and commit what it writes",
    },
    Generator {
        package: "replay",
        example: "profile",
        watches: &[
            "tools/replay/",
            "crates/wire/",
            "spec/",
            "docs/spec/kernel.md",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes the served profile under its header row in §13 of `docs/spec/kernel.md` from the wire's lists and the kit's vectors and lists of passes, and commit what it writes",
    },
    Generator {
        package: "xtask",
        example: "hubs",
        watches: &[
            "AGENTS.md",
            "crates/",
            "tools/",
            "sdk/",
            "models/AGENTS.md",
            "docs/AGENTS.md",
            "chart/AGENTS.md",
            "site/AGENTS.md",
            "harness/AGENTS.md",
            "examples/AGENTS.md",
            "runbooks/AGENTS.md",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes each hub's generated first line and map from the things under it, and commit what it writes",
    },
    Generator {
        package: "xtask",
        example: "copies",
        watches: &[
            "LICENSE",
            "NOTICE",
            "crates/",
            copies::SOURCE,
            "models/reference/README.md",
            "site/docusaurus.config.js",
        ],
        held: &[],
        mend: "Run `cargo xtask gen`, which writes the licence and the notice into each published crate's folder and the notice on the specification from `docs/spec/index.md`, and commit what it writes",
    },
];

impl Generator {
    /// Returns the command that runs this generator in `mode` at the root,
    /// with cargo's messages as JSON, so that a build that fails is the
    /// compiler's finding.
    #[must_use]
    pub fn invocation(&self, context: &Context, mode: &[&str]) -> Invocation {
        let mut args = vec![
            "run",
            "--quiet",
            "--message-format",
            "json",
            "-p",
            self.package,
            "--example",
            self.example,
            "--",
        ];
        args.extend_from_slice(mode);
        cargo(context, &args)
    }

    /// Returns the name that notes and findings give this generator: its
    /// crate, and its example after it when another generator is an example
    /// of the same crate.
    #[must_use]
    pub fn name(&self) -> String {
        if GENERATORS
            .iter()
            .filter(|other| other.package == self.package)
            .count()
            > 1
        {
            format!("{} {}", self.package, self.example)
        } else {
            self.package.to_owned()
        }
    }

    /// Returns the tool that a failed run of this generator names; it is
    /// started by cargo, so cargo's install is the one that a missing program
    /// needs.
    #[must_use]
    pub fn tool(&self) -> Tool {
        Tool::new(self.package, CARGO_INSTALL)
    }

    /// Returns whether `change` concerns this generator.
    #[must_use]
    pub fn concerns(&self, change: &Change) -> bool {
        self.watches
            .iter()
            .chain(WORKSPACE_FILES.iter())
            .any(|watched| change.touches(watched))
    }

    /// Returns whether this generator holds `path` against its base.
    #[must_use]
    pub fn holds(&self, path: &str) -> bool {
        self.held.iter().any(|held| path.starts_with(held))
    }
}

/// The stage that finds each stale generated file, and each file that a
/// change breaks against its copy at the base.
#[derive(Clone, Copy, Debug)]
pub struct Gen;

impl Stage for Gen {
    fn name(&self) -> &'static str {
        "gen"
    }

    fn kind(&self) -> Kind {
        Kind::Lint
    }

    fn decide(&self, context: &Context) -> Decision {
        if concerned(context).next().is_some() {
            Decision::Run
        } else {
            Decision::Skip(
                context
                    .change
                    .untouched("no generator's sources or files and not the workspace's build"),
            )
        }
    }

    fn run(&self, context: &Context, system: &dyn System) -> Outcome {
        let mut outcome = Outcome::default();
        for generator in concerned(context) {
            let check = generator.invocation(context, &["--check"]);
            outcome.absorb(report::run(
                generator,
                context,
                system,
                &check,
                report::Against::Sources,
            ));
            outcome.absorb(base::judge(generator, context, system));
        }
        outcome
    }

    fn detail(&self, context: &Context) -> Option<String> {
        let names: Vec<String> = concerned(context)
            .map(|generator| format!("`{}`", generator.name()))
            .collect();
        let ran = format!("It ran {} with `--check`", names.join(", "));
        let held: Vec<String> = match context.against() {
            Change::Known { paths, .. } => paths
                .iter()
                .filter(|changed| {
                    concerned(context).any(|generator| generator.holds(&changed.path))
                })
                .map(|changed| format!("`{}`", changed.path))
                .collect(),
            Change::Unknown(_) => Vec::new(),
        };
        Some(match context.against() {
            Change::Unknown(_) => format!(
                "{ran}. The changed set is unknown, so no generated file was held against a base."
            ),
            Change::Known { from, .. } if from == NO_COMMIT => format!(
                "{ran}. The repository holds no commit, so no generated file was held against a base."
            ),
            Change::Known { .. } if held.is_empty() => {
                format!(
                    "{ran}. The change rewrites no file that a generator holds against its base."
                )
            }
            Change::Known { base, from, .. } => {
                let uncommitted = if base == "HEAD" {
                    " The base is `HEAD`, so only the uncommitted change is held."
                } else {
                    ""
                };
                format!(
                    "{ran}. Of the files a generator holds against its base, the change touches {}, each judged against its copy at `{base}`, from `{from}`, where git reads one.{uncommitted}",
                    held.join(", ")
                )
            }
        })
    }
}

/// The generators that the context's change concerns, in the list's order.
fn concerned(context: &Context) -> impl Iterator<Item = &'static Generator> + '_ {
    GENERATORS
        .iter()
        .filter(|generator| generator.concerns(&context.change))
}

#[cfg(test)]
mod tests {
    use super::{GENERATORS, Generator};

    /// A generator is named by its crate, and by its crate and example where
    /// its crate has two.
    ///
    /// Scenario: every entry of `GENERATORS`.
    ///
    /// Expected behavior:
    /// - their names are, in order, `munus-wire schemas`, `munus-wire reasons`,
    ///   `munus-api-a2a extensions`, `munus-api-a2a tables`, `munus-cli`,
    ///   `replay schema`, `replay profile`, `xtask hubs` and `xtask copies`.
    #[test]
    fn a_generator_is_named_by_its_crate_and_by_its_example_where_its_crate_has_two() {
        let names: Vec<String> = GENERATORS.iter().map(Generator::name).collect();

        assert_eq!(
            names,
            [
                "munus-wire schemas",
                "munus-wire reasons",
                "munus-api-a2a extensions",
                "munus-api-a2a tables",
                "munus-cli",
                "replay schema",
                "replay profile",
                "xtask hubs",
                "xtask copies"
            ]
        );
    }
}
