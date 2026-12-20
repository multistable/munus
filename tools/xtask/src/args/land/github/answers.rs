// SPDX-License-Identifier: Apache-2.0
//! What each answer of `gh` is read into, and its reader.
//!
//! A reader takes the text that a call printed and gives a value or says, as
//! a sentence, what the text lacks: a field that is missing, a list cut
//! short, text that is no JSON. A field that a check decides by is never
//! filled with a default, since a pull request read as having no file, no
//! thread or no run would pass a check it must not.

use serde_json::Value;

use crate::changed::full_id;

use super::kinds::{Association, Conclusion, Event, State, Status};

/// Holds who opened a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Author {
    /// The account's login, as `gh` gives it: an app's opens with `app/`.
    pub login: String,
    /// Whether the account is an app's.
    pub bot: bool,
}

/// Holds one comment of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comment {
    /// The login of the account that posted it; empty where the account is
    /// gone.
    pub author: String,
    /// What that account is to the repository.
    pub association: Association,
    /// Whether it was edited after it was posted.
    pub edited: bool,
    /// Its text.
    pub body: String,
}

/// Holds what `land` reads of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    /// Its number.
    pub number: u64,
    /// Its title.
    pub title: String,
    /// Its state.
    pub state: State,
    /// Whether it is a draft.
    pub draft: bool,
    /// The branch it merges into.
    pub base: String,
    /// The commit at its head, by its full id.
    pub head: String,
    /// How many files it changes.
    pub changed: u64,
    /// Who opened it.
    pub author: Author,
    /// Its comments, oldest first.
    pub comments: Vec<Comment>,
}

/// Holds one file that a pull request changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changed {
    /// The path, from the root.
    pub path: String,
    /// The path it had before, where the change renames it.
    pub earlier: Option<String>,
}

impl Changed {
    /// Returns the path, and the earlier one where the file was renamed.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.path.as_str()).chain(self.earlier.as_deref())
    }
}

/// Holds one run of a workflow on a commit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// Its id.
    pub id: u64,
    /// The workflow's file, from the root.
    pub path: String,
    /// The event that started it.
    pub event: Event,
    /// Where it stands.
    pub status: Status,
    /// How it ended, once it has.
    pub conclusion: Option<Conclusion>,
    /// When its latest attempt started, as GitHub writes a time.
    pub started: String,
}

/// Holds one job of a run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// Its name.
    pub name: String,
    /// How it ended, once it has.
    pub conclusion: Option<Conclusion>,
}

/// Holds one review thread of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thread {
    /// Whether it is resolved.
    pub resolved: bool,
    /// The file it is on.
    pub path: String,
    /// The line it is on; 1 where GitHub gives none.
    pub line: u32,
}

/// Holds one commit of a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit {
    /// Its full id.
    pub id: String,
    /// Its message.
    pub message: String,
    /// The full id of its tree.
    pub tree: String,
    /// The full id of each of its parents, in order: two or more for a merge.
    pub parents: Vec<String>,
}

/// Returns the text at `key` of `value`.
fn string(value: &Value, key: &str) -> Result<String, String> {
    match value.get(key) {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(_) | None => Err(format!("It holds no text `{key}`.")),
    }
}

/// Returns the text at `key` of `value`, or none where it is `null`.
fn optional(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

/// Returns how the run or the job `value` ended, or none while it has not:
/// GitHub gives `null` until then.
fn conclusion(value: &Value) -> Result<Option<Conclusion>, String> {
    match value.get("conclusion") {
        Some(Value::String(text)) => Ok(Some(Conclusion::read(text))),
        Some(Value::Null) => Ok(None),
        Some(_) | None => Err("It holds no `conclusion`.".to_owned()),
    }
}

/// Reads `text` as one JSON value.
fn one(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| format!("It is not JSON: {error}."))
}

/// Reads `text` as JSON values one after another, each through `read`.
fn each<T>(text: &str, read: impl Fn(&Value) -> Result<T, String>) -> Result<Vec<T>, String> {
    serde_json::Deserializer::from_str(text)
        .into_iter::<Value>()
        .map(|value| read(&value.map_err(|error| format!("It is not JSON: {error}."))?))
        .collect()
}

/// Reads a pull request from what `gh pr view --json` printed.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn pull(text: &str) -> Result<Pull, String> {
    let value = one(text)?;
    let author = value.get("author").ok_or("It holds no `author`.")?;
    let comments = value
        .get("comments")
        .and_then(Value::as_array)
        .ok_or("It holds no list `comments`.")?
        .iter()
        .map(|comment| {
            Ok(Comment {
                author: comment
                    .get("author")
                    .and_then(|author| optional(author, "login"))
                    .unwrap_or_default(),
                association: Association::read(&string(comment, "authorAssociation")?),
                edited: comment
                    .get("includesCreatedEdit")
                    .and_then(Value::as_bool)
                    .ok_or("A comment does not say whether it was edited.")?,
                body: string(comment, "body")?,
            })
        })
        .collect::<Result<Vec<Comment>, String>>()?;
    Ok(Pull {
        number: value
            .get("number")
            .and_then(Value::as_u64)
            .ok_or("It holds no `number`.")?,
        title: string(&value, "title")?,
        state: State::read(&string(&value, "state")?),
        draft: value
            .get("isDraft")
            .and_then(Value::as_bool)
            .ok_or("It does not say whether it is a draft.")?,
        base: string(&value, "baseRefName")?,
        head: Some(string(&value, "headRefOid")?)
            .filter(|id| full_id(id))
            .ok_or("Its head is no commit's full id.")?,
        changed: value
            .get("changedFiles")
            .and_then(Value::as_u64)
            .ok_or("It holds no count `changedFiles`.")?,
        author: Author {
            login: string(author, "login")?,
            bot: author
                .get("is_bot")
                .and_then(Value::as_bool)
                .ok_or("It does not say whether its author is an app.")?,
        },
        comments,
    })
}

/// Reads the files that a pull request changes, one object a line.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn files(text: &str) -> Result<Vec<Changed>, String> {
    each(text, |file| {
        Ok(Changed {
            path: string(file, "filename")?,
            earlier: optional(file, "previous_filename"),
        })
    })
}

/// Reads the runs of a commit, one object a line.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn runs(text: &str) -> Result<Vec<Run>, String> {
    each(text, |run| {
        Ok(Run {
            id: run
                .get("id")
                .and_then(Value::as_u64)
                .ok_or("A run has no `id`.")?,
            path: string(run, "path")?,
            event: Event::read(&string(run, "event")?),
            status: Status::read(&string(run, "status")?),
            conclusion: conclusion(run)?,
            started: string(run, "run_started_at")?,
        })
    })
}

/// Reads the jobs of a run, one object a line.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn jobs(text: &str) -> Result<Vec<Job>, String> {
    each(text, |job| {
        Ok(Job {
            name: string(job, "name")?,
            conclusion: conclusion(job)?,
        })
    })
}

/// Reads the commits of a pull request, one object a line.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn commits(text: &str) -> Result<Vec<Commit>, String> {
    each(text, |commit| {
        let parents = (commit.get("parents").and_then(Value::as_array))
            .ok_or("A commit holds no list `parents`.")?
            .iter()
            .map(|parent| (parent.as_str().map(str::to_owned)).ok_or("A parent is no commit's id."))
            .collect::<Result<_, _>>()?;
        Ok(Commit {
            id: string(commit, "sha")?,
            message: string(commit, "message")?,
            tree: string(commit, "tree")?,
            parents,
        })
    })
}

/// Reads the review threads from what the GraphQL call printed.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence, a list shorter than the
/// count it states among it.
pub fn threads(text: &str) -> Result<Vec<Thread>, String> {
    let value = one(text)?;
    let listed = value
        .pointer("/data/repository/pullRequest/reviewThreads")
        .ok_or("It holds no `reviewThreads`.")?;
    let total = listed
        .get("totalCount")
        .and_then(Value::as_u64)
        .ok_or("It holds no `totalCount`.")?;
    let threads = listed
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("It holds no list `nodes`.")?
        .iter()
        .map(|thread| {
            Ok(Thread {
                resolved: thread
                    .get("isResolved")
                    .and_then(Value::as_bool)
                    .ok_or("A thread does not say whether it is resolved.")?,
                path: string(thread, "path")?,
                line: thread
                    .get("line")
                    .and_then(Value::as_u64)
                    .and_then(|line| u32::try_from(line).ok())
                    .unwrap_or(1),
            })
        })
        .collect::<Result<Vec<Thread>, String>>()?;
    if u64::try_from(threads.len()).ok() == Some(total) {
        Ok(threads)
    } else {
        Err(format!(
            "It lists {} of the pull request's {total} threads.",
            threads.len()
        ))
    }
}

/// Reads the commit that a pull request merged as, or none while it is not
/// merged, from what `gh pr view --json state,mergeCommit` printed.
///
/// # Errors
///
/// Returns what the text lacks, as a sentence.
pub fn merged(text: &str) -> Result<Option<String>, String> {
    let value = one(text)?;
    match State::read(&string(&value, "state")?) {
        State::Merged => {}
        State::Open | State::Closed | State::Unknown(_) => return Ok(None),
    }
    value
        .pointer("/mergeCommit/oid")
        .and_then(Value::as_str)
        .filter(|id| full_id(id))
        .map(|id| Some(id.to_owned()))
        .ok_or_else(|| "It is merged, and names no merge's commit.".to_owned())
}
