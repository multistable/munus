// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask land N --message FILE`: merges a pull request by squash, or
//! refuses and names the move that clears the refusal.
//!
//! It checks, in this order, and the first check that fails is the refusal:
//!
//! | # | The check | Its module |
//! |---|---|---|
//! | 0 | the checkout is `main`'s commit, as GitHub has it, and git reports no other path and no tracked file it is told to pass over, so that the `land` that runs is `main`'s and never the change's | [`checkout`] |
//! | 1 | the pull request is open, against `main`, and opened by a code owner or by Dependabot | [`whose`] |
//! | 2 | it is no draft | [`whose`] |
//! | 3 | it does not change the release's signers, among all its files, read whole by [`files`] | [`whose`] |
//! | 4 | a record of acceptance names its head | [`record`] |
//! | 5 | `ci-ok` passed on that commit, in a pull request's run on it, the one that started last | [`green`] |
//! | 6 | the head is not behind `main` | [`current`] |
//! | 7 | no review thread is open | [`current`] |
//! | 8 | the merge's message brings no trailer of the commits' own, and ends as its commits do | [`message`] |
//!
//! After check 8 it judges each merge of the pull request by plain git, and
//! notes each that plain git does not make, with its files ([`merges`]): a
//! note, never a refusal, in `--check` as in a landing.
//!
//! Then it merges at the exact commit it checked ([`github::Github::merge`]),
//! with the `Test-Change` and `Known-Finding` trailers of every commit of
//! the pull request in the message, says the merge's commit, and starts the
//! walk of the model and the kernel where the change touches what is walked
//! ([`merge`]). `--check` stops before the merge, and starts nothing.
//!
//! Every fact of the pull request is GitHub's, read through `gh`, each call
//! in [`github`], and never the checkout's: the head, the files, the commits
//! with their parents and how far the branch is behind. git gives the
//! objects, judges each merge, and lists the files of a pull request that
//! changes more of them than GitHub lists ([`files`]). `land` writes nothing
//! in the tree and moves no ref. Where git is asked about the head, for a
//! merge or for those files, and the checkout lacks it, `land` fetches the
//! head's objects into the checkout's repository, with no ref, no
//! `FETCH_HEAD` and no maintenance, and `merge-tree` writes the objects of
//! the tree it judges; so check 0 passes on the next run.
//!
//! A refusal is a finding under the id `land`, whose fix is the move, at the
//! place in the tree where its fact lives: the line of the page that states
//! the rule ([`places`]), the thread's own line, the message's file. A `gh`
//! that cannot run, or answers what cannot be read, is a tool's failure, and
//! so is a git that does not answer; nothing merges.
//!
//! What it cannot check: who wrote the record, and that whoever accepted
//! the change and whoever lands it wrote none of it. Every agent of the
//! project posts from one account,
//! so the record's line shows only that the head has not moved since that
//! account posted it (`docs/review.md`). Nor a merge made under a setting or
//! a driver in the checkout's own `.git/config` or `.git/info/attributes`:
//! plain git reads those too (`system/git.rs`), so such a merge is judged as
//! git's own.

pub mod checkout;
pub mod current;
pub mod files;
pub mod github;
pub mod green;
pub mod merge;
pub mod merges;
pub mod message;
pub mod places;
pub mod record;
pub mod whose;

use std::path::PathBuf;

use crate::ci::held;
use crate::context::Context;
use crate::finding::lints::Staged;
use crate::finding::{Finding, Outcome, ToolFailure};
use crate::render::Format;
use crate::system::System;

use self::github::Github;
use self::places::Pages;

/// The id of every refusal.
pub const LINT: Staged = Staged::Land;

/// The branch that a pull request merges into: the one that a change is
/// measured against.
pub use crate::changed::MAIN;

/// The root hub, which states that a change reaches `main` by `land`: at
/// the root, a hub's path is its file's name.
pub use crate::stages::guides::tree::HUB;

/// The page that states how a change is made, and who answers for it.
pub const STEPS: &str = "CONTRIBUTING.md";

/// The review standard, which states what a record is.
pub const STANDARD: &str = "docs/review.md";

/// The page that states the rule that guards `main`, and who merges.
pub const RULE: &str = "GOVERNANCE.md";

/// Names what `land` does once every check has passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Merge the pull request.
    Merge,
    /// Say that it would merge, and merge nothing: `--check`.
    Check,
}

/// Holds what the command line asks of `land`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The pull request's number.
    pub number: u64,
    /// The file that holds the merge's message.
    pub message: PathBuf,
    /// Whether to merge, or only to check.
    pub act: Act,
    /// How to render a refusal.
    pub format: Format,
}

/// Holds what `land` gave: the lines it prints, its notes, and its refusal
/// or the tool that failed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landed {
    /// The lines of standard output: the merge's commit, and the walk.
    pub lines: Vec<String>,
    /// The notes, each a sentence.
    pub notes: Vec<String>,
    /// The refusal, as findings, and each tool that failed.
    pub outcome: Outcome,
}

/// Names why a landing stopped before its end.
enum Stop {
    /// A check refused: its findings, each with the move that clears it.
    Refused(Vec<Finding>),
    /// A tool could not do its work, so nothing is known.
    Failed(ToolFailure),
}

impl From<ToolFailure> for Stop {
    fn from(failure: ToolFailure) -> Self {
        Self::Failed(failure)
    }
}

/// Returns a refusal at `path` and `line`, with the move that clears it: for
/// a place that is no page's, a thread's line or the message's file. A
/// refusal at a page is [`Pages::finding`]'s.
#[must_use]
pub fn refusal(path: &str, line: u32, what: &str, the_move: &str) -> Finding {
    Finding::new(LINT, path, line, what, the_move)
}

/// Lands the pull request that `asked` names, or says why it does not.
#[must_use]
pub fn run(asked: &Asked, context: &Context, system: &dyn System) -> Landed {
    let mut landed = Landed::default();
    match land(asked, context, system, &mut landed) {
        Ok(()) => {}
        Err(Stop::Refused(findings)) => landed.outcome.findings.extend(findings),
        Err(Stop::Failed(failure)) => landed.outcome.failures.push(failure),
    }
    landed
}

/// Passes when a check found nothing, and stops at its refusal otherwise.
fn pass(found: impl IntoIterator<Item = Finding>) -> Result<(), Stop> {
    let found: Vec<Finding> = found.into_iter().collect();
    if found.is_empty() {
        Ok(())
    } else {
        Err(Stop::Refused(found))
    }
}

/// Runs the checks in their order, then merges and starts the walk; what it
/// prints goes into `landed`.
fn land(
    asked: &Asked,
    context: &Context,
    system: &dyn System,
    landed: &mut Landed,
) -> Result<(), Stop> {
    let file = asked.message.to_string_lossy().into_owned();
    let text = system.read(&asked.message).map_err(|why| {
        ToolFailure::new(
            "xtask",
            &format!("The file `{file}`, the merge's message, cannot be read: {why}"),
            "Write the merge's message to a file outside the checkout, and give its path to `--message`.",
        )
    })?;
    let github = Github::new(system, &context.root);
    let pages = Pages::new(system, &context.root);

    let main = github.main()?;
    pass(checkout::check(system, &context.root, &main, &pages)?)?;
    let pull = github.pull(asked.number)?;
    pass(whose::open(&pull, &pages))?;
    let owners = system
        .read(&context.root.join(held::OWNERS))
        .unwrap_or_default();
    pass(whose::author(&pull, &owners, &pages))?;
    pass(whose::draft(&pull, &pages))?;
    let files = files::changed(&github, system, &context.root, &main, &pull)?;
    pass(whose::signers(&pull, &files))?;
    pass(record::check(&pull, &pages))?;
    pass(green::check(&github, &pull, &pages)?)?;
    pass(current::behind(&pull, github.behind(&pull.head)?, &pages))?;
    pass(current::threads(&pull, &github.threads(pull.number)?))?;
    let commits = github.commits(&pull)?;
    let composed = message::compose(&file, &text, &commits).map_err(Stop::Refused)?;
    landed.notes.extend(composed.notes);
    let ids = (main.as_str(), pull.head.as_str());
    landed.notes.extend(merges::notes(
        &github,
        system,
        &context.root,
        ids,
        &commits,
    )?);

    let bypass = merge::bypass(&pull, &files);
    landed.notes.extend(merge::bypass_note(&pull, bypass));
    match asked.act {
        Act::Check => {
            landed.lines.push(format!("would-merge={}", pull.head));
            Ok(())
        }
        Act::Merge => {
            let commit = merge::squash(&github, &pull, &composed.text, bypass, &pages)?
                .map_err(|refused| Stop::Refused(vec![refused]))?;
            landed.lines.push(format!("merged={commit}"));
            if merge::walked(context, &files) {
                let (line, note) = merge::walk(&github)?;
                landed.lines.push(line);
                landed.notes.push(note);
            }
            Ok(())
        }
    }
}
