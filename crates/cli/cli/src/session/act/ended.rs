// SPDX-License-Identifier: Apache-2.0
//! How a call through a session ends: an act's answer settled in the session's file, and the
//! answer of a call that is no act, each as the leaf answers it.

use serde_json::Value;
use wire::{Natural, Receipt, Refusal, Text};

use super::super::Stopped;
use super::super::file::{Change, Session, Sessions};
use super::super::kept::Kept;
use super::super::key::Key;
use crate::{Error, Unanswered, World};

/// Settles what came of the act that `kept` keeps, in the session at `key`: a receipt, or a
/// refusal that no earlier attempt can undo, removes it, and a start that landed begins its
/// session with the hold its receipt opened, and goes on with the acts the one before it left
/// unsure where both are the same `MUNUS_SESSION`'s ([`Session::goes_on`]); a start anew drops
/// those another left, each recorded where it landed and refused where not, made under the start
/// it replaced, and a rejoin keeps them as they are; a lost answer keeps it. A take of a task that landed
/// names the task among those the session took and the open turn's pulls name, sent first or
/// again; an answer, a refuse or a release that landed ends its task or gives it back, which no
/// pull names and no cursor reports then ([`Session::gave_up`]). A file left with no hold and
/// nothing kept, a start that never landed, is removed.
///
/// # Errors
///
/// [`Stopped::Refused`] with the plane's refusal, relayed; with `server_untrusted` where the
/// client called no server it cannot trust with the token, which removes the act, as nothing was
/// sent; with `not_running` where no attempt of it reached a server at the act's address, which
/// removes the act too, as nothing of it landed, but where another run has picked it up
/// ([`Kept::again`]), by which it may land still; with `unsure`, the act's id, where no answer said whether it
/// landed. [`Error::Plane`] where the call was never sent, or a start's receipt opened no hold;
/// [`Error::Session`] where the file cannot be written.
pub(crate) fn settled(
    world: &World,
    sessions: &Sessions,
    key: &Key,
    kept: &Kept,
    came: Result<Receipt, Unanswered>,
) -> Result<Receipt, Stopped> {
    let decided = matches!(
        &came,
        Ok(_)
            | Err(Unanswered::Refused { kept: false, .. }
                | Unanswered::Unauthenticated { kept: false }
                | Unanswered::Untrusted { .. }
                | Unanswered::Unreached
                | Unanswered::Fault(_))
    );
    if decided {
        let opened = (came.as_ref().ok())
            .and_then(|receipt| receipt.opened.first())
            .map(|fact| fact.fact.as_str().to_owned());
        let incarnation = (came.as_ref().ok())
            .and_then(|receipt| receipt.incarnation.as_ref())
            .map(Natural::get);
        sessions.change(key.text.as_str(), world.random(), |found| {
            let Some(mut session) = found else {
                return Ok((Change::Keep, ()));
            };
            let unmarked = |other: &Kept| other.id == kept.id && !other.again;
            if matches!(&came, Err(Unanswered::Unreached)) && !session.unsure.iter().any(unmarked) {
                return Ok((Change::Keep, ()));
            }
            session.unsure.retain(|other| other.id != kept.id);
            if let (Some(start), Ok(_)) = (&kept.start, &came) {
                let mut begun = Session::read(start).ok_or(Error::Session)?;
                begun.hold = Some(opened.clone().ok_or(Error::Plane)?);
                begun.incarnation = incarnation;
                session = begins(session, begun);
            }
            if let (Ok(_), Some((leaf, task))) = (&came, on_task(&kept.says)) {
                match leaf.as_str() {
                    "take" => session.took(&task),
                    "answer" | "refuse" | "release" => session.gave_up(&task),
                    _ => {}
                }
            }
            if session.hold.is_none() && session.unsure.is_empty() {
                return Ok((Change::Remove, ()));
            }
            Ok((Change::Write(Box::new(session)), ()))
        })?;
    }
    answered(kept, came)
}

/// Returns `begun`, the session that a start that landed begins after `before`, going on with the
/// acts `before` left unsure where both are the same `MUNUS_SESSION`'s ([`Session::goes_on`]),
/// keeping them as they are where `begun` rejoins, and dropping them where it starts anew for
/// another. The answer to a retry names no incarnation once a newer start, or the hold's end, has
/// come since: `begun` then keeps the one `before` had of the same hold, in the same space of the
/// same server, so that a start that another replaced is still refused.
pub(crate) fn begins(before: Session, mut begun: Session) -> Session {
    let same_hold =
        (&before.server, &before.space, &before.hold) == (&begun.server, &begun.space, &begun.hold);
    if begun.incarnation.is_none() && same_hold {
        begun.incarnation = before.incarnation;
    }
    let own = before.session == begun.session;
    let keeps = own || !begun.inherits;
    begun.unsure = (before.unsure.into_iter())
        .filter(|_| keeps)
        .map(|kept| if own { begun.goes_on(kept) } else { kept })
        .collect();
    begun
}

/// Returns what came of the act that `kept` keeps, as its leaf answers it: the receipt; or the
/// refusal it was given, `server_untrusted`, `not_running` or `unsure`, as [`settled`] says.
///
/// # Errors
///
/// As [`settled`], but for the file, which this leaves as it is.
pub(crate) fn answered(kept: &Kept, came: Result<Receipt, Unanswered>) -> Result<Receipt, Stopped> {
    match came {
        Ok(receipt) => Ok(receipt),
        Err(Unanswered::Refused { refusal, .. }) => Err(Stopped::Refused(refusal)),
        Err(Unanswered::Unauthenticated { kept: false }) => {
            Err(Stopped::Refused(Box::new(Refusal::unauthenticated())))
        }
        Err(Unanswered::Untrusted { cause }) => Err(untrusted(cause)),
        Err(Unanswered::Unreached) => {
            let server = Text::new(&kept.retry.server().to_string())?;
            Err(Stopped::Refused(Box::new(Refusal::not_running(&server))))
        }
        Err(Unanswered::Unsure | Unanswered::Unauthenticated { kept: true }) => {
            let id = Text::new(&kept.id)?;
            Err(Stopped::Refused(Box::new(Refusal::unsure(&id))))
        }
        Err(Unanswered::Fault(_)) => Err(Stopped::Fault(Error::Plane)),
    }
}

/// Returns the refusal `server_untrusted`, for `cause`: the client called no server it cannot
/// trust with the token.
fn untrusted(cause: &str) -> Stopped {
    match Text::new(cause) {
        Ok(cause) => Stopped::Refused(Box::new(Refusal::server_untrusted(&cause))),
        Err(fault) => Stopped::Fault(fault.into()),
    }
}

/// Returns the leaf and the task of what a kept act says, where it is an act on a task.
pub(crate) fn on_task(says: &str) -> Option<(String, String)> {
    let said: Value = serde_json::from_str(says).ok()?;
    let leaf = said.get("leaf")?.as_str()?.to_owned();
    let task = said.pointer("/args/task")?.as_str()?.to_owned();
    Some((leaf, task))
}

/// Adds each of `more` to `list` that it does not hold yet.
pub(crate) fn joined(list: &mut Vec<String>, more: &[String]) {
    for one in more {
        if !list.contains(one) {
            list.push(one.clone());
        }
    }
}

/// Returns what came of a call that is no act, a signal, a read or a wait, made to `server`: its
/// answer, or why it has none, as the leaf answers it.
///
/// # Errors
///
/// [`Stopped::Refused`] with the server's refusal, relayed; with `server_untrusted` where the
/// client called no server it cannot trust with the token; with `not_running` where no server
/// answered at `server`; with `unavailable` where no whole answer came, which the same line, made
/// again, answers as it would have. [`Error::Plane`] where the answer was of no shape.
pub(crate) fn called<T>(server: &str, came: Result<T, Unanswered>) -> Result<T, Stopped> {
    match came {
        Ok(answer) => Ok(answer),
        Err(Unanswered::Refused { refusal, .. }) => Err(Stopped::Refused(refusal)),
        Err(Unanswered::Unauthenticated { .. }) => {
            Err(Stopped::Refused(Box::new(Refusal::unauthenticated())))
        }
        Err(Unanswered::Untrusted { cause }) => Err(untrusted(cause)),
        Err(Unanswered::Unreached) => Err(Stopped::Refused(Box::new(Refusal::not_running(
            &Text::new(server)?,
        )))),
        Err(Unanswered::Unsure) => Err(Stopped::Refused(Box::new(Refusal::unavailable()))),
        Err(Unanswered::Fault(_)) => Err(Stopped::Fault(Error::Plane)),
    }
}
