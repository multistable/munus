// SPDX-License-Identifier: Apache-2.0
//! An act's life through its session: the session found at the world's key, and its token; the
//! act's literal retry written into the session's file before its first attempt, keyed by what it
//! says; the first attempt, or, where the same line was left unsure before, its retry sent again;
//! and the answer settled. A receipt, or a refusal that no earlier attempt can undo, removes the
//! retry; a lost answer keeps it, and the leaf answers `unsure` with the act's id.

use client::{Retry, Server};
use serde_json::{Map, Value};
use wire::{Act, Receipt, Refusal, Text};

use super::Stopped;
use super::file::{Change, Session, Sessions, state_directory};
use super::kept::{Kept, says};
use super::key::{Key, key, own};
use crate::serve::{FILE, Token};
use crate::{Call, Error, Unanswered, World, act_id};

/// What an act's leaf makes of its arguments: the act, under the id given, made as the session's
/// seat where the arguments state nothing else, in the world given.
pub(crate) type Make = fn(&Session, &Map<String, Value>, Text, &World) -> Result<Act, Stopped>;

/// The session a leaf acts through: the sessions it is kept among, its key, and the session.
pub(crate) struct Through {
    /// The sessions of the world's state directory.
    pub sessions: Sessions,
    /// The key, as the leaf found it.
    pub key: Key,
    /// The session kept at the key, which is the leaf's own.
    pub session: Session,
}

/// Returns the session that a leaf in `world` acts through: the one at its key, where it is its
/// own.
///
/// # Errors
///
/// [`Stopped::Refused`] with `no_session` where none is kept at the key, or the one kept there is
/// another's; and the refusals and faults of [`key`].
pub(crate) fn through(world: &World) -> Result<Through, Stopped> {
    let key = key(world, None)?;
    let none = || Stopped::Refused(Box::new(Refusal::no_session(&key.text)));
    let state = state_directory(world).ok_or_else(none)?;
    let sessions = Sessions::of(&state);
    let session = (sessions.read(key.text.as_str())?)
        .filter(|session| own(world, &key, session))
        .ok_or_else(none)?;
    Ok(Through {
        sessions,
        key,
        session,
    })
}

/// Returns the token kept in the data directory that `session` names, read at this call.
///
/// # Errors
///
/// [`Stopped::Refused`] with `token_unreadable`, its path, where it is missing or unreadable to
/// this user; [`Error::Session`] where the sessions' owner cannot be read.
pub(crate) fn token(sessions: &Sessions, session: &Session) -> Result<Token, Stopped> {
    Token::read_kept(&session.data, sessions.owner()?).ok_or_else(|| {
        let path = session.data.join(FILE).to_string_lossy().into_owned();
        match Text::new(&crate::bound::cut(&path)) {
            Ok(path) => Stopped::Refused(Box::new(Refusal::token_unreadable(&path))),
            Err(fault) => Stopped::from(fault),
        }
    })
}

/// What a leaf sends: an act never sent, with the retry kept for it; or the retry of the same
/// line, kept from before, sent again.
pub(crate) enum Sent {
    /// The act, sent for the first time, and what was kept of it.
    First(Box<Act>, Kept),
    /// What was kept of the same line before, its retry sent again.
    Again(Kept),
}

impl Sent {
    /// Returns what was kept of the act.
    pub(crate) const fn kept(&self) -> &Kept {
        match self {
            Self::First(_, kept) | Self::Again(kept) => kept,
        }
    }
}

/// Takes the act that the leaf at `path` makes of `args` with `make`, through the session at the
/// world's key, and returns its receipt.
///
/// # Errors
///
/// The refusals and faults of [`through`], [`token`], `make` and [`settled`].
pub(crate) fn acted(
    world: &World,
    path: &str,
    args: &Map<String, Value>,
    make: Make,
) -> Result<Receipt, Stopped> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let token = token(&sessions, &session)?;
    let says = says(path, args);
    let sent = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut session = (found.filter(|session| own(world, &key, session)))
            .ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_session(&key.text))))?;
        if let Some(kept) = session.unsure.iter().find(|kept| kept.says == says) {
            return Ok((Change::Keep, Sent::Again(kept.clone())));
        }
        let act = make(&session, args, act_id(world.random())?, world)?;
        let kept = keep(&session, says, &act, None)?;
        session.unsure.push(kept.clone());
        Ok((
            Change::Write(Box::new(session)),
            Sent::First(Box::new(act), kept),
        ))
    })?;
    let came = send(world, &token, &sent);
    settled(world, &sessions, &key, sent.kept(), came)
}

/// Sends the act that `make` makes of `says`, its retry kept first in the file at `key`: the one
/// `opened` turns what is kept there, or nothing, into; or, where that file keeps the same line's
/// retry, that retry sent again. Settles what came, and returns the receipt with what was kept.
///
/// # Errors
///
/// What `opened` and `make` stop with, and the refusals and faults of [`settled`].
pub(crate) fn kept_first(
    world: &World,
    (sessions, key, token): (&Sessions, &Key, &Token),
    says: String,
    opened: impl FnOnce(Option<Session>) -> Result<Session, Stopped>,
    make: impl FnOnce(String) -> Result<(Act, Kept), Stopped>,
) -> Result<(Receipt, Kept), Stopped> {
    let sending = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut file = opened(found)?;
        if let Some(kept) = file.unsure.iter().find(|kept| kept.says == says) {
            return Ok((Change::Keep, Sent::Again(kept.clone())));
        }
        let (act, kept) = make(says)?;
        file.unsure.push(kept.clone());
        Ok((
            Change::Write(Box::new(file)),
            Sent::First(Box::new(act), kept),
        ))
    })?;
    let came = send(world, token, &sending);
    let receipt = settled(world, sessions, key, sending.kept(), came)?;
    Ok((receipt, sending.kept().clone()))
}

/// Returns what is kept of `act`, made through `session`, which says `says`: its id, and its
/// literal retry, as the client would hand it back; and `start`, for a take that starts a session.
///
/// # Errors
///
/// [`Error::Session`] where the session's server is no URL a client calls; [`Error::Plane`] where
/// the act is one no server could read.
pub(crate) fn keep(
    session: &Session,
    says: String,
    act: &Act,
    start: Option<Value>,
) -> Result<Kept, Stopped> {
    let server = session
        .server
        .parse::<Server>()
        .map_err(|_| Error::Session)?;
    let retry = Retry::of(
        &server,
        &Text::new(&session.principal)?,
        &Text::new(&session.space)?,
        act,
    )
    .map_err(|_| Error::Plane)?;
    Ok(Kept {
        id: act.id.as_str().to_owned(),
        says,
        retry,
        start,
    })
}

/// Sends what `sent` holds, with `token`: the act, or its retry again, each where its retry says.
pub(crate) fn send(world: &World, token: &Token, sent: &Sent) -> Result<Receipt, Unanswered> {
    let retry = &sent.kept().retry;
    let call = Call {
        server: retry.server(),
        token: token.as_str(),
        principal: retry.principal(),
        space: retry.space(),
    };
    match sent {
        Sent::First(act, _) => world.plane().act(&call, act),
        Sent::Again(kept) => world.plane().again(&call, &kept.retry),
    }
}

/// Settles what came of the act that `kept` keeps, in the session at `key`: a receipt, or a
/// refusal that no earlier attempt can undo, removes it, and a start that landed begins its
/// session with the hold its receipt opened; a lost answer keeps it. A take of a task that landed
/// names the task among those the session took and the open turn's pulls name, sent first or
/// again; an answer, a refuse or a release that landed ends its task, which no pull names then. A file left with no hold and
/// nothing kept, a start that never landed, is removed.
///
/// # Errors
///
/// [`Stopped::Refused`] with the plane's refusal, relayed; with `not_running` where no server
/// answered at the act's address; with `unsure`, the act's id, where no answer said whether it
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
        Ok(_) | Err(Unanswered::Refused { kept: false, .. } | Unanswered::Fault(_))
    );
    if decided {
        let opened = (came.as_ref().ok())
            .and_then(|receipt| receipt.opened.first())
            .map(|fact| fact.fact.as_str().to_owned());
        sessions.change(key.text.as_str(), world.random(), |found| {
            let Some(mut session) = found else {
                return Ok((Change::Keep, ()));
            };
            session.unsure.retain(|other| other.id != kept.id);
            if let (Some(start), Ok(_)) = (&kept.start, &came) {
                let begun = opened.clone().ok_or(Error::Plane)?;
                let unsure = std::mem::take(&mut session.unsure);
                session = Session {
                    hold: Some(begun),
                    unsure,
                    ..Session::read(start).ok_or(Error::Session)?
                };
            }
            if let (Ok(_), Some((leaf, task))) = (&came, on_task(&kept.says)) {
                match leaf.as_str() {
                    "take" => session.took(&task),
                    "answer" | "refuse" | "release" => session.named.retain(|one| *one != task),
                    _ => {}
                }
            }
            if session.hold.is_none() && session.unsure.is_empty() {
                return Ok((Change::Remove, ()));
            }
            Ok((Change::Write(Box::new(session)), ()))
        })?;
    }
    match came {
        Ok(receipt) => Ok(receipt),
        Err(Unanswered::Refused { refusal, .. }) => Err(Stopped::Refused(refusal)),
        Err(Unanswered::Unreached) => {
            let server = Text::new(&kept.retry.server().to_string())?;
            Err(Stopped::Refused(Box::new(Refusal::not_running(&server))))
        }
        Err(Unanswered::Unsure) => {
            let id = Text::new(&kept.id)?;
            Err(Stopped::Refused(Box::new(Refusal::unsure(&id))))
        }
        Err(Unanswered::Fault(_)) => Err(Stopped::Fault(Error::Plane)),
    }
}

/// Returns the leaf and the task of what a kept act says, where it is an act on a task.
fn on_task(says: &str) -> Option<(String, String)> {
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
/// [`Stopped::Refused`] with the server's refusal, relayed; with `not_running` where no server
/// answered at `server`; with `unavailable` where no whole answer came, which the same line, made
/// again, answers as it would have. [`Error::Plane`] where the answer was of no shape.
pub(crate) fn called<T>(server: &str, came: Result<T, Unanswered>) -> Result<T, Stopped> {
    match came {
        Ok(answer) => Ok(answer),
        Err(Unanswered::Refused { refusal, .. }) => Err(Stopped::Refused(refusal)),
        Err(Unanswered::Unreached) => Err(Stopped::Refused(Box::new(Refusal::not_running(
            &Text::new(server)?,
        )))),
        Err(Unanswered::Unsure) => Err(Stopped::Refused(Box::new(Refusal::unavailable()))),
        Err(Unanswered::Fault(_)) => Err(Stopped::Fault(Error::Plane)),
    }
}

/// Runs `call` with the call `session` makes, `token` read for it.
///
/// # Errors
///
/// [`Error::Session`] where the session's server is no URL a client calls; a fault where its
/// principal or space is no text.
pub(crate) fn calling<T>(
    session: &Session,
    token: &Token,
    call: impl FnOnce(&Call<'_>) -> T,
) -> Result<T, Stopped> {
    let server = session.server.parse().map_err(|_| Error::Session)?;
    Ok(call(&Call {
        server: &server,
        token: token.as_str(),
        principal: &Text::new(&session.principal)?,
        space: &Text::new(&session.space)?,
    }))
}
