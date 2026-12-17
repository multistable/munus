// SPDX-License-Identifier: Apache-2.0
//! What an act states, as the wire's `declared` carries it, read as the kernel's `Stated`: each
//! value it states, in the act's own order, then each pair of a name and its value, in the order of
//! the names, each name once (§1.1). A fact the act names is the pair of its kind and its id, as
//! `["task","t1"]`; a time is the ledger's, in seconds, as a whole number in a string, and so is an
//! incarnation. A take of a seat of a role matched by `prefix` covers that seat and every seat
//! under its point (§3.1): one registration, so, covers every key under it.
//!
//! The forms the machine reads, one for each act of the first fleet's journeys:
//!
//! | Act | Its values | Its pairs |
//! |---|---|---|
//! | `rule` | the role it declares; or none | `eligible`, which is `any` or the list of the principals it admits, `lease`, which is `none`, `match`, which is `exact` or `prefix`, and `scope`, which is `key`, each where it states one; or `limit` alone, a list of pairs of a line of §6.7 and its value |
//! | `take` | the seat it takes; or none | `incarnation`, where it states one; or `task` |
//! | `send`, which carries its content | the seat it is to | `about`, the pair of `task` or `message` and its id, `context`, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `joins`, which is `true`, and `reply_by`, these two beside a task alone, and `turn`, each where it states one |
//! | `answer` | none | `task` |
//! | `attend` | the turn it ends | none |
//! | `cancel` | none | `task` |
//! | `release` | none | `hold`, or `task` |
//! | `report` | `completion`, where it is one | `task` |
//! | `refuse` | none | `reason`, where it gives one, and `task` |
//!
//! Any other act, and any other form of these, stops as not built, naming the form it reads. A
//! send asks for a wake by the act's `wake`, which is no field it declares (§8.4, rule 7); any
//! other act that asks for one stops as not built.
//!
//! The wire publishes these forms, in the description of an act's `declared` and as its
//! `ACT_FORMS`, with examples of each and of forms the machine does not read; the machine's tests
//! hold this table to it, word for word.

use kernel::acts::rule::Rule;
use kernel::acts::{Answering, Canceling, Releasing, Stated, Taking};
use kernel::saying::on::{Refuse, Report};
use kernel::saying::parent::Said as Turned;
use kernel::saying::send::{Addressed, Send, Topic};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Digest, Generation, Id, Name, Space, Time};
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Eligible, Match, Seat};
use serde_json::Value;
use wire::{Act, ActName, Natural, Open, Text};

use crate::machine::Failed;

mod line;

use line::limit;

/// What reads one act's `declared`, and the form it reads, in words.
type Reading = (
    ActName,
    &'static str,
    fn(&Said<'_>) -> Result<Stated, Failed>,
);

/// Each act the machine reads from the wire, with its form and what reads it.
const READ: [Reading; 9] = [
    (
        ActName::Rule,
        "the role it declares, then `eligible`, which is `any` or the list of the principals it admits, `lease`, which is `none`, `match`, which is `exact` or `prefix`, and `scope`, which is `key`, each where it states one; or the pair `limit` alone, a list of pairs of a line of §6.7 and its value, a text in the line's form, in the order the owner sets them",
        rule,
    ),
    (
        ActName::Take,
        "the seat it takes, then `incarnation`, the live one a replica presents, where it states one; or the pair `task` alone",
        take,
    ),
    (
        ActName::Send,
        "the seat it is to, then `about`, the pair of `task` or `message` and its id, `context`, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `joins`, which is `true`, and `reply_by`, these two beside a task alone, and `turn`, each where it states one, and carries its content",
        send,
    ),
    (ActName::Answer, "the pair `task` alone", answer),
    (ActName::Attend, "the turn it ends alone", attend),
    (ActName::Cancel, "the pair `task` alone", cancel),
    (ActName::Release, "the pair `hold` or `task` alone", release),
    (
        ActName::Report,
        "`completion`, where it is one, then the pair `task`",
        report,
    ),
    (
        ActName::Refuse,
        "`reason`, where it gives one, then `task`",
        refuse,
    ),
];

/// What an act's `declared` states, read: its values, in the act's own order, then its pairs, by
/// name, with the act's space, its content, and the form the act is read in, for a stop.
pub(super) struct Said<'a> {
    /// The space the act is made in.
    space: &'a Space,
    /// The act's word.
    word: &'a str,
    /// The form the act is read in, in words.
    form: &'static str,
    /// Each value it states, in its order.
    values: Vec<&'a str>,
    /// Each pair of a name and its value, in the order of the names.
    pairs: Vec<(&'a str, &'a Value)>,
    /// The act's content, where it has one.
    content: Option<&'a wire::Content>,
    /// Whether it asks for a wake, which only a send does (§8.4, rule 7).
    wake: bool,
}

/// Returns what `act`, made in `space`, states, as the kernel's `Stated`.
///
/// # Errors
///
/// Not built, naming what the machine reads, for an act this version does not know, one it does
/// not read from the wire, and a form of one it reads that it does not; in the wire's words, for a
/// send whose content has no digest, which no line carries (`speak/malformed.rs`).
pub(super) fn stated(space: &Space, act: &Act) -> Result<Stated, Failed> {
    let word = match &act.act {
        Open::Known(word) => *word,
        Open::Unknown(text) => {
            return Err(Failed::NotBuilt(format!(
                "the act `{}` is no act of the wire's version the machine reads",
                text.as_str()
            )));
        }
    };
    let named = name_of(word);
    if act.wake && word != ActName::Send {
        return Err(Failed::NotBuilt(format!(
            "a wake asked by a `{named}`, where only a send asks for one (§8.4, rule 7)"
        )));
    }
    let Some((_, form, read)) = READ.iter().find(|(known, _, _)| *known == word) else {
        return Err(Failed::NotBuilt(format!(
            "the machine reads no `{named}` from the wire; it reads {}",
            read_words()
        )));
    };
    read(&Said::read(space, &named, form, act)?)
}

/// Returns the act's word, as the wire spells it.
fn name_of(word: ActName) -> String {
    match serde_json::to_value(word) {
        Ok(Value::String(name)) => name,
        Ok(_) | Err(_) => format!("{word:?}"),
    }
}

/// Returns the words of every act the machine reads, in the order of `READ`.
fn read_words() -> String {
    let names: Vec<String> = READ
        .iter()
        .map(|(word, _, _)| format!("`{}`", name_of(*word)))
        .collect();
    names.join(", ")
}

impl<'a> Said<'a> {
    /// Reads `act`'s `declared`: its values, then its pairs, each name once and in order.
    fn read(
        space: &'a Space,
        word: &'a str,
        form: &'static str,
        act: &'a Act,
    ) -> Result<Self, Failed> {
        let mut said = Self {
            space,
            word,
            form,
            values: Vec::new(),
            pairs: Vec::new(),
            content: act.content.as_ref(),
            wake: act.wake,
        };
        for stated in &act.declared {
            match stated {
                Value::String(value) if said.pairs.is_empty() => said.values.push(value),
                Value::Array(pair) => match pair.as_slice() {
                    [Value::String(name), value]
                        if said
                            .pairs
                            .last()
                            .is_none_or(|(last, _)| *last < name.as_str()) =>
                    {
                        said.pairs.push((name, value));
                    }
                    _ => return Err(said.unread()),
                },
                Value::String(_)
                | Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::Object(_) => return Err(said.unread()),
            }
        }
        Ok(said)
    }

    /// Returns the stop of a form the machine does not read, naming the one it reads.
    fn unread(&self) -> Failed {
        Failed::NotBuilt(format!(
            "the machine reads a `{}` that states {}, each value before the pairs and the pairs in the order of their names; it reads no other form",
            self.word, self.form
        ))
    }

    /// Returns its values, where it states as many as `count` allows and no pair but those
    /// `names` lists; else the stop of a form the machine does not read.
    fn shaped(
        &self,
        count: std::ops::RangeInclusive<usize>,
        names: &[&str],
    ) -> Result<&[&'a str], Failed> {
        let listed = (self.pairs.iter()).all(|(name, _)| names.contains(name));
        if count.contains(&self.values.len()) && listed {
            Ok(&self.values)
        } else {
            Err(self.unread())
        }
    }

    /// Returns the value of the pair `name`, where it states one.
    fn value(&self, name: &str) -> Option<&'a Value> {
        (self.pairs.iter())
            .find(|(named, _)| *named == name)
            .map(|(_, value)| *value)
    }

    /// Returns the text of the pair `name`, where it states one; a value that is not a text is a
    /// form the machine does not read.
    fn text(&self, name: &str) -> Result<Option<&'a str>, Failed> {
        match self.value(name) {
            None => Ok(None),
            Some(Value::String(text)) => Ok(Some(text)),
            Some(_) => Err(self.unread()),
        }
    }

    /// Returns the id of the fact the pair `kind` names, which it states.
    fn fact(&self, kind: &str) -> Result<Id, Failed> {
        self.text(kind)?
            .map(|id| Id(id.to_owned()))
            .ok_or_else(|| self.unread())
    }

    /// Returns the whole number of the pair `name`, in a string, where it states one.
    fn whole(&self, name: &str) -> Result<Option<u64>, Failed> {
        match self.value(name) {
            None => Ok(None),
            Some(value) => serde_json::from_value::<Natural>(value.clone())
                .map(|natural| Some(natural.get()))
                .map_err(|_| self.unread()),
        }
    }

    /// Returns the time of the pair `name`, the ledger's in seconds, where it states one.
    fn time(&self, name: &str) -> Result<Option<Time>, Failed> {
        Ok(self.whole(name)?.map(Time))
    }
}

/// Returns the seat `text` names in `space`, written `<role>/<key>`.
///
/// # Errors
///
/// Not built, where the text is not written so.
pub(super) fn seat(space: &Space, text: &Text) -> Result<Seat, Failed> {
    match text.as_str().split_once('/') {
        Some((role, point)) if !role.is_empty() && !point.is_empty() => Ok(Seat {
            space: space.clone(),
            role: Name(role.to_owned()),
            point: Name(point.to_owned()),
        }),
        Some(_) | None => Err(Failed::NotBuilt(format!(
            "a seat is written `<role>/<key>`, which `{}` is not",
            text.as_str()
        ))),
    }
}

/// Reads the seat a value names, as [`seat`] does.
fn seat_of(said: &Said<'_>, value: &str) -> Result<Seat, Failed> {
    Text::new(value)
        .map_err(|_| said.unread())
        .and_then(|text| seat(said.space, &text))
}

/// Returns the principals `named` lists, in its order, each a text; any other value is a form the
/// machine does not read.
fn principals(said: &Said<'_>, named: &[Value]) -> Result<Vec<Principal>, Failed> {
    (named.iter())
        .map(|principal| {
            (principal.as_str())
                .filter(|name| Text::new(name).is_ok())
                .map(|name| Principal(Name(name.to_owned())))
                .ok_or_else(|| said.unread())
        })
        .collect()
}

/// Reads a `rule`: the owner's declaration of a role, an agent's where its scope is `key`, open to
/// every principal where it says `any`, or to the principals it lists alone, with no lease where
/// it says `none`, whose regions match by `prefix` where it says so (§3.1, §3.2).
fn rule(said: &Said<'_>) -> Result<Stated, Failed> {
    if let ([], [("limit", lines)]) = (said.values.as_slice(), said.pairs.as_slice()) {
        return limit(said, lines);
    }
    let [role] = said.shaped(1..=1, &["eligible", "lease", "match", "scope"])? else {
        return Err(said.unread());
    };
    let eligible = match said.value("eligible") {
        None => None,
        Some(Value::String(word)) if word == "any" => Some(Eligible::Any),
        Some(Value::Array(named)) if !named.is_empty() => {
            Some(Eligible::Principals(principals(said, named)?))
        }
        Some(_) => return Err(said.unread()),
    };
    match said.text("lease")? {
        None | Some("none") => {}
        Some(_) => return Err(said.unread()),
    }
    let matching = match said.text("match")? {
        None => None,
        Some("exact") => Some(Match::Exact),
        Some("prefix") => Some(Match::Prefix),
        Some(_) => return Err(said.unread()),
    };
    let keys = match said.text("scope")? {
        None => None,
        Some("key") => Some(true),
        Some(_) => return Err(said.unread()),
    };
    Ok(Stated::Rule(Rule::Role {
        name: Name((*role).to_owned()),
        declaration: Declaration {
            keys,
            eligible,
            places: None,
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching,
            keepalive: None,
        },
    }))
}

/// Reads a `take`: of a seat, by its address, presenting the incarnation `incarnation` names
/// where it states one, as a replica joins the live one (§3.3); or of a task, by the pair `task`.
fn take(said: &Said<'_>) -> Result<Stated, Failed> {
    match said.shaped(0..=1, &["incarnation", "task"])? {
        [seat] if said.text("task")?.is_none() => Ok(Stated::Take(Taking::Seat(Take {
            seat: seat_of(said, seat)?,
            incarnation: said.whole("incarnation")?.map(Generation),
        }))),
        [] if said.pairs.len() == 1 => Ok(Stated::Take(Taking::Task(said.fact("task")?))),
        _ => Err(said.unread()),
    }
}

/// Reads what a `send` is about (§4.3): a task or a message, by the pair of its kind and its id; and
/// with `joins`, a task it may only join, which only `true` says, so that one meaning has one form.
fn topic(said: &Said<'_>) -> Result<Option<Topic>, Failed> {
    let joins = match said.value("joins") {
        None => false,
        Some(Value::Bool(true)) => true,
        Some(_) => return Err(said.unread()),
    };
    let named = match said.value("about") {
        None if joins => return Err(said.unread()),
        None => return Ok(None),
        Some(named) => named.as_array().map(Vec::as_slice),
    };
    let Some([Value::String(kind), Value::String(id)]) = named else {
        return Err(said.unread());
    };
    let id = Id(id.clone());
    match (kind.as_str(), joins) {
        ("task", true) => Ok(Some(Topic::Joins(id))),
        ("task", false) => Ok(Some(Topic::Task(id))),
        ("message", false) => Ok(Some(Topic::Message(id))),
        _ => Err(said.unread()),
    }
}

/// Reads the name a `send` gives its conversation, of [`Act::CONTEXT`] characters at most.
fn context(said: &Said<'_>) -> Result<Option<Name>, Failed> {
    match said.text("context")? {
        None => Ok(None),
        Some(name) if (1..=Act::CONTEXT).contains(&name.chars().count()) => {
            Ok(Some(Name(name.to_owned())))
        }
        Some(_) => Err(said.unread()),
    }
}

/// Reads a `send` to one seat: the digest of its content, which it carries, what it is about, the
/// name it gives its conversation, the deadline, the time to reply by and the turn it states. What
/// one part leaves no meaning to is no form it reads, so that nothing a sender states is dropped
/// unsaid: a name for the conversation beside a fact, whose thread it is in; a deadline on a send
/// that only joins, which opens nothing to end; a time to reply by on one that joins no task.
fn send(said: &Said<'_>) -> Result<Stated, Failed> {
    let pairs = ["about", "context", "deadline", "joins", "reply_by", "turn"];
    let [to] = said.shaped(1..=1, &pairs)? else {
        return Err(said.unread());
    };
    let (about, conversation) = (topic(said)?, context(said)?);
    let (deadline, reply_by) = (said.time("deadline")?, said.time("reply_by")?);
    let meant = match &about {
        None => reply_by.is_none(),
        Some(Topic::Joins(_)) => conversation.is_none() && deadline.is_none(),
        Some(Topic::Task(_)) => conversation.is_none(),
        Some(Topic::Fact(_) | Topic::Message(_)) => conversation.is_none() && reply_by.is_none(),
    };
    if !meant {
        return Err(said.unread());
    }
    let Some(content) = said.content else {
        return Err(said.unread());
    };
    let digest = (content.digest()).map_err(|error| Failed::NotBuilt(error.to_string()))?;
    let turn = said.text("turn")?.map(|turn| match turn {
        "none" => Turned::None,
        named => Turned::Turn(Name(named.to_owned())),
    });
    Ok(Stated::Send(Send {
        to: Addressed::Seat(seat_of(said, to)?),
        content: Digest(digest.as_str().to_owned()),
        deadline,
        expires: None,
        budget: Vec::new(),
        turn,
        parent: None,
        about,
        context: conversation,
        reply_by,
        copies: 1,
        set: None,
        wake: said.wake,
    }))
}

/// Reads an `answer` of a task.
fn answer(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["task"])?;
    Ok(Stated::Answer(Answering::Task(said.fact("task")?)))
}

/// Reads an `attend`, naming the turn it ends.
fn attend(said: &Said<'_>) -> Result<Stated, Failed> {
    let [turn] = said.shaped(1..=1, &[])? else {
        return Err(said.unread());
    };
    Ok(Stated::Attend(Name((*turn).to_owned())))
}

/// Reads a `cancel` of a task.
fn cancel(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["task"])?;
    Ok(Stated::Cancel(Canceling::Task(said.fact("task")?)))
}

/// Reads a `release`: of a hold, or of a task, each by its id.
fn release(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["hold", "task"])?;
    match (said.text("hold")?, said.text("task")?) {
        (Some(hold), None) => Ok(Stated::Release(Releasing::Hold(Release {
            hold: Id(hold.to_owned()),
        }))),
        (None, Some(task)) => Ok(Stated::Release(Releasing::Task(Id(task.to_owned())))),
        (Some(_), Some(_)) | (None, None) => Err(said.unread()),
    }
}

/// Reads a `report` on a task, of kind `completion` where it states it.
fn report(said: &Said<'_>) -> Result<Stated, Failed> {
    let completion = match said.shaped(0..=1, &["task"])? {
        [] => false,
        ["completion"] => true,
        _ => return Err(said.unread()),
    };
    Ok(Stated::Report(Report {
        task: said.fact("task")?,
        completion,
    }))
}

/// Reads a `refuse` of a task, with the reason it gives, where it gives one.
fn refuse(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["reason", "task"])?;
    Ok(Stated::Refuse(Refuse {
        task: said.fact("task")?,
        reason: said.text("reason")?.map(|reason| Name(reason.to_owned())),
    }))
}
