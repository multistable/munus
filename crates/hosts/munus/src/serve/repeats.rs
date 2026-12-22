// SPDX-License-Identifier: Apache-2.0
//! The failures the server tells its log, each said once and then counted while it repeats: a
//! failure is the same as another where its event, space, kind and note are all the same; and a
//! failure that no fold could hold, written at once ([`Repeats::unfolded`]).
//!
//! A failure no fold holds is written at once, and a fold opens on it with a window of
//! [`FIRST`] tick; each time it comes again it is only counted. When a window ends with a count,
//! the failure is written again with `repeated`, that count, and the window doubles, to at most
//! [`LONGEST`] ticks; a window that ends with none doubles too, and one of [`LONGEST`] that ends
//! with none closes the fold, so the failure's next coming is written at once. So a failure the
//! courier meets on every round, once a second or once an act, is a line at its first coming,
//! then a count as each window ends, at the ticks 1, 3, 7, 15, 31 and 63: six lines in its first
//! minute, and from the 63rd tick on a line a minute at most, never one a round; and a different
//! failure is written at once.
//! The first windows are short so that a reader learns soon that a failure repeats, and they
//! grow as the courier's restarts do.
//!
//! A tick is a second ([`TICK`]), given by [`ticking`] while any fold is open; at a stop every
//! count still held is written ([`Repeats::ended`]). At most [`FOLDS`] failures are folded at
//! once: a new one past them ends the fold that opened first, writing its count.

use std::future::Future;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use cli::serve::{Event, Failed as Said, Logs};
use tokio::sync::Notify;

/// How long a tick lasts.
pub const TICK: Duration = Duration::from_secs(1);

/// The ticks of a fold's first window.
const FIRST: u32 = 1;

/// The ticks of a fold's longest window: a failure that repeats is written at most once in it.
const LONGEST: u32 = 60;

/// The most failures folded at once.
const FOLDS: usize = 16;

/// The failures a server tells its log, folded while they repeat.
pub struct Repeats {
    /// The log they are written to.
    log: Arc<dyn Logs>,
    /// Each failure folded, in the order its fold opened.
    folds: Mutex<Vec<Fold>>,
    /// Told when a fold opens, so that the ticks start.
    opened: Notify,
}

/// One failure, folded while it repeats.
struct Fold {
    /// The event that said it first, by which its repeats are known.
    first: Event,
    /// How it is said again, with a count: the event's own maker.
    make: fn(Said) -> Event,
    /// What it said.
    said: Said,
    /// How many times it came again since it was last written.
    again: u64,
    /// The ticks of its window.
    window: u32,
    /// The ticks left in its window.
    left: u32,
}

impl Fold {
    /// Returns the event that writes its count, none where it came not again since its last line.
    fn counted(&mut self) -> Option<Event> {
        (self.again > 0).then(|| {
            (self.make)(Said {
                repeated: std::mem::take(&mut self.again),
                ..self.said.clone()
            })
        })
    }
}

impl Repeats {
    /// Returns the folds of the failures written to `log`, none open.
    pub fn new(log: Arc<dyn Logs>) -> Self {
        Self {
            log,
            folds: Mutex::new(Vec::new()),
            opened: Notify::new(),
        }
    }

    /// Tells the failure `said` as `make` makes it: writes it where no fold holds it, opening one,
    /// and counts it where one does.
    pub fn told(&self, make: fn(Said) -> Event, said: Said) {
        let first = make(said.clone());
        let mut folds = self.folds.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(fold) = folds.iter_mut().find(|fold| fold.first == first) {
            fold.again = fold.again.saturating_add(1);
            return;
        }
        if folds.len() >= FOLDS {
            let mut oldest = folds.remove(0);
            self.written(oldest.counted());
        }
        self.written(Some(first.clone()));
        folds.push(Fold {
            first,
            make,
            said,
            again: 0,
            window: FIRST,
            left: FIRST,
        });
        drop(folds);
        self.opened.notify_one();
    }

    /// Writes `event` at once, folding nothing: what differs from one line to the next by its
    /// fields, as each `bell.unanswered` does by its attempt, and comes no faster than its own
    /// schedule.
    pub fn unfolded(&self, event: &Event) {
        let _written = self.log.event(event);
    }

    /// Moves every fold one tick on, writing the count of each whose window ends with one.
    pub fn tick(&self) {
        let mut folds = self.folds.lock().unwrap_or_else(PoisonError::into_inner);
        folds.retain_mut(|fold| {
            fold.left = fold.left.saturating_sub(1);
            if fold.left > 0 {
                return true;
            }
            let counted = fold.counted();
            let quiet = counted.is_none() && fold.window >= LONGEST;
            self.written(counted);
            fold.window = fold.window.saturating_mul(2).min(LONGEST);
            fold.left = fold.window;
            !quiet
        });
    }

    /// Writes the count of every fold that holds one, and closes them all: the server stopped.
    pub fn ended(&self) {
        let folds = std::mem::take(&mut *self.folds.lock().unwrap_or_else(PoisonError::into_inner));
        for mut fold in folds {
            self.written(fold.counted());
        }
    }

    /// Returns whether a fold is open.
    fn any(&self) -> bool {
        !self
            .folds
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty()
    }

    /// Writes `event`, where there is one; a log that cannot be written has no reader left, and
    /// the server goes on.
    fn written(&self, event: Option<Event>) {
        if let Some(event) = event {
            let _written = self.log.event(&event);
        }
    }
}

/// Ticks `repeats` once each `pause` of [`TICK`] while a fold is open, and waits for one to open
/// while none is, so that a server with no failure is never woken by its log.
pub async fn ticking<P: Future<Output = ()>>(repeats: Arc<Repeats>, pause: impl Fn(Duration) -> P) {
    loop {
        if !repeats.any() {
            repeats.opened.notified().await;
        }
        pause(TICK).await;
        repeats.tick();
    }
}

#[cfg(test)]
mod tests;
