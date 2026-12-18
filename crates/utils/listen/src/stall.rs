// SPDX-License-Identifier: Apache-2.0
//! A connection whose writes may not stall: one that waits for its caller to read, and moves no
//! byte within the bound on a stall, fails, which closes the connection. It bounds a stall, never a
//! whole answer: each byte taken starts the bound again, and with nothing to write none runs, as on
//! a stream held open between two events.
//!
//! Linux says that a full connection may be written only once about a third of what it holds is
//! gone, near a megabyte, though it takes bytes long before. So a wait that runs out is no stall
//! yet: the write is made once more, whatever was said, and fails only where it moves nothing.

use std::io::{Error, ErrorKind, IoSlice, Result};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use hyper::rt::{Read, ReadBufCursor, Write};
use hyper_util::rt::TokioIo;
use socket2::SockRef;
use tokio::net::TcpStream;
use tokio::time::{Sleep, sleep};

/// A connection that fails a write which moves no byte for `stall`.
pub struct Unstalled {
    /// The connection.
    stream: TokioIo<TcpStream>,
    /// The longest a write waits for its caller to read before any byte of it moves.
    stall: Duration,
    /// What is left of it, while a write waits.
    waiting: Option<Pin<Box<Sleep>>>,
}

impl Unstalled {
    /// Returns `stream`, whose writes fail where they move no byte for `stall`.
    pub fn new(stream: TcpStream, stall: Duration) -> Self {
        Self {
            stream: TokioIo::new(stream),
            stall,
            waiting: None,
        }
    }

    /// Returns `written`, what the stream said of a write: one that moved, or failed, ends the wait;
    /// one that waits goes on waiting. Once it has for the bound on a stall, it is what `again`, the
    /// same write made at once, says, and fails where that moves nothing either.
    fn within(
        &mut self,
        context: &mut Context<'_>,
        written: Poll<Result<usize>>,
        again: impl FnOnce(SockRef<'_>) -> Result<usize>,
    ) -> Poll<Result<usize>> {
        if written.is_ready() {
            self.waiting = None;
            return written;
        }
        let stall = self.stall;
        let waiting = (self.waiting).get_or_insert_with(|| Box::pin(sleep(stall)));
        if waiting.as_mut().poll(context).is_pending() {
            return Poll::Pending;
        }
        self.waiting = None;
        let moved = again(SockRef::from(self.stream.inner()));
        Poll::Ready(moved.map_err(|error| {
            if error.kind() == ErrorKind::WouldBlock {
                Error::from(ErrorKind::TimedOut)
            } else {
                error
            }
        }))
    }
}

impl Read for Unstalled {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: ReadBufCursor<'_>,
    ) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_read(context, into)
    }
}

impl Write for Unstalled {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<Result<usize>> {
        let written = Pin::new(&mut self.stream).poll_write(context, bytes);
        self.within(context, written, |stream| stream.send(bytes))
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        slices: &[IoSlice<'_>],
    ) -> Poll<Result<usize>> {
        let written = Pin::new(&mut self.stream).poll_write_vectored(context, slices);
        self.within(context, written, |stream| stream.send_vectored(slices))
    }
}
