// SPDX-License-Identifier: Apache-2.0
//! One call, from its head to its answer: who calls, its route and method, its principal and its
//! space, in that order; then its body, read within its bounds and as its route's shape; then the
//! machine's answer, through `Speak`, written as the wire writes it.
//!
//! The host comes first, for every call of a development server. Health answers without a token;
//! every other call is let in by the identity seam, so that a call it refuses learns nothing more,
//! whatever its path. A call answered before
//! its body is read, health or a refusal, has its body read off first (`body::read_off`).
//!
//! A `rule` that names a role the server's settings declare, its charter, is refused `chartered`
//! before the machine is asked, as a space the settings do not serve is refused before it: the
//! host made those roles stand as the owner before it listened, and the settings are their one
//! writer.
//!
//! A wait is held for its `seconds` (`wait::seconds`) while it holds one of the waits' share of the
//! connections, and is refused `busy` where the share is full. The held clock's route asks the
//! seam to let the call in, and takes no principal, as it moves the server's time and is no one's act; where the server
//! holds no clock it is no route.

use std::collections::BTreeMap;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use hyper::body::Incoming;
use hyper::http::request::Parts;
use hyper::{Method, Request, Response};
use machine::{Acted, Failed, Heard, Identity, Speak, Unidentified};
use tokio::sync::{Semaphore, watch};
use wire::{Act, ActName, Advance, Advanced, Natural, Open, Read, Signal, Text};

use crate::answer::{self, Mode};
use crate::body::{self, Cut};
use crate::bounds::Bounds;
use crate::caller;
use crate::clock::{Clock, FURTHEST, HeldClock};
use crate::race::{Raced, raced};
use crate::refused::Refused;
use crate::route::{self, Call, Route};
use crate::wait;

/// What every connection of a server shares: the machine it asks, the seam it lets calls in by,
/// the mode it states, the clock it holds, the bounds it holds callers to, the waits' share of
/// the connections, where the server is in its run, and the roles its settings declare.
pub(crate) struct Serving<M> {
    /// The machine, which every call is asked of.
    pub(crate) machine: Arc<M>,
    /// The identity seam's adapter, which every call but health is let in by.
    pub(crate) identity: Arc<dyn Identity>,
    /// The mode every answer states.
    pub(crate) mode: Mode,
    /// The clock the store reads, held or the system's.
    pub(crate) clock: Clock,
    /// The bounds of a call.
    pub(crate) bounds: Bounds,
    /// The waits' share of the connections, a permit for each wait held.
    pub(crate) waits: Semaphore,
    /// What the host is told of each call the machine took to no answer, where it gave one.
    pub(crate) told: Option<Told>,
    /// Where the server is in its run, which readiness and the waits read.
    pub(crate) phase: watch::Sender<Phase>,
    /// The roles the server's settings declare, whose `rule` it refuses.
    pub(crate) chartered: Vec<Text>,
}

/// Where a server is in its run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// It serves, and is ready where the machine reads its anchor and its store.
    Serving,
    /// It was stopped to drain: it serves on, and is not ready, so that whoever sends it calls
    /// stops.
    Draining,
    /// It accepts no more: it lets every wait go, and the other calls in flight end.
    Closing,
}

/// What a host is told of a call the machine took to no answer.
pub(crate) type Told = Box<dyn Fn(&Failed) + Send + Sync>;

/// A call whose head was taken.
enum Admitted {
    /// A call on liveness.
    Live,
    /// A call on readiness.
    Ready,
    /// A move of the held clock.
    Clock(Arc<HeldClock>),
    /// A call on the space the machine serves, by the principal it states.
    Call {
        /// The call.
        call: Call,
        /// The principal it states.
        principal: Text,
        /// The attributes the identity seam asserts for it, by name.
        asserted: BTreeMap<String, String>,
    },
}

impl<M: Speak> Serving<M> {
    /// Returns the answer to `request`.
    ///
    /// # Errors
    ///
    /// [`Cut`] where its body does not come whole within its time, or its caller leaves: its
    /// connection is then closed with no answer.
    pub(crate) async fn answer(&self, request: Request<Incoming>) -> Result<Response<String>, Cut> {
        let (head, body) = request.into_parts();
        let answered = match self.admitted(&head).await {
            Ok(Admitted::Live) => {
                body::read_off(&head, body, &self.bounds).await?;
                return Ok(answer::healthy(self.mode));
            }
            Ok(Admitted::Ready) => {
                body::read_off(&head, body, &self.bounds).await?;
                if self.ready().await {
                    return Ok(answer::healthy(self.mode));
                }
                Err(Refused::Unavailable)
            }
            Ok(Admitted::Clock(clock)) => match body::whole(&head, body, &self.bounds).await? {
                Ok(bytes) => moved(&clock, &bytes, self.bounds.pass_time).await,
                Err(refused) => Err(refused),
            },
            Ok(Admitted::Call {
                call,
                principal,
                asserted,
            }) => match body::whole(&head, body, &self.bounds).await? {
                Ok(bytes) => {
                    let called = Called {
                        call,
                        principal: &principal,
                        asserted: &asserted,
                        query: head.uri.query(),
                    };
                    if call == Call::Wait {
                        // A wait is let go, unanswered, once the server closes.
                        match raced(pin!(self.closing()), self.called(called, &bytes)).await {
                            Raced::Done(waited) => waited,
                            Raced::Stopped(()) => return Err(Cut),
                        }
                    } else {
                        self.called(called, &bytes).await
                    }
                }
                Err(refused) => Err(refused),
            },
            Err(refused) => {
                body::read_off(&head, body, &self.bounds).await?;
                Err(refused)
            }
        };
        Ok(match answered {
            Ok(shape) => answer::shaped(self.mode, shape),
            Err(refused) => answer::refused(self.mode, refused),
        })
    }

    /// Takes the head `head`: its host in development, health, what it presents to the identity
    /// seam, its route and method, its principal and its space, in that order; the held clock's
    /// route, no principal and no space. A call the seam refuses is refused before its route is
    /// read, but for a principal stated wrong in development, which only a route that takes one
    /// refuses, as a fault of its form.
    async fn admitted(&self, head: &Parts) -> Result<Admitted, Refused> {
        if self.mode == Mode::Development && !caller::names_us(head) {
            return Err(Refused::ForeignHost);
        }
        let path = head.uri.path();
        let route = route::route(path);
        match (route, &head.method) {
            (Some(Route::Live), &Method::GET) => return Ok(Admitted::Live),
            (Some(Route::Ready), &Method::GET) => return Ok(Admitted::Ready),
            _ => {}
        }
        let identified = match self
            .identity
            .identify(&caller::presented(&head.headers))
            .await
        {
            Err(Unidentified::Unstated(said)) => Err(said),
            Err(unidentified) => return Err(Refused::unidentified(unidentified)),
            Ok(identified) => Ok(identified),
        };
        let holding = match &self.clock {
            Clock::Held(clock) => Some(clock),
            Clock::System => None,
        };
        let Some(route) = route.filter(|route| *route != Route::Clock || holding.is_some()) else {
            return Err(Refused::UnknownRoute(path.to_owned()));
        };
        if head.method != route.method() {
            return Err(Refused::WrongMethod {
                method: head.method.as_str().to_owned(),
                allowed: route.allowed(),
            });
        }
        let (space, call) = match (route, holding) {
            (Route::Live, _) => return Ok(Admitted::Live),
            (Route::Ready, _) => return Ok(Admitted::Ready),
            (Route::Clock, Some(clock)) => return Ok(Admitted::Clock(Arc::clone(clock))),
            (Route::Clock, None) => return Err(Refused::UnknownRoute(path.to_owned())),
            (Route::Call { space, call }, _) => (space, call),
        };
        let identified = identified.map_err(Refused::Malformed)?;
        let principal = Text::new(&identified.principal).map_err(|_| Refused::Fault)?;
        let served = (route::decoded(space))
            .and_then(|name| Text::new(&name).ok())
            .is_some_and(|name| self.machine.serves_named(&name));
        if !served {
            return Err(Refused::UnknownSpace(space.to_owned()));
        }
        Ok(Admitted::Call {
            call,
            principal,
            asserted: identified.asserted,
        })
    }

    /// Returns whether the server is ready: it was not stopped, and the machine read its anchor
    /// and its store within the bound on readiness's time.
    async fn ready(&self) -> bool {
        if *self.phase.borrow() != Phase::Serving {
            return false;
        }
        let read = tokio::time::timeout(self.bounds.ready_time, self.machine.ready()).await;
        matches!(read, Ok(Ok(())))
    }

    /// Returns once the server closes: it accepts no more.
    async fn closing(&self) {
        let mut phase = self.phase.subscribe();
        drop(phase.wait_for(|phase| *phase == Phase::Closing).await);
    }

    /// Returns what the machine answers `called`, whose body is `bytes`, written as the wire writes
    /// it.
    async fn called(&self, called: Called<'_>, bytes: &[u8]) -> Result<String, Refused> {
        let principal = called.principal;
        match called.call {
            Call::Act => {
                let act: Act = shaped(serde_json::from_slice(bytes))?;
                if let Some(role) = self.chartered(&act) {
                    return Err(Refused::Chartered(role));
                }
                match self
                    .machine
                    .act(principal, called.asserted, &act)
                    .await
                    .map_err(|f| self.failed(f))?
                {
                    Acted::Receipt(receipt) => written(serde_json::to_string(&receipt)),
                    Acted::Refused { refusal, rule } => Err(Refused::Plane {
                        refusal: Box::new(refusal),
                        rule,
                    }),
                }
            }
            Call::Signal => {
                let signal: Signal = shaped(serde_json::from_slice(bytes))?;
                match (self.machine.heard(principal, &signal).await).map_err(|f| self.failed(f))? {
                    Heard::Kept(signalled) => written(serde_json::to_string(&signalled)),
                    Heard::Refused { refusal, rule } => Err(Refused::Plane {
                        refusal: Box::new(refusal),
                        rule,
                    }),
                }
            }
            Call::Read => {
                let read: Read = shaped(serde_json::from_slice(bytes))?;
                let seen = self.machine.viewed(principal, &read).await;
                written(serde_json::to_string(&seen.map_err(|f| self.failed(f))?))
            }
            Call::Wait => {
                let read: Read = shaped(serde_json::from_slice(bytes))?;
                let seconds = wait::seconds(called.query).map_err(Refused::Malformed)?;
                let Ok(_share) = self.waits.try_acquire() else {
                    return Err(Refused::Busy);
                };
                let waited = self.machine.waited(principal, &read, seconds).await;
                written(serde_json::to_string(&waited.map_err(|f| self.failed(f))?))
            }
        }
    }

    /// Returns the role that `act` declares, where it is a `rule` and the server's settings declare
    /// the role it names.
    fn chartered(&self, act: &Act) -> Option<Text> {
        if act.act != Open::Known(ActName::Rule) {
            return None;
        }
        let named = act.declared.first().and_then(serde_json::Value::as_str)?;
        (self.chartered.iter())
            .find(|role| role.as_str() == named)
            .cloned()
    }

    /// Returns what the server answers a call the machine took to no answer, having told the host
    /// of it where the answer carries no word of what failed: all but not built, whose words the
    /// answer carries.
    fn failed(&self, failed: Failed) -> Refused {
        if let Some(tell) = &self.told {
            match failed {
                Failed::NotBuilt(_) => {}
                Failed::Fault(_) | Failed::Store(_) | Failed::Unsure(_) => tell(&failed),
            }
        }
        Refused::from(failed)
    }
}

/// A call on the space, with what of its head it is answered by.
struct Called<'a> {
    /// The call.
    call: Call,
    /// The principal it states.
    principal: &'a Text,
    /// The attributes the identity seam asserts for it, by name, which an act carries.
    asserted: &'a BTreeMap<String, String>,
    /// Its route's query, which gives a wait's length.
    query: Option<&'a str>,
}

/// Moves the held clock `clock` as the move in `bytes` says, and answers the time it holds once
/// the courier's loop has passed at it, written as the wire writes it.
///
/// # Errors
///
/// `malformed`, where the body is not a move, or moves the clock past [`FURTHEST`], which it
/// refuses before it moves; `unavailable`, where no pass at the time it holds is reported within
/// `within`: the clock stays moved, and the same move sent again waits for a pass again.
async fn moved(clock: &HeldClock, bytes: &[u8], within: Duration) -> Result<String, Refused> {
    let advance: Advance = shaped(serde_json::from_slice(bytes))?;
    let to = advance.to.get();
    if to > FURTHEST {
        return Err(Refused::Malformed(format!(
            "`to` is {to}, past {FURTHEST}, the last second of the year 9999, the furthest the \
             held clock moves to"
        )));
    }
    let now = clock.moved(to);
    tokio::time::timeout(within, clock.passed(now))
        .await
        .map_err(|_| Refused::Unavailable)?;
    written(serde_json::to_string(&Advanced::new(Natural::from(now))))
}

/// Returns a body as the wire's reader `read` it into a shape.
///
/// # Errors
///
/// `malformed`, with what the reader said, where the body is not JSON or not the shape.
fn shaped<T>(read: serde_json::Result<T>) -> Result<T, Refused> {
    read.map_err(|said| Refused::Malformed(said.to_string()))
}

/// Returns a shape as the JSON library `wrote` it, as the wire writes it.
///
/// # Errors
///
/// A fault, where it could not be written.
fn written(wrote: serde_json::Result<String>) -> Result<String, Refused> {
    wrote.map_err(|_| Refused::Fault)
}

/// Returns the answer to `request` that `serving` gives, for hyper.
///
/// # Errors
///
/// As [`Serving::answer`].
pub(crate) async fn answered<M: Speak>(
    serving: Arc<Serving<M>>,
    request: Request<Incoming>,
) -> Result<Response<String>, Cut> {
    serving.answer(request).await
}
