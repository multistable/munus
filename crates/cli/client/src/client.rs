// SPDX-License-Identifier: Apache-2.0
//! The client: what it states in every call, how it times and tries a call again, its four calls on a space, the move of a held clock, and the retry of an act.
//!
//! The four calls on a space are `POST`s under `/v1/spaces/<space>/`, one for
//! each of its routes in the API's version 1: `acts`, `signals`, `reads` and
//! `waits`, whose length in seconds is the route's parameter `seconds`; the
//! move of a held clock, in development, is a `POST` to `/v1/clock`. Each blocks, on a runtime of
//! one thread that it starts and ends, as both its callers do: a leaf of the
//! command tree and the kit's driver. So no call is made from inside an
//! asynchronous runtime. A call whose body is past the wire's bound is
//! withheld before it is sent, since the server would refuse it and might be
//! read as a reset.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::time::Duration;

use hyper::StatusCode;
use hyper::header::HeaderValue;
use serde::de::DeserializeOwned;
use wire::{
    Act, Advance, Advanced, AgentSeat, MadeAs, Read, Receipt, Seen, Signal, Signalled, Text, Until,
    Waited,
};

use crate::attempt::{self, Stated};
use crate::failure::{self, Class, Failure, Transport, Unsendable, Withheld};
use crate::retries::{self, Retries, Told};
use crate::retry::Retry;
use crate::server::{Server, route};
use crate::verdict::{Ended, Landed};

/// A client of one munus server: the token and the principal it calls with, or none where its token names it, the session's own seat, and how it times and tries a call again.
///
/// # Examples
///
/// ```no_run
/// use std::net::SocketAddr;
/// use munus_client::Client;
/// use wire::{AgentSeat, Read, Text, Thing};
///
/// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
/// let client = Client::new(server, "dev_0123", &Text::new("ana")?)?
///     .seated(AgentSeat::new(Text::new("agent/ana")?));
/// let made_as = client.made_as(None).unwrap();
/// let seen = client.read(&Text::new("dev")?, &Read::new(made_as, Thing::Task(Text::new("t1")?)))?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct Client {
    stated: Stated,
    principal: Option<Text>,
    seat: Option<AgentSeat>,
    retries: Retries,
    told: Option<Arc<Told>>,
}

impl std::fmt::Debug for Client {
    /// Writes the client as its fields say, and whether it tells anyone it tries again.
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Client")
            .field("stated", &self.stated)
            .field("principal", &self.principal)
            .field("seat", &self.seat)
            .field("retries", &self.retries)
            .field("told", &self.told.is_some())
            .finish()
    }
}

impl Client {
    /// The longest a wait is, in seconds: five minutes. A caller that has more to wait for waits again.
    pub const LONGEST_WAIT: u16 = failure::LONGEST_WAIT;

    /// Returns a client of `server`, a [`Server`] or the address of one, that calls with the development token `token`, as `principal`; seated nowhere, and timed and tried again as [`Client::attempts`], [`Client::backoff`], [`Client::deadline`] and [`Client::answer_within`] say by default.
    ///
    /// # Errors
    ///
    /// [`Unsendable`] when the token or the principal holds a character that a
    /// header cannot carry.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::{Client, Server, Unsendable};
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// assert!(Client::new(server, "dev_0123", &Text::new("ana")?).is_ok());
    /// assert!(Client::new("http://localhost:7117".parse::<Server>()?, "dev_0123", &Text::new("ana")?).is_ok());
    /// assert_eq!(Client::new(server, "dev_0123", &Text::new("ana\nbo")?).unwrap_err(), Unsendable::Principal);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(
        server: impl Into<Server>,
        token: &str,
        principal: &Text,
    ) -> Result<Self, Unsendable> {
        Self::made(server.into(), token, Some(principal))
    }

    /// Returns a client of `server`, a [`Server`] or the address of one, that calls with `token`, an issuer's, which names the principal it calls as: it states no principal, since a server believes the token alone where an issuer made it, and its retries name none. Seated nowhere, and timed and tried again as [`Client::new`]'s.
    ///
    /// # Errors
    ///
    /// [`Unsendable::Token`] when the token holds a character that a header
    /// cannot carry.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::{Client, Unsendable};
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// assert!(Client::issued(server, "an-issuers-token").is_ok());
    /// assert_eq!(Client::issued(server, "two\nlines").unwrap_err(), Unsendable::Token);
    /// ```
    pub fn issued(server: impl Into<Server>, token: &str) -> Result<Self, Unsendable> {
        Self::made(server.into(), token, None)
    }

    /// Returns the client of `server` that calls with `token`, stating `principal` where it is
    /// given.
    fn made(server: Server, token: &str, principal: Option<&Text>) -> Result<Self, Unsendable> {
        let mut authorization =
            HeaderValue::try_from(format!("Bearer {token}")).map_err(|_| Unsendable::Token)?;
        authorization.set_sensitive(true);
        let stated = (principal.map(|principal| HeaderValue::try_from(principal.as_str())))
            .transpose()
            .map_err(|_| Unsendable::Principal)?;
        Ok(Self {
            stated: Stated {
                server,
                authorization,
                principal: stated,
            },
            principal: principal.cloned(),
            seat: None,
            retries: Retries::DEFAULT,
            told: None,
        })
    }

    /// Returns the client seated at the session's own seat, which a call is made as where its caller states nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::{AgentSeat, MadeAs, Text};
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let client = Client::new(server, "dev_0123", &Text::new("ana")?)?
    ///     .seated(AgentSeat::new(Text::new("agent/ana")?));
    /// assert_eq!(client.made_as(None), Some(MadeAs::Seat(Text::new("agent/ana")?)));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn seated(self, seat: AgentSeat) -> Self {
        Self {
            seat: Some(seat),
            ..self
        }
    }

    /// Returns the client making at most `attempts` attempts of a call, 1 turning retries off; by default, as many as its deadline allows.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::num::NonZeroU32;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let once = Client::new(server, "dev_0123", &Text::new("ana")?)?.attempts(NonZeroU32::MIN);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn attempts(mut self, attempts: NonZeroU32) -> Self {
        self.retries.attempts = attempts;
        self
    }

    /// Returns the client pausing at most `first` after a call's first attempt, twice as long after each next, and never more than `most`; by default 100 ms and 2 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let quick = Client::new(server, "dev_0123", &Text::new("ana")?)?
    ///     .backoff(Duration::from_millis(1), Duration::from_millis(4));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn backoff(mut self, first: Duration, most: Duration) -> Self {
        self.retries.first = first;
        self.retries.most = most;
        self
    }

    /// Returns the client cutting a call `deadline` after its first attempt, and a wait its seconds later still; by default 30 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let brief = Client::new(server, "dev_0123", &Text::new("ana")?)?.deadline(Duration::from_secs(5));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn deadline(mut self, deadline: Duration) -> Self {
        self.retries.deadline = deadline;
        self
    }

    /// Returns the client ending a call once refused connections in a row have gone on for
    /// `time` from the first of them, where its deadline has not ended it first; by default only
    /// the deadline does, so that a caller that runs for long rides through a server's restart. A
    /// command a person or an agent waits on states a short time, so that a server that is gone is
    /// told soon.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let told_soon = Client::new(server, "dev_0123", &Text::new("ana")?)?.refused_within(Duration::from_secs(10));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn refused_within(mut self, time: Duration) -> Self {
        self.retries.refused = time;
        self
    }

    /// Returns the client telling `told`, once a call, the first time it tries again after a
    /// refused connection, how long it goes on trying; by default it tells nobody.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::sync::Arc;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let telling = Client::new(server, "dev_0123", &Text::new("ana")?)?.telling(Arc::new(|_| {}));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn telling(mut self, told: Arc<Told>) -> Self {
        self.told = Some(told);
        self
    }

    /// Returns the client waiting `time` for an attempt's whole answer, and a wait's the seconds it asks for longer; by default 10 s.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use std::time::Duration;
    /// use munus_client::Client;
    /// use wire::Text;
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let brisk = Client::new(server, "dev_0123", &Text::new("ana")?)?.answer_within(Duration::from_secs(1));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn answer_within(mut self, time: Duration) -> Self {
        self.retries.answer = time;
        self
    }

    /// Returns what an act or a read is made as: what its caller states, else the session's own seat, and nothing where neither is given, never the owner unasked.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::{AgentSeat, MadeAs, Text};
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let client = Client::new(server, "dev_0123", &Text::new("ana")?)?;
    /// assert_eq!(client.made_as(None), None);
    /// let seated = client.seated(AgentSeat::new(Text::new("agent/ana")?));
    /// assert_eq!(seated.made_as(Some(MadeAs::Owner)), Some(MadeAs::Owner));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn made_as(&self, stated: Option<MadeAs>) -> Option<MadeAs> {
        stated.or_else(|| {
            self.seat
                .as_ref()
                .map(|seated| MadeAs::Seat(seated.seat.clone()))
        })
    }

    /// Returns what a signal is made as: the seat its caller states, else the session's own, and nothing where neither is given.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::{AgentSeat, Text};
    ///
    /// let server = SocketAddr::from(([127, 0, 0, 1], 7117));
    /// let ana = AgentSeat::new(Text::new("agent/ana")?);
    /// let client = Client::new(server, "dev_0123", &Text::new("ana")?)?.seated(ana.clone());
    /// assert_eq!(client.signalled_as(None), Some(ana));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn signalled_as(&self, stated: Option<AgentSeat>) -> Option<AgentSeat> {
        stated.or_else(|| self.seat.clone())
    }

    /// Returns the receipt of `act`, an act never sent before, sent to the space `space` and tried again under its id until an answer decides it or the call's time runs out.
    ///
    /// An act sent before, whose call was left unsure, is sent again by
    /// [`Client::again`] with its retry, in this process or a later one that
    /// read it back, and never by `act` under the same id. The client keeps
    /// nothing of a call once it has answered, so `act` cannot tell an id it
    /// was given before: it takes the act as never sent, and an answer that is
    /// not about its id, as a 401 or a refusal, would then call it not
    /// recorded, though an earlier attempt may have landed.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`Class`]; one that leaves the act unsure, by the
    /// crate's table, carries its [`Retry`], which [`Client::again`] sends. An
    /// act that no server could read, or written in more bytes than a server
    /// takes, is [withheld](Withheld), sure not to be recorded, as nothing was
    /// sent.
    pub fn act(&self, space: &Text, act: &Act) -> Result<Receipt, Failure> {
        let retry = Retry::of(&self.stated.server, self.principal.as_ref(), space, act)
            .map_err(|said| Failure::of(Class::Withheld(Withheld::Unreadable { said })))?;
        self.acted(&retry, Landed::No)
    }

    /// Returns the receipt of the act that `retry` holds, sent again byte for byte: the receipt of the act as it was recorded, where it was.
    ///
    /// A retry may have been sent before, by this process or by another that
    /// read it, so one is always sent as that of an act which may have landed:
    /// only its receipt, or an `id_conflict`, makes it sure.
    ///
    /// # Errors
    ///
    /// A [`Failure`] as [`Client::act`] gives one, carrying the same retry
    /// where the act is still unsure; a retry of an act sent to another server
    /// than the client's, by another principal, or past the bound on a body,
    /// is [withheld](Withheld), and as unsure as it was.
    pub fn again(&self, retry: &Retry) -> Result<Receipt, Failure> {
        let withheld = if retry.server() != &self.stated.server {
            Some(Withheld::AnotherServer)
        } else if retry.principal() != self.principal.as_ref() {
            Some(Withheld::AnotherPrincipal)
        } else {
            None
        };
        match withheld {
            Some(withheld) => Err(Failure::unsure(Class::Withheld(withheld), retry)),
            None => self.acted(retry, Landed::Maybe),
        }
    }

    /// Returns what munus kept of `signal`, a pull or a cursor, sent to the space `space`.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`Class`], which carries no retry: a signal is made
    /// again as it was. One past the bound on a body is [withheld](Withheld::TooLarge).
    pub fn signal(&self, space: &Text, signal: &Signal) -> Result<Signalled, Failure> {
        self.sent(|_| route(space, "signals"), signal, Duration::ZERO)
    }

    /// Returns what `read` sees, in the space `space`: nothing there, where it names what does not exist or what its reader may not see, is an answer, [`Seen::Nothing`].
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`Class`], which carries no retry: a read writes
    /// nothing, and is made again as it was. One past the bound on a body is
    /// [withheld](Withheld::TooLarge).
    pub fn read(&self, space: &Text, read: &Read) -> Result<Seen, Failure> {
        self.sent(|_| route(space, "reads"), read, Duration::ZERO)
    }

    /// Returns what a wait of `seconds` on what `read` names answers, in the space `space`: the server holds the call until that has ended or the seconds have passed.
    ///
    /// Where an attempt drops, the next asks for the whole seconds that are
    /// left, so that the wait ends within the seconds it was made for.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`Class`], which carries no retry: a wait writes
    /// nothing, and is made again as it was. One past [`Client::LONGEST_WAIT`]
    /// is [withheld](Withheld::TooLong), and one past the bound on a body
    /// [too](Withheld::TooLarge).
    pub fn wait(&self, space: &Text, read: &Read, seconds: u16) -> Result<Waited, Failure> {
        self.wait_until(space, read, seconds, Until::Ended)
    }

    /// Waits as [`Client::wait`] does, until what `read` names has ended or, where `until` is
    /// [`Until::Asked`], asks its waiter a question, which it answers `asked`.
    ///
    /// # Errors
    ///
    /// As [`Client::wait`].
    pub fn wait_until(
        &self,
        space: &Text,
        read: &Read,
        seconds: u16,
        until: Until,
    ) -> Result<Waited, Failure> {
        if seconds > Self::LONGEST_WAIT {
            return Err(Failure::of(Class::Withheld(Withheld::TooLong)));
        }
        let waits = route(space, "waits");
        let asked = if until == Until::Asked {
            "&until=asked"
        } else {
            ""
        };
        self.sent(
            |left| format!("{waits}?seconds={}{asked}", left.as_secs()),
            read,
            Duration::from_secs(u64::from(seconds)),
        )
    }

    /// Returns the time a server's held clock holds once moved as `advance` says, which it answers only once the courier's loop has passed at that time: a move to a time not after the one it holds moves nothing, and answers that one.
    ///
    /// A server holds a clock only in development, started with `--clock
    /// held`; on the system's clock `/v1/clock` is no route, and the call is
    /// refused as one. The move is no one's act: the server reads its token
    /// and no principal.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of its [`Class`], which carries no retry: a move sent
    /// again is answered as the first was.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use std::net::SocketAddr;
    /// use munus_client::Client;
    /// use wire::{Advance, Natural, Text};
    ///
    /// let client = Client::new(SocketAddr::from(([127, 0, 0, 1], 7117)), "dev_0123", &Text::new("ana")?)?;
    /// let now = client.clock(&Advance::new(Natural::from(0)))?.now.get();
    /// let later = client.clock(&Advance::new(Natural::from(now + 60)))?;
    /// assert_eq!(later.now.get(), now + 60);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn clock(&self, advance: &Advance) -> Result<Advanced, Failure> {
        self.sent(|_| CLOCK.to_owned(), advance, Duration::ZERO)
    }

    /// Returns the receipt of the act that `retry` holds, where `landed` is what was known of the act before this call.
    fn acted(&self, retry: &Retry, landed: Landed) -> Result<Receipt, Failure> {
        let path = |_| route(retry.space(), "acts");
        let ended = match self.call(path, retry.body(), Duration::ZERO, landed) {
            Ok(receipt) => match retry.amiss(&receipt) {
                None => return Ok(receipt),
                Some(said) => Ended {
                    class: Class::NotTheShape {
                        status: StatusCode::OK.as_u16(),
                        said,
                    },
                    landed: Landed::Maybe,
                },
            },
            Err(ended) => ended,
        };
        Err(ended.of_act(retry))
    }

    /// Returns the answer to `shape`, written as JSON and sent to the path that `path` gives for what is left of `held`, for which the server holds it.
    fn sent<T: DeserializeOwned>(
        &self,
        path: impl Fn(Duration) -> String,
        shape: &impl serde::Serialize,
        held: Duration,
    ) -> Result<T, Failure> {
        let body = serde_json::to_string(shape)
            .map_err(|_| Failure::of(Class::Transport(Transport::Unsent)))?;
        self.call(path, &body, held, Landed::No)
            .map_err(|ended| Failure::of(ended.class))
    }

    /// Returns the answer to `body` sent to the path that `path` gives for what is left of `held`, tried as the client's retries say, on a runtime of one thread that lives as long as the call; a body past the wire's bound is withheld, and nothing is sent.
    fn call<T: DeserializeOwned>(
        &self,
        path: impl Fn(Duration) -> String,
        body: &str,
        held: Duration,
        landed: Landed,
    ) -> Result<T, Ended> {
        if body.len() > wire::BODY_BOUND {
            return Err(Ended {
                class: Class::Withheld(Withheld::TooLarge),
                landed,
            });
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .map_err(|_| Ended {
                class: Class::Transport(Transport::Unsent),
                landed,
            })?;
        let stated = &self.stated;
        let attempt = |left| {
            let path = path(left);
            async move {
                let request = stated.request(&path, body.to_owned())?;
                let (status, answer) = attempt::exchange(&stated.server, request).await?;
                attempt::answered(status, &answer)
            }
        };
        let told = self.told.as_deref();
        runtime.block_on(retries::tried(&self.retries, held, landed, (attempt, told)))
    }
}

/// The path of the held clock's route.
const CLOCK: &str = "/v1/clock";
