// SPDX-License-Identifier: Apache-2.0
//! Judges a change (`cargo xtask verify`), lands it (`land`), answers an agent's session (`hook`), writes every generated file (`gen`) and checks the pinned tools (`doctor`).
//!
//! The tool is built for Unix alone: a build of it for a system that is not
//! Unix's stops with a sentence that says so, which the first line of code
//! below gives. The compiler may add errors of its own after it, for what
//! is Unix's alone.
//!
//! The contract of its commands' exits:
//!
//! | Exit | Meaning |
//! |---|---|
//! | `0` | clean |
//! | `1` | findings on standard output, one a line: `[LINT-ID] path:line: what — fix: how` |
//! | `2` | a tool itself failed, and nothing was found; one line for each tool on standard error |
//! | `3` | a stage or perch could not reach its far side, a package index, a registry or the service that perch asks, no tool failed and nothing was found; one line for each on standard error |
//!
//! A finding outranks a tool's failure, and a failed tool a stage or perch that
//! could not reach its far side: a run with two of them prints both, and exits by
//! the first. `cargo xtask semantic` is [`args::semantic`], and `cargo xtask land`,
//! which merges a pull request or gives its refusal as a finding, is
//! [`args::land`]. `cargo xtask hook`, which answers an agent's session, is
//! [`args::hook`]: it alone always exits `0`, and replies on standard output.
//! A finding in its reply, the guard's own or one that `verify` gave a stop,
//! is a value there and no outcome of the command: it moves no exit. Notes go
//! to standard error and move no exit code. The stages only
//! decide; [`run`] alone prints and exits. `cargo xtask` alone, or
//! `--help`, prints every command with its line, from [`args::COMMANDS`].
//! `cargo xtask explain` answers from the registry of lints before the
//! workspace is read ([`args::explain`]).
//!
//! `verify` runs what the change affects and no more: the changed set comes
//! from [`changed`], what it affects in the workspace from [`affected`], and
//! each stage says whether it runs, with a note that says why when it does not.
//! `cargo xtask` is cargo's own `run --locked` (`.cargo/config.toml`): at a
//! `Cargo.lock` that does not fit, cargo stops with its own error and the tool
//! never starts. Where the built tool is started directly, `verify` asserts
//! the lockfile itself before any stage ([`doctor::lockfile`]), and stops
//! there at one that does not fit, as `PIN-002`, or where cargo cannot resolve
//! the workspace: that is what makes every stage meet a fitting lockfile, so
//! that none writes it. The
//! crates that depend on a changed one are CI's: the stage that would
//! compile them on the laptop, [`stages::dependents`], is not among the
//! stages, and [`stages::standard`] says why.
//!
//! A stage is a [`stage::Stage`]. The stages that `verify` runs are the list
//! that [`stages::standard`] returns, and a later lint is one more entry there.
//! The stages of the ten rules that no compiler lint holds are in [`rules`],
//! and the map lint, which holds what each crate may import, is [`map`].
//! The known findings, which only shrink, and the trailers that admit an
//! entry or answer for a weakened test, are [`known`]. The portal's build,
//! for a change under `docs/` or `site/`, is [`stages::pnpm::site`]. The generated
//! files, their generators, `gen` and the stage that holds them, are the
//! module `gen`, whose stage is `gen::Gen`. The lints on the guides, the
//! `AGENTS.md` files and the skills' indexes, are [`stages::guides`]. The dependency policy of
//! `deny.toml`, a dependency that nothing uses and a feature that only the
//! tests turn on are [`stages::dependencies`]; code written twice is
//! [`stages::jscpd`]. What the workflow asks of the tool, its plan and the
//! verdict of its one required job, is [`ci`].
//!
//! The top-level modules run in one order, lowest first, which [`ORDER`]
//! holds: each module uses only those above it in the table, and the root
//! composes them all. `MAP-011` refuses a use that closes a circle; the test
//! of the order, beside the map's tests, refuses any use against the table,
//! a module the table does not list, and a table out of step with [`ORDER`].
//!
//! | Module | Holds |
//! |---|---|
//! | `system` | the machine: programs, files, the environment, the clock |
//! | `finding` | a finding, an exit, a tool's failure, and every lint of the tool's own |
//! | `context` | what every stage knows before it runs, the change's shape among it |
//! | `change` | the change and a checkout's state read from git, the files each crate reads, what a change affects |
//! | `stage` | a stage, and what every stage shares to run a tool and read its report |
//! | `doctor` | each pinned tool and where it is pinned; `cargo xtask doctor` |
//! | `report` | what a run prints |
//! | `map` | the map and its lints |
//! | `rules` | the rules that no compiler lint holds |
//! | `known` | the known findings and the trailers |
//! | `gen` | the generated files; `cargo xtask gen` |
//! | `ci` | what the workflow asks of the tool; `cargo xtask ci` |
//! | `release` | the release's stage and checks |
//! | `stages` | every stage of `verify`, and the list that composes them |
//! | `args` | the command line, and the commands that are no stage's: `explain`, `semantic`, `land`, `hook` |

#[cfg(not(unix))]
compile_error!(
    "The tool `xtask` is built for Unix alone, and this target is not Unix's: it kills a program that runs past its deadline through a process group, with every program that one started. Build it on a Unix system; CI builds it on Linux."
);

pub mod args;
pub mod change;
pub mod ci;
pub mod context;
pub mod doctor;
pub mod finding;
pub mod r#gen;
pub mod known;
pub mod map;
pub mod release;
pub mod report;
pub mod rules;
pub mod stage;
pub mod stages;
pub mod system;

pub use change::{affected, changed};
pub use report::render;
pub use stage::junit;

use std::io::Write;

use crate::args::Command;
use crate::context::Context;
use crate::finding::{Exit, Outcome};
use crate::render::Format;
use crate::stage::{Scope, Stage};
use crate::system::System;

/// The crate's top-level modules, lowest first: each uses only those before
/// it. The table of the crate's own text states the same order.
pub const ORDER: [&str; 15] = [
    "system", "finding", "context", "change", "stage", "doctor", "report", "map", "rules", "known",
    "gen", "ci", "release", "stages", "args",
];

/// Runs the command that `args` names, prints what it found, and returns the
/// exit it earns.
pub fn run(args: &[String], system: &dyn System, out: &mut dyn Write, err: &mut dyn Write) -> Exit {
    let command = match args::parse(args) {
        Ok(Command::List) => return print(&args::list(), out),
        Ok(Command::Explain { id, format }) => return explain(id.as_deref(), format, out, err),
        Ok(Command::Hook(asked)) => return hook(&asked, system, out),
        Ok(command) => command,
        Err(refused) => return finish(&Outcome::failed(refused), Format::Text, out, err),
    };
    if let Command::Ci(ask) = &command
        && !ask.reads_workspace()
    {
        return finish(&ci::answer(ask, system), Format::Text, out, err);
    }
    let mut context = match Context::load(system) {
        Ok(context) => context,
        Err(failed) => return finish(&Outcome::failed(failed), Format::Text, out, err),
    };
    match command {
        Command::Verify {
            scope,
            format,
            base,
            all,
        } => {
            let lockfile = doctor::lockfile::fits(&context, system);
            if lockfile.exit() != Exit::Clean {
                return finish(&lockfile, format, out, err);
            }
            context.change = match changed::read(system, &context.root, &base) {
                Ok(change) => change,
                Err(refused) => return finish(&Outcome::failed(refused), Format::Text, out, err),
            };
            if all {
                whole(&mut context);
            } else if let context::Change::Known { paths, .. } = &context.change
                && !paths.is_empty()
            {
                context.reads = change::reads::read(&context, system);
            }
            let graph = stages::graph::Graph::read(&context, system);
            let stages = stages::standard(&context, &graph);
            verify(&stages, scope, format, &context, system, out, err)
        }
        Command::Gen { mode, format } => {
            let started = system.now();
            let (outcome, ran) = r#gen::command::run(&context, system, mode);
            let took = system.now().saturating_duration_since(started);
            if r#gen::command::notes(&ran, mode, took, err).is_err() {
                return Exit::ToolFailed;
            }
            finish(&outcome, format, out, err)
        }
        Command::List => print(&args::list(), out),
        Command::Explain { id, format } => explain(id.as_deref(), format, out, err),
        Command::Hook(asked) => hook(&asked, system, out),
        Command::Doctor { format, tools } => {
            finish(&doctor::check(&context, system, tools), format, out, err)
        }
        Command::Ci(ci::Ask::Floor) => floor(&context, system, out, err),
        Command::Ci(ask) => match ci::lines(&ask, &context, system) {
            Ok(lines) => print(&lines, out),
            Err(outcome) => finish(&outcome, Format::Text, out, err),
        },
        Command::Semantic {
            rules,
            base,
            format,
        } => {
            let gating = args::semantic::GATING;
            let judged = args::semantic::judge(&context, system, &rules, &base, &gating);
            semantic(&judged, format, out, err)
        }
        Command::Land(asked) => {
            let landed = args::land::run(&asked, &context, system);
            land(&landed, asked.format, out, err)
        }
        Command::Remainder(asked) => remainder(&asked, &context, system, (out, err)),
        Command::A2aKit { file, munus } => {
            a2a_kit(&context, system, (file, munus.as_deref()), (out, err))
        }
    }
}

/// Runs `cargo xtask ci floor`: the suite of the TypeScript client on the Node of the pin
/// `node-floor`, or the refusal of any other Node; it prints the suite's outcome, as `verify` does.
fn floor(context: &Context, system: &dyn System, out: &mut dyn Write, err: &mut dyn Write) -> Exit {
    if let Some(refused) = ci::floor::refused(context, system) {
        return finish(&refused, Format::Text, out, err);
    }
    let suite = stages::suites::node::Node::on_the_floor(ci::floor::MEMBER);
    finish(&suite.run(context, system), Format::Text, out, err)
}

/// Runs `cargo xtask a2a-kit`, prints the lines the tool printed, then its outcome, and returns
/// its exit.
fn a2a_kit(
    context: &Context,
    system: &dyn System,
    (file, munus): (args::a2a_kit::File, Option<&str>),
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> Exit {
    let (lines, outcome) = args::a2a_kit::run(context, system, file, munus);
    lines_then(&lines, &outcome, out, err)
}

/// Runs `cargo xtask remainder`, prints its lines, then its outcome, and
/// returns its exit.
fn remainder(
    asked: &args::remainder::Asked,
    context: &Context,
    system: &dyn System,
    (out, err): (&mut dyn Write, &mut dyn Write),
) -> Exit {
    let (lines, outcome) = args::remainder::run(asked, context, system);
    lines_then(&lines, &outcome, out, err)
}

/// Prints a command's lines, then its outcome, and returns its exit.
fn lines_then(
    lines: &[String],
    outcome: &Outcome,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    match print(lines, out) {
        Exit::Clean => finish(outcome, Format::Text, out, err),
        exit @ (Exit::Findings | Exit::ToolFailed | Exit::Unanswered) => exit,
    }
}

/// Prints a hook's reply, and returns exit `0` whatever became of it: its
/// host reads any other exit as a refusal or as a failure of its own, so a
/// reply that could not be written passes like any failure of a hook.
fn hook(asked: &args::hook::Asked, system: &dyn System, out: &mut dyn Write) -> Exit {
    let _ = print(&args::hook::answer(asked, system), out);
    Exit::Clean
}

/// Prints what `cargo xtask land` gave: its lines on standard output, its
/// notes on standard error, then its refusal or the tool that failed; and
/// returns its exit.
fn land(
    landed: &args::land::Landed,
    format: Format,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let printed = landed
        .lines
        .iter()
        .try_for_each(|line| writeln!(out, "{line}"))
        .and_then(|()| {
            landed
                .notes
                .iter()
                .try_for_each(|note| writeln!(err, "note: {note}"))
        });
    match printed {
        Ok(()) => finish(&landed.outcome, format, out, err),
        Err(_) => Exit::ToolFailed,
    }
}

/// Prints what the semantic tier gave: its lines and its findings on
/// standard output, its notes and failed tools on standard error, a note at
/// a place in `format`; and returns its exit.
fn semantic(
    judged: &args::semantic::Judged,
    format: Format,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let printed = judged
        .lines
        .iter()
        .try_for_each(|line| writeln!(out, "{line}"))
        .and_then(|()| {
            judged
                .advice
                .iter()
                .try_for_each(|advice| writeln!(err, "{}", render::advice(advice, format)))
        })
        .and_then(|()| {
            judged
                .notes
                .iter()
                .try_for_each(|note| writeln!(err, "note: {note}"))
        })
        .and_then(|()| render::outcome(&judged.outcome, format, out, err));
    match printed {
        Ok(()) => judged.exit(),
        Err(_) => Exit::ToolFailed,
    }
}

/// Prints a command's lines, its one output, and returns the exit it earns.
fn print(lines: &[String], out: &mut dyn Write) -> Exit {
    match lines.iter().try_for_each(|line| writeln!(out, "{line}")) {
        Ok(()) => Exit::Clean,
        Err(_) => Exit::ToolFailed,
    }
}

/// Prints what `cargo xtask explain` answers: every id, or the entry of
/// `id` in `format`; an id that no entry holds is this tool's failure.
fn explain(id: Option<&str>, format: Format, out: &mut dyn Write, err: &mut dyn Write) -> Exit {
    match id.map(args::explain::answer) {
        None => print(&args::explain::list(), out),
        Some(Ok(said)) => print(&[render::finding(&said, format)], out),
        Some(Err(refused)) => finish(&Outcome::failed(refused), Format::Text, out, err),
    }
}

/// Makes every stage run over the whole workspace, as `--all` asks: the
/// change read against the base is kept for the stages that judge it so, and
/// the changed set is unknown to the rest.
fn whole(context: &mut Context) {
    let why = match &context.change {
        context::Change::Unknown(why) => why.clone(),
        context::Change::Known { base, from, paths } => format!(
            "`--all` asks for every stage over the whole workspace; the change against `{base}`, from `{from}`, holds {} path(s), which the stages that judge a change against its base read.",
            paths.len()
        ),
    };
    let measured = std::mem::replace(&mut context.change, context::Change::Unknown(why));
    context.measured = Some(measured);
}

/// Runs `stages` as `verify` does, prints what they found and a note for each,
/// and returns the exit it earns. A file that does not parse and that the
/// compiler reported is the compiler's finding alone
/// ([`stages::format::yield_to_compiler`]).
pub fn verify(
    stages: &[Box<dyn Stage>],
    scope: Scope,
    format: Format,
    context: &Context,
    system: &dyn System,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Exit {
    let started = system.now();
    let mut report = stage::judge(stages, scope, context, system);
    crate::stages::format::yield_to_compiler(&mut report);
    let took = system.now().saturating_duration_since(started);
    if render::notes(&report.notes, &context.change, took, err).is_err() {
        return Exit::ToolFailed;
    }
    if let Some(note) = stages::nextest::rewrite::note(stages, &report.notes, context, system)
        && writeln!(err, "note: {note}").is_err()
    {
        return Exit::ToolFailed;
    }
    finish(&report.outcome, format, out, err)
}

/// Prints an outcome and returns its exit; a stream that cannot be written is
/// this tool's own failure.
fn finish(outcome: &Outcome, format: Format, out: &mut dyn Write, err: &mut dyn Write) -> Exit {
    match render::outcome(outcome, format, out, err) {
        Ok(()) => outcome.exit(),
        Err(_) => Exit::ToolFailed,
    }
}
