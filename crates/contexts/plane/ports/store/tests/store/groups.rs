// SPDX-License-Identifier: Apache-2.0
//! Each group is a trait of its own: a type that implements one group, and no other, is handed
//! to code that asks for that group alone.
//!
//! Each type here answers every call as not built (§13), as an implementation built in parts
//! does. None is a store, and none leaves these tests.

use std::future::ready as answer;

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Revision, Signal, Space, Time, Window,
};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::{Author, Plane};
use kernel::shape::seats::{Region, Seat};
use munus_store::{
    Backed, Beside, By, Commit, Courier, Due, Era, Error, Feed, Followers, Kept, Ledger, Operator,
    Read, Sink, Step, Supply,
};

use crate::ready;

/// A type that implements the group of a step alone.
struct OnlyLedger;

impl Ledger for OnlyLedger {
    fn read(&self, _: &Space, _: By) -> impl Future<Output = Result<Read, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn time(&self) -> impl Future<Output = Result<Time, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn commit(&self, _: Step) -> impl Future<Output = Result<Commit, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// A type that implements the group of what takes no revision alone.
struct OnlyBeside;

impl Beside for OnlyBeside {
    fn keep(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
        _: Kept,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn signal(
        &self,
        _: &Space,
        _: Signal,
        _: &Id,
    ) -> impl Future<Output = Result<Option<Kept>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn count(
        &self,
        _: &Space,
        _: &Refusal,
        _: &Author,
    ) -> impl Future<Output = Result<u64, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn keep_last_able(&self, _: &Space, _: Time) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn last_able(&self, _: &Space) -> impl Future<Output = Result<Option<Time>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// A type that implements the courier's group alone.
struct OnlyCourier;

impl Courier for OnlyCourier {
    fn due(
        &self,
        _: Time,
        _: Option<&Due>,
        _: usize,
    ) -> impl Future<Output = Result<Vec<Due>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// A type that implements the followers' group alone.
struct OnlyFollowers;

impl Followers for OnlyFollowers {
    fn feed(
        &self,
        _: &Space,
        _: Bookmark,
        _: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn save(
        &self,
        _: &Name,
        _: &Space,
        _: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn cursor(
        &self,
        _: &Name,
        _: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// A type that implements the operator's group alone.
struct OnlyOperator;

impl Operator for OnlyOperator {
    fn backup<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn restore<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn export<S: Sink + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn import<S: Supply + Send>(
        &self,
        _: &mut S,
        _: Era,
    ) -> impl Future<Output = Result<Vec<(Space, Bookmark)>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn backed<S: Supply + Send>(
        &self,
        _: &mut S,
    ) -> impl Future<Output = Result<Backed, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }

    fn past(&self, _: &Space, _: Revision) -> impl Future<Output = Result<u64, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// Bytes that go nowhere and come from nowhere, for the operator's calls.
struct Nowhere;

impl Sink for Nowhere {
    fn write(&mut self, _: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

impl Supply for Nowhere {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        answer(Err(Error::NotBuilt))
    }
}

/// Returns the space every call names.
fn space() -> Space {
    Space(Name("a".to_owned()))
}

/// Returns the head of a space with no entry.
const fn empty() -> Bookmark {
    Bookmark {
        generation: Generation(0),
        revision: Revision(0),
    }
}

/// Returns a step that writes nothing.
fn step() -> Step {
    Step {
        space: space(),
        era: Era(0),
        expected: empty(),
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

/// Makes every call of the group of a step on what it is handed, and returns each answer's error.
fn steps<L: Ledger>(ledger: &L) -> Vec<Option<Error>> {
    vec![
        ready(ledger.read(&space(), By::Due(Time(0)))).err(),
        ready(ledger.time()).err(),
        ready(ledger.commit(step())).err(),
    ]
}

/// Makes each call of the group of a step that the port gives a default, and returns each
/// answer's error.
fn defaulted<L: Ledger>(ledger: &L) -> Vec<Option<Error>> {
    let window = Window::Rolling(Time(1));
    let group = [Grouped::About(None)];
    let measure = Measure {
        name: Name("m".to_owned()),
    };
    let seat = Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name("p".to_owned()),
    };
    vec![
        ready(ledger.sum(&space(), &measure, &group, window, Time(0))).err(),
        ready(ledger.served(&space(), &seat)).err(),
        ready(ledger.begun(&space(), &Region::Seat(seat.clone()))).err(),
        ready(ledger.worked(&space(), &Id("h1".to_owned()))).err(),
        ready(ledger.counted(&space(), (&measure, &group), None, Time(0), None)).err(),
        ready(ledger.contents(&space(), &[empty()])).err(),
    ]
}

/// Makes every call of the group of what takes no revision, and returns each answer's error.
fn besides<B: Beside>(beside: &B) -> Vec<Option<Error>> {
    let about = Id("t1".to_owned());
    let kept = Kept {
        at: Time(0),
        value: Vec::new(),
        due: None,
    };
    let refusal = Refusal {
        code: Name("full".to_owned()),
        rule: None,
        values: Values::None,
    };
    vec![
        ready(beside.keep(&space(), Signal::Heartbeat, &about, kept, empty())).err(),
        ready(beside.signal(&space(), Signal::Heartbeat, &about)).err(),
        ready(beside.count(&space(), &refusal, &Author::Plane(Plane))).err(),
        ready(beside.keep_last_able(&space(), Time(0))).err(),
        ready(beside.last_able(&space())).err(),
    ]
}

/// Makes the courier's call, and returns its answer's error.
fn couriers<C: Courier>(courier: &C) -> Vec<Option<Error>> {
    vec![ready(courier.due(Time(0), None, 1)).err()]
}

/// Makes every call of the followers' group, and returns each answer's error.
fn follows<F: Followers>(followers: &F) -> Vec<Option<Error>> {
    let follower = Name("audit".to_owned());
    vec![
        ready(followers.feed(&space(), empty(), 1)).err(),
        ready(followers.save(&follower, &space(), empty())).err(),
        ready(followers.cursor(&follower, &space())).err(),
    ]
}

/// Makes every call of the operator's group, and returns each answer's error.
fn operates<O: Operator>(operator: &O) -> Vec<Option<Error>> {
    vec![
        ready(operator.backup(&mut Nowhere)).err(),
        ready(operator.restore(&mut Nowhere, Era(1))).err(),
        ready(operator.export(&mut Nowhere)).err(),
        ready(operator.import(&mut Nowhere, Era(1))).err(),
        ready(operator.backed(&mut Nowhere)).err(),
        ready(operator.past(&space(), Revision(0))).err(),
    ]
}

/// The group of a step is handed alone.
///
/// Scenario: a type that implements `Ledger` and no other trait of the port is handed to code
/// that asks for that group alone, and every call of the group is made.
///
/// Expected behavior:
/// - its read, its time and its commit each answer `NotBuilt`.
#[test]
fn the_group_of_a_step_is_handed_alone() {
    let answers = steps(&OnlyLedger);

    assert_eq!(answers, vec![Some(Error::NotBuilt); 3]);
}

/// Each call of a step that the port gives a default answers not built where a store does not
/// build it.
///
/// Scenario: a type that implements `Ledger` with its read, its time and its commit alone is
/// asked each call the port gives a default: one group of a measure over a window, what was
/// served to a seat's head, how many holds began at a region, the last work under a hold, one group of a measure over live
/// facts, and the content kept with each of some entries.
///
/// Expected behavior:
/// - each of the six answers `NotBuilt`.
#[test]
fn each_call_of_a_step_that_the_port_gives_a_default_answers_not_built_where_a_store_does_not_build_it()
 {
    let answers = defaulted(&OnlyLedger);

    assert_eq!(answers, vec![Some(Error::NotBuilt); 6]);
}

/// The group of what takes no revision is handed alone.
///
/// Scenario: a type that implements `Beside` and no other trait of the port is handed to code
/// that asks for that group alone, and every call of the group is made.
///
/// Expected behavior:
/// - its five calls, the signal kept and read, the refusal counted and the last time the plane
///   could admit anything kept and read, each answer `NotBuilt`.
#[test]
fn the_group_of_what_takes_no_revision_is_handed_alone() {
    let answers = besides(&OnlyBeside);

    assert_eq!(answers, vec![Some(Error::NotBuilt); 5]);
}

/// The courier's group is handed alone.
///
/// Scenario: a type that implements `Courier` and no other trait of the port is handed to code
/// that asks for that group alone, and its call is made.
///
/// Expected behavior:
/// - what is due by a time answers `NotBuilt`.
#[test]
fn the_courier_s_group_is_handed_alone() {
    let answers = couriers(&OnlyCourier);

    assert_eq!(answers, vec![Some(Error::NotBuilt)]);
}

/// The followers' group is handed alone.
///
/// Scenario: a type that implements `Followers` and no other trait of the port is handed to code
/// that asks for that group alone, and every call of the group is made.
///
/// Expected behavior:
/// - the feed, the cursor saved and the cursor read each answer `NotBuilt`.
#[test]
fn the_followers_group_is_handed_alone() {
    let answers = follows(&OnlyFollowers);

    assert_eq!(answers, vec![Some(Error::NotBuilt); 3]);
}

/// The operator's group is handed alone.
///
/// Scenario: a type that implements `Operator` and no other trait of the port is handed to code
/// that asks for that group alone, and every call of the group is made.
///
/// Expected behavior:
/// - the backup, the restore, the export, the import, the read of a backup and the count past a
///   revision each answer `NotBuilt`.
#[test]
fn the_operator_s_group_is_handed_alone() {
    let answers = operates(&OnlyOperator);

    assert_eq!(answers, vec![Some(Error::NotBuilt); 6]);
}
