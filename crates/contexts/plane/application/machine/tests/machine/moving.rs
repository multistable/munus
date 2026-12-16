// SPDX-License-Identifier: Apache-2.0
//! A store that lets another writer in at a point armed: before the next commit, before the next
//! sum, before the next keep over what was read (a pull's turn, a cursor's position or a
//! heartbeat's time), before the next read of a signal's last value, or before a read after some
//! reads (a read by an index, of a seat's head, of the holds begun, of a hold's work, of a count,
//! of the turns or of an entry's content), it runs what is armed (another machine's act on the same store), and
//! then passes the call through; or a writer that comes in again before a read each time the reads
//! since it last came in have given so many rows, as a space written to at a steady rate is
//! written to more often during a read the more it reads. Every other call passes through as it is; and an anchor two
//! machines share, which lets another writer in before an advance the same way, or refuses the
//! next advance with an error armed. It keeps the id of each fact read by its id, so that a test
//! can say how often a fact was read.
//!
//! Its due list can be made to read from its start whatever item it is asked after, a store that
//! does not read on; and it answers at most [`PAGES`] pages of it, then unavailable, so that a loop
//! that reads the list without end fails its test, never hangs it. It counts the reads made at a
//! head, and passes the feed through to a follower, which saves no cursor; its pages can be made
//! short or too old, and its time made to fail, so that a follower meets what the port allows.
//! It counts the reads of its time, one for each try of a call. What it answers wrongly once a
//! test sets it is `twist`'s; the anchor two machines share is `shared`'s.

mod shared;
mod twist;

pub use shared::Shared;
pub use twist::{Fed, Twist};

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use kernel::shape::ledger::{Bookmark, Grouped, Id, Measure, Name, Signal, Space, Time, Window};
use kernel::shape::machine::Refusal;
use kernel::shape::parties::Author;
use kernel::shape::seats::{Region, Seat};
use store::{
    Begun, Beside, By, Commit, Contents, Counted, Courier, Due, Error, Feed, Followers, Keep, Kept,
    Ledger, Read, SeatHead, Step, Summed, Turn, TurnBy, Turns, Work,
};

/// Where the other writer comes in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    /// Before the next commit.
    Commit,
    /// Before the read that follows this many reads.
    Read(usize),
    /// Before the next read of a sum over a window, which counts as no read above.
    Sum,
    /// Before the next keep over what was read: a pull's turn, or a cursor's position.
    Keep,
    /// Before the next read of a signal's last value.
    Signal,
}

/// A call the wrapper is reached by: a read, a sum or a commit.
#[derive(Clone, Copy, Debug)]
enum Call {
    /// A read made at a head.
    Read,
    /// A read of a sum over a window.
    Sum,
    /// A commit.
    Commit,
    /// A keep over what was read: a pull's turn, or a cursor's position.
    Keep,
    /// A read of a signal's last value.
    Signal,
}

/// What runs at the point armed.
type Writer = Box<dyn FnOnce() + Send>;

/// What runs again and again: after how many rows read each time, the writer, and the rows read
/// since it last ran.
type Again = (usize, Arc<dyn Fn() + Send + Sync>, usize);

/// The most pages of the due list one wrapper answers, far past what any test's loop reads.
pub const PAGES: usize = 256;

/// A store, and the writer armed at a point, with the reads by an index made since it was armed.
pub struct Moving<S> {
    /// The store every call reaches.
    store: S,
    /// The point armed and its writer, and the reads made since.
    armed: Mutex<Option<(Point, Writer, usize)>>,
    /// The writer that comes in again, after how many rows, and the rows read since it came in.
    again: Mutex<Option<Again>>,
    /// The id of each fact read by its id, in the order read.
    facts: Mutex<Vec<Id>>,
    /// Whether the due list reads from its start whatever item it is asked after.
    from_the_start: AtomicBool,
    /// The pages of the due list asked for.
    pages: AtomicUsize,
    /// The reads made at a head.
    reads: AtomicUsize,
    /// What the feed and the time answer a follower.
    feeding: Feeding,
    /// The reads of its time.
    times: AtomicUsize,
    /// What it answers wrongly.
    twist: Twist,
}

/// What the feed and the time answer: the pages asked for, the most entries a page gives where
/// not none, the next pages to answer too old, and the next calls of the time to fail.
#[derive(Default)]
struct Feeding {
    /// The pages of the feed asked for.
    pages: AtomicUsize,
    /// The most entries a page gives, where not none.
    short: AtomicUsize,
    /// The next pages to answer that the place is too old.
    too_old: AtomicUsize,
    /// The next calls of the time to fail, unavailable.
    failing: AtomicUsize,
}

impl<S> Moving<S> {
    /// Returns the store wrapped, with nothing armed.
    pub const fn new(store: S) -> Self {
        Self {
            store,
            armed: Mutex::new(None),
            again: Mutex::new(None),
            facts: Mutex::new(Vec::new()),
            from_the_start: AtomicBool::new(false),
            pages: AtomicUsize::new(0),
            reads: AtomicUsize::new(0),
            feeding: Feeding {
                pages: AtomicUsize::new(0),
                short: AtomicUsize::new(0),
                too_old: AtomicUsize::new(0),
                failing: AtomicUsize::new(0),
            },
            times: AtomicUsize::new(0),
            twist: Twist::new(),
        }
    }

    /// Returns what it answers wrongly, for a test to set.
    pub const fn twist(&self) -> &Twist {
        &self.twist
    }

    /// Returns how many times its time has been read.
    pub fn times(&self) -> usize {
        self.times.load(Ordering::SeqCst)
    }

    /// Returns how many pages of the feed it has been asked for.
    pub fn feeds(&self) -> usize {
        self.feeding.pages.load(Ordering::SeqCst)
    }

    /// Gives at most `entries` entries a page of the feed from now on, as the port allows.
    pub fn short_pages(&self, entries: usize) {
        self.feeding.short.store(entries, Ordering::SeqCst);
    }

    /// Answers the next `pages` pages of the feed that the place is too old, as after a restore.
    pub fn too_old(&self, pages: usize) {
        self.feeding.too_old.store(pages, Ordering::SeqCst);
    }

    /// Fails the next `calls` calls of the time, unavailable, as a store that does not answer.
    pub fn fail_times(&self, calls: usize) {
        self.feeding.failing.store(calls, Ordering::SeqCst);
    }

    /// Returns how many reads at a head it has passed through.
    pub fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }

    /// Makes the due list read from its start whatever item it is asked after, from now on.
    pub fn reads_from_the_start(&self) {
        self.from_the_start.store(true, Ordering::SeqCst);
    }

    /// Returns the id of each fact read by its id since the last call, in the order read, and
    /// forgets them.
    pub fn facts_read(&self) -> Vec<Id> {
        std::mem::take(&mut *self.facts.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Returns the store it wraps.
    pub const fn inner(&self) -> &S {
        &self.store
    }

    /// Arms `writer` at `point`, for once.
    pub fn arm(&self, point: Point, writer: impl FnOnce() + Send + 'static) {
        *self.armed.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((point, Box::new(writer), 0));
    }

    /// Arms `writer` to come in before a read at a head each time the reads since it last came in
    /// have given `rows` rows of facts or entries, or contents, from now on.
    pub fn arm_every(&self, rows: usize, writer: impl Fn() + Send + Sync + 'static) {
        *self.again.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((rows, Arc::new(writer), 0));
    }

    /// Stops the writer that comes in again.
    pub fn disarm_every(&self) {
        *self.again.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    /// Runs the writer where the call is the one its point names, and the writer that comes in
    /// again where its count of reads is reached.
    fn reach(&self, call: Call) {
        if let Call::Read = call {
            self.reads.fetch_add(1, Ordering::SeqCst);
            self.write_again();
        }
        let mut armed = self.armed.lock().unwrap_or_else(PoisonError::into_inner);
        let due = match (armed.as_mut(), call) {
            (Some((Point::Commit, _, _)), Call::Commit)
            | (Some((Point::Sum, _, _)), Call::Sum)
            | (Some((Point::Keep, _, _)), Call::Keep)
            | (Some((Point::Signal, _, _)), Call::Signal) => true,
            (Some((Point::Read(after), _, made)), Call::Read) => {
                *made += 1;
                *made > *after
            }
            (Some((Point::Commit, _, _)), Call::Read | Call::Sum | Call::Keep | Call::Signal)
            | (
                Some((Point::Read(_), _, _)),
                Call::Commit | Call::Sum | Call::Keep | Call::Signal,
            )
            | (Some((Point::Sum, _, _)), Call::Read | Call::Commit | Call::Keep | Call::Signal)
            | (Some((Point::Keep, _, _)), Call::Read | Call::Sum | Call::Commit | Call::Signal)
            | (Some((Point::Signal, _, _)), Call::Read | Call::Sum | Call::Commit | Call::Keep)
            | (None, _) => false,
        };
        if due && let Some((_, writer, _)) = armed.take() {
            drop(armed);
            writer();
        }
    }
}

impl<S> Moving<S> {
    /// Runs the writer that comes in again where the rows read since it last came in reach its
    /// count, and counts them from none again. It writes through a store of its own.
    fn write_again(&self) {
        let mut again = self.again.lock().unwrap_or_else(PoisonError::into_inner);
        let writer = match again.as_mut() {
            Some((rows, writer, given)) if *given >= *rows => {
                *given = 0;
                Some(Arc::clone(writer))
            }
            Some(_) | None => None,
        };
        drop(again);
        if let Some(writer) = writer {
            writer();
        }
    }

    /// Counts `rows` rows read towards the writer that comes in again.
    fn given(&self, rows: usize) {
        if let Some((_, _, given)) =
            (self.again.lock().unwrap_or_else(PoisonError::into_inner)).as_mut()
        {
            *given += rows;
        }
    }
}

impl<S: Ledger + Sync> Ledger for Moving<S> {
    fn read(&self, space: &Space, by: By) -> impl Future<Output = Result<Read, Error>> + Send {
        self.reach(Call::Read);
        if let By::Facts(ids) = &by {
            (self.facts.lock().unwrap_or_else(PoisonError::into_inner)).extend(ids.iter().cloned());
        }
        let hidden = self.twist.hidden(&by);
        let read = self.store.read(space, by);
        async move {
            let mut read = read.await?;
            self.given(read.rows.len());
            read.rows.retain(|row| !hidden.contains(&row.id));
            self.twist.read(&mut read);
            Ok(read)
        }
    }

    fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> impl Future<Output = Result<Summed, Error>> + Send {
        self.reach(Call::Sum);
        self.store.sum(space, measure, group, window, now)
    }

    fn served(
        &self,
        space: &Space,
        seat: &Seat,
    ) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        self.reach(Call::Read);
        self.store.served(space, seat)
    }

    fn begun(
        &self,
        space: &Space,
        region: &Region,
    ) -> impl Future<Output = Result<Begun, Error>> + Send {
        self.reach(Call::Read);
        self.store.begun(space, region)
    }

    fn worked(&self, space: &Space, hold: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        self.reach(Call::Read);
        self.store.worked(space, hold)
    }

    fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        self.reach(Call::Read);
        let counted = self.store.counted(space, group, window, now, without);
        async move {
            let mut counted = counted.await?;
            self.twist.counted(&mut counted);
            Ok(counted)
        }
    }

    fn turns(
        &self,
        space: &Space,
        by: TurnBy,
    ) -> impl Future<Output = Result<Turns, Error>> + Send {
        self.reach(Call::Read);
        let turns = self.store.turns(space, by);
        async move {
            let mut turns = turns.await?;
            self.twist.turns(&mut turns);
            Ok(turns)
        }
    }

    fn contents(
        &self,
        space: &Space,
        at: &[Bookmark],
    ) -> impl Future<Output = Result<Contents, Error>> + Send {
        self.reach(Call::Read);
        let contents = self.store.contents(space, at);
        async move {
            let mut contents = contents.await?;
            self.given(contents.contents.len());
            self.twist.contents(&mut contents);
            Ok(contents)
        }
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.times.fetch_add(1, Ordering::SeqCst);
        let failing = taken(&self.feeding.failing);
        let time = self.store.time();
        async move {
            if failing {
                Err(Error::Unavailable)
            } else {
                time.await
            }
        }
    }

    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        self.reach(Call::Commit);
        self.store.commit(step)
    }
}

impl<S: Courier> Courier for Moving<S> {
    fn due(
        &self,
        by: Time,
        after: Option<&Due>,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        let page = self.pages.fetch_add(1, Ordering::SeqCst);
        let after = after.filter(|_| !self.from_the_start.load(Ordering::SeqCst));
        let read = self.store.due(by, after, limit);
        async move {
            if page < PAGES {
                read.await
            } else {
                Err(Error::Unavailable)
            }
        }
    }
}

impl<S: Beside> Beside for Moving<S> {
    fn keep(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
        kept: Kept,
        decided: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.store.keep(space, signal, about, kept, decided)
    }

    fn pull(
        &self,
        space: &Space,
        turn: Turn,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        self.reach(Call::Keep);
        self.store.pull(space, turn, read)
    }

    fn keep_over(
        &self,
        space: &Space,
        (signal, about): (Signal, &Id),
        kept: Kept,
        decided: Bookmark,
        read: Option<&[u8]>,
    ) -> impl Future<Output = Result<Keep, Error>> + Send {
        self.reach(Call::Keep);
        self.store
            .keep_over(space, (signal, about), kept, decided, read)
    }

    fn signal(
        &self,
        space: &Space,
        signal: Signal,
        about: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send {
        self.reach(Call::Signal);
        let (kept, twist) = (self.store.signal(space, signal, about), &self.twist);
        async move {
            let mut kept = kept.await?;
            twist.kept(&mut kept);
            Ok(kept)
        }
    }

    fn count(
        &self,
        space: &Space,
        refusal: &Refusal,
        author: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send {
        self.store.count(space, refusal, author)
    }

    fn keep_last_able(
        &self,
        space: &Space,
        at: Time,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        self.store.keep_last_able(space, at)
    }

    fn last_able(&self, space: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send {
        self.store.last_able(space)
    }
}

impl<S: Followers + Sync> Followers for Moving<S> {
    fn feed(
        &self,
        space: &Space,
        after: Bookmark,
        limit: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        self.feeding.pages.fetch_add(1, Ordering::SeqCst);
        let too_old = taken(&self.feeding.too_old);
        let limit = match self.feeding.short.load(Ordering::SeqCst) {
            0 => limit,
            short => limit.min(short),
        };
        let fed = self.store.feed(space, after, limit);
        async move {
            if too_old {
                return Ok(Feed::TooOld);
            }
            let mut page = fed.await?;
            self.twist.fed(&mut page);
            Ok(page)
        }
    }

    /// Saves nothing: the machine's follower keeps its place in memory alone.
    fn save(
        &self,
        _follower: &Name,
        _space: &Space,
        _at: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads nothing: the machine's follower saves no cursor.
    fn cursor(
        &self,
        _follower: &Name,
        _space: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        std::future::ready(Err(Error::NotBuilt))
    }
}

/// Takes one from `count` where it is above none, and says whether it did.
fn taken(count: &AtomicUsize) -> bool {
    count
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
            left.checked_sub(1)
        })
        .is_ok()
}
