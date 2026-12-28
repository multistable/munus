// SPDX-License-Identifier: Apache-2.0
//! What serves a start of `serve`, composed: the embedded store and its anchor, in memory or in
//! the data directory ([`kept`]), or the store on Postgres beside an anchor in a directory
//! ([`postgres`]), which `munus migrate` makes or moves forward; the store's clock, the system's or the held one ([`clock`]);
//! one machine for the one space, made where it is new, the roles its settings declare made to stand
//! in it as its owner ([`charter`]); the seam that nudges the space's follower
//! and the courier's loop, each by its own listener ([`seam`]); the follower and the loop, each
//! started again after a pause when it fails, the failure told to the log ([`loops`]), as is a
//! call's, said once and then counted while it repeats ([`repeats`]); what tells the log each act
//! that lands and each task that ends ([`landed`]); the identity seam the start names,
//! development's over its token or the OIDC adapter over its issuers ([`identity`]); the door's
//! adapter over HTTP that rings each bell a pass leaves, under the policy and with the token the
//! start's settings name; and `api-http` in the start's mode, at its address and port, and beside it
//! `api-a2a` at a port of its own where the start serves A2A ([`a2a`]), on tokio's runtime of
//! several threads, until `SIGINT`, `SIGTERM` or its store found put back, which stops both. On the
//! system's clock, a data directory that keeps a time ahead of it is refused ([`clock::ahead`]).
//!
//! [`Composed`]'s start makes all of it and listens before it returns, so `server.ready`, which
//! the command tree writes once it returns, says a port that is listened on. Every rule it meets
//! is the crate's that owns it; this module only joins them. It copies a store for `munus backup`
//! too ([`backup`]), puts a copy back in a data directory for `munus restore` ([`restore`]), and
//! migrates one on Postgres for `munus migrate`.

mod a2a;
mod backup;
mod charter;
mod clock;
mod doors;
mod identity;
mod kept;
mod landed;
mod loops;
mod postgres;
mod repeats;
mod restore;
mod seam;

use std::future::{Future, poll_fn};
use std::io::{self, ErrorKind};
use std::net::SocketAddrV4;
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::Duration;

use api_http::{Clock, HeldClock, Mode, Server};
use cli::serve::settings::Mode as Moded;
use cli::serve::{
    Asked, Event, FILE, Identity, LOCK, Logs, Migrated, Postgres, Serve, Serving, Storage, Why,
};
use cli::{Ahead, AheadOf, Error, Unstarted};
use kernel::shape::ledger::{Name, Space};
use kernel::shape::parties::Principal;
use listen::Stop;
use machine::follow::Through;
use machine::spell::mark::{self, Judged, Marked};
use machine::{Failed, Machine, Setting};
use store::Anchor;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;
use tokio::signal::unix::{Signal, SignalKind, signal};
use tokio::sync::{Notify, watch};

use self::clock::Hands;
use self::kept::{Absent, Locked, Place, SystemDisk};
use self::landed::Telling;
use self::loops::Kept;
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
        let lock = locking(start);
        match start.storage() {
            Storage::Memory => {
                let (place, anchor) = kept::memory(MEMORY, hands)?;
                if start.address().port() != 0 {
                    // Found by its port, as an earlier server there was: its ids begin apart from
                    // that one's, which a session or a front may still keep.
                    let from = kept::apart(&space, clock::since_the_epoch());
                    let from = runtime.block_on(anchor.advance(from));
                    from.map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
                }
                let handles = opened(start, place)?;
                listening(
                    runtime,
                    start,
                    (handles, anchor, None, held, seam),
                    log,
                    bound,
                )
            }
            Storage::Directory(directory) => {
                let kept = kept::directory(&SystemDisk, directory, lock, hands);
                let (place, anchor, lock) = runtime.block_on(kept)?;
                let handles = opened(start, place)?;
                let composing = (handles, anchor, Some(lock), held, seam);
                listening(runtime, start, composing, log, bound)
            }
            Storage::Postgres(postgres) => {
                let (place, store, courier) = runtime.block_on(postgres::served(postgres))?;
                let entered = runtime.block_on(postgres::entered(&store, &space))?;
                let absent = if entered {
                    Absent::Refused(postgres::unanchored(&space, &postgres.data))
                } else {
                    Absent::Made
                };
                let (anchor, lock) = kept::anchored(&SystemDisk, &postgres.data, lock, absent)?;
                if entered {
                    runtime.block_on(postgres::anchored(&anchor, &space, &postgres.data))?;
                }
                let handles = (store, courier, Box::new(place) as Box<dyn Send>);
                let composing = (handles, anchor, Some(lock), held, seam);
                listening(runtime, start, composing, log, bound)
            }
        }
    }
}

impl cli::serve::Backing for Composed {
    fn backup(
        &self,
        stored: cli::serve::Stored<'_>,
        into: &mut (dyn std::io::Write + Send),
    ) -> Result<cli::serve::Backed, Error> {
        backup::copied(stored, into)
    }
}

impl cli::serve::Migrating for Composed {
    fn migrate(&self, postgres: &Postgres, asked: Asked) -> Result<Migrated, Error> {
        postgres::migrated(postgres, asked)
    }
}

/// Returns the file of a start's data directory whose lock orders the starts on it: the
/// development token's, where development's identity keeps one there, and the empty lock's where
/// a call is known by an issuer's token.
fn locking(start: &Serve) -> &'static str {
    match start.identity() {
        Identity::Development(_) => FILE,
        Identity::Issuers(_) => LOCK,
    }
}

/// Returns two handles on the embedded store at `place`, for the machine and the courier's loop,
/// and the place, which they need while they stand.
///
/// # Errors
///
/// [`Error::Unstarted`] as [`kept::unserved`] and [`kept::stepped`] give it, where one is not
/// opened.
fn opened(start: &Serve, place: Place) -> Result<Handles<store_embedded::Embedded<Hands>>, Error> {
    let unopened = |error| {
        Error::Unstarted(kept::unserved(
            start.storage(),
            kept::stepped(&error, Unstarted::Unopened),
        ))
    };
    let (store, courier) = (
        place.open().map_err(unopened)?,
        place.open().map_err(unopened)?,
    );
    Ok((store, courier, Box::new(place)))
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

/// Two handles on a store, the machine's and the courier's loop's, and the place they are opened
/// on, which they need while they stand.
type Handles<S> = (S, S, Box<dyn Send>);

/// What a start is served on: the store's handles, the anchor, the data directory's lock where
/// it holds one, the held clock where there is one, and the seam.
type Composing<S, A> = (Handles<S>, A, Option<Locked>, Option<Arc<HeldClock>>, Seam);

/// What serves a start once it listens: the runtime, the server and the place it keeps the
/// store at, which the store's handles need while they stand.
struct Listening<S: Kept, A: Anchor + Send + Sync + 'static> {
    /// The runtime every task runs on.
    runtime: Runtime,
    /// The server, listening.
    server: Server<Machine<S, A>>,
    /// The port its listener holds.
    port: u16,
    /// What serves A2A beside it, with the port its own listener holds, where the start does.
    edge: Option<(api_a2a::Server<Machine<S, A>>, u16)>,
    /// What stops it: `SIGINT` at once, and `SIGTERM` or the machine's word of its store put back
    /// under it after a drain.
    signals: (Signal, Signal, Arc<Notify>),
    /// How long a drain serves on, its readiness failing, before it accepts no more.
    drain: Duration,
    /// The failures told to the log, whose counts are written at the stop.
    repeats: Arc<Repeats>,
    /// What tells the log what lands, until the stop.
    landed: Telling<S, A>,
    /// Where the store is kept, held while the server stands.
    _place: Box<dyn Send>,
}

/// Makes the space of `start`, as [`made`] does, on the store at `place` and the anchor `anchor`,
/// telling the log of a restore it recorded and what came of its charter's roles, then gives back
/// the data directory's lock where it holds one, so that a start on the same directory reads them
/// as they stand; starts the follower and the
/// courier's loop; and listens on the start's address and A2A's, each bound by `bind` before either
/// serves, all on `runtime`.
fn listening<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: Runtime,
    start: &Serve,
    ((store, courier, place), anchor, lock, held, seam): Composing<S, A>,
    log: Arc<dyn Logs>,
    bind: Bind,
) -> Result<Box<dyn Serving>, Error> {
    let setting = Setting::new(
        Space(Name(start.space().to_owned())),
        Principal(Name(start.owner().to_owned())),
    );
    let door = Arc::new(doors::rung(start.doors())?);
    let chartering = (start.charter().names().into_iter()).map(Name).collect();
    let machine = Machine::new(store, anchor, setting)
        .nudging(seam.clone())
        .ringing(door.clone())
        .chartering(chartering)
        .limiting((start.charter().lines().into_iter()).map(Name).collect());
    let (charted, present) = made(&runtime, start, &machine, held.as_deref())?;
    let moved = Arc::new(Notify::new());
    let told = Arc::clone(&moved);
    let machine = machine.refusing(landed::refusals(Arc::clone(&log), start.space()));
    // `notify_one`, whose permit keeps a tell made before the host waits; `notify_waiters` loses it.
    let machine = machine.telling_put_back(move || told.notify_one());
    drop(lock);
    let (listener, port) = listened(&runtime, start.address(), bind, Unstarted::Taken)?;
    let beside = match start.a2a() {
        Some(a2a) => {
            let address = Address::new(*start.address().ip(), a2a.port);
            let bound = match listened(&runtime, address, bind, Unstarted::TakenA2a) {
                Err(Error::Unstarted(Unstarted::TakenA2a)) if a2a.gives_way => {
                    let anywhere = Address::new(*start.address().ip(), 0);
                    listened(&runtime, anywhere, bind, Unstarted::TakenA2a)?
                }
                bound => bound?,
            };
            Some((a2a, bound))
        }
        None => None,
    };
    let signals = signals(&runtime)?;
    let machine = Arc::new(machine);
    let space = start.space().to_owned();
    for event in &charted {
        log.event(event)?;
    }
    let repeats = Arc::new(Repeats::new(Arc::clone(&log)));
    loops::spawn(
        &runtime,
        (&machine, courier, &seam, held.as_ref()),
        (&space, &repeats, &door),
    );
    let dropping = Arc::clone(&log);
    let landed = Telling::started(
        &runtime,
        (&machine, present),
        (&space, &seam),
        (log, &repeats),
    );
    let clock = held.map_or(Clock::System, Clock::Held);
    let identity = identity::identified(start.identity()).map_err(Error::Unidentified)?;
    let mode = match start.mode() {
        Moded::Development => Mode::Development,
        Moded::Production => Mode::Production,
    };
    let telling = Arc::clone(&repeats);
    let edge = match beside {
        Some((a2a, (socket, port))) => {
            let shared = (Arc::clone(&machine), Arc::clone(&identity));
            let edge = a2a::edge(start, a2a, (socket, port), shared, &repeats)?;
            Some((edge, port))
        }
        None => None,
    };
    let server = Server::new(listener, machine, identity, mode, clock)
        .telling(move |failed| loops::told(&telling, &space, Event::CallFailed, failed))
        .stating(wire::Text::new(crate::RELEASE)?, move || dropping.dropped());
    Ok(Box::new(Listening {
        runtime,
        server,
        port,
        edge,
        signals: (signals.0, signals.1, moved),
        drain: start.drain(),
        repeats,
        landed,
        _place: place,
    }))
}

/// Returns the signals that stop the server, `SIGINT` and `SIGTERM`, heard on `runtime` from here
/// on.
///
/// # Errors
///
/// [`Unstarted::Unrun`], where the system lets one not be heard.
fn signals(runtime: &Runtime) -> Result<(Signal, Signal), Error> {
    let _entered = runtime.enter();
    let unrun = |_| Error::Unstarted(Unstarted::Unrun);
    Ok((
        signal(SignalKind::interrupt()).map_err(unrun)?,
        signal(SignalKind::terminate()).map_err(unrun)?,
    ))
}

/// Makes the space of `start` on `machine` where it is new, and the roles of its charter stand in
/// it, returning what came of them, in this order: the store's mark read and judged, writing
/// nothing, the start refused `store_ahead` where a later release marked it ([`mark::judged`]);
/// the store's time read, which may move the store's clock forward, the clock `held` where it is
/// one starting at it, the start refused on the system's clock where the store keeps a time ahead
/// of it; the mark raised to this build's spelling, judged again ([`mark::marked`]); then the space
/// made; the store judged against its anchor, a restore through the port owed its reaction
/// recorded, the start refused `anchor_behind` or `era_behind` where the two are out of step
/// ([`kept::behind`]), and the restore it recorded told as `restore.recorded`, after the ready
/// line and before the charter's lines ([`kept::recorded`]); the charter applied, and the place
/// its ledger then stands at, from which the log tells what lands ([`landed`]). A start refused
/// for its clock leaves the mark as it was.
fn made<S: Kept, A: Anchor + Send + Sync + 'static>(
    runtime: &Runtime,
    start: &Serve,
    machine: &Machine<S, A>,
    held: Option<&HeldClock>,
) -> Result<(Vec<Event>, Through), Error> {
    let unserved = |step| Error::Unstarted(kept::unserved(start.storage(), step));
    let unmade = |error: store::Error| kept::unmade(start.storage(), &error);
    let ahead = |holds| {
        Error::Ahead(Ahead {
            of: AheadOf::Spelling,
            holds,
            reads: machine::spell::SPELLING,
        })
    };
    if let Judged::Ahead(holds) = runtime
        .block_on(mark::judged(machine.store()))
        .map_err(unmade)?
    {
        return Err(ahead(holds));
    }
    let kept = runtime.block_on(machine.store().time()).map_err(unmade)?;
    match held {
        Some(held) => {
            held.moved(kept.0);
        }
        None if clock::ahead(kept, clock::seconds()) => {
            return Err(Error::Unstarted(Unstarted::Ahead));
        }
        None => {}
    }
    let failed = |failed: Failed| match failed {
        Failed::Store(error) => unmade(error),
        Failed::NotBuilt(_)
        | Failed::Refuses(_)
        | Failed::PutBack(_)
        | Failed::Fault(_)
        | Failed::Unsure(_) => unserved(Unstarted::Unmade),
    };
    if let Marked::Ahead(holds) = runtime
        .block_on(mark::marked(machine.store()))
        .map_err(unmade)?
    {
        return Err(ahead(holds));
    }
    runtime.block_on(machine.make()).map_err(failed)?;
    let found = runtime.block_on(machine.restored()).map_err(failed)?;
    kept::behind(&found, start.space())?;
    let mut told: Vec<Event> = (kept::recorded(&found, start.space()).into_iter())
        .map(Event::RestoreRecorded)
        .collect();
    told.extend(charter::applied(runtime, machine, start.charter())?);
    let present = runtime.block_on(machine.present()).map_err(failed)?;
    Ok((told, present))
}

impl<S: Kept, A: Anchor + Send + Sync + 'static> Serving for Listening<S, A> {
    fn port(&self) -> u16 {
        self.port
    }

    fn a2a_port(&self) -> Option<u16> {
        self.edge.as_ref().map(|(_, port)| *port)
    }

    fn serve(self: Box<Self>) -> Result<Why, Error> {
        let Self {
            runtime,
            server,
            edge,
            signals: (mut interrupt, mut terminate, put_back),
            drain,
            repeats,
            landed,
            ..
        } = *self;
        let mut why = None;
        let asked = async {
            let stopped = stopped(&mut interrupt, &mut terminate, &put_back).await;
            why = Some(stopped);
            match stopped {
                Why::Interrupted => Stop::Now,
                Why::Terminated | Why::StoreMoved => Stop::Draining(drain),
            }
        };
        let (stop, told) = watch::channel(None);
        let api = async {
            (server.run(a2a::stopping(told.clone())).await)
                .map_err(|_| Error::Unstarted(Unstarted::Unbound))
        };
        let edge = a2a::served(edge.map(|(edge, _)| edge), told.clone());
        let ran = runtime.block_on(a2a::both(api, edge, asked, &stop));
        landed.ended(&runtime, ENDING);
        runtime.shutdown_timeout(ENDING);
        repeats.ended();
        ran?;
        why.ok_or(Error::Ended)
    }
}

/// Returns the listener that `bind` gives at `address`, on `runtime`, and the port it holds.
///
/// # Errors
///
/// `taken` where another program listens there, which another port clears; [`Unstarted::Unbound`]
/// where the system refuses otherwise, which no port named is sure to clear; and
/// [`Unstarted::Unrun`] where the runtime does not take the listener.
fn listened(
    runtime: &Runtime,
    address: Address,
    bind: Bind,
    taken: Unstarted,
) -> Result<(TcpListener, u16), Error> {
    let listener = bind(address).map_err(|error| {
        let in_use = error.kind() == ErrorKind::AddrInUse;
        Error::Unstarted(if in_use { taken } else { Unstarted::Unbound })
    })?;
    let _entered = runtime.enter();
    let listener =
        TcpListener::from_std(listener).map_err(|_| Error::Unstarted(Unstarted::Unrun))?;
    let port = listener
        .local_addr()
        .map_err(|_| Error::Unstarted(Unstarted::Unbound))?
        .port();
    Ok((listener, port))
}

/// Returns once `interrupt` or `terminate` is received, or the machine tells `put_back` it found
/// its store put back, saying which: told once or many times, it is told.
async fn stopped(interrupt: &mut Signal, terminate: &mut Signal, put_back: &Notify) -> Why {
    let mut moved = pin!(put_back.notified());
    poll_fn(|context| {
        if interrupt.poll_recv(context).is_ready() {
            Poll::Ready(Why::Interrupted)
        } else if terminate.poll_recv(context).is_ready() {
            Poll::Ready(Why::Terminated)
        } else if moved.as_mut().poll(context).is_ready() {
            Poll::Ready(Why::StoreMoved)
        } else {
            Poll::Pending
        }
    })
    .await
}

#[cfg(test)]
mod tests;
