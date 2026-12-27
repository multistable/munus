// SPDX-License-Identifier: Apache-2.0
//! The writer that comes in again: armed to run before a read each time the reads since it last
//! ran have given so many rows, a space written to at a steady rate; and the read of its time that
//! fails once a commit landed.

use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};

use super::{Moving, Point};

/// What runs again and again: after how many rows read each time, the writer, and the rows read
/// since it last ran.
pub(super) type Again = (usize, Arc<dyn Fn() + Send + Sync>, usize);

impl<S> Moving<S> {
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

    /// Runs the writer that comes in again where the rows read since it last came in reach its
    /// count, and counts them from none again. It writes through a store of its own.
    pub(super) fn write_again(&self) {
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
    pub(super) fn given(&self, rows: usize) {
        self.rows.fetch_add(rows, Ordering::SeqCst);
        if let Some((_, _, given)) =
            (self.again.lock().unwrap_or_else(PoisonError::into_inner)).as_mut()
        {
            *given += rows;
        }
    }
}

impl<S> Moving<S> {
    /// Makes the first read of its time after the next commit fail, unavailable.
    pub fn fail_time_once_committed(&self) {
        let failing = Arc::clone(&self.feeding.failing);
        self.arm(Point::Commit, move || failing.store(1, Ordering::SeqCst));
    }
}
