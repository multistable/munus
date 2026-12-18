// SPDX-License-Identifier: Apache-2.0
//! What the tests hand the suite: places in memory, each under a name of its own, a clock that
//! runs back on every read, and work run at once on a thread of its own, each future driven by
//! parking its thread until it is woken.
//!
//! A future that wakes itself, as the suite's look for work beside it does, is polled again only
//! after its thread has given way to the system's scheduler, so that a look costs a turn of the
//! scheduler and gives a reader the machine starves its turn. The suite's patience is then a
//! count of those turns: on a loaded machine, twelve stores' tests at once, a writer waited at
//! most 31,969 of them for its readers on a file and 8,780 in memory, against 421,461 spins when
//! it did not give way.

use std::future::ready;
use std::pin::pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kernel::shape::ledger::Time;
use munus_store_embedded::{Clock, Embedded, Memory};
use store::Error;
use store_suite::Factory;

/// A clock that runs back on every read, so that only a store that holds its own time never to
/// run back passes the clauses that read it.
#[derive(Debug, Default)]
pub struct Backward {
    /// How many times it was read.
    reads: AtomicU64,
}

impl Clock for Backward {
    fn now(&self) -> Time {
        Time(1_000_000 - self.reads.fetch_add(1, Ordering::SeqCst))
    }
}

/// How many turns of the scheduler a clause gives work beside it, thirty times the most a
/// writer waited on a loaded machine.
pub const PATIENCE: u64 = 1_000_000;

/// Returns the name of a place of the calling test's own: its word and its thread, which no other
/// test has, so that tests at once in one process never meet under one word.
pub fn own(word: &str) -> String {
    format!("{word} of {:?}", thread::current().id())
}

/// A factory of places in memory, each named by the factory's word, the test that made the factory
/// and a count.
pub struct Places {
    /// What opens each place's name: the word given and the test, as [`own`] joins them.
    word: String,
    /// How many places it made.
    made: AtomicU64,
}

impl Places {
    /// Returns a factory whose places' names open with `word` and the calling test.
    pub fn named(word: impl Into<String>) -> Self {
        Self {
            word: own(&word.into()),
            made: AtomicU64::new(0),
        }
    }
}

impl Factory for Places {
    type Place = Memory<Backward>;
    type Opened = Embedded<Backward>;

    fn place(&self) -> impl Future<Output = Result<Self::Place, Error>> + Send {
        let name = format!("{} {}", self.word, self.made.fetch_add(1, Ordering::SeqCst));
        ready(Memory::new(&name, Backward::default()))
    }

    fn open(
        &self,
        place: &Self::Place,
    ) -> impl Future<Output = Result<Self::Opened, Error>> + Send {
        ready(place.open())
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        apart(work)
    }

    fn patience(&self) -> u64 {
        PATIENCE
    }
}

/// Begins `work` at once on a thread of its own, and returns a future of what it gives.
pub fn apart<T, W>(work: W) -> impl Future<Output = T> + Send
where
    T: Send + 'static,
    W: Future<Output = T> + Send + 'static,
{
    let slot = Arc::new(Mutex::new(Slot::Waiting(None)));
    let done = Finish(Arc::clone(&slot));
    thread::spawn(move || {
        let given = drive(work);
        done.give(given);
    });
    Finished(slot)
}

/// Drives a future on the current thread to its end, parking the thread until it is woken, and
/// giving way to the scheduler first where the future woke itself.
pub fn drive<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let unpark = Arc::new(Unpark {
        thread: thread::current(),
        woken: AtomicBool::new(false),
    });
    let waker = Waker::from(Arc::clone(&unpark));
    let mut context = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(given) = future.as_mut().poll(&mut context) {
            return given;
        }
        if unpark.woken.swap(false, Ordering::SeqCst) {
            thread::yield_now();
        }
        thread::park();
    }
}

/// A waker that unparks the thread that drives a future, and keeps that it was woken.
struct Unpark {
    /// The thread that drives the future.
    thread: Thread,
    /// Whether it was woken since the driver last looked.
    woken: AtomicBool,
}

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.woken.store(true, Ordering::SeqCst);
        self.thread.unpark();
    }
}

/// What work run apart has given: nothing yet, with the waker of whoever waits; what it gave; or
/// nothing ever, as its thread panicked.
enum Slot<T> {
    /// Still running, and who waits for it.
    Waiting(Option<Waker>),
    /// What it gave.
    Given(T),
    /// Its thread panicked.
    Lost,
}

/// The work's side of a slot: gives what the work gave, or marks it lost when dropped first.
struct Finish<T>(Arc<Mutex<Slot<T>>>);

impl<T> Finish<T> {
    /// Puts what the work gave in the slot, and wakes whoever waits.
    fn give(self, given: T) {
        let waiting = std::mem::replace(&mut *self.lock(), Slot::Given(given));
        if let Slot::Waiting(Some(waker)) = waiting {
            waker.wake();
        }
    }

    /// Returns the slot, to read or to change.
    fn lock(&self) -> std::sync::MutexGuard<'_, Slot<T>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Drop for Finish<T> {
    fn drop(&mut self) {
        let mut slot = self.lock();
        if let Slot::Waiting(waiting) = &mut *slot {
            let waker = waiting.take();
            *slot = Slot::Lost;
            drop(slot);
            if let Some(waker) = waker {
                waker.wake();
            }
        }
    }
}

/// The waiter's side of a slot: a future of what the work gives.
struct Finished<T>(Arc<Mutex<Slot<T>>>);

impl<T> Future for Finished<T> {
    type Output = T;

    fn poll(self: std::pin::Pin<&mut Self>, context: &mut Context<'_>) -> Poll<T> {
        let mut slot = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        match std::mem::replace(&mut *slot, Slot::Lost) {
            Slot::Given(given) => Poll::Ready(given),
            Slot::Waiting(_) => {
                *slot = Slot::Waiting(Some(context.waker().clone()));
                Poll::Pending
            }
            Slot::Lost => panic!("the work run apart panicked"),
        }
    }
}
