// SPDX-License-Identifier: Apache-2.0
//! What serves a start of `serve`, composed: the embedded store and its anchor, in memory or in
//! the data directory ([`kept`]); the store's clock, the system's or the held one ([`clock`]);
//! one machine for the one space, made where it is new; the seam that nudges the space's follower
//! and the courier's loop, each by its own listener ([`seam`]); the follower and the loop, each
//! started again after a pause when it fails, the failure told to the log ([`loops`]), as is a
//! call's, said once and then counted while it repeats ([`repeats`]); the identity seam the
//! start names, development's over its token or the OIDC adapter over its issuers; the door's
//! adapter over HTTP that rings each bell a pass leaves, under the policy and with the token the
//! start's settings name; and `api-http` in the start's mode, at its address and port, on a
//! runtime of tokio's on several threads, until `SIGINT` or `SIGTERM`. On the system's clock, a
//! data directory that keeps a time ahead of it is refused ([`clock::ahead`]).
//!
//! [`Composed`]'s start makes all of it and listens before it returns, so `server.ready`, which
//! the command tree writes once it returns, says a port that is listened on. Every rule it meets
//! is the crate's that owns it; this module only joins them.

mod clock;
mod kept;
mod loops;
mod repeats;
mod seam;

use std::future::poll_fn;
use std::io::{self, ErrorKind};
use std::net::SocketAddrV4;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use api_http::{Clock, HeldClock, Mode, Server};
use cli::serve::settings::Mode as Moded;
use cli::serve::{Doors, Event, Identity, Logs, Serve, Serving, Storage, Why};
use cli::{Error, Unstarted};
use door_http::{Caps, DoorHttp, Policy, Unread};
use identity_oidc::{Issuer, Oidc};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use machine::{Development, Failed, Machine, Setting};
use store::{Anchor, Ledger};
use store_embedded::Embedded;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};

use self::clock::Hands;
use self::kept::{Locked, Place, SystemDisk};
use self::repeats::Repeats;
use self::seam::Seam;

/// The name of the store a start keeps in memory: the process's one start.
const MEMORY: &str = "serve";

/// How long a stopped server's runtime waits for its tasks to end before it leaves them.
const ENDING: Duration = Duration::from_secs(1);

/// The program's composition: what serves each start that the line asks for.
pub struct Composed;

impl cli::serve::Server for Composed {
    fn start(&self, start: &Serve, log: Arc<dyn Logs>) -> Result<Box<dyn Serving>, Error> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
        let space = Space(Name(start.space().to_owned()));
        let seam = Seam::new(std::slice::from_ref(&space), start.clock());
        let held = match start.clock() {
            cli::serve::Clock::System => None,
            cli::serve::Clock::Held => Some(Arc::new(HeldClock::new(clock::seconds(), {
                let seam = seam.clone();
                move || seam.nudge_every()
            }))),
        };
        let hands = held.clone().map_or(Hands::System, Hands::Held);
        match start.storage() {
            Storage::Memory => {
                let (place, anchor) = kept::memory(MEMORY, hands)?;
                listening(
                    runtime,
                    start,
                    (place, anchor, None, held, seam),
                    log,
                    bound,
                )
            }
            Storage::Directory(directory) => {
                let kept = kept::directory(&SystemDisk, directory, hands);
                let (place, anchor, lock) = runtime.block_on(kept)?;
                listening(
                    runtime,
                    start,
                    (place, anchor, Some(lock), held, seam),
                    log,
                    bound,
                )
            }
        }
    }
}

/// The listener a start binds, as the system gives it before the runtime takes it.
type Listener = std::net::TcpListener;

/// The address a start binds.
type Address = SocketAddrV4;

/// How a start binds its address: the system's way, [`bound`], or a test's.
type Bind = fn(Address) -> io::Result<Listener>;

/// Binds `address` on the system, a listener that never blocks, as the runtime takes one.
fn bound(address: Address) -> io::Result<Listener> {
    let listener = Listener::bind(address)?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

/// What a start is served on: where the store is kept, the anchor, the data directory's lock where
/// it holds one, the held clock where there is one, and the seam.
type Composing<A> = (Place, A, Option<Locked>, Option<Arc<HeldClock>>, Seam);

/// What serves a start once it listens: the runtime, the server and the place it keeps the
/// store at, which the store's handles need while they stand.
struct Listening<A: Anchor + Send + Sync + 'static> {
    /// The runtime every task runs on.
    runtime: Runtime,
    /// The server, listening.
    server: Server<Machine<Embedded<Hands>, A>>,
    /// The port its listener holds.
    port: u16,
    /// The signals that stop it, `SIGINT` and `SIGTERM`.
    signals: (Signal, Signal),
    /// The failures told to the log, whose counts are written at the stop.
    repeats: Arc<Repeats>,
    /// Where the store is kept, held while the server stands.
    _place: Place,
}

/// Makes the space of `start` where it is new, on the store at `place` and the anchor `anchor`,
/// then gives back the data directory's lock where it holds one; starts the follower and the
/// courier's loop; and listens on the start's address, bound by `bind`, all on `runtime`; the clock
/// held where `held` is one, which starts at the store's own time, and refused on the system's
/// clock where the store keeps a time ahead of it.
fn listening<A: Anchor + Send + Sync + 'static>(
    runtime: Runtime,
    start: &Serve,
    (place, anchor, lock, held, seam): Composing<A>,
    log: Arc<dyn Logs>,
    bind: Bind,
) -> Result<Box<dyn Serving>, Error> {
    let unserved = |step| Error::Unstarted(kept::unserved(start.storage(), step));
    let unopened = |error| unserved(kept::stepped(&error, Unstarted::Unopened));
    let unmade = |error: &store::Error| unserved(kept::stepped(error, Unstarted::Unmade));
    let (store, courier) = (
        place.open().map_err(unopened)?,
        place.open().map_err(unopened)?,
    );
    let setting = Setting::new(
        Space(Name(start.space().to_owned())),
        Principal(Name(start.owner().to_owned())),
    );
    let door = Arc::new(rung(start.doors()).map_err(|_| Error::Unstarted(Unstarted::Unrun))?);
    let machine = Machine::new(store, anchor, setting)
        .nudging(seam.clone())
        .ringing(door.clone());
    let kept = runtime
        .block_on(machine.store().time())
        .map_err(|error| unmade(&error))?;
    match &held {
        Some(held) => {
            held.moved(kept.0);
        }
        None if clock::ahead(kept, clock::seconds()) => {
            return Err(Error::Unstarted(Unstarted::Ahead));
        }
        None => {}
    }
    runtime
        .block_on(machine.make())
        .map_err(|failed| match &failed {
            Failed::Store(error) => unmade(error),
            Failed::NotBuilt(_) | Failed::Fault(_) | Failed::Unsure(_) => {
                unserved(Unstarted::Unmade)
            }
        })?;
    drop(lock);
    let listener =
        bind(start.address()).map_err(|error| Error::Unstarted(unlistened(error.kind())))?;
    let listener = {
        let _entered = runtime.enter();
        TcpListener::from_std(listener).map_err(|_| Error::Unstarted(Unstarted::Unrun))?
    };
    let port = listener
        .local_addr()
        .map_err(|_| Error::Unstarted(Unstarted::Unbound))?
        .port();
    let signals = {
        let _entered = runtime.enter();
        let unrun = |_| Error::Unstarted(Unstarted::Unrun);
        (
            signal(SignalKind::interrupt()).map_err(unrun)?,
            signal(SignalKind::terminate()).map_err(unrun)?,
        )
    };
    let machine = Arc::new(machine);
    let space = start.space().to_owned();
    let repeats = Arc::new(Repeats::new(log));
    loops::spawn(
        &runtime,
        (&machine, courier, &seam, held.as_ref()),
        (&space, &repeats, &door),
    );
    let clock = held.map_or(Clock::System, Clock::Held);
    let identity = identified(start.identity()).map_err(Error::Unidentified)?;
    let mode = match start.mode() {
        Moded::Development => Mode::Development,
        Moded::Production => Mode::Production,
    };
    let telling = Arc::clone(&repeats);
    let server = Server::new(listener, machine, identity, mode, clock)
        .telling(move |failed| loops::told(&telling, &space, Event::CallFailed, failed));
    Ok(Box::new(Listening {
        runtime,
        server,
        port,
        signals,
        repeats,
        _place: place,
    }))
}

impl<A: Anchor + Send + Sync + 'static> Serving for Listening<A> {
    fn port(&self) -> u16 {
        self.port
    }

    fn serve(self: Box<Self>) -> Result<Why, Error> {
        let Self {
            runtime,
            server,
            signals: (mut interrupt, mut terminate),
            repeats,
            ..
        } = *self;
        let mut why = None;
        let ran = runtime.block_on(server.run(async {
            why = Some(stopped(&mut interrupt, &mut terminate).await);
        }));
        runtime.shutdown_timeout(ENDING);
        repeats.ended();
        ran.map_err(|_| Error::Unstarted(Unstarted::Unbound))?;
        why.ok_or(Error::Ended)
    }
}

/// Returns the door's adapter over HTTP that `doors` say: the addresses that are not public which
/// a bell may reach, under the standard caps, each bell carrying the token in `doors`' file.
///
/// # Errors
///
/// The range that is no range, which the settings' check has refused before.
fn rung(doors: &Doors) -> Result<DoorHttp, Unread> {
    let allow: Vec<&str> = doors.allow.iter().map(String::as_str).collect();
    Ok(DoorHttp::new(
        Policy::read(&allow)?,
        Caps::STANDARD,
        doors.token.clone(),
    ))
}

/// Returns the identity seam's adapter that `identity` names: development's, over its token; or
/// the OIDC adapter over its issuers, on the system's clock.
///
/// # Errors
///
/// The OIDC adapter's words, naming the issuer and why, where it cannot be made: a prefix or an
/// address of keys that the settings' check has refused before, or a client it could not make.
fn identified(identity: &Identity) -> Result<Arc<dyn machine::Identity>, String> {
    Ok(match identity {
        Identity::Development(token) => Arc::new(Development::new(token.as_str())),
        Identity::Issuers(issuers) => {
            Arc::new(Oidc::new(trusted(issuers), Box::new(clock::seconds))?)
        }
    })
}

/// Returns the adapter's issuers that `issuers`, as the settings name them, are: each its `iss`,
/// the address of its keys, its audience, its prefix and the organisation its tokens must name.
fn trusted(issuers: &[cli::serve::settings::Issuer]) -> Vec<Issuer> {
    (issuers.iter())
        .map(|issuer| Issuer {
            issuer: issuer.issuer.clone(),
            jwks: issuer.jwks.clone(),
            audience: issuer.audience.clone(),
            prefix: issuer.prefix.clone(),
            org: issuer.org.clone(),
        })
        .collect()
}

/// Returns why a start did not come to listen where its bind failed as `kind` says: another
/// program at the port, which another port clears; or a refusal of the system's own, which no port
/// named is sure to clear.
fn unlistened(kind: ErrorKind) -> Unstarted {
    if kind == ErrorKind::AddrInUse {
        Unstarted::Taken
    } else {
        Unstarted::Unbound
    }
}

/// Returns once `interrupt` or `terminate` is received, saying which.
async fn stopped(interrupt: &mut Signal, terminate: &mut Signal) -> Why {
    poll_fn(|context| {
        if interrupt.poll_recv(context).is_ready() {
            Poll::Ready(Why::Interrupted)
        } else if terminate.poll_recv(context).is_ready() {
            Poll::Ready(Why::Terminated)
        } else {
            Poll::Pending
        }
    })
    .await
}

#[cfg(test)]
mod tests;
