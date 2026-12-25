// SPDX-License-Identifier: Apache-2.0
//! The HTTP API of munus: the routes of its version 1 over a machine, who calls, the problem form
//! and the bounds. A driving adapter: it adapts HTTP to the machine's calls, and decides nothing.
//!
//! A [`Server`] is one value, made of what its host gives it: a listener, on `127.0.0.1` in
//! development; a machine that speaks the wire ([`machine::Speak`]); the identity seam's adapter
//! that a call is let in by ([`machine::Identity`]); the [`Mode`] every answer states in
//! `munus-mode`; and the [`Clock`] the store reads. It serves, each `POST`:
//!
//! - `/v1/spaces/{space}/acts`: a `wire::Act`, answered with its `wire::Receipt`;
//! - `/v1/spaces/{space}/signals`: a `wire::Signal`, answered with what munus kept, a
//!   `wire::Signalled`;
//! - `/v1/spaces/{space}/reads`: a `wire::Read`, answered with what is `wire::Seen`, nothing there
//!   among it, `{"nothing":{}}`, for what does not exist and for what its reader may not see alike;
//! - `/v1/spaces/{space}/waits?seconds=<n>`: a `wire::Read` held until what it names has ended or
//!   its seconds have passed, 60 where it gives none, 0 answered at once, past 300 `malformed`,
//!   answered `wire::Waited`; a caller that leaves lets its wait go, and so does a stop; with
//!   `until=changed&joined=<n>&position=<position>`, a wait on a task its caller sees, held until
//!   a message joins it past `n` or it reads in another position, answered `changed`;
//! - `/v1/clock`, where the clock is held ([`HeldClock`]): a `wire::Advance`, answered
//!   `wire::Advanced` once the courier's loop has passed at the time the clock holds;
//!
//! with a `GET`, `/v1/spaces/{space}/health`: the space's health as its owner reads it, a
//! `wire::Health`, with the release and the count of its log's dropped lines that the host states
//! ([`Server::stating`]), and `not_holder` for any other principal; and `/metrics`, the same
//! read of the one space the server serves, with the refusals its store counted, as a page of six
//! series in the text form collectors read, to the space's owner alone, `not_holder` for any other;
//!
//! and, without a token, `GET /livez`, which answers an empty 200 at once and asks the machine
//! nothing; and `GET /readyz`, an empty 200 where the machine reads its anchor and its store
//! within [`Bounds::ready_time`], and `unavailable`, 503, where it does not, or once the server
//! was stopped to drain ([`Stop`]).
//!
//! In development a call names `127.0.0.1` or `localhost` as its host, with any port, or is
//! refused `foreign_host`, 421. Then every call but health is let in by the seam, the metrics
//! among them, from its
//! `authorization` and the principal it states in `munus-principal`, or is refused whatever it
//! asked: development's adapter refuses one without the server's token `unauthenticated`, 401; an
//! issuer's, a token that fails a check `token_refused`, 401, naming the check, and one whose
//! issuer's keys cannot be read `keys_unavailable`, 503. Then its route, its method, its principal,
//! the one the seam names, and its space, but for the held clock's, which is no one's act; a
//! principal stated wrong in development is refused `malformed` there; then its body, read within the [`Bounds`], a
//! field of it that its route's shape does not have refused `malformed`, by its name. A
//! call answered before its body is read has its body read off first, to twice the bound, so that
//! its caller reads the answer and not a reset. Waits hold at most `Bounds::waits` of the
//! connections, so that the rest stay for the calls answered at once; a wait past that share is
//! refused `busy`, 503, with `Retry-After`. A wait held when the server begins its drain is answered
//! then, as it stands, and one that comes during the drain is refused `busy`, its `Retry-After` what
//! is left of the drain; every other call is served on, to the close.
//!
//! Every answer of 400 to 599 carries the wire's `Problem`, whose status is its line's: a plane's
//! refusal is 409, `not_built` 501, `unavailable` and `busy` 503, the one status of the code
//! `transient`, and a fault `internal_error`, 500. A head that hyper cannot read is answered by
//! hyper's own status line, 400, 431 or 414, before any route; a body that does not come whole in
//! its time is cut off with no answer.

mod answer;
mod bounds;
mod call;
mod caller;
mod clock;
mod known;
mod metrics;
mod refused;
mod route;
mod server;
mod wait;

pub use answer::Mode;
pub use bounds::Bounds;
pub use clock::{Clock, HeldClock};
pub use listen::Stop;
pub use server::{Server, Unserved};
