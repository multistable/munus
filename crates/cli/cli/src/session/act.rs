// SPDX-License-Identifier: Apache-2.0
//! An act's life through its session: the session found at the world's key, and its credential; the
//! act's literal retry written into the session's file before its first attempt, keyed by what it
//! says; the first attempt, or, where the same line was left unsure before, its retry sent again;
//! and the answer settled. A receipt, or a refusal that no earlier attempt can undo, removes the
//! retry; a lost answer keeps it, and the leaf answers `unsure` with the act's id. Where a served
//! munus does not take the session's credential, the credential is got again once and the act's
//! retry sent again, as every call is made again once so ([`renewed`]).

use client::{Retry, Server};
use serde_json::{Map, Value};
use wire::{Act, Receipt, Refusal, Text};

use super::Stopped;
use super::file::{AsSeat, Change, Reach, Session, Sessions, state_directory};
use super::kept::{Kept, says};
use super::key::{Key, key, own};
use crate::bound::cut;
use crate::profile::credential::{self, Got, Ungot};
use crate::profile::{Profile, Unread};
use crate::serve::{FILE, Token};
use crate::{Call, Error, Unanswered, World, act_id};

mod ended;

pub(crate) use ended::{answered, begins, called, joined, on_task, settled};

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
/// another's; with `server_not_plain` where it cannot be called ([`Session::plain`]); and the
/// refusals and faults of [`key`].
pub(crate) fn through(world: &World) -> Result<Through, Stopped> {
    let key = key(world, None)?;
    let none = || Stopped::Refused(Box::new(Refusal::no_session(&key.text)));
    let state = state_directory(world).ok_or_else(none)?;
    let sessions = Sessions::of(&state);
    let session = (sessions.read(key.text.as_str())?)
        .filter(|session| own(world, &key, session))
        .ok_or_else(none)?;
    session.plain(key.text.as_str())?;
    Ok(Through {
        sessions,
        key,
        session,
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
/// The refusals and faults of [`through`], [`credential`], `make` and [`settled`].
pub(crate) fn acted(
    world: &World,
    path: &str,
    args: &Map<String, Value>,
    make: Make,
) -> Result<Receipt, Stopped> {
    acted_as(world, path, args, make).map(|(receipt, _)| receipt)
}

/// Takes the act as [`acted`] does, and returns its receipt with whose seat it was made as
/// ([`Session::made`]).
///
/// # Errors
///
/// As [`acted`].
pub(crate) fn acted_as(
    world: &World,
    path: &str,
    args: &Map<String, Value>,
    make: Make,
) -> Result<(Receipt, AsSeat), Stopped> {
    let Through {
        sessions,
        key,
        session,
    } = through(world)?;
    let credential = credential(world, &sessions, &session)?;
    let says = says(path, args);
    let sent = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut session = (found.filter(|session| own(world, &key, session)))
            .ok_or_else(|| Stopped::Refused(Box::new(Refusal::no_session(&key.text))))?;
        if let Some((change, kept)) = marked(&mut session, |kept| kept.says == says) {
            return Ok((change, Sent::Again(kept)));
        }
        let mut act = make(&session, args, act_id(world.random())?, world)?;
        act.under = session.under(&act.made_as);
        let kept = keep(&session, says, &act, None)?;
        session.unsure.push(kept.clone());
        Ok((
            Change::Write(Box::new(session)),
            Sent::First(Box::new(act), kept),
        ))
    })?;
    let came = send(world, &credential, &sent);
    let receipt = settled(world, &sessions, &key, sent.kept(), came)?;
    Ok((receipt, session.made(sent.kept())))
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
    (sessions, key, credential): (&Sessions, &Key, &Credential),
    says: String,
    opened: impl FnOnce(Option<Session>) -> Result<Session, Stopped>,
    make: impl FnOnce(String) -> Result<(Act, Kept), Stopped>,
) -> Result<(Receipt, Kept), Stopped> {
    let sending = sessions.change(key.text.as_str(), world.random(), |found| {
        let mut file = opened(found)?;
        if let Some((change, kept)) = marked(&mut file, |kept| kept.says == says) {
            return Ok((change, Sent::Again(kept)));
        }
        let (act, kept) = make(says)?;
        file.unsure.push(kept.clone());
        Ok((
            Change::Write(Box::new(file)),
            Sent::First(Box::new(act), kept),
        ))
    })?;
    let came = send(world, credential, &sending);
    let receipt = settled(world, sessions, key, sending.kept(), came)?;
    Ok((receipt, sending.kept().clone()))
}

/// Picks up the act under `id` in the file at `key`, to send its retry again: marks it there, under
/// the file's lock, and returns it; none where the file keeps none under it.
///
/// # Errors
///
/// The refusals and faults of [`Sessions::change`].
pub(crate) fn picked_up(
    world: &World,
    (sessions, key): (&Sessions, &Key),
    id: &str,
) -> Result<Option<Kept>, Stopped> {
    sessions.change(key.text.as_str(), world.random(), |found| {
        let picked = found.and_then(|mut file| marked(&mut file, |kept| kept.id == id));
        Ok(picked.map_or((Change::Keep, None), |(change, kept)| (change, Some(kept))))
    })
}

/// Marks the act of `file` that `which` finds as one another run than its maker's sends again, and
/// returns it, with the change that writes the mark: none where the act was marked before.
fn marked(file: &mut Session, which: impl Fn(&Kept) -> bool) -> Option<(Change, Kept)> {
    let kept = file.unsure.iter_mut().find(|kept| which(kept))?;
    let before = std::mem::replace(&mut kept.again, true);
    let kept = kept.clone();
    let change = if before {
        Change::Keep
    } else {
        Change::Write(Box::new(file.clone()))
    };
    Some((change, kept))
}

/// Returns what is kept of `act`, made through `session`, which says `says`: its id, and its
/// literal retry, as the client would hand it back; and `start`, for a take that starts a session.
///
/// `session` is one that can be called: one that [`through`] or [`Sessions::called`] gave, or one
/// the command made for a server it parsed.
///
/// # Errors
///
/// [`Error::Session`] where the session's server is none this release takes; [`Error::Plane`]
/// where the act is one no server could read.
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
    let principal = session.principal().map(Text::new).transpose()?;
    let retry = Retry::of(
        &server,
        principal.as_ref(),
        &Text::new(&session.space)?,
        act,
    )
    .map_err(|_| Error::Plane)?;
    Ok(Kept {
        id: act.id.as_str().to_owned(),
        says,
        retry,
        start,
        again: false,
    })
}

/// Sends what `sent` holds, with `credential`, the last got of it ([`Credential::latest`]): the
/// act, or its retry again, each where its retry says; and, where a served munus did not take the
/// credential, sends it once more with the credential got again ([`renewed`]): as it was first sent
/// where no attempt can have landed, since a call whose credential is not taken records nothing,
/// and as its retry where one may have.
pub(crate) fn send(
    world: &World,
    credential: &Credential,
    sent: &Sent,
) -> Result<Receipt, Unanswered> {
    let latest = credential.latest(world);
    let credential = latest.as_ref().unwrap_or(credential);
    let retry = &sent.kept().retry;
    let first = |token: &str| match sent {
        Sent::First(act, _) => world.plane().act(&aimed(retry, token), act),
        Sent::Again(_) => world.plane().again(&aimed(retry, token), retry),
    };
    let came = first(credential.as_str());
    let landed = matches!(&came, Err(Unanswered::Unauthenticated { kept: true }));
    renewed(world, credential, came, |token| {
        if landed {
            world.plane().again(&aimed(retry, token), retry)
        } else {
            first(token)
        }
    })
}

/// What lets a call in.
#[derive(Debug)]
pub(crate) enum Credential {
    /// A development server's token, read from its data directory at this call.
    Kept(Token),
    /// A served munus's credential, as this process got it.
    Got(Got),
}

impl Credential {
    /// Returns the text a call carries after `Bearer`.
    pub(crate) fn as_str(&self) -> &str {
        match self {
            Self::Kept(token) => token.as_str(),
            Self::Got(got) => got.as_str(),
        }
    }

    /// Returns what a call goes out with in its place: a served munus's credential, as this process
    /// got it last, so that a call after a renewal never goes out with the one the server refused;
    /// none for a development server's token, which stands for the whole run.
    fn latest(&self, world: &World) -> Option<Self> {
        match self {
            Self::Kept(_) => None,
            Self::Got(got) => Some(Self::Got(credential::latest(got, world.fetched()))),
        }
    }
}

/// Returns what lets the calls of `session`, kept among `sessions`, in: its data directory's token,
/// read at this call, for a development server; the profile's credential for a served munus.
///
/// # Errors
///
/// [`Stopped::Refused`] with `token_unreadable`, its path, where a development server's token is
/// missing or unreadable to this user; the refusals of [`got`] for a served munus;
/// [`Error::Session`] where the sessions' owner cannot be read.
pub(crate) fn credential(
    world: &World,
    sessions: &Sessions,
    session: &Session,
) -> Result<Credential, Stopped> {
    match &session.reach {
        Reach::Local { data, .. } => Token::read_kept(data, sessions.owner()?)
            .map(Credential::Kept)
            .ok_or_else(|| {
                let path = data.join(FILE).to_string_lossy().into_owned();
                match Text::new(&cut(&path)) {
                    Ok(path) => Stopped::Refused(Box::new(Refusal::token_unreadable(&path))),
                    Err(fault) => Stopped::from(fault),
                }
            }),
        Reach::Served => Ok(Credential::Got(got(world)?)),
    }
}

/// Returns a served munus's credential in `world`, as its profile says where it comes from
/// ([`credential::got`]).
///
/// # Errors
///
/// [`Stopped::Refused`] with `invalid_setting` where the profile cannot be read; `no_credential`
/// where it names none; `credential_unusable`, where it came from and why, where the command or
/// the variable gave none that a call can carry.
pub(crate) fn got(world: &World) -> Result<Got, Stopped> {
    let profile = Profile::read(&|name| world.variable(name)).map_err(unread)?;
    let Some((source, _)) = profile.source() else {
        return Err(Stopped::Refused(Box::new(Refusal::no_credential())));
    };
    let (wait, _) = profile.wait();
    credential::got(source, wait, &|name| world.variable(name), world.fetched()).map_err(ungot)
}

/// Returns the credential got again in `world` for a call the server did not take `got` for
/// ([`credential::again`]); none where it is not got again.
///
/// # Errors
///
/// [`Stopped::Refused`] with `credential_unusable` where the command, run again, gave none that a
/// call can carry.
fn got_again(world: &World, got: &Got) -> Result<Option<Got>, Stopped> {
    credential::again(got, world.fetched()).map_err(ungot)
}

/// Returns the refusal `invalid_setting` of a profile's setting not understood.
pub(crate) fn unread(unread: Unread) -> Stopped {
    match unread.refusal() {
        Ok(refusal) => Stopped::Refused(Box::new(refusal)),
        Err(fault) => Stopped::from(fault),
    }
}

/// Returns the refusal `credential_unusable` of a credential not got.
fn ungot(ungot: Ungot) -> Stopped {
    match ungot.refusal() {
        Ok(refusal) => Stopped::Refused(Box::new(refusal)),
        Err(fault) => Stopped::from(fault),
    }
}

/// Returns the call that sends `retry` where it says, with `token`.
fn aimed<'a>(retry: &'a Retry, token: &'a str) -> Call<'a> {
    Call {
        server: retry.server(),
        token,
        principal: retry.principal(),
        space: retry.space(),
    }
}

/// Returns what came of a call made with `credential`, `came`; but where a served munus did not
/// take the credential, what came of `again`, made once with the credential got again
/// ([`got_again`]): an act's retry, or the same call. Where none can be got again, or the
/// one got again is not taken either, the call is refused `credential_refused`, an act's retry
/// kept where an attempt may have landed. A development server's token is never read again, and
/// what came of it stays as it came.
pub(crate) fn renewed<T>(
    world: &World,
    credential: &Credential,
    came: Result<T, Unanswered>,
    again: impl FnOnce(&str) -> Result<T, Unanswered>,
) -> Result<T, Unanswered> {
    let (Credential::Got(got), Err(Unanswered::Unauthenticated { kept })) = (credential, &came)
    else {
        return came;
    };
    let kept = *kept;
    // `credential_refused` of the credential `got`, naming where it came from, an act's retry
    // kept where `kept` says.
    let refused = |got: &Got, kept| match got.source() {
        Ok(source) => Err(Unanswered::Refused {
            refusal: Box::new(Refusal::credential_refused(&source)),
            kept,
        }),
        Err(fault) => Err(Unanswered::Fault(fault.to_string())),
    };
    match got_again(world, got) {
        Ok(Some(fresh)) => match again(fresh.as_str()) {
            Err(Unanswered::Unauthenticated { kept: later }) => refused(&fresh, kept || later),
            other => other,
        },
        Ok(None) => refused(got, kept),
        Err(Stopped::Refused(refusal)) => Err(Unanswered::Refused { refusal, kept }),
        Err(Stopped::Fault(fault)) => Err(Unanswered::Fault(fault.to_string())),
    }
}

/// Runs `call` with the call `session` makes, with `credential`, the last got of it
/// ([`Credential::latest`]); and once more where a served munus did not take it, got again
/// ([`renewed`]).
///
/// # Errors
///
/// [`Error::Session`] where the session's server is no URL a client calls; a fault where its
/// principal or space is no text.
pub(crate) fn calling<T>(
    world: &World,
    session: &Session,
    credential: &Credential,
    call: impl Fn(&Call<'_>) -> Result<T, Unanswered>,
) -> Result<Result<T, Unanswered>, Stopped> {
    let latest = credential.latest(world);
    let credential = latest.as_ref().unwrap_or(credential);
    let server = session.server.parse().map_err(|_| Error::Session)?;
    let principal = session.principal().map(Text::new).transpose()?;
    let space = Text::new(&session.space)?;
    let made = |token: &str| {
        call(&Call {
            server: &server,
            token,
            principal: principal.as_ref(),
            space: &space,
        })
    };
    Ok(renewed(world, credential, made(credential.as_str()), made))
}
