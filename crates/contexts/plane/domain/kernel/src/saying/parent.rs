// SPDX-License-Identifier: Apache-2.0
//! A send's parent and its turn (§10, §4.6): an act that opens a task, made as a seat at which its
//! registration has a turn open, says its turn or says it is under none; the task a named turn
//! fetched is its parent. §10's table is decided here in its order.

use crate::shape::ledger::{Id, Name, Time};
use crate::shape::turn::Turn;

/// How long a turn that its runtime has not ended by `attend` stays open, counted from its first
/// pull: one hour, the default of the line on turns (§4.6, §6.7).
pub const HOUR: Time = Time(60 * 60);

/// What an act that opens a task said of its turn (§10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Said {
    /// It named a turn.
    Turn(Name),
    /// It said `turn: none`.
    None,
}

/// Why §10's table refuses an act that opens a task, by its code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// `parent_without_turn`: it names a parent and no turn, or says `turn: none` and names one.
    ParentWithoutTurn,
    /// `turn_unnamed`: it says nothing, its registration having a turn open at the seat.
    TurnUnnamed,
    /// `no_such_turn`: it names a turn its registration, at its incarnation, did not pull.
    NoSuchTurn,
    /// `turn_ended`: it names a turn that has ended, by `attend` or by its hour.
    TurnEnded,
    /// `not_fetched`: it names a parent its turn did not fetch.
    NotFetched,
    /// `parent_unnamed`: it names a turn that fetched several, and none of them.
    ParentUnnamed,
}

impl Refused {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::ParentWithoutTurn => "parent_without_turn",
            Self::TurnUnnamed => "turn_unnamed",
            Self::NoSuchTurn => "no_such_turn",
            Self::TurnEnded => "turn_ended",
            Self::NotFetched => "not_fetched",
            Self::ParentUnnamed => "parent_unnamed",
        }
    }
}

/// What an act that opens a task meets of §10's table, before its turn is read: no parent, or the
/// turn to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Under {
    /// It has no parent, as a person's send has none.
    Nothing,
    /// It names this turn, which its registration at its incarnation must have pulled.
    Turn(Name),
}

/// Returns what an act meets of §10's table before its turn is read, from what it `said` of its
/// turn, the parent it `named`, and a turn its registration has `open` at the seat it acts as,
/// where it has any, in the table's order. Which of several is open is not read.
///
/// # Errors
///
/// [`Refused::ParentWithoutTurn`] for a parent named under no turn; [`Refused::TurnUnnamed`] for
/// an act that says nothing while a turn is open.
pub fn under(
    said: Option<&Said>,
    named: Option<&Id>,
    open: Option<&Name>,
) -> Result<Under, Refused> {
    match said {
        None | Some(Said::None) if named.is_some() => Err(Refused::ParentWithoutTurn),
        None if open.is_some() => Err(Refused::TurnUnnamed),
        None | Some(Said::None) => Ok(Under::Nothing),
        Some(Said::Turn(turn)) => Ok(Under::Turn(turn.clone())),
    }
}

/// Returns the parent an act under a named turn has, from the turn its registration pulled under
/// that name at its incarnation, where it did, and the parent it `named`, at `now` (§10): the task
/// it names among those the turn fetched, or the one task the turn fetched.
///
/// # Errors
///
/// [`Refused::NoSuchTurn`] for a turn not pulled; [`Refused::TurnEnded`] for one that has ended,
/// by `attend` or past its hour; [`Refused::NotFetched`] for a parent it did not fetch;
/// [`Refused::ParentUnnamed`] where it fetched several and the act names none.
pub fn parent(turn: Option<&Turn>, named: Option<&Id>, now: Time) -> Result<Option<Id>, Refused> {
    let open = match turn {
        None => return Err(Refused::NoSuchTurn),
        Some(Turn::Ended(_)) => return Err(Refused::TurnEnded),
        Some(Turn::Open(open)) => open,
    };
    if now.0 >= open.opened.0.saturating_add(HOUR.0) {
        return Err(Refused::TurnEnded);
    }
    let fetched = |id: &Id| open.fetched.iter().any(|fetched| fetched.task == *id);
    match (named, open.fetched.as_slice()) {
        (Some(named), _) if fetched(named) => Ok(Some(named.clone())),
        (Some(_), _) => Err(Refused::NotFetched),
        (None, []) => Ok(None),
        (None, [one]) => Ok(Some(one.task.clone())),
        (None, [_, _, ..]) => Err(Refused::ParentUnnamed),
    }
}
