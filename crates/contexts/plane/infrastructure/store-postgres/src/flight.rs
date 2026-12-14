// SPDX-License-Identifier: Apache-2.0
//! A flight: statements sent to the server one after another without waiting, and their answers
//! read once all are sent, so that a call costs one round trip a flight; and the transaction a
//! flight opens, rolled back on every path that does not end it.
//!
//! The driver sends a statement at the first poll of its future, so polling every future of a
//! flight once, in order, before any answer is read, sends them in that order, and the server
//! runs them in that order. A call's statements of a flight are sent through the connection it
//! holds ([`crate::handle::Held`]), its `typed` and `fixed`. A transaction is opened by the first statement of a flight and ended
//! by `COMMIT` or `ROLLBACK`; where the call is dropped before either is answered, [`Open`] sends
//! `ROLLBACK` as it is dropped, the way the driver's own transaction does: the request is sent at
//! the first poll of its future, so that one poll sends it and the answer is left to the
//! connection. A transaction is then never left open on a connection a call has given back.

use std::pin::{Pin, pin};
use std::task::{Context, Poll, Waker};

use tokio_postgres::types::{ToSql, Type};
use tokio_postgres::{Client, Row};

/// A statement's future in a flight, boxed so that one flight holds statements of every shape.
pub(crate) type Sent<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// What a statement of a flight answers.
pub(crate) type Answer = Result<Vec<Row>, tokio_postgres::Error>;

/// A statement's parameters, each with its type.
pub(crate) type Parameters<'a> = Vec<(&'a (dyn ToSql + Sync), Type)>;

/// Returns what each future of a flight gives, in the order of the flight, once every one has
/// given it; each is polled first in that order, so that each statement is sent in it.
pub(crate) async fn all<T>(flight: Vec<Sent<'_, T>>) -> Vec<T> {
    let mut flying: Vec<Option<Sent<'_, T>>> = flight.into_iter().map(Some).collect();
    let mut given: Vec<Option<T>> = flying.iter().map(|_| None).collect();
    std::future::poll_fn(|context| {
        let mut waiting = false;
        for (future, slot) in flying.iter_mut().zip(given.iter_mut()) {
            let Some(sent) = future.as_mut() else {
                continue;
            };
            match sent.as_mut().poll(context) {
                Poll::Ready(answer) => {
                    *slot = Some(answer);
                    *future = None;
                }
                Poll::Pending => waiting = true,
            }
        }
        if waiting {
            Poll::Pending
        } else {
            Poll::Ready(given.iter_mut().filter_map(Option::take).collect())
        }
    })
    .await
}

/// Holds a transaction a flight opened on a connection, and sends `ROLLBACK` when it is dropped
/// before it was ended.
pub(crate) struct Open<'a> {
    /// The connection the transaction is open on.
    client: &'a Client,
    /// Whether `COMMIT` or `ROLLBACK` was answered, or sent and left to the connection.
    ended: bool,
}

impl<'a> Open<'a> {
    /// Returns the guard of a transaction about to be opened on `client`.
    pub(crate) const fn on(client: &'a Client) -> Self {
        Self {
            client,
            ended: false,
        }
    }

    /// Says that the transaction was ended by a statement whose answer came, or that its end was
    /// sent: the guard then sends nothing.
    pub(crate) const fn ended(&mut self) {
        self.ended = true;
    }
}

impl Drop for Open<'_> {
    fn drop(&mut self) {
        if self.ended {
            return;
        }
        // The rollback's request is sent at its future's first poll, which a waker that does
        // nothing is enough for; its answer is read and dropped by the connection.
        let mut rollback = pin!(self.client.batch_execute("ROLLBACK"));
        let _sent = rollback
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
    }
}

#[cfg(test)]
mod tests {
    use std::future::{pending, ready};
    use std::pin::pin;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::{Context, Poll, Waker};

    use super::{Sent, all};

    /// Returns a future that counts its first poll in `polled` under the number given, then is
    /// ready with that number at its second poll.
    fn second(n: usize, polled: &Arc<AtomicUsize>) -> Sent<'static, usize> {
        let polled = Arc::clone(polled);
        let mut first = true;
        Box::pin(std::future::poll_fn(move |context| {
            if first {
                first = false;
                polled.fetch_add(n, Ordering::SeqCst);
                context.waker().wake_by_ref();
                Poll::Pending
            } else {
                Poll::Ready(n)
            }
        }))
    }

    /// A flight polls every statement before any answer and gives the answers in its order.
    ///
    /// Scenario: a flight of three futures, the first ready at once and the two others pending at
    /// their first poll and ready at their second, as statements whose answers come later.
    ///
    /// Expected behavior:
    /// - its first poll is pending, and has polled the two pending ones once each;
    /// - its second poll gives the three answers in the order of the flight.
    #[test]
    fn a_flight_polls_every_statement_before_any_answer_and_gives_the_answers_in_its_order() {
        let polled = Arc::new(AtomicUsize::new(0));
        let flight: Vec<Sent<'static, usize>> = vec![
            Box::pin(ready(1)),
            second(10, &polled),
            second(100, &polled),
        ];
        let mut flying = pin!(all(flight));
        let mut context = Context::from_waker(Waker::noop());

        let first = flying.as_mut().poll(&mut context);
        let after_first = polled.load(Ordering::SeqCst);
        let second = flying.as_mut().poll(&mut context);

        assert_eq!((first, after_first), (Poll::Pending, 110));
        assert_eq!(second, Poll::Ready(vec![1, 10, 100]));
    }

    /// A flight waits for its last answer.
    ///
    /// Scenario: a flight of a future ready at once beside one that is never ready, polled three
    /// times.
    ///
    /// Expected behavior:
    /// - each poll is pending.
    #[test]
    fn a_flight_waits_for_its_last_answer() {
        let flight: Vec<Sent<'static, usize>> = vec![Box::pin(ready(1)), Box::pin(pending())];
        let mut flying = pin!(all(flight));
        let mut context = Context::from_waker(Waker::noop());

        let polls: Vec<Poll<Vec<usize>>> =
            (0..3).map(|_| flying.as_mut().poll(&mut context)).collect();

        assert_eq!(polls, vec![Poll::Pending, Poll::Pending, Poll::Pending]);
    }
}
