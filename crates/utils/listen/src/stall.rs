// SPDX-License-Identifier: Apache-2.0
//! A connection whose writes may not stall: one that waits for its caller to read, and moves no
//! byte within the bound on a stall, fails, which closes the connection. It bounds a stall, never a
//! whole answer: each byte taken starts the bound again, and with nothing to write none runs, as on
//! a stream held open between two events.

use std::io::{Error, ErrorKind, IoSlice, Result};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use hyper::rt::{Read, ReadBufCursor, Write};
use hyper_util::rt::TokioIo;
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
    /// one that waits goes on waiting, or fails once it has for the bound on a stall.
    fn within<T>(
        &mut self,
        context: &mut Context<'_>,
        written: Poll<Result<T>>,
    ) -> Poll<Result<T>> {
        if written.is_ready() {
            self.waiting = None;
            return written;
        }
        let stall = self.stall;
        let waiting = (self.waiting).get_or_insert_with(|| Box::pin(sleep(stall)));
        (waiting.as_mut().poll(context)).map(|()| Err(Error::from(ErrorKind::TimedOut)))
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
        self.within(context, written)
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
        self.within(context, written)
    }
}
