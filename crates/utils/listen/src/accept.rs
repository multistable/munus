// SPDX-License-Identifier: Apache-2.0
//! A listener's run: it accepts each connection while it holds fewer than its bound, serves each on
//! a task of its own with hyper's HTTP/1.1, one call to a connection, until its [`Stop`]. Stopped
//! now, it accepts no more and drops every connection it holds, a call in the middle among them.
//! Stopped to drain, it tells its [`Phases`] so first, while it serves on for the time the stop
//! gives, so that whoever sends it calls can learn to stop; then it accepts no more, lets each call
//! in flight end within the bound on a drain's time, and drops what is left.

use std::error::Error;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use hyper::body::{Body, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioTimer;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::task::JoinSet;
use tokio::time::Instant;

use super::body::Cut;
use super::bounds::Bounds;
use super::race::{Raced, raced};
use super::stall::Unstalled;

/// How long a listener waits after it fails to accept a connection, as when the process has no
/// file left to open, before it tries again.
const AFTER_A_FAILED_ACCEPT: Duration = Duration::from_millis(100);

/// How a listener stops.
///
/// # Examples
///
/// ```
/// use std::time::Duration;
///
/// use munus_listen::Stop;
///
/// assert_ne!(Stop::Now, Stop::Draining(Duration::from_secs(5)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// At once: it accepts no more, and drops every connection it holds, a call in the middle
    /// among them.
    Now,
    /// After a drain: it is draining at once, while it serves on for this long, so that whoever
    /// sends it calls can learn to stop; then it accepts no more, and lets each call in flight end
    /// within the bound on a drain's time, dropping what is left.
    Draining(Duration),
}

/// Where a listener is in its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// It serves.
    Serving,
    /// It was stopped to drain: it serves on, so that whoever sends it calls stops.
    Draining,
    /// It accepts no more: after a drain, the calls in flight end; at a stop at once, they are
    /// dropped already.
    Closing,
}

/// The phase of one listener, told by its run and read by what answers its calls: each copy is of
/// the same one.
#[derive(Clone, Debug)]
pub struct Phases(watch::Sender<Told>);

/// A listener's phase as its run told it, with when its drain ends, where it was stopped to drain.
#[derive(Clone, Copy, Debug)]
struct Told {
    /// The phase.
    phase: Phase,
    /// When its drain ends, by tokio's clock.
    ends: Option<Instant>,
}

impl Phases {
    /// Returns the phase of a listener that serves.
    #[must_use]
    pub fn new() -> Self {
        Self(watch::Sender::new(Told {
            phase: Phase::Serving,
            ends: None,
        }))
    }

    /// Returns where the listener is in its run.
    #[must_use]
    pub fn now(&self) -> Phase {
        self.0.borrow().phase
    }

    /// Returns what is left of the listener's drain, once it no longer serves: none while it
    /// serves, and nothing once its drain is over, or where it was stopped at once.
    #[must_use]
    pub(crate) fn left(&self) -> Option<Duration> {
        let told = *self.0.borrow();
        (told.phase != Phase::Serving).then(|| {
            (told.ends).map_or(Duration::ZERO, |ends| {
                ends.saturating_duration_since(Instant::now())
            })
        })
    }

    /// Returns once the listener accepts no more, however it was stopped: after a drain, while the
    /// calls in flight end; at a stop at once, once every connection is dropped.
    pub async fn closed(&self) {
        let mut told = self.0.subscribe();
        drop(told.wait_for(|told| told.phase == Phase::Closing).await);
    }

    /// Returns once the listener no longer serves: at the start of a drain, or at a stop at once,
    /// so that a call held open can end before the calls in flight are let end.
    pub async fn draining(&self) {
        let mut told = self.0.subscribe();
        drop(told.wait_for(|told| told.phase != Phase::Serving).await);
    }

    /// Returns once a call held for a caller whose credential holds for `lasts`, or does not run
    /// out where none is given, is held no longer: at the start of the listener's drain, or once
    /// the credential stops holding, whichever comes first. Its holder then answers what it has.
    pub async fn unheld(&self, lasts: Option<Duration>) {
        let expired = async {
            match lasts {
                Some(lasts) => tokio::time::sleep(lasts).await,
                None => std::future::pending().await,
            }
        };
        raced(pin!(self.draining()), expired).await;
    }

    /// Tells that the listener is at `phase`, its drain ending at `ends` where it drains.
    fn tell(&self, phase: Phase, ends: Option<Instant>) {
        self.0.send_replace(Told { phase, ends });
    }
}

impl Default for Phases {
    fn default() -> Self {
        Self::new()
    }
}

/// What answers each call a listener takes.
pub trait Answers: Send + Sync + 'static {
    /// The body of an answer: a text, or a stream where one is held open.
    type Body: Body<Data: Send, Error: Into<Box<dyn Error + Send + Sync>>> + Send + 'static;

    /// Returns the answer to `request`.
    ///
    /// The listener reads no body: it is the answer's to read, before it is returned, whole
    /// ([`whole`](super::whole)) or off ([`read_off`](super::read_off)), within the bounds the
    /// listener runs with. An answer returned with the body unread closes its connection with bytes
    /// left on it, so its caller may read a reset in the answer's place, and cannot tell whether its
    /// call was taken.
    ///
    /// # Errors
    ///
    /// [`Cut`] where the call is cut off: its connection is then closed with no answer.
    fn answer(
        &self,
        request: Request<Incoming>,
    ) -> impl Future<Output = Result<Response<Self::Body>, Cut>> + Send;
}

/// Serves `listener`, each call answered by `answers`, within `bounds`, telling `phases` where it is,
/// until `stop` is ready; then stops as it says ([`Stop`]), before it returns: `phases` is then
/// [`Phase::Closing`].
pub async fn run<A: Answers>(
    listener: TcpListener,
    answers: Arc<A>,
    bounds: Bounds,
    phases: Phases,
    stop: impl Future<Output = Stop>,
) {
    let mut accepting = Accepting {
        listener,
        bounds,
        slots: Arc::new(Semaphore::new(bounds.connections)),
        connections: JoinSet::new(),
    };
    if let Stop::Draining(serving_on) = accepting.until(&answers, stop).await {
        let ends = Instant::now().checked_add(serving_on);
        phases.tell(Phase::Draining, ends);
        let served_on =
            ends.map_or_else(|| tokio::time::sleep(serving_on), tokio::time::sleep_until);
        accepting.until(&answers, served_on).await;
        phases.tell(Phase::Closing, ends);
        let Accepting {
            listener,
            mut connections,
            ..
        } = accepting;
        drop(listener);
        let ended = async { while connections.join_next().await.is_some() {} };
        drop(tokio::time::timeout(bounds.drain_time, ended).await);
        connections.shutdown().await;
        return;
    }
    let Accepting {
        listener,
        mut connections,
        ..
    } = accepting;
    connections.shutdown().await;
    drop(listener);
    // Told once no call is left to hear it: what waits for it here is a task of the user's own.
    phases.tell(Phase::Closing, None);
}

/// What a running listener accepts connections with: the listener, its bounds, its connections'
/// slots, and the connections it serves.
struct Accepting {
    /// The listener.
    listener: TcpListener,
    /// The bounds it holds its callers to.
    bounds: Bounds,
    /// The slots, one taken for each connection held.
    slots: Arc<Semaphore>,
    /// The connections served, each on a task of its own.
    connections: JoinSet<()>,
}

impl Accepting {
    /// Accepts each connection while it holds fewer than its bound, each call answered by
    /// `answers`, until `stop` is ready; returns what `stop` gives.
    async fn until<A: Answers, T>(&mut self, answers: &Arc<A>, stop: impl Future<Output = T>) -> T {
        let mut stop = pin!(stop);
        loop {
            let acquired = Arc::clone(&self.slots).acquire_owned();
            let slot = match raced(stop.as_mut(), acquired).await {
                Raced::Stopped(stopped) => return stopped,
                Raced::Done(Ok(slot)) => slot,
                Raced::Done(Err(_)) => return stop.await,
            };
            match raced(stop.as_mut(), self.listener.accept()).await {
                Raced::Stopped(stopped) => return stopped,
                Raced::Done(Ok((stream, _))) => {
                    let served = connection(Arc::clone(answers), self.bounds, stream, slot);
                    self.connections.spawn(served);
                }
                Raced::Done(Err(_)) => tokio::time::sleep(AFTER_A_FAILED_ACCEPT).await,
            }
            while self.connections.try_join_next().is_some() {}
        }
    }
}

/// Serves one connection, `stream`, with hyper's HTTP/1.1 within `bounds`, its call answered by
/// `answers`, holding `slot` until it closes: one call, then the connection closes. A head that
/// does not come whole in its time, a caller that leaves and a call cut off each close it with no
/// answer; a caller that stops reading its answer closes it once nothing more of the answer is
/// taken for the bound on a stall.
async fn connection<A: Answers>(
    answers: Arc<A>,
    bounds: Bounds,
    stream: TcpStream,
    slot: OwnedSemaphorePermit,
) {
    let service = service_fn(move |request| {
        let answers = Arc::clone(&answers);
        async move { answers.answer(request).await }
    });
    let mut builder = http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(bounds.head_time)
        .max_buf_size(bounds.head)
        .max_headers(bounds.headers)
        .keep_alive(false)
        .auto_date_header(false);
    let _closed = builder
        .serve_connection(Unstalled::new(stream, bounds.stall_time), service)
        .await;
    drop(slot);
}
