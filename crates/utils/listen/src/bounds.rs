// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller may send a listener and hold of it, each its user's to choose.

use std::time::Duration;

/// The bounds a listener holds every caller to: each is its user's, who says why it is what it is.
/// None covers the whole time a caller takes to read its answer: one that goes on taking bytes of it
/// is served to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// The most bytes of a call's body. A body is read off to twice this before any answer, a
    /// refused call's too.
    pub body: usize,
    /// The most bytes of a call's head, its line and headers together: past it, the head is
    /// answered 431 before the call is. At least 8,192, the smallest buffer hyper reads a head
    /// into: with less, hyper panics at each connection, and its caller reads a reset.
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
    /// write, and each byte the connection takes starts it again. A caller's reads give room back
    /// some at a time, up to 256 KiB on Linux and on macOS, so one that reads less than that within
    /// the bound may be cut off as one that stopped.
    pub stall_time: Duration,
    /// The most connections held at once: past it, the next is accepted only when one has closed.
    pub connections: usize,
    /// The longest a listener stopped to drain waits, once it accepts no more, for the calls in
    /// flight to end: past it, it drops them.
    pub drain_time: Duration,
}
