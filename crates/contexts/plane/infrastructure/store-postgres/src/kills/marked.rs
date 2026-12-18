// SPDX-License-Identifier: Apache-2.0
//! A stub behind the handle the pair's child commits through: it answers each call with a marker of
//! its own and remembers what it was given, so that a call the handle forgets, which the port's
//! default would answer, shows. It keeps nothing, is no store, and leaves these tests for no crate.

// jscpd:ignore-start: the kill harness's glue is each store's own, as the other store's is, until one crate of tests holds it
use std::future::ready;
use std::sync::{Mutex, PoisonError};

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Revision, Space, Time, Window,
};
use kernel::shape::seats::{Region, Seat};
use store::{Begun, By, Commit, Counted, Era, Error, Ledger, Read, SeatHead, Step, Summed, Work};

use super::held::OneWrite;

/// The stub, with each call it was given, in words.
#[derive(Debug, Default)]
pub(super) struct Marked(Mutex<Vec<String>>);

/// The head every marker is read at.
pub(super) const HEAD: Bookmark = Bookmark {
    generation: Generation(1),
    revision: Revision(7),
};

impl Marked {
    /// Keeps a call and what it was given, in words.
    fn given(&self, call: String) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(call);
    }

    /// Returns each call it was given, in order.
    pub(super) fn calls(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// Returns the space the handle is asked of.
pub(super) fn space() -> Space {
    Space(Name("a".to_owned()))
}

/// Returns the seat the handle is asked of.
pub(super) fn seat() -> Seat {
    Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name("p".to_owned()),
    }
}

/// Returns a step of no entry on the marker's head.
pub(super) fn step() -> Step {
    Step {
        space: space(),
        era: Era(0),
        expected: HEAD,
        signals: Vec::new(),
        entries: Vec::new(),
        facts: Vec::new(),
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
        values: Vec::new(),
    }
}

impl Ledger for Marked {
    fn read(&self, space: &Space, by: By) -> impl Future<Output = Result<Read, Error>> + Send {
        self.given(format!("read {} {by:?}", space.0.0));
        ready(Err(Error::Unreadable))
    }

    fn sum(
        &self,
        space: &Space,
        measure: &Measure,
        group: &[Grouped],
        window: Window,
        now: Time,
    ) -> impl Future<Output = Result<Summed, Error>> + Send {
        self.given(format!(
            "sum {} {} {group:?} {window:?} {}",
            space.0.0, measure.name.0, now.0
        ));
        ready(Ok(Summed {
            era: Era(1),
            head: HEAD,
            amounts: vec![(Time(1), 1)],
        }))
    }

    fn served(
        &self,
        space: &Space,
        seat: &Seat,
    ) -> impl Future<Output = Result<SeatHead, Error>> + Send {
        self.given(format!("served {} {}", space.0.0, seat.point.0));
        ready(Ok(SeatHead {
            era: Era(2),
            head: HEAD,
            served: Vec::new(),
        }))
    }

    fn begun(
        &self,
        space: &Space,
        region: &Region,
    ) -> impl Future<Output = Result<Begun, Error>> + Send {
        self.given(format!(
            "begun {} {}",
            space.0.0,
            *region == Region::Seat(seat())
        ));
        ready(Ok(Begun {
            era: Era(3),
            head: HEAD,
            count: 3,
        }))
    }

    fn worked(&self, space: &Space, hold: &Id) -> impl Future<Output = Result<Work, Error>> + Send {
        self.given(format!("worked {} {}", space.0.0, hold.0));
        ready(Ok(Work {
            era: Era(4),
            head: HEAD,
            at: Some(Time(4)),
        }))
    }

    fn counted(
        &self,
        space: &Space,
        group: (&Measure, &[Grouped]),
        window: Option<Window>,
        now: Time,
        without: Option<&Id>,
    ) -> impl Future<Output = Result<Counted, Error>> + Send {
        self.given(format!(
            "counted {} {} {:?} {window:?} {} {without:?}",
            space.0.0, group.0.name.0, group.1, now.0
        ));
        ready(Ok(Counted {
            era: Era(6),
            head: HEAD,
            count: 6,
        }))
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        self.given("time".to_owned());
        ready(Ok(Time(5)))
    }

    fn commit(&self, step: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        self.given(format!("commit {step:?}"));
        ready(Err(Error::Unreadable))
    }
}
// jscpd:ignore-end

impl OneWrite for Marked {
    fn held(
        &self,
        step: &Step,
        opening: &'static str,
        _: impl FnOnce() + Send,
    ) -> impl Future<Output = Result<Commit, Error>> + Send {
        self.given(format!("the one write, opened by `{opening}`, {step:?}"));
        ready(Ok(Commit::Landed(HEAD)))
    }
}
