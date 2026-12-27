// SPDX-License-Identifier: Apache-2.0
//! Every start of `gh` that `cargo xtask land` makes, one function a call.
//!
//! Each call runs in the checkout's root, and is told this repository on
//! its start, by [`REPOSITORY`]: the one that `repository` of the root
//! manifest names ([`checkout::repository`]). So `gh`'s own placeholders,
//! `{owner}` and `{repo}`, and its commands on a pull request and on a
//! workflow all go to that repository, whatever the checkout's remotes say
//! and whatever `GH_REPO` the caller's environment holds: in a fork `land`
//! does not land in the fork, and it works with no remote. The host is
//! `gh`'s own choice, which a `GH_HOST` of the caller's still moves, as
//! `change/checkout.rs` says. The tool names no repository: the tree's
//! manifest does. A list of GitHub's REST
//! interface is asked whole, page after page (`--paginate`), and cut by
//! `gh`'s own `--jq` to one object a line, the fields that decide; so a list
//! is read whole or the call fails. What each answer is read into is
//! [`answers`]'s.
//!
//! A `gh` that does not start, a read that exits other than 0, and an answer
//! that is not what the call asks for are each a tool's failure: nothing is
//! known, so nothing merges. The merge alone is not judged by its exit:
//! [`Github::merged`] reads the pull request again, and says whether it
//! merged.

pub mod answers;
pub mod kinds;

pub use answers::{Author, Changed, Comment, Commit, Job, Pull, Run, Thread};
pub use kinds::{Association, Conclusion, Event, State, Status};

use std::path::Path;

use crate::change::checkout;
use crate::changed::full_id;
use crate::ci::WORKFLOW;
use crate::doctor::programs::{self, GH, REPOSITORY};
use crate::finding::ToolFailure;
use crate::system::{Invocation, Output, System};

use super::MAIN;

/// What `gh` cuts a list of changed files to: each path, and a renamed
/// file's earlier path.
const FILES: &str = ".[] | {filename, previous_filename}";

/// What `gh` cuts a commit's runs to.
const RUNS: &str = ".workflow_runs[] | {id, path, event, status, conclusion, run_started_at}";

/// What `gh` cuts a run's jobs to.
const JOBS: &str = ".jobs[] | {name, conclusion}";

/// What `gh` cuts a pull request's commits to: each one's id, message, tree
/// and parents, so that a merge among them is known by GitHub's answer.
const COMMITS: &str =
    ".[] | {sha, message: .commit.message, tree: .commit.tree.sha, parents: [.parents[].sha]}";

/// The fields of a pull request that `land` reads.
const FIELDS: &str =
    "number,title,state,isDraft,baseRefName,headRefOid,changedFiles,author,comments";

/// The review threads of a pull request, by GitHub's GraphQL interface: the
/// REST one does not say whether a thread is resolved.
const THREADS: &str = "query=query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviewThreads(first: 100) { totalCount nodes { isResolved path line } } } } }";

/// Names whether a merge goes through the owners' bypass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bypass {
    /// The rule on `main` judges the merge whole.
    None,
    /// `--admin`: the merge goes through the owners' bypass.
    Owners,
}

/// Reaches GitHub for one checkout.
#[derive(Clone, Copy)]
pub struct Github<'a> {
    system: &'a dyn System,
    root: &'a Path,
}

impl<'a> Github<'a> {
    /// Returns what reaches GitHub from the checkout at `root`.
    #[must_use]
    pub fn new(system: &'a dyn System, root: &'a Path) -> Self {
        Self { system, root }
    }

    /// Starts `gh` with `args`, told this repository, and returns what it
    /// left.
    fn start(&self, args: &[&str]) -> Result<(Invocation, Output), ToolFailure> {
        let repository = checkout::repository(self.system, self.root).ok_or_else(unstated)?;
        let invocation = Invocation::new("gh", args, self.root).with_env(REPOSITORY, &repository);
        let output = self
            .system
            .run(&invocation)
            .map_err(|error| programs::unstarted(&error))?;
        Ok((invocation, output))
    }

    /// Starts a call that only reads, and returns its answer through
    /// `read`; `what` names what is read, for the failure.
    fn read<T>(
        &self,
        args: &[&str],
        what: &str,
        read: impl Fn(&str) -> Result<T, String>,
    ) -> Result<T, ToolFailure> {
        let (asked, output) = self.start(args)?;
        if !output.succeeded() {
            return Err(ToolFailure::new(
                GH,
                &format!(
                    "`{}` failed while {what} was read. It printed: {}",
                    asked.short(),
                    output.last_words()
                ),
                &format!(
                    "Run `{}` in the checkout to read its error, and `gh auth status` to see whether it is signed in",
                    asked.short()
                ),
            ));
        }
        read(&output.stdout).map_err(|why| {
            ToolFailure::new(
                GH,
                &format!(
                    "`{}` answered what cannot be read as {what}. {why}",
                    asked.short()
                ),
                &format!(
                    "Run `{}` in the checkout to read what it prints; `cargo xtask doctor --land` checks that `gh` starts",
                    asked.short()
                ),
            )
        })
    }

    /// Returns this repository's address, as the root `Cargo.toml` states
    /// it: where git fetches the commits that the checkout lacks.
    ///
    /// # Errors
    ///
    /// Returns a failure of the tool's own when the manifest states none.
    pub fn address(&self) -> Result<String, ToolFailure> {
        checkout::address(self.system, self.root).ok_or_else(unstated)
    }

    /// Returns the commit that `main` is at on GitHub.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or prints no commit.
    pub fn main(&self) -> Result<String, ToolFailure> {
        let endpoint = format!("repos/{{owner}}/{{repo}}/commits/{MAIN}");
        self.read(
            &["api", &endpoint, "--jq", ".sha"],
            "the commit of `main`",
            |text| {
                Some(text.trim().to_owned())
                    .filter(|id| full_id(id))
                    .ok_or_else(|| "It printed no commit's id.".to_owned())
            },
        )
    }

    /// Returns the pull request `number`, with its comments.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or its answer is not a
    /// pull request.
    pub fn pull(&self, number: u64) -> Result<Pull, ToolFailure> {
        self.read(
            &["pr", "view", &number.to_string(), "--json", FIELDS],
            "the pull request",
            answers::pull,
        )
    }

    /// Returns every file that `pull` changes, of a pull request that changes
    /// no more than GitHub lists ([`super::files::LISTED`]).
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails, or lists another
    /// number of files than the pull request changes.
    pub fn files(&self, pull: &Pull) -> Result<Vec<Changed>, ToolFailure> {
        let endpoint = format!(
            "repos/{{owner}}/{{repo}}/pulls/{}/files?per_page=100",
            pull.number
        );
        self.read(
            &["api", &endpoint, "--paginate", "--jq", FILES],
            "the files the pull request changes",
            |text| {
                let files = answers::files(text)?;
                if u64::try_from(files.len()).ok() == Some(pull.changed) {
                    Ok(files)
                } else {
                    Err(format!(
                        "It lists {} file(s), and the pull request changes {}.",
                        files.len(),
                        pull.changed
                    ))
                }
            },
        )
    }

    /// Returns every run of a workflow on the commit `head`.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or its answer is not a
    /// list of runs.
    pub fn runs(&self, head: &str) -> Result<Vec<Run>, ToolFailure> {
        let endpoint =
            format!("repos/{{owner}}/{{repo}}/actions/runs?head_sha={head}&per_page=100");
        self.read(
            &["api", &endpoint, "--paginate", "--jq", RUNS],
            "the runs of the head",
            answers::runs,
        )
    }

    /// Returns the jobs of the latest attempt of the run `run`.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or its answer is not a
    /// list of jobs.
    pub fn jobs(&self, run: u64) -> Result<Vec<Job>, ToolFailure> {
        let endpoint =
            format!("repos/{{owner}}/{{repo}}/actions/runs/{run}/jobs?filter=latest&per_page=100");
        self.read(
            &["api", &endpoint, "--paginate", "--jq", JOBS],
            "the jobs of the run",
            answers::jobs,
        )
    }

    /// Returns how many commits of `main` the commit `head` lacks.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or prints no number.
    pub fn behind(&self, head: &str) -> Result<u64, ToolFailure> {
        let endpoint = format!("repos/{{owner}}/{{repo}}/compare/{MAIN}...{head}");
        self.read(
            &["api", &endpoint, "--jq", ".behind_by"],
            "how far the head is behind `main`",
            |text| {
                text.trim()
                    .parse()
                    .map_err(|_| "It printed no number.".to_owned())
            },
        )
    }

    /// Returns every review thread of the pull request `number`.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails, its answer is not the
    /// threads, or the pull request holds more threads than one call lists.
    pub fn threads(&self, number: u64) -> Result<Vec<Thread>, ToolFailure> {
        let number = format!("number={number}");
        let args = [
            "api",
            "graphql",
            "-F",
            "owner={owner}",
            "-F",
            "name={repo}",
            "-F",
            &number,
            "-f",
            THREADS,
        ];
        self.read(&args, "the review threads", answers::threads)
    }

    /// Returns the commits of `pull`, oldest first, which end at its head.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails, or when the list does
    /// not end at the head: GitHub lists 250 commits at most.
    pub fn commits(&self, pull: &Pull) -> Result<Vec<Commit>, ToolFailure> {
        let endpoint = format!(
            "repos/{{owner}}/{{repo}}/pulls/{}/commits?per_page=100",
            pull.number
        );
        self.read(
            &["api", &endpoint, "--paginate", "--jq", COMMITS],
            "the commits of the pull request",
            |text| {
                let commits = answers::commits(text)?;
                if commits.last().is_some_and(|last| last.id == pull.head) {
                    Ok(commits)
                } else {
                    Err(format!(
                        "Its {} commit(s) do not end at the head `{}`: the head moved, or the pull request holds more commits than GitHub lists.",
                        commits.len(),
                        pull.head
                    ))
                }
            },
        )
    }

    /// Asks GitHub to merge `pull` by squash at its head, with `body` as the
    /// message, and returns everything `gh` printed, its lines joined.
    /// Whether it merged is [`Github::merged`]'s to say.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when it does not start.
    pub fn merge(&self, pull: &Pull, body: &str, bypass: Bypass) -> Result<String, ToolFailure> {
        let (number, subject) = (pull.number.to_string(), subject(pull));
        let mut args = vec![
            "pr",
            "merge",
            &number,
            "--squash",
            "--match-head-commit",
            &pull.head,
            "--subject",
            &subject,
            "--body",
            body,
        ];
        match bypass {
            Bypass::None => {}
            Bypass::Owners => args.push("--admin"),
        }
        let (_, output) = self.start(&args)?;
        let said: Vec<&str> = output
            .stderr
            .lines()
            .chain(output.stdout.lines())
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        Ok(said.join(" "))
    }

    /// Returns the commit that the pull request `number` merged as, or none
    /// while it is not merged.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the call fails or its answer is not a
    /// pull request's state.
    pub fn merged(&self, number: u64) -> Result<Option<String>, ToolFailure> {
        self.read(
            &[
                "pr",
                "view",
                &number.to_string(),
                "--json",
                "state,mergeCommit",
            ],
            "the pull request's state after the merge",
            answers::merged,
        )
    }

    /// Starts the walk of the model and the kernel on `main`, a run by hand
    /// of the workflow, and returns what `gh` printed.
    ///
    /// # Errors
    ///
    /// Returns a failure of `gh` when the run did not start.
    pub fn walk(&self) -> Result<String, ToolFailure> {
        let file = WORKFLOW.rsplit('/').next().unwrap_or(WORKFLOW);
        let (asked, output) = self.start(&["workflow", "run", file, "--ref", MAIN])?;
        if output.succeeded() {
            return Ok(format!("{}\n{}", output.stdout, output.stderr));
        }
        Err(ToolFailure::new(
            GH,
            &format!(
                "The walk of the model and the kernel did not start: `{}` printed: {}",
                asked.shown(),
                output.last_words()
            ),
            &format!("Run `{}` in the checkout, and read its run", asked.shown()),
        ))
    }
}

/// Returns the failure of a root manifest that states no repository.
fn unstated() -> ToolFailure {
    ToolFailure::new(
        "xtask",
        "The root `Cargo.toml` states no `repository`, so `land` cannot tell `gh` which repository this is",
        "State `repository` in the root `Cargo.toml`, as an address whose last two parts are the owner and the name.",
    )
}

/// Returns the subject of the merge's commit: the pull request's title and
/// its number.
#[must_use]
pub fn subject(pull: &Pull) -> String {
    format!("{} (#{})", pull.title, pull.number)
}
