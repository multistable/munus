// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller may send and hold, in one place: the size of a call's head and
//! body, the time to send each, the time an answer waits to be read, the calls held at once; and
//! how much of a caller's own text, or of a reader's words, a refusal echoes.

use std::time::Duration;

/// The bounds a server holds every caller to.
///
/// Each is a ceiling a caller meets only by sending more, or more slowly, than any call of the API
/// needs, so that a caller that stops sending, or stops reading, holds its place for no longer than
/// a bound, nor makes the server hold what it sends: callers that take every connection and send
/// nothing still hold them for `head_time`. An answer that fits the systems' buffers gives its place
/// back, read or not; a longer one holds it while it is read, but a caller that reads it slowly may
/// be cut off, as [`stall_time`](Self::stall_time) says.
///
/// # Examples
///
/// ```
/// use munus_api_http::Bounds;
///
/// assert_eq!(Bounds::STANDARD.body, 1_048_576);
/// assert_eq!(Bounds::STANDARD.connections, 128);
/// assert_eq!(Bounds::STANDARD.waits, 96);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The most bytes of a call's body: past it, the call is refused `too_large`. A body is read
    /// off to twice this before any answer, a refused call's too.
    pub body: usize,
    /// The most bytes of a call's head, its line and headers together, which is what the server
    /// reads a head into: past it, the head is answered 431 before the routes run. At least 8,192,
    /// the smallest buffer hyper reads a head into: with less, no call is answered.
    pub head: usize,
    /// The most headers a call's head holds: past it, the head is answered 431.
    pub headers: usize,
    /// The longest a caller takes to send a whole head, from its connection: past it, the
    /// connection is closed with no answer.
    pub head_time: Duration,
    /// The longest a caller takes to send a whole body, from its head: past it, the connection is
    /// closed with no answer.
    pub body_time: Duration,
    /// The longest an answer waits for its caller to read before any more of it is taken: past it,
    /// the connection is closed, the answer cut short. It runs only while there is an answer to
    /// write, so a wait held with nothing to send is no stall, and each byte the connection takes
    /// starts it again. A caller's reads give room back some at a time, up to 256 KiB on Linux and
    /// on macOS, so one that reads less than that within the bound may be cut off as one that
    /// stopped.
    pub stall_time: Duration,
    /// The most connections the server holds at once: past it, it accepts the next only when one
    /// has closed.
    pub connections: usize,
    /// The most of those connections that waits hold at once: past it, a wait is refused `busy`,
    /// so that the rest stay for acts, signals and reads, whatever the waits do.
    pub waits: usize,
    /// The longest a move of the held clock waits for the courier's loop to report a pass at the
    /// time moved to: past it, the move is answered `unavailable`, the clock left moved, so that a
    /// courier that does not pass holds no connection for longer.
    pub pass_time: Duration,
    /// The longest `/readyz` waits for the machine to read its anchor and its store: past it, the
    /// server is not ready, answered `unavailable`.
    pub ready_time: Duration,
    /// The longest a server stopped to drain waits, once it accepts no more, for the calls in
    /// flight to end: past it, it drops them.
    pub drain_time: Duration,
}

impl Bounds {
    /// The bounds a server holds its callers to, each chosen so:
    ///
    /// - `body`, 1 MiB: the wire's [`BODY_BOUND`](wire::BODY_BOUND), which says why, read from it
    ///   so that what a client withholds is what the server refuses.
    /// - `head`, 16 KiB, and `headers`, 32: a call of the API sends six headers of a few dozen
    ///   bytes; 16 KiB is twice the smallest buffer hyper reads a head into, and leaves room for a
    ///   proxy's headers on the way.
    /// - `head_time` and `body_time`, 10 s each: on the loopback address a whole call takes
    ///   milliseconds; a caller that dribbles its bytes holds a connection no longer than this.
    /// - `stall_time`, 10 s, a head's time: a caller reads its answer as it comes, so one that
    ///   takes nothing for as long has stopped, and would hold its connection for ever.
    /// - `connections`, 128: a fleet of agents on one machine makes a few calls at once, a wait
    ///   holding one each; it stays below macOS's default limit of 256 open files, which the
    ///   store's files share.
    /// - `waits`, 96 of those, the share of held calls (`listen::share`): a wait holds its
    ///   connection for up to five minutes, so waits alone could fill the bound and hold every act
    ///   out; 32 stay for the calls that are answered at once.
    /// - `pass_time`, 10 s: the courier's loop passes as soon as a move nudges it, in
    ///   milliseconds; a move outside the waits' share holds its connection no longer than a
    ///   head's time.
    /// - `ready_time`, 1 s: reading the anchor and the space's head takes milliseconds; a store
    ///   that takes longer is one calls should not be sent to.
    /// - `drain_time`, 10 s: a call answered at once ends in milliseconds, and a commit within
    ///   its store's own bound; together with the time a drain serves on, a stop ends well within
    ///   the 30 s an orchestrator gives by default.
    pub const STANDARD: Self = Self {
        body: wire::BODY_BOUND,
        head: 16_384,
        headers: 32,
        head_time: Duration::from_secs(10),
        body_time: Duration::from_secs(10),
        stall_time: Duration::from_secs(10),
        connections: 128,
        waits: listen::share(128),
        pass_time: Duration::from_secs(10),
        ready_time: Duration::from_secs(1),
        drain_time: Duration::from_secs(10),
    };

    /// Returns those of them that the listener holds its callers to; the rest are the routes'.
    pub(crate) const fn listening(&self) -> listen::Bounds {
        listen::Bounds {
            body: self.body,
            head: self.head,
            headers: self.headers,
            head_time: self.head_time,
            body_time: self.body_time,
            stall_time: self.stall_time,
            connections: self.connections,
            drain_time: self.drain_time,
        }
    }
}

/// The most characters of a caller's own text, a path, a method or a space, that a refusal echoes;
/// a longer text is cut there, and [`MARK`] says that it was.
pub(crate) const ECHO: usize = 128;

/// The most characters of what a reader said of a call, or of the plane's words of what it has not
/// built, that a refusal carries; a longer text is cut there, and [`MARK`] says that it was.
pub(crate) const SAID: usize = 512;

/// What ends a text that was cut.
pub(crate) const MARK: char = '…';

/// Returns `text`, or its first `most` characters and [`MARK`] when it is longer.
pub(crate) fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{}{MARK}", text.get(..end).unwrap_or_default()),
        None => text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::Bounds;

    /// The bound on a stall is a head's time, 10 s, and the listener is given it, so that a caller
    /// that stops reading its answer holds its place no longer than one that stops sending its head.
    ///
    /// Scenario: the standard bounds, and those of them the listener holds its callers to.
    ///
    /// Expected behavior:
    /// - the standard bound on a stall is the bound on a head's time, 10 s;
    /// - the listener's bound on a stall is that same 10 s.
    #[test]
    fn the_bound_on_a_stall_is_a_head_s_time_and_the_listener_s() {
        let standard = Bounds::STANDARD;

        let listening = standard.listening();

        assert_eq!(standard.stall_time, standard.head_time);
        assert_eq!(listening.stall_time, Duration::from_secs(10));
    }
}
