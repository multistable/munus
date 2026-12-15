// SPDX-License-Identifier: Apache-2.0
//! What the moving store answers wrongly once a test sets it, a store whose answers do not fit
//! what was written: reads that find none of the rows they would, rows, values and entries whose
//! bytes no spelling reads back, a count past what 64 signed bits hold, content kept with no
//! entry, and a feed that gives an entry again after itself. Each holds from the call that sets it
//! on; an id hidden may first be read as the store answers it a given number of times.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use kernel::shape::ledger::Id;
use store::{By, Contents, Counted, Feed, Kept, Read, Turns};

/// The bytes a garbled row, value or entry answers, which no spelling reads back.
const GARBLED: &[u8] = b"garbled";

/// What a feed answers wrongly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fed {
    /// Each entry's bytes garbled.
    Garbled,
    /// Each entry given twice, the second at once after the first.
    Twice,
}

/// What the store answers wrongly, each off until a test sets it.
pub struct Twist {
    /// The ids whose rows reads by ids find none of, each as a read of its kind that names it
    /// alone, with how many more reads that name it are answered first as the store answers them.
    hidden: Mutex<Vec<(By, usize)>>,
    /// Whether each row a read by an index finds is garbled.
    rows: AtomicBool,
    /// Whether each value of a signal a read finds is garbled.
    values: AtomicBool,
    /// Whether each turn a read finds is garbled.
    turns: AtomicBool,
    /// Whether each count is past 2^63.
    past: AtomicBool,
    /// Whether the store keeps no content with any entry.
    withheld: AtomicBool,
    /// What the feed answers wrongly, where anything.
    fed: Mutex<Option<Fed>>,
}

impl Twist {
    /// Returns a store's answers as it gives them, nothing set.
    pub(super) const fn new() -> Self {
        Self {
            hidden: Mutex::new(Vec::new()),
            rows: AtomicBool::new(false),
            values: AtomicBool::new(false),
            turns: AtomicBool::new(false),
            past: AtomicBool::new(false),
            withheld: AtomicBool::new(false),
            fed: Mutex::new(None),
        }
    }

    /// Garbles each row a read by an index finds, from now on.
    pub fn garble_rows(&self) {
        self.rows.store(true, Ordering::SeqCst);
    }

    /// Garbles each value of a signal kept that a read finds, from now on.
    pub fn garble_values(&self) {
        self.values.store(true, Ordering::SeqCst);
    }

    /// Garbles each turn kept that a read finds, from now on.
    pub fn garble_turns(&self) {
        self.turns.store(true, Ordering::SeqCst);
    }

    /// Leaves the rows under each id that `by`, a read by ids, names out of each read by ids of its
    /// kind that names it, once `after` more of them were answered as the store answers them: a
    /// conversation that gathers several ids into one read finds none of them.
    pub fn hide(&self, by: By, after: usize) {
        lock(&self.hidden).push((by, after));
    }

    /// Answers each count as the most 64 unsigned bits hold, past 2^63, from now on.
    pub fn count_past(&self) {
        self.past.store(true, Ordering::SeqCst);
    }

    /// Answers each read of content that the store keeps none with the entry, from now on.
    pub fn withhold_content(&self) {
        self.withheld.store(true, Ordering::SeqCst);
    }

    /// Answers each page of the feed wrongly, as `fed` says, from now on.
    pub fn feed(&self, fed: Fed) {
        *lock(&self.fed) = Some(fed);
    }

    /// The ids whose rows the read by `by` leaves out: each hidden one it names, once the reads
    /// before it that named it were answered as the store answers them.
    pub(super) fn hidden(&self, by: &By) -> Vec<Id> {
        let mut hidden = lock(&self.hidden);
        let mut out = Vec::new();
        for (hide, after) in hidden.iter_mut() {
            let ((By::Facts(one), By::Facts(ids)) | (By::Entries(one), By::Entries(ids))) =
                (&*hide, by)
            else {
                continue;
            };
            if !one.iter().any(|id| ids.contains(id)) {
                continue;
            }
            match after.checked_sub(1) {
                Some(left) => *after = left,
                None => out.extend(one.iter().cloned()),
            }
        }
        out
    }

    /// The read `read`, by an index, as answered: each row garbled where rows are.
    pub(super) fn read(&self, read: &mut Read) {
        if self.rows.load(Ordering::SeqCst) {
            for row in &mut read.rows {
                row.written = GARBLED.to_vec();
            }
        }
    }

    /// The count `counted` as answered.
    pub(super) fn counted(&self, counted: &mut Counted) {
        if self.past.load(Ordering::SeqCst) {
            counted.count = u64::MAX;
        }
    }

    /// The contents `kept` as answered.
    pub(super) fn contents(&self, kept: &mut Contents) {
        if self.withheld.load(Ordering::SeqCst) {
            kept.contents.iter_mut().for_each(|content| *content = None);
        }
    }

    /// The turns `read` as answered.
    pub(super) fn turns(&self, read: &mut Turns) {
        if self.turns.load(Ordering::SeqCst) {
            for turn in &mut read.turns {
                turn.written = GARBLED.to_vec();
            }
        }
    }

    /// The value of a signal `kept` as answered.
    pub(super) fn kept(&self, kept: &mut Option<Kept>) {
        if let Some(kept) = kept
            && self.values.load(Ordering::SeqCst)
        {
            kept.value = GARBLED.to_vec();
        }
    }

    /// The page of the feed `page` as answered.
    pub(super) fn fed(&self, page: &mut Feed) {
        let Feed::Entries(entries) = page else {
            return;
        };
        match *lock(&self.fed) {
            Some(Fed::Garbled) => {
                for entry in entries.iter_mut() {
                    entry.written = GARBLED.to_vec();
                }
            }
            Some(Fed::Twice) => {
                *entries = (entries.iter())
                    .flat_map(|entry| [entry.clone(), entry.clone()])
                    .collect();
            }
            None => {}
        }
    }
}

/// Locks `mutex`, whatever a panic left in it.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
