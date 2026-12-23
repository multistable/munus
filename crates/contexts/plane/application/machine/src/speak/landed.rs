// SPDX-License-Identifier: Apache-2.0
//! An entry of the ledger as a host's log may say it ([`Landed`]): the word of its act, its place,
//! the roles of the seats it names, the task it is on, the ids of what it opened and of each task
//! it ended, and how; and an act the plane refused ([`Refused`]): its word, its id, the role it was
//! made as and the reason it was refused for.
//!
//! It holds no word that a caller chose but a role's name: never a seat's key, a principal's name,
//! a text, a token or a field's value. An entry's own id is its author's client's to choose, so it
//! is given by its digest alone, the one the wire gives a content that is that id's text. An id the
//! plane derived, a reaction's or a door's take's, is made of what it acts on, a principal's name
//! among them, and so few guesses find it from its digest that it is not given at all: the entry's
//! revision names it. A fact's id is the plane's own.

use kernel::acts::{Made, Stated, Taking};
use kernel::seats::declare::OWNER;
use kernel::shape::act::Act;
use kernel::shape::envelope::Said;
use kernel::shape::ledger::{Entry, Id};
use kernel::shape::machine::Reaction;
use kernel::shape::parties::{Author, Party};
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use kernel::shape::task::Closed;
use wire::{ActName, Content, Detail, Digest, Ending, Open, Reason, Refusal};

use super::reads;
use crate::machine::Failed;

/// An entry of the ledger, an act's or a reaction of the plane's, as a host's log may say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    /// The word of its act.
    pub act: ActName,
    /// The digest of its id, as of a content that is the id's text, where its author's client gave
    /// it; none where the plane derived it.
    pub id: Option<Digest<Content>>,
    /// Its revision.
    pub revision: u64,
    /// The role of the seat it was made as, `owner` for the space's owner; none for the plane's.
    pub made_as: Option<String>,
    /// The task it is on: the one task among the facts it names, where it names one; none where it
    /// names none, as a rule or a take of a seat, or several, as a send of copies or a cancel that
    /// ends several of them, whose tasks `opened` and `ended` say.
    pub task: Option<String>,
    /// The role of each address a send is to, in the order it names them; none for any other act.
    pub to: Vec<String>,
    /// The ids of what it opened or holds, as its receipt names them: a send's set, its one task, or
    /// the message of its several copies.
    pub opened: Vec<String>,
    /// Each task it ended, in the order it names them.
    pub ended: Vec<TaskEnded>,
}

/// An act the plane refused, as a host's log may say it: what its caller was answered, but its
/// words. Its code and who can clear it are its reason's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The word of the act.
    pub act: ActName,
    /// The digest of its id, as of a content that is the id's text: its caller chose the id.
    pub id: Digest<Content>,
    /// The role of the seat it was made as, `owner` for the space's owner.
    pub made_as: String,
    /// The reason it was refused for.
    pub reason: Reason,
}

/// Returns `act`, read as `made`, which the plane refused as `refusal`, as a host's log may say
/// it, made as the seat it names, or the one a take of a seat takes, else as the owner; none where the refusal's reason is not the registry's or the act's word is not the wire's,
/// which a refusal the machine made never is.
pub(crate) fn refused(made: &Made, act: &wire::Act, refusal: &Refusal) -> Option<Refused> {
    let (Open::Known(word), Open::Known(reason)) = (&act.act, refusal.reason()) else {
        return None;
    };
    let taken = if let Stated::Take(Taking::Seat(take)) = &made.stated {
        Some(&take.seat)
    } else {
        None
    };
    let made_as =
        (made.seat.as_ref().or(taken)).map_or_else(|| OWNER.to_owned(), |seat| seat.role.0.clone());
    Some(Refused {
        act: *word,
        id: crate::answer::text_digest(&made.id.0).ok()?,
        made_as,
        reason: *reason,
    })
}

/// A task an entry ended, as a host's log may say it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskEnded {
    /// The task.
    pub task: String,
    /// How it ended.
    pub ending: Ending,
    /// The ending's detail, where it has one (§4.5).
    pub detail: Option<Detail>,
    /// How many seconds it was open, from its start to its end.
    pub seconds: u64,
}

/// Returns `entry`, which is on the task `task`, where it is on one, joined a task by the message
/// `joined`, where it did, and ended `ended`, as a host's log may say it.
///
/// # Errors
///
/// A fault, where the wire gives its id no digest, which it does every text.
pub(crate) fn landed(
    entry: &Entry,
    task: Option<&Id>,
    joined: Option<&Message>,
    ended: &[Closed],
) -> Result<Landed, Failed> {
    let id = if derived(entry) {
        None
    } else {
        Some(crate::answer::text_digest(&entry.id.0)?)
    };
    Ok(Landed {
        act: word(entry.act),
        id,
        revision: entry.revision.0,
        made_as: match &entry.author {
            Author::Principal { seat, .. } => Some(seat.role.0.clone()),
            Author::Owner(_) => Some(OWNER.to_owned()),
            Author::Plane(_) => None,
        },
        task: task.map(|task| task.0.clone()),
        to: to(entry, joined),
        opened: opened(entry, joined),
        ended: ended.iter().map(closed).collect(),
    })
}

/// Returns whether the plane derived the id of `entry`: the plane's own entry's, and a door's take's,
/// which the kernel records as its own digest, where an act a client made has the digest of what
/// it stated.
fn derived(entry: &Entry) -> bool {
    matches!(entry.author, Author::Plane(_)) || entry.digest.0 == entry.id.0
}

/// Returns the role of each address the send `entry` is to: what it said names them, or the
/// message by which it joined a task; none for any other act.
fn to(entry: &Entry, joined: Option<&Message>) -> Vec<String> {
    let seats: Vec<&Seat> = match joined.map(|message| &message.to) {
        Some(Party::Seat(seat)) => vec![seat],
        None if entry.act == Act::Send => {
            (entry.declared.said.iter().flat_map(addressed)).collect()
        }
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => Vec::new(),
    };
    seats.into_iter().map(|seat| seat.role.0.clone()).collect()
}

/// Returns the ids of what `entry` opened or holds, as its receipt names them (§4.7, §13): what a
/// take took; for a send that opened tasks, which its entry names after its message, their set
/// where it states a line, which its entry names last, else its one task, else that message, the
/// root of its several copies; the message by which a send joined a task; and none for any other
/// act.
fn opened(entry: &Entry, joined: Option<&Message>) -> Vec<String> {
    let named = match (joined, entry.effects.as_slice()) {
        (Some(message), _) => return vec![message.id.0.clone()],
        (None, [message, opened @ ..]) if entry.act == Act::Send && !opened.is_empty() => {
            let lined =
                (entry.declared.fields.iter()).any(|(_, said)| matches!(said, Said::Lines(_)));
            match (lined, opened) {
                (true, [.., set]) => std::slice::from_ref(set),
                (false, [one]) => std::slice::from_ref(one),
                _ => std::slice::from_ref(message),
            }
        }
        (None, all) if matches!(entry.act, Act::Send | Act::Take) => all,
        (None, _) => &[],
    };
    named.iter().map(|effect| effect.fact.0.clone()).collect()
}

/// Returns the seats that what a send said names.
fn addressed(said: &Said) -> &[Seat] {
    match said {
        Said::Seat(seat) => std::slice::from_ref(seat),
        Said::Seats(seats) => seats,
        Said::Name(_) | Said::Digest(_) | Said::Number(_) | Said::Waits(_) | Said::Lines(_) => &[],
    }
}

/// Returns a closed task as a host's log may say it.
fn closed(task: &Closed) -> TaskEnded {
    let (ending, detail) = reads::ended(task.ending);
    TaskEnded {
        task: task.id.0.clone(),
        ending,
        detail,
        seconds: (task.ended.0).saturating_sub(task.envelope.lifetime.started.0),
    }
}

/// Returns the wire's word for `act`.
const fn word(act: Act) -> ActName {
    match act {
        Act::Take => ActName::Take,
        Act::Hand => ActName::Transfer,
        Act::Send => ActName::Send,
        Act::Ask => ActName::Ask,
        Act::Promise => ActName::Promise,
        Act::Assign => ActName::Assign,
        Act::Amend => ActName::Amend,
        Act::Release => ActName::Release,
        Act::Refuse => ActName::Refuse,
        Act::Answer => ActName::Answer,
        Act::Report => ActName::Report,
        Act::Attend => ActName::Attend,
        Act::Cancel => ActName::Cancel,
        Act::Revoke => ActName::Revoke,
        Act::Post => ActName::Post,
        Act::Witness => ActName::Witness,
        Act::Apply => ActName::Apply,
        Act::Watch => ActName::Watch,
        Act::Rule => ActName::Rule,
        Act::Grant => ActName::Grant,
        Act::Open => ActName::Open,
        Act::Redact => ActName::Redact,
        Act::Reaction(Reaction::Hand) => ActName::Hand,
        Act::Reaction(Reaction::Wake) => ActName::Wake,
        Act::Reaction(Reaction::Pass) => ActName::Pass,
        Act::Reaction(Reaction::End) => ActName::End,
        Act::Reaction(Reaction::Close) => ActName::Close,
        Act::Reaction(Reaction::TakeBack) => ActName::TakeBack,
        Act::Reaction(Reaction::SetAside) => ActName::SetAside,
        Act::Reaction(Reaction::ApplyDefault) => ActName::ApplyDefault,
        Act::Reaction(Reaction::RecordBreach) => ActName::RecordBreach,
        Act::Reaction(Reaction::ChangeStatus) => ActName::ChangeStatus,
        Act::Reaction(Reaction::Reveal) => ActName::Reveal,
        Act::Reaction(Reaction::Overrun) => ActName::Overrun,
        Act::Reaction(Reaction::Gate) => ActName::Gate,
        Act::Reaction(Reaction::Unanswered) => ActName::Unanswered,
        Act::Reaction(Reaction::Restore) => ActName::Restore,
    }
}

#[cfg(test)]
mod tests;
