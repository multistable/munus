// SPDX-License-Identifier: Apache-2.0
//! An act made as a caller ([`Serving::acted`]), its seat taken first where it attends none, as the
//! registry's fix for `not_holder` says; and the refusal of an act the plane refused, as the
//! operation that made it answers one ([`refused`]).

use std::fmt::Write as _;

use machine::{Acted, Speak};
use serde_json::{Value, json};
use wire::{Act, ActName, MadeAs, Open, Reason, Text, Thing};

use crate::call::Serving;
use crate::caller::Caller;
use crate::facing::Told;
use crate::operation::Operation;
use crate::refused::Refused;

impl<M: Speak> Serving<M> {
    /// Returns what the machine answers `act`, made by `caller`. Where the plane refuses it
    /// `not_holder`, the caller's seat is read, as that seat, and `act` made once more: as it is,
    /// where the seat shows anything, since its principal now attends it, by whichever take; else
    /// once the seat is taken, as the registry's fix for `not_holder` says. So of a new caller's
    /// first acts in flight together, each is made, whichever took the seat. A seat that shows
    /// anything is never taken: a take of a seat its principal attends is a new start, which fences
    /// the runtime it replaces (§3.3). The take's id is made of the principal, the seat and `act`'s
    /// id, so that one request retried, by any process, takes once, and a seat whose registration
    /// ended is taken again by the next request. What the act made once more comes to is the
    /// answer, a refusal among them.
    ///
    /// # Errors
    ///
    /// [`Refused::Untaken`] where the take is refused `undeclared` or `not_eligible`, which the host
    /// is told; the plane's refusal of the take, for any other reason; and what the machine took to
    /// no answer.
    pub(crate) async fn acted(&self, caller: &Caller, act: &Act) -> Result<Acted, Refused> {
        let acted = self.once(caller, act).await?;
        if reason(&acted) != Some(Reason::NotHolder) {
            return Ok(acted);
        }
        if (self.shown(caller, Thing::Seat(caller.seat.clone())).await?).is_some() {
            return self.once(caller, act).await;
        }
        let take = taking(caller, &act.id)?;
        if let Acted::Refused { refusal, .. } = self.once(caller, &take).await? {
            return Err(match refusal.reason() {
                Open::Known(why @ (Reason::Undeclared | Reason::NotEligible)) => {
                    self.tell(Told::Untaken(&caller.principal, &caller.seat, *why));
                    let role = caller.seat.as_str().split('/').next().unwrap_or_default();
                    let role = Text::new(role).map_err(|_| fault())?;
                    Refused::Untaken(*why, role, self.facing.declares)
                }
                Open::Known(other) => Refused::Munus(*other, None),
                Open::Unknown(unknown) => {
                    Refused::Munus(Reason::InternalError, Some(unknown.as_str().to_owned()))
                }
            });
        }
        self.once(caller, act).await
    }

    /// Returns what the machine answers `act`, made by `caller`, once.
    async fn once(&self, caller: &Caller, act: &Act) -> Result<Acted, Refused> {
        (self
            .machine
            .act(&caller.principal, &caller.asserted, act)
            .await)
            .map_err(|failed| self.failed(&failed))
    }
}

/// Returns the reason the plane refused `acted` for, where it refused it with one of the registry's.
fn reason(acted: &Acted) -> Option<Reason> {
    match acted {
        Acted::Refused { refusal, .. } => match refusal.reason() {
            Open::Known(reason) => Some(*reason),
            Open::Unknown(_) => None,
        },
        Acted::Receipt(_) => None,
    }
}

/// Returns the refusal of `acted`, an act of `operation` that the plane refused: for a task that
/// has ended, as `operation` answers one; else the plane's reason, with what the wire's reader
/// said of the act where the refusal says it, as `malformed`'s `said` does.
pub(crate) fn refused(acted: &Acted, operation: Operation) -> Refused {
    match reason(acted) {
        Some(Reason::Closed) => Refused::Ended(operation),
        Some(reason) => Refused::Munus(reason, said(acted)),
        None => fault(),
    }
}

/// Returns what the wire's reader said of the act `acted` refused, where its refusal says it.
fn said(acted: &Acted) -> Option<String> {
    match acted {
        Acted::Refused { refusal, .. } => (refusal.details().get("said"))
            .and_then(Value::as_str)
            .map(str::to_owned),
        Acted::Receipt(_) => None,
    }
}

/// Returns the take of `caller`'s seat, as its principal and made as that seat, under the id
/// [`digested`] of the principal, the seat and `act`, the id of the act it is taken for.
fn taking(caller: &Caller, act: &Text) -> Result<Act, Refused> {
    let named = [
        caller.principal.as_str(),
        caller.seat.as_str(),
        act.as_str(),
    ];
    let mut take = Act::new(
        digested("take", &named)?,
        ActName::Take,
        MadeAs::Seat(caller.seat.clone()),
    );
    take.declared = vec![json!(caller.seat.as_str())];
    Ok(take)
}

/// Returns the id of an act the edge makes for a caller, `word`, `:` and the SHA-256 of `named`,
/// written as a JSON list so that no two lists give one id, in 64 lowercase hexadecimal digits:
/// the same act, whichever process makes it, and whenever.
pub(crate) fn digested(word: &str, named: &[&str]) -> Result<Text, Refused> {
    let mut id = format!("{word}:");
    for byte in hmac_sha256::Hash::hash(json!(named).to_string().as_bytes()) {
        // A write to a `String` never fails.
        let _ = write!(id, "{byte:02x}");
    }
    Text::new(&id).map_err(|_| fault())
}

/// Returns the refusal of a fault of the edge's own.
fn fault() -> Refused {
    Refused::Munus(Reason::InternalError, None)
}
