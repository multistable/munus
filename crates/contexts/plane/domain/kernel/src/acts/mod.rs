// SPDX-License-Identifier: Apache-2.0
//! The acts as their authors make them (§7): who acts, as which seat, and what each states.
//!
//! An act is made with a credential, as a seat its principal attends or, for the scope's owner,
//! as none, in a capacity it names, under the id its client made and the digest of what it says
//! (§2, §8.1, §9, clause 3). What it states is one case for each act the kernel takes; each
//! case's fields are its section's: a `take` of a seat's, a `release`'s and a `revoke`'s of a hold
//! in `seats`, a `send`'s and every act on a task's in `saying`, a `rule`'s in [`rule`]. A word
//! that acts on more than one kind of thing names its target as a closed sum: [`Taking`],
//! [`Releasing`], [`Revoking`], [`Canceling`], [`Asking`], [`Answering`].

pub mod rule;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::saying::amend::Amend;
use crate::saying::ask::{Addition, Answer, Ask};
use crate::saying::cost::Cost;
use crate::saying::on::{Refuse, Report};
use crate::saying::parent::Said as Turned;
use crate::saying::send::{Addressed, Send};
use crate::seats::end::{Release, Revoke};
use crate::seats::offer::Assign;
use crate::seats::take::Take;
use crate::shape::act::Act;
use crate::shape::envelope::{Declared, Said};
use crate::shape::ledger::{Digest, Entry, Generation, Id, Name, Space};
use crate::shape::parties::{Author, Capacity, Credential, Principal};
use crate::shape::seats::Seat;

/// An act as its author made it (§7, §8.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The credential it was made with, which the identity seam authenticates (§8.1, step 1).
    pub credential: Credential,
    /// The space it is made in.
    pub space: Space,
    /// The seat it is made as; none for the scope's owner, and for an act that names none.
    pub seat: Option<Seat>,
    /// The capacity it names, where it names one (§2).
    pub capacity: Option<Capacity>,
    /// The hold its author's runtime says it makes the act under, where it says one (§3.3, rule 3).
    pub under: Option<Under>,
    /// The id its author's client made (§9, clause 3).
    pub id: Id,
    /// The digest of the act, which binds the id (§9, clause 3).
    pub digest: Digest,
    /// What it states.
    pub stated: Stated,
}

/// The registration an act's runtime says it acts by: the hold its take of the seat was answered
/// with, and that hold's incarnation as the runtime knows it. Any other registration of the same
/// principal at the seat, or the same one started again since, is another runtime's, and an act
/// that says so is refused once what fell due on its author's holds is recorded (§3.3, rule 3 and
/// "The same principal supersedes itself"; §8.1, step 4). The act's digest leaves it out, and a
/// retry under its id is answered before it is judged (§8.1, step 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Under {
    /// The hold.
    pub hold: Id,
    /// The incarnation of it, where the runtime knows one.
    pub incarnation: Option<Generation>,
}

/// What an act states, one case for each act the kernel takes; closed (§7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stated {
    /// A `rule`.
    Rule(rule::Rule),
    /// A `take`: of a seat, of a task, or of an amendment offered.
    Take(Taking),
    /// A `send`, to one seat or to a selection.
    Send(Send),
    /// An `ask`, or an addition to one by an `ask` naming its set.
    Ask(Asking),
    /// A `report` on a task.
    Report(Report),
    /// An `answer`, of a task or of an ask.
    Answer(Answering),
    /// A `refuse` of a task.
    Refuse(Refuse),
    /// A `cancel`, of what it names.
    Cancel(Canceling),
    /// An `amend` of a task's deadline.
    Amend(Amend),
    /// An `attend`, naming the turn it ends.
    Attend(Name),
    /// A `witness`: a record.
    Witness(Witnessed),
    /// An `assign`: an offer.
    Assign(Assigned),
    /// A `release`, of what it names.
    Release(Releasing),
    /// A `revoke`, of what it names.
    Revoke(Revoking),
    /// An `apply` of a plan of its author's own, by the plan's digest (§5): its entry, where it
    /// passes, is the `send` the plan holds.
    Apply(Digest),
}

/// What a `take` takes (§3.3, §4.4, §7): a seat in its taker's own name or as a seat, a task,
/// or the amendment offered of a task.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Taking {
    /// A seat.
    Seat(Take),
    /// A task, by its id.
    Task(Id),
    /// The amendment offered of a task, by the task's id.
    Amendment(Id),
}

/// What an `ask` states (§4.7, §7): an ask, which opens its set; or an addition to the expected set
/// of one, by an `ask` naming its set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asking {
    /// An ask.
    Ask(Ask),
    /// An addition to an ask.
    Addition(Addition),
}

/// What an `answer` answers (§4.3, §4.7): a word that acts on more than one kind of thing names its
/// target as a closed sum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answering {
    /// A task, by its id: a joined message that also ends it.
    Task(Id),
    /// An ask, by its set's id, with the kind of the answer: it counts in the ask.
    Set(Answer),
}

/// What a `witness` records (§1.2, §1.5, §5).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Witnessed {
    /// A cost spent on a task.
    Cost(Cost),
    /// An approval of a gated act, by the id the plane made for it (§5).
    Approval(Id),
}

/// What an `assign` offers (§3.2, §4.5, §7): a seat, to a principal; or a task set aside, again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assigned {
    /// A seat, to a named principal, which may then take it.
    Seat(Assign),
    /// A task that was set aside, again: a redrive, by the task's id.
    Task(Id),
}

/// What a `release` releases, a closed sum of its targets (§3.3, rule 4; §4.4; §7): a word that
/// acts on more than one kind of thing names its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Releasing {
    /// A hold, by the holder it covers or the seat that holds it.
    Hold(Release),
    /// A task its custodian gives back to its seat, by the task's id (§4.4, §4.5).
    Task(Id),
}

/// What a `cancel` cancels, a closed sum of its targets (§4.5, §4.7, §7): a word that acts on more
/// than one kind of thing names its target.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Canceling {
    /// A task, by its id.
    Task(Id),
    /// A message with several copies, their root, by its id: it acts on every copy (§4.7).
    Message(Id),
    /// The set that copies under a line close as, by its id: a cancel of their root ends every
    /// copy, whatever the set's `rest` says (§4.7).
    Set(Id),
}

/// What a `revoke` revokes, a closed sum of its targets (§3.3, rule 4; §7; §10): a word that acts
/// on more than one kind of thing names its target. The kernel revokes a hold alone so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Revoking {
    /// A hold, by a party with the power.
    Hold(Revoke),
}

impl Made {
    /// Returns the author a refusal of the act is counted under (§8.1), made by `principal`: the
    /// principal at the seat the act is made as, with the capacity it names; for a take of a seat
    /// made as none, the principal at the seat it takes, in no capacity; and for any other act
    /// made as none, the principal acting with no seat (`Author::Owner`), whether or not it owns
    /// the scope. It names who acted, whether or not the act was admitted, and agrees with the
    /// author of the act's own entry apart from the capacity; what fell due on its way, and what
    /// follows it, are the plane's.
    #[must_use]
    pub fn author(&self, principal: &Principal) -> Author {
        match self.key(principal) {
            (principal, Some(seat), _) => Author::Principal {
                principal,
                seat,
                capacity: self.seat.as_ref().and(self.capacity.clone()),
                chain: Vec::new(),
            },
            (principal, None, _) => Author::Owner(principal),
        }
    }

    /// Returns the key the act is looked up under, made by `principal`, and that each entry it
    /// records carries (§8.1, step 2; §9, clause 3): the principal; the seat it is made as, or for
    /// a take of a seat made as none the seat it takes, or none; and its id. It is the one
    /// function of both, and [`Made::author`] is read off it, so that a retry finds its act where
    /// its first attempt recorded it.
    #[must_use]
    pub fn key(&self, principal: &Principal) -> Key {
        let seat = match (&self.seat, &self.stated) {
            (Some(seat), _) => Some(seat.clone()),
            (None, Stated::Take(Taking::Seat(take))) => Some(take.seat.clone()),
            (None, _) => None,
        };
        (principal.clone(), seat, self.id.clone())
    }
}

/// The key an act is recorded under (§9, clause 3): the principal, the seat it acted as or none
/// for the scope's owner, and the id its client made.
pub type Key = (Principal, Option<Seat>, Id);

/// Returns the key an entry is recorded under (§9, clause 3): its author's principal and the
/// seat it acted as, never its capacity or its chain, or no seat for the scope's owner, and its
/// id; none for the plane's, whose reactions are keyed by the ids derived for them alone.
#[must_use]
pub fn recorded_under(entry: &Entry) -> Option<Key> {
    keyed(&entry.author, &entry.id)
}

/// Returns the key an act by `author` under the id `id` is recorded under, as
/// [`recorded_under`] reads it off each of its entries (§9, clause 3): so a fact's source, its
/// author and its act's id, names the act's entries, the last of which is the act's own.
#[must_use]
pub fn keyed(author: &Author, id: &Id) -> Option<Key> {
    match author {
        Author::Principal {
            principal,
            seat,
            capacity: _,
            chain: _,
        } => Some((principal.clone(), Some(seat.clone()), id.clone())),
        Author::Owner(principal) => Some((principal.clone(), None, id.clone())),
        Author::Plane(_) => None,
    }
}

/// Returns whether `entry` is recorded under `key` (§8.1, step 2; §9, clause 3): an entry of its
/// author's, under the key [`recorded_under`] reads off it; or the plane's entry that is all an act
/// recorded, the `end` of a plan whose pass its `apply` failed (§5), under the id [`recorded_for`]
/// derives from the key. Whoever answers the question of the entry under a key answers by this.
#[must_use]
pub fn is_recorded_under(entry: &Entry, key: &Key) -> bool {
    match &entry.author {
        Author::Plane(_) => entry.id == recorded_for(key),
        Author::Principal {
            principal: _,
            seat: _,
            capacity: _,
            chain: _,
        }
        | Author::Owner(_) => recorded_under(entry).as_ref() == Some(key),
    }
}

/// Returns the id of the plane's entry that is all the act under `key` recorded, in place of an
/// entry of its own (§5; §9, clause 3), spelt from the key's parts: `apply:`, the principal, then
/// `:seat:` and the seat's space, role and point, each after a `:`, or `:owner` for the scope's
/// owner, then `:` and the act's id; each name and the id written as its length in bytes, a `.`,
/// and its text. The lengths say where each part ends, whatever it holds, a `:` or a `.` included,
/// and the word after the principal says whether a seat follows, so two different keys never give
/// one id, and no part needs a rule about what it may hold. Derived from the whole key, as no
/// reaction's id is, it names that entry alone wherever two authors use one id; a reader of the
/// entry under the key reads under it as well as under the key's id.
#[must_use]
pub fn recorded_for((principal, seat, id): &Key) -> Id {
    let seat = seat.as_ref().map_or_else(
        || String::from("owner"),
        |seat| {
            format!(
                "seat:{}:{}:{}",
                counted(&(seat.space.0).0),
                counted(&seat.role.0),
                counted(&seat.point.0)
            )
        },
    );
    Id(format!(
        "apply:{}:{seat}:{}",
        counted(&principal.0.0),
        counted(&id.0)
    ))
}

/// Returns `text` after its length in bytes and a `.`, so that where it ends is read from its
/// start, whatever it holds.
fn counted(text: &str) -> String {
    format!("{}.{text}", text.len())
}

impl Stated {
    /// Returns the act's word of §7's closed set.
    #[must_use]
    pub const fn act(&self) -> Act {
        match self {
            Self::Rule(_) => Act::Rule,
            Self::Take(_) => Act::Take,
            Self::Send(_) => Act::Send,
            Self::Ask(_) => Act::Ask,
            Self::Report(_) => Act::Report,
            Self::Answer(_) => Act::Answer,
            Self::Refuse(_) => Act::Refuse,
            Self::Cancel(_) => Act::Cancel,
            Self::Amend(_) => Act::Amend,
            Self::Attend(_) => Act::Attend,
            Self::Witness(_) => Act::Witness,
            Self::Assign(_) => Act::Assign,
            Self::Release(_) => Act::Release,
            Self::Revoke(_) => Act::Revoke,
            Self::Apply(_) => Act::Apply,
        }
    }

    /// Returns the word of the entry the act records as its own (§1.1): its own word, but for an
    /// `apply`, whose entry is the `send` its plan holds (§5). A retry is answered only where the
    /// entry under its key is of this word.
    #[must_use]
    pub const fn recorded(&self) -> Act {
        if matches!(self, Self::Apply(_)) {
            Act::Send
        } else {
            self.act()
        }
    }

    /// Returns what the act's entry records of what it stated alone (§1.1): a role's name for a
    /// `rule` that declares it, and `limit` with, as its field `lines`, each line it sets for one
    /// that sets lines (a name read as no line is refused before any entry is made); a seat's role
    /// and point for a `take` of a seat, the address, or the word `plan` for a plan, the name it
    /// gives its conversation and what it said of its turn for a `send`,
    /// the seat it is to and its turn for an `ask` and `add` for an addition to one, the deadline
    /// for an `amend`, the turn for an `attend`, how a hold ended for a `release` and a `revoke`
    /// of one, and the pair `plan` and its digest for an `apply`, which its `send` states beside
    /// what its plan holds (§1.1's table, §5). What
    /// the plane decides of an act on a task, its taker, its ending or who recorded a cost, the
    /// act's own decider adds where it records it.
    #[must_use]
    pub fn declared(&self) -> Declared {
        let mut fields = Vec::new();
        let said = match self {
            Self::Rule(rule::Rule::Role {
                name,
                declaration: _,
            }) => vec![Said::Name(name.clone())],
            Self::Rule(rule::Rule::Limit { lines }) => {
                let set = lines
                    .iter()
                    .filter_map(|limited| match limited {
                        rule::Limited::Line { name, line } => Some((name.clone(), line.clone())),
                        rule::Limited::Unread(_) => None,
                    })
                    .collect();
                fields.push((Name("lines".into()), Said::Lines(set)));
                vec![Said::Name(Name("limit".into()))]
            }
            Self::Take(Taking::Seat(take)) => vec![
                Said::Name(take.seat.role.clone()),
                Said::Name(take.seat.point.clone()),
            ],
            Self::Send(send) => {
                if let Some(context) = &send.context {
                    fields.push((Name("context".into()), Said::Name(context.clone())));
                }
                if let Some(turn) = &send.turn {
                    fields.push((Name("turn".into()), Said::Name(turned(turn))));
                }
                vec![match (&send.to, send.plan) {
                    (_, true) => Said::Name(Name("plan".into())),
                    (Addressed::Seat(seat), false) => Said::Seat(seat.clone()),
                    (Addressed::Selection(seats), false) => Said::Seats(seats.clone()),
                }]
            }
            Self::Ask(Asking::Ask(ask)) => {
                if let Some(turn) = &ask.turn {
                    fields.push((Name("turn".into()), Said::Name(turned(turn))));
                }
                vec![Said::Seat(ask.to.clone())]
            }
            Self::Ask(Asking::Addition(_)) => vec![Said::Name(Name("add".into()))],
            Self::Amend(amend) => vec![Said::Number(
                i64::try_from(amend.deadline.0).unwrap_or(i64::MAX),
            )],
            Self::Attend(turn) => vec![Said::Name(turn.clone())],
            Self::Assign(Assigned::Seat(assign)) => vec![
                Said::Name(assign.seat.role.clone()),
                Said::Name(assign.seat.point.clone()),
                Said::Name(assign.to.0.clone()),
            ],
            Self::Take(Taking::Task(_) | Taking::Amendment(_))
            | Self::Report(_)
            | Self::Answer(_)
            | Self::Refuse(_)
            | Self::Cancel(_)
            | Self::Witness(_)
            | Self::Assign(Assigned::Task(_))
            | Self::Release(Releasing::Task(_)) => Vec::new(),
            Self::Apply(digest) => {
                fields.push((Name("plan".into()), Said::Digest(digest.clone())));
                Vec::new()
            }
            Self::Release(Releasing::Hold(_)) => vec![Said::Name(Name("released".into()))],
            Self::Revoke(Revoking::Hold(_)) => vec![Said::Name(Name("revoked".into()))],
        };
        Declared {
            said,
            fields,
            ..Declared::default()
        }
    }
}

/// Returns the name an act's entry records for what it said of its turn (§1.1): the turn's name, or
/// `none` where it said it is under none.
fn turned(turn: &Turned) -> Name {
    match turn {
        Turned::Turn(name) => name.clone(),
        Turned::None => Name("none".into()),
    }
}
