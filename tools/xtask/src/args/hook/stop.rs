// SPDX-License-Identifier: Apache-2.0
//! The stop: when an agent is about to end its turn on a branch, the lints
//! of what the branch changes are run once for each state of the tree, and
//! the next step is said.
//!
//! It runs one program, `cargo xtask verify --fast`, the command an agent
//! types and so the same verdict, with a hook's bounds:
//!
//! - **Nothing is run, and nothing said,** where the host says that a hook
//!   already continued this turn, so that a second stop always ends it; on
//!   `main`; on a detached head, which a rebase is too; while the index
//!   holds an unmerged path, as after a merge, a cherry-pick or a popped
//!   stash that stopped at a conflict, since that tree is not yet one (a
//!   tree that `git am` left, stopped with no three-way merge, holds no
//!   unmerged path: it is whole, and is judged);
//!   where nothing differs from the base; on a tree already judged
//!   ([`judged`]); and where another stop of the checkout holds the lock.
//! - **A limit.** The program is run to [`LIMIT`], 90 seconds, and killed
//!   at it, with every program of its group, so that no build outlives the
//!   hook and keeps the build folder's lock. The host's own timeout sits above it. A run that was cut says
//!   nothing of any stage, since `verify` prints its notes at its end.
//! - **Told to work offline.** The program starts with cargo's, uv's and
//!   pnpm's offline switches set, and with rustup told to install no
//!   toolchain ([`SWITCHES`]). Each of the four is told, and none is held:
//!   a program that reads no switch of these, as a build script may be, is
//!   not bound by them. A tool that is not on the machine is then a failed
//!   tool, and a stage whose package is not there could not reach its far
//!   side: `verify` says each in its own line.
//! - **One build folder.** The program starts with `CARGO_TARGET_DIR` set
//!   to the checkout's own `target`, whatever the session names: the tool
//!   that answers the hooks is built there, and the stop's two files, its
//!   lock and the tree it remembers, lie under that folder, where `verify`
//!   keeps its own. So a stop writes only where
//!   `cargo xtask verify --fast` writes.
//! - **No call to GitHub.** The next step is read from git alone ([`next`]).
//!
//! What it answers: `verify`'s exit decides. Findings (exit 1, and a finding
//! printed) are one more round for the agent, every finding a line; so is
//! cargo's stop at a `Cargo.lock` that does not fit (exit 101, and
//! [`lockfile::STOPPED`]), which the change made: one round, as `PIN-002`.
//! A green tree with work to commit or to land is told so, once. So is a
//! tree of which a stage could not reach its far side (exit 3, and such a
//! stage named), with the stages: the rest was judged, and CI, green on exit
//! 0 alone, judges those with its network. Any other exit, the limit and a
//! program that did not start are one line for the person, and the turn
//! ends. A tree is remembered as judged only when `verify` judged it: it is
//! clean, has findings, or lacks such stages alone.

pub mod judged;
pub mod next;

use std::path::Path;
use std::time::Duration;

use crate::change::checkout;
use crate::changed::{self, Base, MAIN};
use crate::context::Change;
use crate::doctor::lockfile;
use crate::finding::ToolFailure;
use crate::system::{Ended, Invocation, Output, System};

use super::built;
use super::host::{Event, Host, Reply};

/// How long the lints may run. The slowest one-line change measured on a
/// warm build folder took 18 seconds, and this is five times that; a cold
/// folder takes longer, and its run is cut.
pub const LIMIT: Duration = Duration::from_secs(90);

/// What the program starts with, by which it is told to work offline:
/// cargo's, uv's and pnpm's offline switches, and rustup's, whose `cargo`
/// would install the toolchain that a change names.
pub const SWITCHES: [(&str, &str); 4] = [
    ("CARGO_NET_OFFLINE", "true"),
    ("UV_OFFLINE", "1"),
    ("pnpm_config_offline", "true"),
    ("RUSTUP_AUTO_INSTALL", "0"),
];

/// The command it runs, as an agent types it.
pub const COMMAND: &str = "cargo xtask verify --fast";

/// The variable by which cargo is told its build folder.
pub const BUILD_FOLDER: &str = "CARGO_TARGET_DIR";

/// The most findings one round carries, and the most characters.
const MOST: (usize, usize) = (60, 8_000);

/// Answers a stop.
#[must_use]
pub fn answer(system: &dyn System, root: &Path, host: Host) -> Reply {
    match system.input().and_then(|payload| host.again(&payload)) {
        Ok(false) => {}
        Ok(true) => return Reply::Pass,
        Err(why) => return super::unread(Event::Stop, &why),
    }
    let Some(branch) = checkout::branch(system, root) else {
        return Reply::Pass;
    };
    // A tree whose index holds an unmerged path is not yet one to judge.
    if branch == MAIN || checkout::unmerged(system, root).unwrap_or(false) {
        return Reply::Pass;
    }
    let Ok(Change::Known { from, paths, .. }) = changed::read(system, root, &Base::Default) else {
        return Reply::Pass;
    };
    if paths.is_empty() {
        return Reply::Pass;
    }
    let kept = built::kept(root);
    let tree = judged::identity(system, root, &from, &paths);
    if tree
        .as_deref()
        .is_some_and(|tree| judged::remembered(system, &kept, tree))
    {
        return Reply::Pass;
    }
    let Ok(Some(_lock)) = system.lock(&kept.join("lock")) else {
        return Reply::Pass;
    };
    let cargo = system.var("CARGO").unwrap_or_else(|| "cargo".to_owned());
    let lints = SWITCHES.iter().fold(
        Invocation::new(&cargo, &["xtask", "verify", "--fast"], root)
            .with_env(BUILD_FOLDER, &built::target(root).to_string_lossy()),
        |lints, (name, value)| lints.with_env(name, value),
    );
    let (reply, said) = match system.run_until(&lints, system.now() + LIMIT) {
        Ok(Ended::Exited(output)) => judge(system, root, &branch, &output),
        Ok(Ended::Cut(_)) => (
            Reply::Person(format!(
                "munus: the stop's `{COMMAND}` passed its limit of {} seconds and was stopped, so this tree was not judged. Run `{COMMAND}` yourself.",
                LIMIT.as_secs()
            )),
            None,
        ),
        Err(error) => (
            Reply::Person(format!(
                "munus: the stop's `{COMMAND}` was not run, so this tree was not judged. {}",
                error.sentence(&lints.name())
            )),
            None,
        ),
    };
    if let (Some(tree), Some(said)) = (tree, said) {
        judged::remember(system, &kept, &tree, &said);
    }
    reply
}

/// Returns the reply to what `verify` answered, and what to remember of
/// the tree: nothing for a failed tool, since the tree was not judged. An
/// exit of 3 that names no such stage, or names a failed tool, is no judgement.
fn judge(
    system: &dyn System,
    root: &Path,
    branch: &str,
    output: &Output,
) -> (Reply, Option<String>) {
    let findings: Vec<&str> = output
        .stdout
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let failed: Vec<&str> = output
        .stderr
        .lines()
        .filter(|line| ToolFailure::prints(line))
        .collect();
    let unreached: Vec<&str> = output
        .stderr
        .lines()
        .filter_map(ToolFailure::names_unreached)
        .collect();
    match (output.code, findings.is_empty()) {
        (Some(0), _) => match next::step(system, root, branch, &[]) {
            Some((said, words)) => (Reply::Agent(words), Some(said.to_owned())),
            None => (Reply::Pass, Some("green".to_owned())),
        },
        (Some(3), true) if failed.is_empty() && !unreached.is_empty() => {
            match next::step(system, root, branch, &unreached) {
                Some((said, words)) => (Reply::Agent(words), Some(said.to_owned())),
                None => (
                    Reply::Person(format!(
                        "munus: the stop's `{COMMAND}` found nothing in what ran. {}",
                        next::unreached(&unreached)
                    )),
                    Some("unreached".to_owned()),
                ),
            }
        }
        (Some(1), false) => (
            Reply::Agent(red(&findings, &failed, &unreached)),
            Some(format!("red {}", findings.len())),
        ),
        (Some(101), _) if output.stderr.contains(lockfile::STOPPED) => (
            Reply::Agent(red(
                &[&lockfile::found(&output.stderr).to_string()],
                &[],
                &[],
            )),
            Some("red 1".to_owned()),
        ),
        (Some(_) | None, _) => {
            let why = if failed.is_empty() {
                output.last_words()
            } else {
                failed.join(" ")
            };
            (
                Reply::Person(format!(
                    "munus: the stop's `{COMMAND}` could not judge this tree: {why} It is no finding of the change."
                )),
                None,
            )
        }
    }
}

/// Returns the round that carries the findings: what to do, each finding
/// on a line of its own up to the most one round carries, the tools that
/// failed beside them, and the stages that could not reach their far side.
fn red(findings: &[&str], failed: &[&str], unreached: &[&str]) -> String {
    let mut lines = vec![format!(
        "`{COMMAND}` found {} finding(s) in what this branch changes. Mend each as its `fix:` says, then run `{COMMAND}` yourself: the next stop of this turn judges nothing.",
        findings.len()
    )];
    let mut held = 0;
    for finding in findings {
        held += finding.chars().count();
        if lines.len() > MOST.0 || held > MOST.1 {
            break;
        }
        lines.push((*finding).to_owned());
    }
    let more = findings.len().saturating_sub(lines.len().saturating_sub(1));
    if more > 0 {
        lines.push(format!("and {more} more: `{COMMAND}` prints them all."));
    }
    if !failed.is_empty() {
        lines.push(format!(
            "{} tool(s) failed as well, so a stage did not run: {}",
            failed.len(),
            failed.join(" ")
        ));
    }
    if !unreached.is_empty() {
        lines.push(next::unreached(unreached));
    }
    lines.join("\n")
}
