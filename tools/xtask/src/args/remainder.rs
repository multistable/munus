// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask remainder READ HEAD`: shows all of the commit `HEAD` that a
//! reader of the commit `READ` has not read. First how `HEAD` differs from
//! git's own merge of `READ` with the `main` that `HEAD` holds, or one line
//! that says it does not; then the message of each commit that `HEAD` holds
//! and neither `READ` nor `main` holds, since `land` gathers trailers from
//! those messages into `main`.
//!
//! It is the read of whoever accepts a head after a read of an earlier
//! commit: what differs is everything in the head that came neither from the
//! commit that was read nor from `main`, the commits added since the read
//! and each part of a merge of `main` that a hand or a tool wrote, in one
//! diff. Where nothing differs and git's own merge met no conflict, the head
//! is the commit that was read with `main` merged in by git alone; where it
//! met one that names no file, the one line says that whoever made the head
//! settled it.
//!
//! `main` is GitHub's answer, as `land`'s check 0 takes it; the `main` the
//! head holds is git's merge base of the head and that commit. Each id the
//! checkout lacks is fetched as `land` fetches one ([`merges::fetched`]).
//! Each id given is peeled to its commit and compared with itself, so the id
//! of a tag is refused. Then plain git merges the commit that was read with
//! that base (`merge-tree --write-tree`, which writes a tree at a conflict
//! too, with its markers), diffs that tree against the head's, and lists the
//! messages (`rev-list`), every call through plain git
//! ([`crate::system::ask_plain`]). The merge and the diff read attributes
//! from that base, a commit of `main`, never from the checkout, which may be
//! the change's own ([`merges::attributes_of`]).
//!
//! It is a read, not a check: it exits 0 whatever it shows, and other than 0
//! only where a tool failed or an id is refused.

use std::path::Path;

use crate::context::Context;
use crate::finding::{Outcome, ToolFailure};
use crate::system::{System, ask_plain};

use super::land::MAIN;
use super::land::github::Github;
use super::land::merges::{self, failed};

/// Holds what the command line asks of `remainder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    /// The full id of the commit that was read.
    pub read: String,
    /// The full id of the head.
    pub head: String,
}

/// Returns the first ten characters of `id`, as the tool's notes name a
/// commit.
fn short(id: &str) -> String {
    id.chars().take(10).collect()
}

/// Returns the lines `remainder` prints, and its outcome: none, or the
/// tool that failed.
#[must_use]
pub fn run(asked: &Asked, context: &Context, system: &dyn System) -> (Vec<String>, Outcome) {
    let shown = || {
        let github = Github::new(system, &context.root);
        let main = github.main()?;
        let ids = [asked.read.as_str(), asked.head.as_str(), main.as_str()];
        merges::fetched(system, &context.root, &github.address()?, &ids)?;
        answer(system, &context.root, &main, (&asked.read, &asked.head))
    };
    match shown() {
        Ok(lines) => (lines, Outcome::default()),
        Err(failure) => (Vec::new(), Outcome::failed(failure)),
    }
}

/// Returns how `head` differs from plain git's own merge of `read` with the
/// `main` it holds, `main` being at `main`, in the repository at `root`: one
/// line where nothing differs, and otherwise a line and the diff; then the
/// messages of the commits `head` holds that neither `read` nor `main` holds,
/// after a line, where there are any.
///
/// # Errors
///
/// Returns the tool's own failure for an id that is no commit's own, and a
/// failure of `git` for a question it did not answer.
pub fn answer(
    system: &dyn System,
    root: &Path,
    main: &str,
    (read, head): (&str, &str),
) -> Result<Vec<String>, ToolFailure> {
    commit(system, root, read)?;
    commit(system, root, head)?;
    let during = "the head was read against git's own merge";
    let base = ask_plain(system, &["merge-base", head, main], root, &[0])
        .map_err(|unanswered| failed(&unanswered, during))?
        .stdout
        .trim()
        .to_owned();
    let own = merges::merged(system, root, &base, (read, &base))
        .map_err(|unanswered| failed(&unanswered, during))?;
    let (from, tree) = (merges::attributes_of(&base), format!("{head}^{{tree}}"));
    let args = [
        from.as_str(),
        "diff-tree",
        "-p",
        "--no-ext-diff",
        "--no-textconv",
        &own.tree,
        &tree,
    ];
    let diff = ask_plain(system, &args, root, &[0])
        .map_err(|unanswered| failed(&unanswered, during))?
        .stdout;
    let merge = format!(
        "git's own merge of `{}` with `{MAIN}` at `{}`",
        short(read),
        short(&base)
    );
    let mut lines = match (diff.trim().is_empty(), own.clean) {
        (true, true) => vec![format!(
            "`{}` is {merge}: nothing in it came from elsewhere.",
            short(head)
        )],
        (true, false) => vec![format!(
            "`{}` is the tree of {merge}, but that merge stops at a conflict that names no file, such as a folder that one side renamed and the other added to: whoever made the head settled it, and it is read before a record names the head.",
            short(head)
        )],
        (false, _) => {
            let mut shown = vec![format!(
                "`{}` differs from {merge}, as follows; each part is read before a record names the head.",
                short(head)
            )];
            shown.extend(diff.lines().map(str::to_owned));
            shown
        }
    };
    let (never_read, never_main) = (format!("^{read}"), format!("^{main}"));
    let args = [
        "rev-list",
        "--reverse",
        "--format=%B",
        head,
        &never_read,
        &never_main,
    ];
    let messages = ask_plain(system, &args, root, &[0])
        .map_err(|unanswered| failed(&unanswered, during))?
        .stdout;
    if !messages.trim().is_empty() {
        lines.push(format!(
            "The message of each commit that `{}` holds and neither `{}` nor `{MAIN}` holds, oldest first, each after its id; `land` gathers their trailers into `{MAIN}`:",
            short(head),
            short(read)
        ));
        lines.extend(messages.trim_end().lines().map(str::to_owned));
    }
    Ok(lines)
}

/// Passes where `id` is a commit's own id, peeled by plain git; refuses the
/// id of a tag, which peels to another, and of any other object.
fn commit(system: &dyn System, root: &Path, id: &str) -> Result<(), ToolFailure> {
    let peel = format!("{id}^{{commit}}");
    let output = ask_plain(
        system,
        &["rev-parse", "--verify", "--quiet", &peel],
        root,
        &[0, 1],
    )
    .map_err(|unanswered| failed(&unanswered, "the ids given were read"))?;
    let peeled = output.stdout.trim();
    if output.code == Some(0) && peeled == id {
        return Ok(());
    }
    let what = if output.code == Some(0) {
        format!(
            "`{id}` is no commit's own id: it peels to the commit `{peeled}`, so it is a tag's."
        )
    } else {
        format!("`{id}` is no commit's id.")
    };
    Err(ToolFailure::new(
        "xtask",
        &what,
        "Give each commit's own full id, which `git rev-parse <name>^{commit}` prints",
    ))
}
