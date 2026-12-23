// SPDX-License-Identifier: Apache-2.0
//! An act made as a caller ([`Serving::acted`]), its seat taken first where it attends none, as the
//! registry's fix for `not_holder` says; and the refusal of an act the plane refused, as the
//! operation that made it answers one ([`refused`]), its details dropped.

use std::fmt::Write as _;

use machine::{Acted, Speak};
use serde_json::json;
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
/// has ended, as `operation` answers one; else the plane's reason.
pub(crate) fn refused(acted: &Acted, operation: Operation) -> Refused {
    match reason(acted) {
        Some(Reason::Closed) => Refused::Ended(operation),
        Some(reason) => Refused::Munus(reason, None),
        None => fault(),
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

#[cfg(test)]
mod tests {
    use machine::Acted;
    use serde_json::json;
    use wire::{Natural, Reason, Refusal, Text};

    use super::refused;
    use crate::operation::Operation;

    /// A refusal by the rate, the burst or a pair, which the plane gave with its line, and for the
    /// rate and the burst the second this guard admits the act, reaches an A2A caller with neither,
    /// so its text promises nothing the error does not carry: it never names a second as given, nor
    /// says that no wait does.
    ///
    /// Scenario: the plane refuses a send `rate`, and apart `burst`, at a line of 2 an hour, from
    /// 3600; and apart `pair`, at a line of 20 a day, with no second; the A2A front answers each as
    /// `SendMessage` refused.
    ///
    /// Expected behavior:
    /// - the error's metadata carries the reason alone, no `line` and no `until`;
    /// - its message is the reason's message and fix, which never says that no wait does;
    /// - for the rate and the burst it says to make the act again once the window holds fewer
    ///   messages, and names `until` only where it is given; for the pair it says to send again once the pair's window
    ///   holds fewer exchanges, and names `until` only to say that none is given.
    #[test]
    fn a_rate_refusal_over_a2a_promises_nothing_its_error_does_not_carry() {
        let given = "Where `until` is given";
        let refusals = [
            (
                Refusal::rate(),
                Reason::Rate,
                "2/1h",
                Some(3_600_u64),
                "Make the act again once",
                given,
            ),
            (
                Refusal::burst(),
                Reason::Burst,
                "2/1h",
                Some(3_600),
                "Make the act again once",
                given,
            ),
            (
                Refusal::pair(),
                Reason::Pair,
                "20/1d",
                None,
                "Send again once",
                "No `until` is given",
            ),
        ];
        for (refusal, reason, line, until, waits, naming) in refusals {
            let refusal = refusal.at_line(&Text::new(line).unwrap(), until.map(Natural::from));
            let rule = Some(Text::new(reason.name()).unwrap());
            let error = refused(&Acted::Refused { refusal, rule }, Operation::SendMessage).error();

            let metadata: Vec<_> = error.details.iter().map(|info| &info["metadata"]).collect();
            assert_eq!(metadata, [&json!({ "reason": reason.name() })]);
            let message = error.message;
            assert_eq!(message, format!("{} {}", reason.message(), reason.fix()));
            assert!(message.contains(waits), "{message}");
            assert!(!message.contains("no wait"), "{message}");
            let named = message.matches(naming).count();
            assert_eq!(message.matches("`until`").count(), named, "{message}");
        }
    }
}
