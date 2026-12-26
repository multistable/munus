// SPDX-License-Identifier: Apache-2.0
//! What `restore` says of a plan and of an apply: the result, with the store as the plan's digest
//! names it, and the next actions, the apply's own line among them where every word of it is
//! within the bound of a word.

use std::path::Path;

use serde_json::{Map, Value, json};
use wire::{NextAction, Outcome, RestorePlace, Text};

use super::{BEFORE_APPLY, Copied, PATH, UNKNOWN, planned_of};
use crate::bound::ARGUMENT;
use crate::command::{Ran, digits};
use crate::serve::{Head, Planned, PutBack, Raise, Raised, Standing};
use crate::shell;

/// What the leaf says, of a plan or an apply, of the store kept as `kept` says, at `place`, and
/// `copy`.
pub(super) struct Said<'a> {
    /// Where the settings keep the store, as the result names it.
    pub(super) kept: Where<'a>,
    /// Where the copy is put back, as the digest names it.
    pub(super) place: &'a RestorePlace,
    /// The copy.
    pub(super) copy: &'a Copied<'a>,
}

/// Where the settings keep the store, as a result names it: by its data directory, or by the schema
/// of a store on Postgres.
#[derive(Clone, Copy)]
pub(super) enum Where<'a> {
    /// In this data directory, as the settings name it.
    Directory(&'a Path),
    /// On Postgres, in this schema.
    Postgres(&'a str),
}

impl Where<'_> {
    /// Returns whether a plan offers a backup first of `store`, by what it would lose: in a data
    /// directory where a store stands, and on Postgres, where one always stands, where it holds a
    /// head.
    fn loses(self, store: Option<&Standing>) -> bool {
        match self {
            Self::Directory(_) => store.is_some(),
            Self::Postgres(_) => store.is_some_and(|store| !store.heads.is_empty()),
        }
    }
}

impl Said<'_> {
    /// Returns the plan's result and its next actions: a backup first where the store holds what
    /// the restore would lose, the apply line where every word of it is within the bound, and the
    /// leaf's help.
    pub(super) fn planned(&self, args: Map<String, Value>, planned: &Planned) -> Ran {
        let plan = planned_of(self.place, self.copy, planned.store.as_ref())?;
        let digest = plan.digest()?;
        let mut restore = self.opening(Asked::Plan);
        restore.insert(
            "copy".to_owned(),
            json!({
                "bytes": self.copy.bytes,
                "sha256": digits(&self.copy.sha256),
                "heads": heads(&planned.copy)
            }),
        );
        restore.insert("store".to_owned(), plan.store()?);
        if planned.store.is_some() {
            let lost: Vec<Value> = (planned.lost.iter())
                .map(|lost| json!({ "space": lost.space, "entries": lost.entries }))
                .collect();
            restore.insert("lost".to_owned(), Value::from(lost));
        }
        restore.insert(
            "anchor".to_owned(),
            json!({ "stands": planned.anchored, "raises": raises(&planned.raises) }),
        );
        restore.insert("begins".to_owned(), Value::from(planned.begins));
        restore.insert("before_apply".to_owned(), Value::from(BEFORE_APPLY));
        if !planned.raises.is_empty() {
            restore.insert("unknown".to_owned(), Value::from(UNKNOWN));
        }
        restore.insert("digest".to_owned(), Value::from(digest.as_str()));
        let mut next = Vec::new();
        if self.kept.loses(planned.store.as_ref()) {
            next.push(NextAction::new(
                Text::new("munus backup --help")?,
                Text::new("Keep a copy of the store as it stands first: the restore replaces it")?,
            ));
        }
        if let Some(line) = applying(&args, digest.as_str()) {
            next.push(NextAction::new(
                Text::new(&line)?,
                Text::new(
                    "Restore the copy, if the store and the copy are still as this plan read them",
                )?,
            ));
        }
        next.push(crate::shell::help(PATH)?);
        let result = json!({ "restore": restore });
        Ok((Outcome::Result { args, result }, next))
    }

    /// Returns the apply's result and its next action, the start that records the restore.
    pub(super) fn applied(&self, args: Map<String, Value>, put: &PutBack) -> Ran {
        let after = planned_of(self.place, self.copy, Some(&put.store))?;
        let mut restore = self.opening(Asked::Apply);
        restore.insert("store".to_owned(), after.store()?);
        restore.insert(
            "anchor".to_owned(),
            json!({ "made": put.made, "raised": raises(&put.raised) }),
        );
        if !put.raised.is_empty() {
            restore.insert("unknown".to_owned(), Value::from(UNKNOWN));
        }
        let next = vec![NextAction::new(
            Text::new("munus serve --help")?,
            Text::new("Start the server again as it is run: its start records the restore")?,
        )];
        let result = json!({ "restore": restore });
        Ok((Outcome::Result { args, result }, next))
    }

    /// Returns the first fields of a plan's or an apply's result, `plan` first, as `asked` gives
    /// it: then the storage, the data directory, or on Postgres the host, the port and the database
    /// the restore opens and the schema, and the copy's path.
    fn opening(&self, asked: Asked) -> Map<String, Value> {
        let mut restore = Map::new();
        restore.insert("plan".to_owned(), Value::from(asked == Asked::Plan));
        match self.kept {
            Where::Directory(directory) => {
                restore.insert("storage".to_owned(), Value::from("directory"));
                let data = directory.to_string_lossy().into_owned();
                restore.insert("data".to_owned(), Value::from(data));
            }
            Where::Postgres(schema) => {
                restore.insert("storage".to_owned(), Value::from("postgres"));
                if let RestorePlace::Postgres {
                    host,
                    port,
                    database,
                    ..
                } = self.place
                {
                    restore.insert("host".to_owned(), Value::from(host.as_str()));
                    restore.insert("port".to_owned(), Value::from(port.get()));
                    restore.insert("database".to_owned(), Value::from(database.as_str()));
                }
                restore.insert("schema".to_owned(), Value::from(schema));
            }
        }
        restore.insert("from".to_owned(), Value::from(self.copy.given));
        restore
    }
}

/// Which the result says it is: a plan's, or an apply's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asked {
    /// A plan's.
    Plan,
    /// An apply's.
    Apply,
}

/// Returns the copy's `heads` as the result writes them: each number a text, as the store's.
fn heads(heads: &[Head]) -> Vec<Value> {
    (heads.iter())
        .map(|head| {
            json!({
                "space": head.space,
                "generation": head.generation.to_string(),
                "revision": head.revision.to_string()
            })
        })
        .collect()
}

/// Returns each of `raises` as the result writes it.
fn raises(raises: &[Raise]) -> Vec<Value> {
    (raises.iter())
        .map(|raise| {
            let mut said = Map::new();
            said.insert("space".to_owned(), Value::from(raise.space.as_str()));
            let value = match &raise.value {
                Raised::Generation => "generation",
                Raised::Issued => "issued",
                Raised::Count(kind) => {
                    said.insert("value".to_owned(), Value::from("count"));
                    said.insert("kind".to_owned(), Value::from(kind.as_str()));
                    "count"
                }
            };
            said.insert("value".to_owned(), Value::from(value));
            said.insert("from".to_owned(), Value::from(raise.from));
            said.insert("to".to_owned(), Value::from(raise.to));
            Value::Object(said)
        })
        .collect()
}

/// Returns the plan's own line with `--plan` replaced by `--apply <digest>`, each word quoted as a
/// literal retry quotes it; none where a word passes the bound of a word of the line.
fn applying(args: &Map<String, Value>, digest: &str) -> Option<String> {
    let mut words = vec![PATH.to_owned()];
    for (name, value) in args {
        match value {
            Value::Bool(true) if name == "plan" => {
                words.extend(["--apply".to_owned(), digest.to_owned()]);
            }
            Value::Bool(true) => words.push(format!("--{name}")),
            Value::String(text) => words.extend([format!("--{name}"), text.clone()]),
            Value::Bool(false)
            | Value::Null
            | Value::Number(_)
            | Value::Array(_)
            | Value::Object(_) => {}
        }
    }
    if words.iter().any(|word| word.chars().count() > ARGUMENT) {
        return None;
    }
    Some(shell::line(words))
}
