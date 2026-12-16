// SPDX-License-Identifier: Apache-2.0
//! The lines of §6.7 a server's settings set, its charter's limits, made to stand in the space it
//! serves before it listens ([`Machine::limited`]), each by the owner's own `rule` as the wire
//! carries it, which the plane admits as it admits any, as the roles of the charter are
//! (`speak/charter.rs`).
//!
//! A line of the charter stands where the space holds an owner's clause for it at the bound the
//! settings give, a share compared in its reduced form. A line the space holds at no owner's
//! bound, or at another, gets its `rule`; one it holds so is kept, and nothing is written. Each
//! `rule` is made under the id `charter:<digest>:limit:<line>:<revision>`, the `limit:` keeping a
//! line's id apart from a role's of the same name, and read again, as a role's is, once every
//! `rule` is answered. Each line is read by itself, one read made again where the head moved, so
//! that writers going on elsewhere never stop a start that could make its lines stand; what keeps
//! a named line from standing, the store's failure among it, refuses the start.
//!
//! A line the space holds an owner's bound for that the settings leave out is kept as it stands
//! and named, at its bound, so that the start's log says it. That read tells the log alone, so it
//! never refuses a start: where it cannot be made, the answer says why, and names no line.

use std::collections::BTreeMap;

use kernel::shape::ledger::Name;
use kernel::shape::rules::{Bound, Clause, Layer, Reads, Scope};
use serde_json::Value;
use store::{Anchor, Beside, Ledger};
use wire::{Act, LineValue, Open, Text};

use super::charter::{Change, digits, halted, paired, text};
use super::{Acted, made};
use crate::answer::as_clause;
use crate::converse::{AGAIN, Halt, UNASSERTED, overtaken};
use crate::machine::{CHARTER, Failed, Machine};
use crate::spell;

/// A line as a charter's settings set it: its name in §6.7 and its value, as they write it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// The line's name in §6.7.
    pub name: Text,
    /// Its value, in its form: `20`, `30/1h`, `24h` or `1/2`.
    pub value: Text,
}

/// What a start's limits came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limited {
    /// Every line of the charter stands as it says.
    Stood {
        /// Each line that a `rule` of the start set, in the charter's order.
        changed: Vec<LineChanged>,
        /// Each line the space holds an owner's bound for that the charter leaves out, at that
        /// bound, in §6.7's order: kept as it stands; or why they could not be read, which
        /// refuses nothing, since they only tell the log.
        extra: Extra,
    },
    /// A line could not be made to stand as the charter says.
    Refused {
        /// The line.
        line: Text,
        /// What kept it from standing: the code the plane refused its `rule` with, and the
        /// nearest names where it gives them, or the words the machine stopped with.
        cause: Text,
    },
}

/// The owner's lines a space holds that its charter leaves out, as a start reads them for its
/// log alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Extra {
    /// Each line, at its bound, in §6.7's order.
    Named(Vec<Line>),
    /// They could not be read, as the words say; none is named, since a list read in part would
    /// be wrong.
    Unread(Text),
}

/// A line of the charter that a `rule` of the start made stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineChanged {
    /// The line, at the value the charter sets.
    pub line: Line,
    /// Whether the space held no owner's bound for it, or held another.
    pub change: Change,
    /// The id the `rule` was made under.
    pub id: Text,
}

/// The words of a line that a landed `rule` did not make stand.
const UNMADE: &str = "the line does not stand as the charter says once its `rule` was answered";

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Makes each line that `said` sets stand in the space it serves, as the space's owner, each
    /// by its `rule` among `rules`, the one at its place, as the wire carries it; `digest` is the
    /// charter's. It reads each line the charter sets, makes each `rule` whose line the space
    /// lacks or holds at another bound under the id this module names, reads each again, and
    /// answers what came of it: each line it set, and each owner's line the charter leaves out,
    /// or why those could not be read; or the first line that could not be made to stand, and
    /// why, where none was written but those before it, a failure of its read among it. A charter
    /// that sets no line writes nothing, and refuses nothing.
    ///
    /// # Errors
    ///
    /// A fault, where `digest` is not a charter's, or `rules` are not as many as `said`.
    pub async fn limited(
        &self,
        digest: &str,
        said: &[Line],
        rules: &[Act],
    ) -> Result<Limited, Failed> {
        let digits = digits(digest)?;
        paired(said.len(), rules.len(), "lines")?;
        let owner = text(&self.setting.owner.0.0)?;
        let mut steps = Vec::with_capacity(rules.len());
        for (line, act) in said.iter().zip(rules) {
            if let Err(failed) = made(&self.setting.space, &owner, act) {
                return refused(&line.name, &failed);
            }
            let (held, revision) = match self.line_held(line.name.as_str()).await {
                Ok(held) => held,
                Err(failed) => return refused(&line.name, &failed),
            };
            match held {
                Some(bound) if Some(&bound) == bound_of(line).as_ref() => {}
                Some(_) => steps.push((line, Change::Amended, act, revision)),
                None => steps.push((line, Change::Declared, act, revision)),
            }
        }
        let mut changed = Vec::with_capacity(steps.len());
        for (line, change, act, revision) in steps {
            let id = text(&format!(
                "{CHARTER}{digits}:limit:{}:{revision}",
                line.name.as_str()
            ))?;
            let mut act = act.clone();
            act.id = id.clone();
            match self.act(&owner, &BTreeMap::new(), &act).await {
                Ok(Acted::Receipt(_)) => changed.push(LineChanged {
                    line: line.clone(),
                    change,
                    id,
                }),
                Ok(Acted::Refused { refusal, .. }) => {
                    let code = match refusal.reason() {
                        Open::Known(reason) => reason.name().to_owned(),
                        Open::Unknown(unknown) => unknown.as_str().to_owned(),
                    };
                    return refused_for(&line.name, &with_nearest(code, refusal.details()));
                }
                Err(failed) => return refused(&line.name, &failed),
            }
        }
        for line in said {
            match self.line_held(line.name.as_str()).await {
                Ok((held, _)) if held.is_some() && held == bound_of(line) => {}
                Ok(_) => return refused_for(&line.name, UNMADE),
                Err(failed) => return refused(&line.name, &failed),
            }
        }
        let extra = match self.lines().await {
            Ok(held) => Extra::Named(extras(&held, said)?),
            Err(failed) => Extra::Unread(text(&super::charter::failure(&failed))?),
        };
        Ok(Limited::Stood { changed, extra })
    }

    /// Reads the owner's bound of the line `name` the space holds, where it holds one, and the
    /// revision of the head it read it at: one read, made again where the head moved under it,
    /// as many times as a call is ([`AGAIN`]).
    async fn line_held(&self, name: &str) -> Result<(Option<Bound>, u64), Failed> {
        for _ in 0..AGAIN {
            match self.line_held_at_one_head(name).await {
                Err(Halt::Moved) => {}
                Err(halt) => return Err(halted(halt)),
                Ok(held) => return Ok(held),
            }
        }
        Err(overtaken())
    }

    /// Reads the owner's bound of the line `name` as [`Machine::line_held`] does, halting where the
    /// head moved.
    async fn line_held_at_one_head(&self, name: &str) -> Result<(Option<Bound>, u64), Halt> {
        let now = (self.store.time().await).map_err(|error| Halt::Failed(Failed::Store(error)))?;
        let mut asking = self.asking(&self.setting.owner, &UNASSERTED, now).await?;
        let scope = Scope::Space(self.setting.space.clone());
        let id = spell::clause(&scope, &Name(name.to_owned()))
            .map_err(|refused| Halt::fault(refused.0.to_owned()))?;
        let clause = self.fact(&mut asking, &id).await?.and_then(as_clause);
        let revision = asking.pinned.map_or(0, |(_, head)| head.revision.0);
        let held = clause
            .filter(|clause| clause.layer == Layer::Charter)
            .and_then(owned)
            .map(|(_, bound)| bound);
        Ok((held, revision))
    }

    /// Reads the owner's bound of each line the space holds one for, by the line's name, for the
    /// log alone: at one head, made again where the head moved under it, as many times as a call
    /// is ([`AGAIN`]).
    async fn lines(&self) -> Result<BTreeMap<String, Bound>, Failed> {
        for _ in 0..AGAIN {
            match self.lines_at_one_head().await {
                Err(Halt::Moved) => {}
                Err(halt) => return Err(halted(halt)),
                Ok(lines) => return Ok(lines),
            }
        }
        Err(overtaken())
    }

    /// Reads the owner's lines as [`Machine::lines`] does, at one head, halting where it moved.
    async fn lines_at_one_head(&self) -> Result<BTreeMap<String, Bound>, Halt> {
        let now = (self.store.time().await).map_err(|error| Halt::Failed(Failed::Store(error)))?;
        let mut asking = self.asking(&self.setting.owner, &UNASSERTED, now).await?;
        let scope = Scope::Space(self.setting.space.clone());
        let clauses = self.clauses(&mut asking, &scope).await?;
        Ok((clauses.into_iter())
            .filter(|clause| clause.layer == Layer::Charter)
            .filter_map(owned)
            .collect())
    }
}

/// Returns the line's name and bound that `clause`, an owner's clause, reads, where it reads one.
fn owned(clause: Clause) -> Option<(String, Bound)> {
    match clause.reads {
        Reads::Line(line) => Some((clause.name.0, line.bound)),
        Reads::Nothing => None,
    }
}

/// Returns the kernel's bound of the value `line` sets, where it writes one.
fn bound_of(line: &Line) -> Option<Bound> {
    LineValue::read(line.value.as_str()).and_then(crate::machine::bound)
}

/// Returns the owner's lines `held` that `said` leaves out, each at its bound, in §6.7's order.
fn extras(held: &BTreeMap<String, Bound>, said: &[Line]) -> Result<Vec<Line>, Failed> {
    let named = |name: &str| said.iter().any(|line| line.name.as_str() == name);
    (kernel::rules::guards::names())
        .filter(|name| !named(name))
        .filter_map(|name| held.get(name).map(|bound| (name, bound)))
        .map(|(name, bound)| {
            Ok(Line {
                name: text(name)?,
                value: text(&written(bound))?,
            })
        })
        .collect()
}

/// Returns `bound` written in its form, a length and a window in the largest unit that writes it
/// whole.
#[must_use]
pub fn written(bound: &Bound) -> String {
    let length = |seconds: u64| {
        let (count, unit) = [(86_400, "d"), (3_600, "h"), (60, "m")]
            .into_iter()
            .find(|(unit, _)| seconds.is_multiple_of(*unit))
            .map_or((seconds, "s"), |(unit, word)| (seconds / unit, word));
        format!("{count}{unit}")
    };
    match bound {
        Bound::Count(count) => count.to_string(),
        Bound::PerWindow { count, window } => format!("{count}/{}", length(window.0)),
        Bound::Length(time) => length(time.0),
        Bound::Share(share) => format!("{}/{}", share.parts(), share.of()),
    }
}

/// Returns `code`, and the nearest names a refusal's `details` give, where it gives any.
fn with_nearest(code: String, details: &serde_json::Map<String, Value>) -> String {
    let nearest: Vec<&str> = (details.get("nearest").and_then(Value::as_array))
        .map_or_else(Vec::new, |names| {
            names.iter().filter_map(Value::as_str).collect()
        });
    if nearest.is_empty() {
        code
    } else {
        format!("{code}: the nearest lines are `{}`", nearest.join("`, `"))
    }
}

/// Returns the charter refused at `line` for `cause`.
fn refused_for(line: &Text, cause: &str) -> Result<Limited, Failed> {
    Ok(Limited::Refused {
        line: line.clone(),
        cause: text(cause)?,
    })
}

/// Returns the charter refused at `line` for what the machine failed with as it set it.
fn refused(line: &Text, failed: &Failed) -> Result<Limited, Failed> {
    refused_for(line, &super::charter::failure(failed))
}
