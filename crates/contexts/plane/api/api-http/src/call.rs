// SPDX-License-Identifier: Apache-2.0
//! One call, from its head to its answer: who calls, its route and method, its principal and its
//! space, in that order; then its body, read within its bounds and strictly as its route's shape
//! (`known`); then the machine's answer, through `Speak`, written as the wire writes it.
//!
//! The host comes first, for every call of a development server. Health answers without a token;
//! every other call is let in by the identity seam, so that a call it refuses learns nothing more,
//! whatever its path. A call answered before
//! its body is read, health or a refusal, has its body read off first (`listen::read_off`).
//!
//! A space's health is read by the space's owner alone: the machine says what the plane shows, and
//! the server adds the release and the count of its log's dropped lines its host stated
//! ([`Stated`]); a principal that is not the owner is refused `not_holder`, as one that does not
//! hold what it reads. The operator's metrics are read so too, of the space the machine serves,
//! and written as the page collectors read (`metrics`) only once the machine has given them.
//!
//! A wait is held for its `seconds` (`wait::parameters`) while it holds one of the waits' share of the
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
use listen::{Answers, Came, Cut, Held, Phase, Phases, Raced, raced};
use machine::{Acted, Awaited, Failed, Heard, Identity, Speak, Unidentified};
use wire::{Advanced, Health, Natural, Read, Refusal, Text, Thing};

use crate::answer::{self, Mode};
use crate::bounds::Bounds;
use crate::caller;
use crate::clock::{Clock, FURTHEST, HeldClock};
use crate::known::Known;
use crate::refused::Refused;
use crate::route::{self, Call, Route};
use crate::wait;

/// What every connection of a server shares: the machine it asks, the seam it lets calls in by,
/// the mode it states, the clock it holds, the bounds it holds callers to, the waits' share of
/// the connections, and where the server is in its run.
pub(crate) struct Serving<M> {
    /// The machine, which every call is asked of.
    pub(crate) machine: Arc<M>,
    /// The identity seam's adapter, which every call but health is let in by.
    pub(crate) identity: Arc<dyn Identity>,
    /// The mode every answer states.
    pub(crate) mode: Mode,
    /// The clock the store reads, held or the system's.
    pub(crate) clock: Clock,
    /// The fields a body may hold; none where a published schema could not be read, and then no
    /// body is taken.
    pub(crate) known: Option<Known>,
    /// The bounds of a call.
    pub(crate) bounds: Bounds,
    /// The waits' share of the connections, a place for each wait held.
    pub(crate) waits: Held,
    /// What the host is told of each call the machine took to no answer, where it gave one.
    pub(crate) told: Option<Told>,
    /// Where the server is in its run, which readiness and the waits read.
    pub(crate) phases: Phases,
    /// What its host states of itself, which a space's health carries, where it stated it.
    pub(crate) stated: Option<Stated>,
}

/// What a host states of itself to the operator, which a space's health carries: its release, and
/// how many lines its log has dropped since it started, read at each call.
pub(crate) struct Stated {
    /// The release of the program that serves.
    pub(crate) version: Text,
    /// How many lines its log has dropped since it started.
    pub(crate) dropped: Box<dyn Fn() -> u64 + Send + Sync>,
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
    /// A read of the operator's metrics, by the principal it states.
    Metrics(Text),
    /// A call on the space the machine serves, by the principal it states.
    Call {
        /// The call.
        call: Call,
        /// The principal it states.
        principal: Text,
        /// The attributes the identity seam asserts for it, by name.
        asserted: BTreeMap<String, String>,
        /// How long its credential still holds, where it runs out.
        lasts: Option<Duration>,
    },
}

impl<M: Speak + 'static> Answers for Serving<M> {
    type Body = String;

    /// Returns the answer to `request`; [`Cut`] where its body does not come whole within its time,
    /// or its caller leaves.
    async fn answer(&self, request: Request<Incoming>) -> Result<Response<String>, Cut> {
        let (head, body) = request.into_parts();
        let answered = match self.admitted(&head).await {
            Ok(Admitted::Live) => {
                self.read_off(&head, body).await?;
                return Ok(answer::healthy(self.mode));
            }
            Ok(Admitted::Ready) => {
                self.read_off(&head, body).await?;
                if self.ready().await {
                    return Ok(answer::healthy(self.mode));
                }
                Err(Refused::Unavailable)
            }
            Ok(Admitted::Metrics(principal)) => {
                self.read_off(&head, body).await?;
                match self.metrics(&principal).await {
                    Ok(page) => return Ok(answer::page(self.mode, page)),
                    Err(refused) => Err(refused),
                }
            }
            Ok(Admitted::Clock(clock)) => match self.whole(&head, body).await? {
                Ok(bytes) => self.moved(&clock, &bytes).await,
                Err(refused) => Err(refused),
            },
            Ok(Admitted::Call {
                call,
                principal,
                asserted,
                lasts,
            }) => match self.whole(&head, body).await? {
                Ok(bytes) => {
                    let called = Called {
                        call,
                        principal: &principal,
                        asserted: &asserted,
                        query: head.uri.query(),
                        lasts,
                    };
                    self.called(called, &bytes).await
                }
                Err(refused) => Err(refused),
            },
            Err(refused) => {
                self.read_off(&head, body).await?;
                Err(refused)
            }
        };
        Ok(match answered {
            Ok(shape) => answer::shaped(self.mode, shape),
            Err(refused) => answer::refused(self.mode, refused),
        })
    }
}

impl<M: Speak> Serving<M> {
    /// Returns the bytes of the body `body` of the call whose head is `head`, or its refusal
    /// `too_large`, once it is read off.
    async fn whole(&self, head: &Parts, body: Incoming) -> Result<Result<Vec<u8>, Refused>, Cut> {
        let came = listen::whole(head, body, &self.bounds.listening()).await?;
        Ok(match came {
            Came::Whole(bytes) => Ok(bytes),
            Came::Over => Err(Refused::TooLarge(self.bounds.body)),
        })
    }

    /// Reads off the body `body` of the call whose head is `head`, answered before it was read.
    async fn read_off(&self, head: &Parts, body: Incoming) -> Result<(), Cut> {
        listen::read_off(head, body, &self.bounds.listening()).await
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
            (Route::Metrics, _) => {
                let identified = identified.map_err(Refused::Malformed)?;
                return Ok(Admitted::Metrics(named(&identified.principal)?));
            }
            (Route::Call { space, call }, _) => (space, call),
        };
        let identified = identified.map_err(Refused::Malformed)?;
        let principal = named(&identified.principal)?;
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
            lasts: identified.lasts,
        })
    }

    /// Returns whether the server is ready: it was not stopped, and the machine read its anchor
    /// and its store within the bound on readiness's time.
    async fn ready(&self) -> bool {
        if self.phases.now() != Phase::Serving {
            return false;
        }
        let read = tokio::time::timeout(self.bounds.ready_time, self.machine.ready()).await;
        matches!(read, Ok(Ok(())))
    }

    /// Moves the held clock `clock` as the move in `bytes` says, and answers the time it holds once
    /// the courier's loop has passed at it, with how many waits the waits' share holds then, written
    /// as the wire writes it: what a test reads to know that a wait it sent is held.
    ///
    /// # Errors
    ///
    /// `malformed`, where the body is not a move, or moves the clock past [`FURTHEST`], which it
    /// refuses before it moves; `unavailable`, where no pass at the time it holds is reported within
    /// the bound on a pass: the clock stays moved, and the same move sent again waits for a pass
    /// again.
    async fn moved(&self, clock: &HeldClock, bytes: &[u8]) -> Result<String, Refused> {
        let to = self.known()?.advance(bytes)?.to.get();
        if to > FURTHEST {
            return Err(Refused::Malformed(format!(
                "`to` is {to}, past {FURTHEST}, the last second of the year 9999, the furthest the \
                 held clock moves to"
            )));
        }
        let now = clock.moved(to);
        tokio::time::timeout(self.bounds.pass_time, clock.passed(now))
            .await
            .map_err(|_| Refused::Unavailable)?;
        let held = u64::try_from(self.waits.taken()).unwrap_or(u64::MAX);
        let advanced = Advanced::new(Natural::from(now)).holding(Natural::from(held));
        written(serde_json::to_string(&advanced))
    }

    /// Returns the fields a body may hold.
    ///
    /// # Errors
    ///
    /// A fault, where a published schema could not be read.
    fn known(&self) -> Result<&Known, Refused> {
        self.known.as_ref().ok_or(Refused::Fault)
    }

    /// Returns what the machine answers `called`, whose body is `bytes`, written as the wire writes
    /// it.
    async fn called(&self, called: Called<'_>, bytes: &[u8]) -> Result<String, Refused> {
        let principal = called.principal;
        match called.call {
            Call::Act => {
                let act = self.known()?.act(bytes)?;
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
                let signal = self.known()?.signal(bytes)?;
                match (self.machine.heard(principal, &signal).await).map_err(|f| self.failed(f))? {
                    Heard::Kept(signalled) => written(serde_json::to_string(&signalled)),
                    Heard::Refused { refusal, rule } => Err(Refused::Plane {
                        refusal: Box::new(refusal),
                        rule,
                    }),
                }
            }
            Call::Read => {
                let read = self.known()?.read(bytes)?;
                let seen = self.machine.viewed(principal, &read).await;
                written(serde_json::to_string(&seen.map_err(|f| self.failed(f))?))
            }
            Call::Wait => {
                let read = self.known()?.read(bytes)?;
                if matches!(read.of, Thing::Seat(_)) && wait::names_until(called.query) {
                    return Err(Refused::Malformed(wait::NO_UNTIL.to_owned()));
                }
                if let Some(past) = wait::changed(called.query).map_err(Refused::Malformed)? {
                    return self.changed(principal, &read, past, called.lasts).await;
                }
                let waiting = wait::parameters(called.query).map_err(Refused::Malformed)?;
                let _held = self.waits.take(&self.phases).map_err(Refused::Busy)?;
                let held = self.machine.waited_until(principal, &read, waiting);
                let now = || (self.machine).waited_until(principal, &read, (Some(0), waiting.1));
                self.hold(called.lasts, held, now).await
            }
            Call::Health => self.health(principal).await,
        }
    }

    /// Answers the read of the space's health made by `principal`: what the plane shows, with the
    /// release and the count of dropped lines its host stated; `not_holder` where the principal is
    /// not the space's owner, and not built where its host stated nothing.
    async fn health(&self, principal: &Text) -> Result<String, Refused> {
        let Some(stated) = &self.stated else {
            return Err(Refused::NotBuilt(
                "a server whose host states no release reads no space's health".to_owned(),
            ));
        };
        let shown = self.owned(self.machine.health(principal).await)?;
        let health = Health::new(
            shown.at,
            stated.version.clone(),
            shown.waiting,
            shown.doors,
            shown.courier,
            shown.set_aside,
            Natural::from((stated.dropped)()),
        );
        written(serde_json::to_string(&health))
    }

    /// Answers the read of the operator's metrics made by `principal`: the page of what the machine
    /// gives, with the count of dropped lines its host stated; `not_holder` where the principal is
    /// not the space's owner, and not built where its host stated nothing.
    async fn metrics(&self, principal: &Text) -> Result<String, Refused> {
        let Some(stated) = &self.stated else {
            return Err(Refused::NotBuilt(
                "a server whose host states no count of its log's lines reads no metrics"
                    .to_owned(),
            ));
        };
        let given = self.owned(self.machine.metrics(principal).await)?;
        Ok(crate::metrics::page(&given, (stated.dropped)()))
    }

    /// Returns what the machine gave of a read the space's owner alone is given, `given`;
    /// `not_holder` where it gave nothing, as to a principal that is not the owner, as one that
    /// does not hold what it reads; and the refusal of its failure where it failed.
    fn owned<T>(&self, given: Result<Option<T>, Failed>) -> Result<T, Refused> {
        given
            .map_err(|failed| self.failed(failed))?
            .ok_or_else(|| Refused::Plane {
                refusal: Box::new(Refusal::not_holder()),
                rule: None,
            })
    }

    /// Answers a wait for a change of the task `read` names, past `past`: held in the waits' share
    /// as any wait, and answered at a drain's start or its token's end as one of no length would
    /// be, what is seen now.
    async fn changed(
        &self,
        principal: &Text,
        read: &Read,
        (joined, position, seconds): (usize, wire::Position, Option<u64>),
        lasts: Option<Duration>,
    ) -> Result<String, Refused> {
        let _held = self.waits.take(&self.phases).map_err(Refused::Busy)?;
        let held = self
            .machine
            .changed_since(principal, read, (joined, position, seconds));
        let now = || (self.machine).changed_since(principal, read, (joined, position, Some(0)));
        self.hold(lasts, held, now).await
    }

    /// Holds a wait, `held`, until it is answered, or until a drain's start or its token's end
    /// stops the hold: then it is answered as one of no length would be, what `now` makes: what is seen now,
    /// `not_ended` where nothing came.
    async fn hold<F: Future<Output = Result<Awaited, Failed>>>(
        &self,
        lasts: Option<Duration>,
        held: impl Future<Output = Result<Awaited, Failed>>,
        now: impl FnOnce() -> F,
    ) -> Result<String, Refused> {
        let awaited = match raced(pin!(self.phases.unheld(lasts)), held).await {
            Raced::Done(awaited) => awaited,
            Raced::Stopped(()) => now().await,
        };
        match awaited.map_err(|f| self.failed(f))? {
            Awaited::Answered(waited) => written(serde_json::to_string(&waited)),
            Awaited::Refused(refusal) => Err(Refused::Plane {
                refusal,
                rule: None,
            }),
        }
    }

    /// Returns what the server answers a call the machine took to no answer, having told the host
    /// of it where the answer carries no word of what failed: all but not built, whose words the
    /// answer carries, and a store put back, which the machine tells its host itself.
    fn failed(&self, failed: Failed) -> Refused {
        if let Some(tell) = &self.told {
            match failed {
                Failed::NotBuilt(_) | Failed::Refuses(_) | Failed::PutBack(_) => {}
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
    /// How long its credential still holds, where it runs out: a wait is held no longer.
    lasts: Option<Duration>,
}

/// Returns the principal the identity seam named, `principal`, as the wire's text.
///
/// # Errors
///
/// A fault, where it is no text the wire holds.
fn named(principal: &str) -> Result<Text, Refused> {
    Text::new(principal).map_err(|_| Refused::Fault)
}

/// Returns a shape as the JSON library `wrote` it, as the wire writes it.
///
/// # Errors
///
/// A fault, where it could not be written.
fn written(wrote: serde_json::Result<String>) -> Result<String, Refused> {
    wrote.map_err(|_| Refused::Fault)
}
