// SPDX-License-Identifier: Apache-2.0
//! A check that refuses, which writes nothing and counts nothing, as a check not built does: the
//! case it met, its words, and how the wire words it ([`Worded`]), which the case and the act it
//! stopped decide in one match ([`Refuses::of`]): by the registry's reason where that reason's
//! message and causes are true of it, and as not built where none is yet.

use kernel::acts::{Answering, Asking, Assigned, Canceling, Releasing, Stated, Taking};
use kernel::shape::ask::Missing;
use wire::Refusal;

/// A check that refuses: the case it met, its words, which are those of a check not built, and how
/// the wire words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refuses {
    /// What the check met.
    pub case: Case,
    /// The check, in its own words.
    pub words: String,
    /// How the wire words it.
    pub worded: Worded,
}

/// What a check that refuses met, as [`Refuses`] says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    /// No task, where the act names one (§8.1).
    Task,
    /// No set, where the act names one (§8.1).
    Set,
    /// No message, where the act names one (§8.1).
    Message,
    /// A fact that a message is about which is no task, set or message: one that exists, of a kind
    /// no message is about (§4.3).
    Thread,
    /// A value that the wire takes for a field, in a form the field does not take: a seat not
    /// written `<role>/<key>`, or a guard's line in another form than its own.
    Form,
    /// An act made as `owner` where only a seat may make it: a take of a seat (§3.3).
    Owner,
}

/// How the wire words a check that refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Worded {
    /// As a check not built, in the check's words: no reason of the registry is true of it yet,
    /// or it was met at a lookup by what no act decides yet, a read or a signal.
    NotBuilt,
    /// As `malformed`, whose `said` is the check's words, which say where to correct the call.
    Malformed,
    /// As the plane's refusal, of a reason the registry holds and that declares no key.
    Refused(Box<Refusal>),
}

impl From<Missing> for Case {
    /// Returns the case of what the kernel's lookup met, `missing`.
    fn from(missing: Missing) -> Self {
        match missing {
            Missing::Task => Self::Task,
            Missing::Set => Self::Set,
            Missing::Message => Self::Message,
            Missing::Thread => Self::Thread,
        }
    }
}

impl Refuses {
    /// Returns the check of the case `case` that refuses in the words `words`, worded as not built
    /// until the act it stopped words it ([`Refuses::of`]).
    #[must_use]
    pub fn new(case: Case, words: String) -> Self {
        Self {
            case,
            words,
            worded: Worded::NotBuilt,
        }
    }

    /// Returns it worded for the act it stopped, which states `stated`, where the act was read;
    /// none where it stopped before, at a form or at an act made as `owner`, which its case alone
    /// words. Each reason is the registry's whose message and causes are true of the case, and the
    /// one the specification and its reference model give the act: one answer whether or not the
    /// id names a fact, so that a stranger learns nothing (§8.1, "Whose before what").
    #[must_use]
    pub fn of(self, stated: Option<&Stated>) -> Self {
        let worded = match (self.case, stated) {
            (Case::Form, _) => Worded::Malformed,
            (Case::Owner, _) | (Case::Task, Some(Stated::Take(Taking::Task(_)))) => {
                Worded::Refused(Box::new(Refusal::not_holder()))
            }
            (
                Case::Task,
                Some(
                    Stated::Answer(Answering::Task(_))
                    | Stated::Report(_)
                    | Stated::Refuse(_)
                    | Stated::Release(Releasing::Task(_)),
                ),
            )
            | (Case::Set, Some(Stated::Answer(Answering::Set(_)))) => {
                Worded::Refused(Box::new(Refusal::not_custodian()))
            }
            (Case::Task, Some(Stated::Cancel(Canceling::Task(_)))) => {
                Worded::Refused(Box::new(Refusal::not_owed()))
            }
            (Case::Task, Some(Stated::Assign(Assigned::Task(_)) | Stated::Send(_)))
            | (Case::Set, Some(Stated::Ask(Asking::Addition(_))))
            | (Case::Thread, Some(Stated::Send(_))) => {
                Worded::Refused(Box::new(Refusal::no_such_fact()))
            }
            // Not built: an `amend` of a task that does not exist, the owner's too, which
            // `not_owed`'s words, of a cancel alone, do not say; a `take` of the amendment offered
            // of one, for which the reference model has no line; a `cancel` of a set or of a
            // message that does not exist; and whatever else meets a fact that does not exist, an
            // `apply` among them, which no reason has been weighed for.
            (Case::Task | Case::Set | Case::Message | Case::Thread, _) => Worded::NotBuilt,
        };
        Self { worded, ..self }
    }
}
