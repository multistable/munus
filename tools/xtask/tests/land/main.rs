// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask land`, end to end through `xtask::run`, over the fake machine
//! of `verify`'s tests: no program starts, so nothing here reaches GitHub
//! and nothing merges. Each check both ways, in the order the command makes
//! them (`checkout`, `whose`, `record`, `green`, `current`, `message`), their
//! order (`order`), the merge, the owners' bypass and GitHub's own refusal
//! (`merge`), the walk (`walk`), a `gh` that fails (`failed`),
//! `doctor --land` (`doctor`), and the merges judged by plain git, with
//! `remainder` (`merges`).
//!
//! What `gh` answers here is what it printed in real runs of the same
//! calls, against a repository on GitHub, cut to the fields `land` reads,
//! with every id, number, login, title and time replaced by a made one: the
//! tree names no pull request, run or commit of its own repository. Each
//! constant says what was recorded and what was made by hand. A test starts
//! from [`landable`], a machine on which the pull request merges, and
//! changes one answer.

#[expect(
    dead_code,
    reason = "the fake machine serves several test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

mod checkout;
mod current;
mod doctor;
mod failed;
mod green;
mod merge;
mod merges;
mod message;
mod order;
mod pages;
mod places;
mod record;
mod repository;
mod walk;
mod whose;

use serde_json::{Value, json};

use fake::{Answer, Fake, exits};

/// The command line that every test runs, but for its options.
const LAND: &str = "land 12 --message /m/message.txt";

/// The commit that `main` is at on GitHub, and the checkout with it.
const MAIN: &str = "1111111111111111111111111111111111111111";

/// The pull request's head.
const HEAD: &str = "2222222222222222222222222222222222222222";

/// The commit that the merge makes.
const MERGE: &str = "3333333333333333333333333333333333333333";

/// The commit of `main` that the branch began at.
const BASE: &str = "6666666666666666666666666666666666666666";

/// The branch's first commit.
const FIRST: &str = "4444444444444444444444444444444444444444";

/// The commit that merges `main` into the branch.
const MERGE_OF_MAIN: &str = "5555555555555555555555555555555555555555";

/// The tree of [`MERGE_OF_MAIN`], as GitHub gives it: the one plain git's own
/// merge of its parents gives, on [`landable`].
const MERGED_TREE: &str = "5ee55ee55ee55ee55ee55ee55ee55ee55ee55ee5";

/// The pull request's title.
const TITLE: &str = "fix(verify): a stage that did not run says why";

/// The code-owners file of the checkout: one owner.
const OWNERS: (&str, &str) = (
    "/r/.github/CODEOWNERS",
    "# The held paths.\n/tools/xtask/ @owner\n/models/ @owner\n",
);

/// The file of the merge's message, outside the checkout, and its text.
const MESSAGE: (&str, &str) = (
    "/m/message.txt",
    "A stage that did not run printed no note, so it read as one that passed.\n\nCo-Authored-By: A Model\n",
);

/// The key of the answer to each call, a part of its command line.
mod key {
    /// The commit of `main`.
    pub const MAIN: &str = "commits/main";
    /// The pull request and its comments.
    pub const VIEW: &str = "gh pr view 12 --json number";
    /// The files it changes.
    pub const FILES: &str = "pulls/12/files";
    /// The runs of its head.
    pub const RUNS: &str = "actions/runs?head_sha=";
    /// How far its head is behind `main`.
    pub const BEHIND: &str = "compare/main...";
    /// Its review threads.
    pub const THREADS: &str = "gh api graphql";
    /// Its commits.
    pub const COMMITS: &str = "pulls/12/commits";
    /// The merge.
    pub const MERGE: &str = "gh pr merge 12";
    /// Whether it merged.
    pub const MERGED: &str = "gh pr view 12 --json state";
    /// The walk.
    pub const WALK: &str = "gh workflow run";
    /// Whether the checkout holds a commit.
    pub const HELD: &str = "cat-file -e";
    /// The fetch of the commits the checkout lacks.
    pub const FETCH: &str = "git fetch";
    /// Whether a commit is in `main`'s history.
    pub const ON_MAIN: &str = "merge-base --is-ancestor";
    /// Plain git's own merge of two commits.
    pub const MERGE_TREE: &str = "merge-tree";
    /// The files in which two trees differ.
    pub const DIFF_TREE: &str = "diff-tree";
}

/// The runs of a head with one green run of each workflow, as the call of
/// [`key::RUNS`] printed them for a pull request's head whose one run of
/// `ci.yml` passed.
const RUNS_GREEN: &str = r#"{"conclusion":"success","event":"pull_request","id":101,"path":".github/workflows/ci.yml","run_started_at":"2026-01-05T10:00:00Z","status":"completed"}
{"conclusion":"success","event":"pull_request","id":100,"path":".github/workflows/semantic.yml","run_started_at":"2026-01-05T10:00:00Z","status":"completed"}
"#;

/// The jobs of a run that passed, as the call for a run's jobs printed
/// them for that green run.
const JOBS_GREEN: &str = r#"{"conclusion":"success","name":"plan"}
{"conclusion":"success","name":"verify"}
{"conclusion":"success","name":"advisories"}
{"conclusion":"success","name":"kept"}
{"conclusion":"skipped","name":"walk"}
{"conclusion":"skipped","name":"rules"}
{"conclusion":"success","name":"ci-ok"}
"#;

/// The files of a change to the tool and to a page, in the shape the call
/// of [`key::FILES`] printed for a pull request of three files.
const FILES: &str = r#"{"filename":"docs/kit.md","previous_filename":null}
{"filename":"tools/xtask/src/stage.rs","previous_filename":null}
"#;

/// No review thread, as the call of [`key::THREADS`] printed it for a pull
/// request with none.
const NO_THREADS: &str =
    r#"{"data":{"repository":{"pullRequest":{"reviewThreads":{"totalCount":0,"nodes":[]}}}}}"#;

/// One commit of the pull request, in the shape the call of
/// [`key::COMMITS`] printed for each: its id, message, tree and parents. The
/// tree of each but a merge is made from its id.
fn commit(sha: &str, message: &str, parents: &[&str]) -> Value {
    let tree: String = (sha.chars().take(1))
        .chain("ee".chars())
        .chain(sha.chars().skip(3))
        .collect();
    json!({"message": message, "parents": parents, "sha": sha, "tree": tree})
}

/// The branch's first commit, with a `Test-Change` trailer.
fn first() -> Value {
    commit(
        FIRST,
        "fix(verify): a stage that did not run says why\n\nIts note was empty.\n\nTest-Change: tools/x/tests/a.rs::a_note_is_empty the note now says why\nCo-Authored-By: A Model\n",
        &[BASE],
    )
}

/// The merge of `main` into the branch, whose message carries a
/// `Test-Change` trailer for what its resolution did, and whose tree is
/// [`MERGED_TREE`].
fn merge_of_main() -> Value {
    json!({
        "message": "Merge `main` into the branch\n\nTest-Change: tools/x/tests/m.rs::two_cases the two sides' cases are one table\nCo-Authored-By: A Model\n",
        "parents": [FIRST, MAIN],
        "sha": MERGE_OF_MAIN,
        "tree": MERGED_TREE,
    })
}

/// The head, a child of `parent`.
fn head(parent: &str) -> Value {
    commit(
        HEAD,
        "fix(verify): the note names the stage\n\nCo-Authored-By: A Model\n",
        &[parent],
    )
}

/// What the call of [`key::COMMITS`] printed of `commits`: one object a line.
fn printed(commits: &[Value]) -> String {
    (commits.iter())
        .map(|commit| [commit.to_string(), "\n".to_owned()].concat())
        .collect()
}

/// The commits of the pull request, oldest first, in the shape the call of
/// [`key::COMMITS`] printed for a pull request of four commits, the second
/// a merge of `main` into the branch, cut to the same fields: here a commit
/// with a `Test-Change` trailer, a merge of `main` whose message carries one
/// for what its resolution did, and the head.
fn commits() -> String {
    printed(&[first(), merge_of_main(), head(MERGE_OF_MAIN)])
}

/// The commits of the same pull request with no merge: its first commit and
/// the head.
fn straight() -> String {
    printed(&[first(), head(FIRST)])
}

/// The merge's message as `land` composes it from [`MESSAGE`] and
/// [`commits`]: the trailers of the pull request's commits, the merge's
/// among them, at the top of the file's last paragraph.
const COMPOSED: &str = "A stage that did not run printed no note, so it read as one that passed.\n\nTest-Change: tools/x/tests/a.rs::a_note_is_empty the note now says why\nTest-Change: tools/x/tests/m.rs::two_cases the two sides' cases are one table\nCo-Authored-By: A Model\n";

/// One comment of the pull request, as [`Viewed`] prints it.
struct Said {
    /// The login of the account that posted it.
    login: &'static str,
    /// What that account is to the repository, as GitHub names it.
    association: &'static str,
    /// Whether it was edited after it was posted.
    edited: bool,
    /// Its text.
    body: String,
}

/// Returns the record of acceptance of `commit`, posted by the owner and
/// never edited, with a body as a record has one.
fn record(commit: &str) -> Said {
    Said {
        login: "owner",
        association: "MEMBER",
        edited: false,
        body: format!(
            "Accepted at `{commit}`, read by an agent that wrote none of it.\n\n| Finding | Answer |\n|---|---|\n"
        ),
    }
}

/// What `gh pr view` printed of a pull request, in the fields `land` asks
/// for: recorded from a merged pull request with its record, from a draft
/// and from Dependabot's (whose author is `app/dependabot`, an app), and
/// cut to what `land` reads of each comment.
struct Viewed {
    /// Its state: `OPEN`, `CLOSED` or `MERGED`.
    state: &'static str,
    /// Whether it is a draft.
    draft: bool,
    /// The branch it merges into.
    base: &'static str,
    /// The commit at its head.
    head: &'static str,
    /// The login of the account that opened it.
    login: &'static str,
    /// Whether that account is an app's.
    bot: bool,
    /// How many files it says it changes.
    changed: u64,
    /// Its comments, oldest first.
    comments: Vec<Said>,
}

impl Default for Viewed {
    /// An open pull request of the owner's, against `main`, ready, of two
    /// files, with a record that names its head.
    fn default() -> Self {
        Self {
            state: "OPEN",
            draft: false,
            base: "main",
            head: HEAD,
            login: "owner",
            bot: false,
            changed: 2,
            comments: vec![record(HEAD)],
        }
    }
}

impl Viewed {
    /// Returns the same pull request as Dependabot's.
    fn dependabot(self) -> Self {
        Self {
            login: "app/dependabot",
            bot: true,
            ..self
        }
    }

    /// Returns what `gh` printed of it.
    fn printed(&self) -> Answer {
        let comments: Vec<_> = self
            .comments
            .iter()
            .map(|said| {
                json!({
                    "author": {"login": said.login},
                    "authorAssociation": said.association,
                    "body": said.body,
                    "includesCreatedEdit": said.edited,
                })
            })
            .collect();
        let printed = json!({
            "author": {"is_bot": self.bot, "login": self.login},
            "baseRefName": self.base,
            "changedFiles": self.changed,
            "comments": comments,
            "headRefOid": self.head,
            "isDraft": self.draft,
            "number": 12,
            "state": self.state,
            "title": TITLE,
        });
        exits(0, &printed.to_string())
    }
}

/// What `gh pr view --json state,mergeCommit` printed of a merged pull
/// request, and of an open one.
fn merged() -> Answer {
    exits(
        0,
        &json!({"mergeCommit": {"oid": MERGE}, "state": "MERGED"}).to_string(),
    )
}

/// What the same call printed of an open pull request.
const NOT_MERGED: &str = r#"{"mergeCommit":null,"state":"OPEN"}"#;

/// A machine on which the pull request 12 merges: the checkout is `main`'s,
/// clean and with no marked file, the owner opened it, a record names its head, `ci-ok` passed
/// there, it is up to date, no thread is open, the message ends as the
/// commits do, and the checkout holds the head, whose one merge of `main`
/// plain git makes.
fn landable() -> Fake {
    Fake::clean()
        .with_file(OWNERS.0, OWNERS.1)
        .with_file(MESSAGE.0, MESSAGE.1)
        .answering("git rev-parse HEAD", exits(0, &format!("{MAIN}\n")))
        .answering("git status --porcelain", exits(0, ""))
        .answering(
            "git ls-files -v",
            exits(0, "H Cargo.toml\nH tools/xtask/src/lib.rs\n"),
        )
        .answering(key::MAIN, exits(0, &format!("{MAIN}\n")))
        .answering(key::VIEW, Viewed::default().printed())
        .answering(key::FILES, exits(0, FILES))
        .answering(key::RUNS, exits(0, RUNS_GREEN))
        .answering("actions/runs/101/jobs", exits(0, JOBS_GREEN))
        .answering(key::BEHIND, exits(0, "0\n"))
        .answering(key::THREADS, exits(0, NO_THREADS))
        .answering(key::COMMITS, exits(0, &commits()))
        .answering(key::HELD, exits(0, ""))
        .answering(&format!("{} {FIRST}", key::ON_MAIN), exits(1, ""))
        .answering(&format!("{} {MAIN}", key::ON_MAIN), exits(0, ""))
        .answering(key::MERGE_TREE, exits(0, &format!("{MERGED_TREE}\n")))
        .answering(key::MERGE, exits(0, ""))
        .answering(key::MERGED, merged())
        .answering(key::WALK, exits(0, ""))
}

/// The one line a refusal prints: `[land] path:line: what — fix: move`.
fn refusal(place: &str, what: &str, the_move: &str) -> String {
    format!("[land] {place}: {what} — fix: {the_move}")
}

/// Every command line the machine was given that starts `git`.
fn git(fake: &Fake) -> Vec<String> {
    fake.lines("git ")
        .into_iter()
        .filter(|line| line.starts_with("git "))
        .collect()
}
