// SPDX-License-Identifier: Apache-2.0
//! The merges of a pull request, judged by plain git: `CONTRIBUTING.md`'s
//! sixth step counts a merge of `main` as no writing of the change where
//! git's own merge makes it, with no merge driver or setting of the
//! machine's, and `land` says of each merge it does not make where it
//! differs.
//!
//! For each commit that GitHub lists of the pull request with more than one
//! parent, by GitHub's own answer:
//!
//! - with more than two parents, a note: no merge of `main` has three;
//! - with neither parent in `main`'s history, a note: it merges no commit of
//!   `main`;
//! - otherwise plain git merges its two parents (`merge-tree --write-tree`,
//!   which writes a tree at a conflict too, with its markers). Where it
//!   merges them with no conflict, exiting 0, and its tree is the merge's
//!   own, git made the merge, and there is no note. Otherwise the note names
//!   the files in which the two trees differ, whether a hand resolved a
//!   conflict, a driver of the machine's did, or a clean merge carries a
//!   change of its own; and a conflict whose tree is the merge's is noted
//!   all the same, since a conflict can name no file, as a folder that one
//!   side renamed and the other added to does.
//!
//! Each is a note and never a refusal: `land` cannot know who resolved what,
//! nor who read it. The record at the head answers for that, and the note
//! puts the fact in front of whoever lands.
//!
//! Every call that judges goes through plain git ([`ask_plain`]), and
//! `merge-tree` and `diff-tree` read attributes from the tree of the commit
//! of `main` they judge against (`--attr-source`), never from the
//! checkout's, which may be the change's own: a `.gitattributes` that the
//! change adds decides nothing, neither a `merge=union` that joins a
//! conflict nor a `-diff` that hides a difference. The checkout's own
//! `.git/info/attributes` stays in force (`system/git.rs`). git gives
//! the objects alone: where the pull request holds a merge and the checkout
//! lacks its head, one fetch from the repository's own address brings the
//! head with every commit under it, and writes no ref, no `FETCH_HEAD` and
//! no maintenance; the fetch keeps the user's settings, by which it reaches
//! GitHub. A fetch or a judging call that does not answer is `git`'s
//! failure, and nothing merges.

use std::path::Path;

use crate::finding::ToolFailure;
use crate::system::{Invocation, System, Unanswered, ask_git, ask_plain};

use super::MAIN;
use super::github::{Commit, Github};

/// Returns the first ten characters of `id`, as `land`'s notes name a
/// commit.
fn short(id: &str) -> String {
    id.chars().take(10).collect()
}

/// Returns the notes of the merges among `commits` that plain git does not
/// make, oldest first, once the checkout holds `head`; none where the pull
/// request holds no merge, and then git is not asked.
///
/// # Errors
///
/// Returns a failure of `git` when the fetch or a judging call does not
/// answer, and the tool's own when the root manifest states no repository.
pub fn notes(
    github: &Github<'_>,
    system: &dyn System,
    root: &Path,
    (main, head): (&str, &str),
    commits: &[Commit],
) -> Result<Vec<String>, ToolFailure> {
    let merges: Vec<&Commit> = (commits.iter())
        .filter(|commit| commit.parents.len() > 1)
        .collect();
    if merges.is_empty() {
        return Ok(Vec::new());
    }
    fetched(system, root, &github.address()?, &[head])?;
    let mut notes = Vec::new();
    for merge in merges {
        notes.extend(judged(system, root, main, merge, head)?);
    }
    Ok(notes)
}

/// Fetches into the checkout at `root`, from `address`, each of `ids` that
/// it lacks, with no ref, no `FETCH_HEAD`, no tag and no maintenance.
///
/// # Errors
///
/// Returns a failure of `git` when git cannot say whether the checkout holds
/// an id, or the fetch does not answer.
pub fn fetched(
    system: &dyn System,
    root: &Path,
    address: &str,
    ids: &[&str],
) -> Result<(), ToolFailure> {
    let mut lacked = Vec::new();
    for id in ids {
        let held = ask_plain(system, &["cat-file", "-e", id], root, &[0, 1])
            .map_err(|unanswered| failed(&unanswered, "the checkout's commits were read"))?;
        if held.code != Some(0) {
            lacked.push(*id);
        }
    }
    if lacked.is_empty() {
        return Ok(());
    }
    let mut args = vec![
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-write-fetch-head",
        "--no-auto-maintenance",
        address,
    ];
    args.extend(lacked);
    ask_git(system, &args, root)
        .map(|_| ())
        .map_err(|unanswered| failed(&unanswered, "the pull request's commits were fetched"))
}

/// Returns the note of `merge` where plain git does not make it, and none
/// where it does.
fn judged(
    system: &dyn System,
    root: &Path,
    main: &str,
    merge: &Commit,
    head: &str,
) -> Result<Option<String>, ToolFailure> {
    let commit = short(&merge.id);
    let during = format!("the merge `{commit}` was judged");
    let [one, other] = merge.parents.as_slice() else {
        return Ok(Some(format!(
            "The commit `{commit}` has {} parents, and a merge of `{MAIN}` has two, so git's own merge is not asked of it. It is read as a change of its own before a record names the head; {}",
            merge.parents.len(),
            whole(head)
        )));
    };
    let on_main = |parent: &str| {
        ask_plain(
            system,
            &["merge-base", "--is-ancestor", parent, main],
            root,
            &[0, 1],
        )
        .map(|output| output.code == Some(0))
        .map_err(|unanswered| failed(&unanswered, &during))
    };
    let source = if on_main(one)? {
        one
    } else if on_main(other)? {
        other
    } else {
        return Ok(Some(format!(
            "The commit `{commit}` merges no commit of `{MAIN}`: neither of its parents is in `{MAIN}`'s history, so git's own merge is not asked of it. It is read as a change of its own before a record names the head; {}",
            whole(head)
        )));
    };
    let judged = differing(system, root, source, (one, other), &merge.tree)
        .map_err(|unanswered| failed(&unanswered, &during))?;
    let opening = format!(
        "The commit `{commit}` merges `{MAIN}` into the branch, and git's own merge of its parents, with no driver or setting of the machine's,"
    );
    let named: Vec<String> = (judged.files.iter())
        .map(|file| format!("`{file}`"))
        .collect();
    Ok(match (judged.clean, named.is_empty()) {
        (true, true) => None,
        (false, true) => Some(format!(
            "{opening} stops at a conflict that names no file, such as a folder that one side renamed and the other added to, and gives its tree all the same: whoever made the merge settled that conflict, and it is read before a record names the head; {}",
            whole(head)
        )),
        (_, false) => Some(format!(
            "{opening} does not give its tree: it differs in {}. That part was written by a hand or a tool, and is read before a record names the head; {}",
            named.join(", "),
            whole(head)
        )),
    })
}

/// Returns the clause that names the command which shows a head whole
/// against what was read.
fn whole(head: &str) -> String {
    format!(
        "`cargo xtask remainder <the commit that was read> {head}` shows it with all else added since the read."
    )
}

/// Returns the option by which git reads attributes from the tree of
/// `source`, a commit of `main`, and never from the checkout's tree, which
/// may be the change's own.
#[must_use]
pub fn attributes_of(source: &str) -> String {
    format!("--attr-source={source}")
}

/// Holds plain git's own merge of two commits: the tree it writes, at a
/// conflict too with its markers, and whether it merged them with none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    /// The id of the tree it writes.
    pub tree: String,
    /// Whether it exited 0: a merge is clean only so.
    pub clean: bool,
}

/// Returns plain git's own merge of `one` and `other` in the repository at
/// `root`, its attributes read from `source`, a commit of `main`.
///
/// # Errors
///
/// Returns the question when git exits other than 0 or 1, or prints no
/// tree.
pub fn merged(
    system: &dyn System,
    root: &Path,
    source: &str,
    (one, other): (&str, &str),
) -> Result<Merged, Unanswered> {
    let from = attributes_of(source);
    let args = [
        from.as_str(),
        "merge-tree",
        "--write-tree",
        "--no-messages",
        one,
        other,
    ];
    let output = ask_plain(system, &args, root, &[0, 1])?;
    match output.stdout.lines().next().map(str::trim) {
        Some(tree) if !tree.is_empty() => Ok(Merged {
            tree: tree.to_owned(),
            clean: output.code == Some(0),
        }),
        Some(_) | None => Err(Unanswered {
            asked: Invocation::plain(&args, root, &[]).args,
            left: Ok(output),
        }),
    }
}

/// Holds how plain git's own merge of a merge's parents stands to the
/// merge's tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Judged {
    /// Whether plain git merged the parents with no conflict.
    pub clean: bool,
    /// Each file in which its tree differs from the merge's, in git's order.
    pub files: Vec<String>,
}

/// Returns how plain git's own merge of `one` and `other`, its attributes
/// read from `source`, a commit of `main`, stands to `tree`: whether it is
/// clean, and each file in which its tree differs.
///
/// # Errors
///
/// Returns the question that git did not answer.
pub fn differing(
    system: &dyn System,
    root: &Path,
    source: &str,
    parents: (&str, &str),
    tree: &str,
) -> Result<Judged, Unanswered> {
    let own = merged(system, root, source, parents)?;
    if own.tree == tree {
        return Ok(Judged {
            clean: own.clean,
            files: Vec::new(),
        });
    }
    let from = attributes_of(source);
    let args = [
        from.as_str(),
        "diff-tree",
        "-r",
        "--name-only",
        "--no-renames",
        "-z",
        &own.tree,
        tree,
    ];
    let output = ask_plain(system, &args, root, &[0])?;
    let files = (output.stdout.split('\0'))
        .filter(|file| !file.is_empty())
        .map(str::to_owned)
        .collect();
    Ok(Judged {
        clean: own.clean,
        files,
    })
}

/// Returns git's failure for a question that it did not answer while
/// `during` happened, a clause such as "the merge `ab12` was judged".
#[must_use]
pub fn failed(unanswered: &Unanswered, during: &str) -> ToolFailure {
    let run = format!(
        "Run `{}` in the checkout to read its error",
        unanswered.shown()
    );
    let fix = if unanswered.command() == "merge-tree" {
        format!("{run}; plain git's judging, with `--attr-source`, needs git 2.41 or later")
    } else {
        run
    };
    ToolFailure::new("git", &unanswered.sentence(during), &fix)
}
