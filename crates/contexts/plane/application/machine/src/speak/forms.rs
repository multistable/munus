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
//! | `send`, which carries its content | the seat it is to; or, in its place, the list of the seats of a selection | `about`, the pair of `task` or `message` and its id, `context`, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `expires`, beside `plan` alone, `joins`, which is `true`, beside a task alone, `parent`, the pair of `task` and its id, the one of the tasks its turn fetched that the send is for, as `["parent",["task","task-7"]]`, never beside `joins`, `plan`, which is `true`, `reply_by`, beside a task alone, and `turn`, each where it states one |
//! | `apply`, which carries no content | none | `plan`, the digest of a plan of its author's own |
//! | `answer` | none | `task` |
//! | `attend` | the turn it ends | none |
//! | `cancel` | none | `task` |
//! | `release` | none | `hold`, or `task` |
//! | `report` | `completion`, where it is one | `task` |
//! | `refuse` | none | `reason`, where it gives one, and `task` |
//! | `assign`, which carries no content | none | `task` |
//!
//! Any other act, and any other form of these, stops as not built, naming the form it reads. A
//! send asks for a wake by the act's `wake`, which is no field it declares (§8.4, rule 7); any
//! other act that asks for one stops as not built.
//!
//! The wire publishes these forms, in the description of an act's `declared` and as its
//! `ACT_FORMS`, with examples of each and of forms the machine does not read; the machine's tests
//! hold this table to it, word for word.

use kernel::acts::rule::Rule;
use kernel::acts::{Answering, Assigned, Canceling, Releasing, Stated, Taking};
use kernel::saying::on::{Refuse, Report};
use kernel::seats::declare::Declaration;
use kernel::seats::end::Release;
use kernel::seats::take::Take;
use kernel::shape::ledger::{Digest, Generation, Id, Name, Space};
use kernel::shape::parties::Principal;
use kernel::shape::seats::{Eligible, Match, Seat};
use serde_json::Value;
use wire::{Act, ActName, Open, Plan, Text};

use crate::machine::{Case, Failed, Refuses};

mod line;
mod said;
mod send;

use line::limit;
use said::Said;
use send::send;

/// What reads one act's `declared`, and the form it reads, in words.
type Reading = (
    ActName,
    &'static str,
    fn(&Said<'_>) -> Result<Stated, Failed>,
);

/// Each act the machine reads from the wire, with its form and what reads it.
const READ: [Reading; 11] = [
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
        "the seat it is to, or in its place the list of the seats of a selection, each a text, then `about`, the pair of `task` or `message` and its id, `context`, a text of 1 to 256 characters, never beside `about`, `deadline`, never beside `joins`, `expires`, beside `plan` alone, `joins`, which is `true`, beside a task alone, `parent`, the pair of `task` and its id, the one of the tasks its turn fetched that the send is for, as `[\"parent\",[\"task\",\"task-7\"]]`, never beside `joins`, `plan`, which is `true`, `reply_by`, beside a task alone, and `turn`, each where it states one, and carries its content",
        send,
    ),
    (
        ActName::Apply,
        "the pair `plan` alone, the digest of a plan of its author's own, and carries no content",
        apply,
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
    (
        ActName::Assign,
        "the pair `task` alone, and carries no content",
        assign,
    ),
];

/// Returns what `act`, made in `space`, states, as the kernel's `Stated`.
///
/// # Errors
///
/// Not built, naming what the machine reads, for an act this version does not know, one it does
/// not read from the wire, and a form of one it reads that it does not.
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
    read(&Said::read(space, (word, &named), form, act)?)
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

/// Returns the seat `text` names in `space`, written `<role>/<key>`, which the call gives `at`.
///
/// # Errors
///
/// [`Failed::Refuses`] in the case of a form, where the text is not written so, in words that say
/// where the call gives it, worded `malformed` as its case alone words it ([`Refuses::of`]), for
/// an act, a read, a wait, a signal and a card alike.
pub(super) fn seat(space: &Space, at: &str, text: &Text) -> Result<Seat, Failed> {
    match text.as_str().split_once('/') {
        Some((role, point)) if !role.is_empty() && !point.is_empty() => Ok(Seat {
            space: space.clone(),
            role: Name(role.to_owned()),
            point: Name(point.to_owned()),
        }),
        Some(_) | None => Err(Failed::Refuses(
            Refuses::new(
                Case::Form,
                format!(
                    "a seat in {at} is written `<role>/<key>`, which `{}` is not",
                    text.as_str()
                ),
            )
            .of(None),
        )),
    }
}

/// Reads the seat a value names, as [`seat`] does.
fn seat_of(said: &Said<'_>, value: &str) -> Result<Seat, Failed> {
    Text::new(value)
        .map_err(|_| said.unread())
        .and_then(|text| seat(said.space, "`declared`", &text))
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

/// Reads an `apply`: the pair `plan` alone, the digest of its author's plan as the wire writes a
/// digest, with no content, since what it sends is what its plan holds (§5).
fn apply(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["plan"])?;
    let digest = (said.text("plan")?).filter(|digest| wire::Digest::<Plan>::new(digest).is_ok());
    match (digest, said.content) {
        (Some(digest), None) => Ok(Stated::Apply(Digest(digest.to_owned()))),
        (Some(_) | None, _) => Err(said.unread()),
    }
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

/// Reads an `assign` of a task: the pair `task` alone, with no content, a redrive of a task set
/// aside (§4.5), which names no taker. An offer of a seat is a form it does not read.
fn assign(said: &Said<'_>) -> Result<Stated, Failed> {
    said.shaped(0..=0, &["task"])?;
    if said.content.is_some() {
        return Err(said.unread());
    }
    Ok(Stated::Assign(Assigned::Task(said.fact("task")?)))
}
