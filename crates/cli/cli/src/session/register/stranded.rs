// SPDX-License-Identifier: Apache-2.0
//! A start at a key whose session cannot be called: one an earlier release kept for a server whose
//! host is not plain, in itself or in an act it keeps. Every other leaf refuses it
//! `server_not_plain`; a start that names a plain server takes the seat there, sends nothing to
//! the old spelling, and, once its take is answered, replaces the file, giving up each act kept for
//! that spelling and naming it. A start that names no plain server, or is not answered, leaves the
//! file as it was.

use std::sync::LazyLock;

use serde_json::{Value, json};
use wire::{Act, Natural, Open, Reason, Receipt, Refusal};

use super::super::Stopped;
use super::super::act::{self, Credential, Sent, answered, begins, keep};
use super::super::file::{Session, Sessions, state_directory};
use super::super::key::Key;
use crate::{Error, World};

/// The schema of the start's `given_up`.
pub(super) static GIVEN_UP: LazyLock<Value> = LazyLock::new(|| {
    json!({
        "description": "Where the session kept at the key could not be called, as an earlier release kept it for a server whose host is not plain: each act it kept for that server, given up without being sent, by its id and the line it was. Read what became of each on the plane.",
        "type": "array",
        "items": {
            "type": "object",
            "properties": { "id": { "type": "string" }, "says": { "type": "string" } },
            "required": ["id", "says"],
            "additionalProperties": false
        }
    })
});

/// Returns the session kept at `key` in `world` where it cannot be called; none where none is kept
/// there, or the one kept there can be.
///
/// # Errors
///
/// [`Error::Session`] where the state directory is none, or the file cannot be read.
pub(super) fn found(world: &World, key: &Key) -> Result<Option<Session>, Stopped> {
    let sessions = Sessions::at(&state_directory(world).ok_or(Error::Session)?)?;
    let session = sessions.read(key.text.as_str())?;
    Ok(session.filter(|session| session.unplain().is_some()))
}

/// Returns what a start reached, `reached`, where the session at its key, `found`, cannot be
/// called: a start that names no server, or names none plainly, has no host to call, and is
/// refused as every other leaf there is.
///
/// # Errors
///
/// [`Stopped::Refused`] with `server_not_plain` where `found` is a session and `reached` was
/// refused `no_server`, or `invalid_setting` for the server; else what `reached` stopped with.
pub(super) fn reached<T>(
    reached: Result<T, Stopped>,
    found: Option<&Session>,
) -> Result<T, Stopped> {
    match (reached, found) {
        (Err(Stopped::Refused(refusal)), Some(found)) if unnamed(&refusal) => {
            found.plain()?;
            Err(Stopped::Refused(refusal))
        }
        (reached, _) => reached,
    }
}

/// Whether `refusal` says that a start names no server it can call: `no_server`, or
/// `invalid_setting` for `--server`, `MUNUS_SERVER` or a profile's `server`.
fn unnamed(refusal: &Refusal) -> bool {
    let setting = (refusal.details().get("setting")).and_then(Value::as_str);
    match refusal.reason() {
        Open::Known(Reason::NoServer) => true,
        Open::Known(Reason::InvalidSetting) => setting.is_some_and(|setting| {
            ["--server", crate::profile::SERVER].contains(&setting) || setting.ends_with(": server")
        }),
        Open::Known(_) | Open::Unknown(_) => false,
    }
}

/// Takes the seat by `act` for `start`, the session it begins, at a key whose session `found`
/// cannot be called, sending nothing to its server; and, once the take is answered, writes `start`
/// in its place, going on with each act `found` keeps for a plain host ([`begins`]). Returns the
/// receipt, the session begun, and the ids and lines of the acts given up, as the leaf prints them.
///
/// The take's retry is kept nowhere before its first attempt, since the file is left as it was
/// until an answer: a lost answer leaves the old session, and the same line run again takes the
/// seat anew, which fences this take.
///
/// # Errors
///
/// What [`answered`] gives of a take that was not answered, the file left as it was; and
/// [`Error::Session`] where the file cannot be written.
pub(super) fn begun(
    world: &World,
    (sessions, credential): (&Sessions, &Credential),
    found: Session,
    mut start: Session,
    (act, says): (Act, String),
) -> Result<(Receipt, Session, Vec<Value>), Stopped> {
    let kept = keep(&start, says, &act, Some(start.value()))?;
    let came = act::send(world, credential, &Sent::First(Box::new(act), kept.clone()));
    let receipt = answered(&kept, came)?;
    let hold = receipt.opened.first().ok_or(Error::Plane)?;
    start.hold = Some(hold.fact.as_str().to_owned());
    start.incarnation = receipt.incarnation.as_ref().map(Natural::get);
    let given_up = (found.stranded.iter())
        .map(|stranded| json!({ "id": stranded.id, "says": stranded.says }))
        .collect();
    let begun = begins(found, start);
    sessions.write(&begun, world.random())?;
    Ok((receipt, begun, given_up))
}
