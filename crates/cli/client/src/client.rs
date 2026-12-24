// SPDX-License-Identifier: Apache-2.0
//! The client: what it states in every call, how it times and tries a call again, its four calls on a space, the move of a held clock, the retry of an act, and the operator's two reads (`client/operating.rs`): whether a server is ready, and a space's health.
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

use std::sync::Arc;
use std::time::Duration;

use hyper::header::HeaderValue;
use hyper::{Method, StatusCode};
use serde::de::DeserializeOwned;
use tokio::time::Instant;
use wire::{
    Act, Advance, Advanced, AgentSeat, MadeAs, Read, Receipt, Seen, Signal, Signalled, Text, Until,
    Waited,
};

use crate::attempt::{self, Stated};
use crate::failure::{self, Class, Failure, Transport, Unsendable, Withheld};
use crate::retries::{self, Missed, Retries, Told};

mod operating;
mod timing;
use crate::retry::Retry;
use crate::server::{Server, route};
use crate::tls::{Tls, Untrustworthy};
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

    /// The longest token a client calls with, in bytes: 8 KiB, far past any issuer's. A call
    /// carries it in one header, and a server reads a call's head, its line and headers together,
    /// into 16 KiB, past which it answers 431 and reads nothing of the call: 8 KiB leaves the rest
    /// for the call's own headers and a proxy's.
    pub const LONGEST_TOKEN: usize = failure::LONGEST_TOKEN;

    /// Returns a client of `server`, a [`Server`] or the address of one, that calls with the development token `token`, as `principal`; seated nowhere, and timed and tried again as [`Client::attempts`], [`Client::backoff`], [`Client::deadline`] and [`Client::answer_within`] say by default.
    ///
    /// # Errors
    ///
    /// [`Unsendable`] when the token or the principal holds a character that a
    /// header cannot carry, or the token is longer than [`Client::LONGEST_TOKEN`].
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
    /// cannot carry, and [`Unsendable::LongToken`] when it is longer than
    /// [`Client::LONGEST_TOKEN`].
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
        if token.len() > Self::LONGEST_TOKEN {
            return Err(Unsendable::LongToken);
        }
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
                tls: Tls::default(),
            },
            principal: principal.cloned(),
            seat: None,
            retries: Retries::DEFAULT,
            told: None,
        })
    }

    /// Returns the client, calling over `https`, trusting the certificates of the PEM bundle `pem`
    /// alone, and not the platform's roots: an operator's own authority, or a test's.
    ///
    /// # Errors
    ///
    /// [`Untrustworthy`] where the bundle holds no certificate, or one that does not read.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::net::SocketAddr;
    /// use munus_client::{Client, Server};
    /// use wire::Text;
    ///
    /// let server: Server = "https://munus.example".parse()?;
    /// let client = Client::new(server, "dev_0123", &Text::new("ana")?)?;
    /// assert!(client.trusting(b"no certificate").is_err());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn trusting(self, pem: &[u8]) -> Result<Self, Untrustworthy> {
        let tls = Tls::bundle(pem)?;
        Ok(Self {
            stated: Stated { tls, ..self.stated },
            ..self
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
    ///
    /// A retry's server is compared in its one written form, and a kept retry
    /// whose `server` this client writes otherwise than its own is withheld
    /// and never sent. Every munus client takes a server's host only where it
    /// is plain, so that each reads it as the host it connects to: a name of
    /// ASCII letters, digits and `-._~!$&'()*+,;=` whose last label is no
    /// number (a name outside ASCII in its `xn--` form), an IPv4 address of
    /// four decimal numbers from 0 to 255 with no leading zero, or an IPv6
    /// address in brackets; a [`Server`] refuses any other.
    pub fn again(&self, retry: &Retry) -> Result<Receipt, Failure> {
        let withheld = if retry.server() != &self.stated.server {
            Some(Withheld::AnotherServer)
        } else if retry.principal() != self.principal.as_ref() {
            Some(Withheld::AnotherPrincipal)
        } else {
            None
        };
        match withheld {
            Some(withheld) => Err(Failure::unsure(Class::Withheld(withheld), retry).maybe_landed()),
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
        let ended = match self.call(
            (Method::POST, path),
            retry.body(),
            Duration::ZERO,
            (landed, attempt::answered),
        ) {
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
    pub(crate) fn sent<T: DeserializeOwned>(
        &self,
        path: impl Fn(Duration) -> String,
        shape: &impl serde::Serialize,
        held: Duration,
    ) -> Result<T, Failure> {
        let body = serde_json::to_string(shape)
            .map_err(|_| Failure::of(Class::Transport(Transport::Unsent)))?;
        self.call(
            (Method::POST, path),
            &body,
            held,
            (Landed::No, attempt::answered),
        )
        .map_err(Ended::of_call)
    }

    /// Returns the answer to `body` sent by `method` to the path that `path` gives for what is left of `held`, read as `read` reads it, tried as the client's retries say, on a runtime of one thread that lives as long as the call; a body past the wire's bound is withheld, and nothing is sent.
    fn call<T>(
        &self,
        (method, path): (Method, impl Fn(Duration) -> String),
        body: &str,
        held: Duration,
        (landed, read): (Landed, Reader<T>),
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
        let answer = self.retries.answer;
        let attempt = |left: Duration, connected: Instant| {
            let path = path(left);
            let within = (connected, answer.saturating_add(left));
            let method = method.clone();
            async move {
                let request = stated.request(method, &path, body.to_owned())?;
                let (status, asked, answer) = attempt::exchange(stated, request, within).await?;
                read(status, &answer).map_err(|class| Missed { class, asked })
            }
        };
        let told = self.told.as_deref();
        runtime.block_on(retries::tried(&self.retries, held, landed, (attempt, told)))
    }
}

/// How an answer is read: its status and its body, into the call's shape or a failure's class.
pub(crate) type Reader<T> = fn(StatusCode, &[u8]) -> Result<T, Class>;

/// The path of the held clock's route.
const CLOCK: &str = "/v1/clock";
