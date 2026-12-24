// SPDX-License-Identifier: Apache-2.0
//! The wrapper that injects faults: a fault at each of its points, armed for one commit or keep,
//! and every other call passed through to the store it holds.

use std::sync::PoisonError;

use kernel::shape::ledger::{
    Bookmark, Generation, Grouped, Id, Measure, Name, Revision, Signal, Space, Time, Window,
};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::{Author, Plane};
use kernel::shape::seats::{Region, Seat};
use munus_store_suite::{Faults, Point};
use store::{
    Beside, By, Capability, Cause, Code, Courier, Era, Error, Followers, Kept, Ledger, Operator,
    Step, Store, Turn, TurnBy,
};

use crate::ready;
use crate::unbuilt::{Asked, Nothing, Nowhere};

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

/// Returns the calls a store was asked, so far.
fn asked(asked: &Asked) -> Vec<&'static str> {
    asked.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Returns a store that has built nothing, behind the wrapper, and the calls it is asked.
fn wrapped(lacks: &'static [Capability]) -> (Faults<Nothing>, Asked) {
    let store = Nothing::lacking(lacks);
    let calls = store.asked();
    (Faults::new(store), calls)
}

/// A fault before the commit answers unavailable, and the store never sees the step.
///
/// Scenario: a store that has built nothing, behind the wrapper, with the point before the
/// commit armed, asked to commit twice.
///
/// Expected behavior:
/// - the first commit answers `Unavailable`;
/// - the second reaches the store, and answers its `NotBuilt`;
/// - the store was asked to commit once, by the second.
#[test]
fn a_fault_before_the_commit_answers_unavailable_and_the_store_never_sees_the_step() {
    let (faults, calls) = wrapped(&[]);
    faults.arm(Point::BeforeTheCommit);

    let faulted = ready(faults.commit(step()));
    let seen = asked(&calls);
    let after = ready(faults.commit(step()));

    assert_eq!(faulted, Err(Error::Unavailable));
    assert_eq!(after, Err(Error::NotBuilt));
    assert_eq!((seen, asked(&calls)), (vec![], vec!["commit"]));
}

/// A fault before the answer reaches the store, and answers unavailable in place of its answer.
///
/// Scenario: a store that has built nothing, behind the wrapper, with the point after the commit
/// and before its answer armed, asked to commit twice.
///
/// Expected behavior:
/// - the first commit reaches the store, and answers `Unavailable` in place of its `NotBuilt`;
/// - the second reaches the store, and answers its `NotBuilt`;
/// - the store was asked to commit twice.
#[test]
fn a_fault_before_the_answer_reaches_the_store_and_answers_unavailable() {
    let (faults, calls) = wrapped(&[]);
    faults.arm(Point::BeforeTheAnswer);

    let faulted = ready(faults.commit(step()));
    let seen = asked(&calls);
    let after = ready(faults.commit(step()));

    assert_eq!((faulted, seen), (Err(Error::Unavailable), vec!["commit"]));
    assert_eq!(after, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["commit", "commit"]);
}

/// A refusal before the commit answers the error it was given, and the store never sees the step.
///
/// Scenario: a store that has built nothing, behind the wrapper, with a refusal armed before the
/// commit, by a store whose volume is full, asked to commit twice.
///
/// Expected behavior:
/// - the first commit answers `Unusable`, a full volume, named `SQLITE_FULL`;
/// - the second reaches the store, and answers its `NotBuilt`;
/// - the store was asked to commit once, by the second.
#[test]
fn a_refusal_before_the_commit_answers_its_error_and_the_store_never_sees_the_step() {
    let (faults, calls) = wrapped(&[]);
    let full = Error::Unusable(Cause::Full(Code::Sqlite("SQLITE_FULL")));
    faults.arm(Point::Refusing(full));

    let refused = ready(faults.commit(step()));
    let seen = asked(&calls);
    let after = ready(faults.commit(step()));

    assert_eq!(refused, Err(full));
    assert_eq!(after, Err(Error::NotBuilt));
    assert_eq!((seen, asked(&calls)), (vec![], vec!["commit"]));
}

/// A point armed takes the place of the one armed before it.
///
/// Scenario: a store that has built nothing, behind the wrapper, with the point before the
/// commit armed and then the point before the answer, asked to commit once.
///
/// Expected behavior:
/// - the commit answers `Unavailable`;
/// - the store was asked to commit, as the later point lets it be.
#[test]
fn a_point_armed_takes_the_place_of_the_one_armed_before_it() {
    let (faults, calls) = wrapped(&[]);
    faults.arm(Point::BeforeTheCommit);
    faults.arm(Point::BeforeTheAnswer);

    let faulted = ready(faults.commit(step()));

    assert_eq!(faulted, Err(Error::Unavailable));
    assert_eq!(asked(&calls), ["commit"]);
}

/// The wrapper passes every other call through, and says what its store lacks.
///
/// Scenario: a store that has built nothing and lacks durability, behind the wrapper with no
/// point armed, asked every call of the five groups once.
///
/// Expected behavior:
/// - every call answers the store's own `NotBuilt`;
/// - the store was asked each call, once, in the order made;
/// - the wrapper says it lacks what the store lacks.
#[test]
fn the_wrapper_passes_every_other_call_through_and_says_what_its_store_lacks() {
    let (faults, calls) = wrapped(&[Capability::Durability]);
    let (s, about, follower) = (space(), Id("t1".to_owned()), Name("audit".to_owned()));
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

    let answers = [
        ready(faults.read(&s, By::Due(Time(0)))).err(),
        ready(faults.time()).err(),
        ready(faults.commit(step())).err(),
        ready(faults.keep(&s, Signal::Heartbeat, &about, kept, empty())).err(),
        ready(faults.signal(&s, Signal::Heartbeat, &about)).err(),
        ready(faults.count(&s, &refusal, &Author::Plane(Plane))).err(),
        ready(faults.keep_last_able(&s, Time(0))).err(),
        ready(faults.last_able(&s)).err(),
        ready(faults.due(Time(0), None, 1)).err(),
        ready(faults.feed(&s, empty(), 1)).err(),
        ready(faults.save(&follower, &s, empty())).err(),
        ready(faults.cursor(&follower, &s)).err(),
        ready(faults.backup(&mut Nowhere)).err(),
        ready(faults.restore(&mut Nowhere, Era(1))).err(),
        ready(faults.export(&mut Nowhere)).err(),
        ready(faults.import(&mut Nowhere, Era(1))).err(),
    ];

    assert_eq!(answers, [Some(Error::NotBuilt); 16]);
    assert_eq!(
        asked(&calls),
        [
            "read",
            "time",
            "commit",
            "keep",
            "signal",
            "count",
            "keep_last_able",
            "last_able",
            "due",
            "feed",
            "save",
            "cursor",
            "backup",
            "restore",
            "export",
            "import",
        ]
    );
    assert_eq!(faults.lacks(), [Capability::Durability]);
}

/// The wrapper passes the read of one group over a window through to its store, though the port
/// gives that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked to read
/// one group of a measure over a rolling window; the port's default for the call answers
/// `NotBuilt` too, so only the calls the store was asked tell the two apart (§1.4).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `sum`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_one_group_over_a_window_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);
    let measure = Measure {
        name: Name("sends".to_owned()),
    };

    let answer = ready(faults.sum(
        &space(),
        &measure,
        &[Grouped::About(None)],
        Window::Rolling(Time(60)),
        Time(100),
    ));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["sum"]);
}

/// Returns a seat of the space every call names.
fn seat() -> Seat {
    Seat {
        space: space(),
        role: Name("agent".to_owned()),
        point: Name("p".to_owned()),
    }
}

/// The wrapper passes the read of a seat's head through to its store, though the port gives that
/// call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked what a
/// seat's head was served; the port's default answers `NotBuilt` too, so only the calls the store
/// was asked tell the two apart (§4.6).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `served`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_a_seat_s_head_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(faults.served(&space(), &seat()));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["served"]);
}

/// The wrapper passes the read of the holds begun at a region through to its store, though the
/// port gives that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked how
/// many holds began at a seat; the port's default answers `NotBuilt` too, so only the calls the
/// store was asked tell the two apart (§3.3, rule 3).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `begun`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_the_holds_begun_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(faults.begun(&space(), &Region::Seat(seat())));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["begun"]);
}

/// The wrapper passes the read of the work under a hold through to its store, though the port
/// gives that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked when
/// the last work under a hold came; the port's default answers `NotBuilt` too, so only the calls
/// the store was asked tell the two apart (§3.2).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `worked`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_the_work_under_a_hold_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(faults.worked(&space(), &Id("h1".to_owned())));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["worked"]);
}

/// The wrapper passes the read of a measure over live facts through to its store, though the port
/// gives that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked for one
/// group of a measure over live facts; the port's default answers `NotBuilt` too, so only the calls
/// the store was asked tell the two apart (§1.4).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `counted`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_a_measure_over_live_facts_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);
    let measure = Measure {
        name: Name("unattended".to_owned()),
    };

    let (s, within) = (space(), (&measure, &[][..]));
    let answer = ready(Ledger::counted(&faults, &s, within, None, Time(1), None));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["counted"]);
}

/// The wrapper passes the read of a space's counts of refusals through to its store, though the
/// port gives that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked for the
/// counts of refusals of one space; the port's default answers `NotBuilt` too, so only the calls
/// the store was asked tell the two apart.
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `counted`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_a_space_s_counts_of_refusals_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(Beside::counted(&faults, &space()));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["counted"]);
}

/// Returns a turn of the space every call names, opened by `r1` and named `u`.
fn turn() -> Turn {
    Turn {
        registration: Id("r1".to_owned()),
        incarnation: Generation(1),
        name: Name("u".to_owned()),
        open: true,
        fetched: Vec::new(),
        written: b"u".to_vec(),
    }
}

/// A point armed faults the keep of a pull's turn as it faults a commit, and the next of the two
/// alone.
///
/// Scenario: a store that has built nothing, behind the wrapper: with the point before the call
/// armed, asked to keep a pull's turn and then to commit; then with the point before the answer
/// armed, asked to keep a pull's turn twice.
///
/// Expected behavior:
/// - the first keep answers `Unavailable` and the store never sees it, and the commit after it
///   reaches the store, which answers its `NotBuilt`;
/// - the keep after the point before the answer reaches the store and answers `Unavailable` in
///   place of its `NotBuilt`, and the next reaches it and answers its `NotBuilt`;
/// - the store was asked to commit once and to keep a pull's turn twice, in that order.
#[test]
fn a_point_armed_faults_the_keep_of_a_pull_s_turn_as_it_faults_a_commit() {
    let (faults, calls) = wrapped(&[]);

    faults.arm(Point::BeforeTheCommit);
    let before = ready(faults.pull(&space(), turn(), None));
    let committed = ready(faults.commit(step()));
    faults.arm(Point::BeforeTheAnswer);
    let lost = ready(faults.pull(&space(), turn(), None));
    let after = ready(faults.pull(&space(), turn(), Some(b"u")));

    assert_eq!(
        (before, committed),
        (Err(Error::Unavailable), Err(Error::NotBuilt))
    );
    assert_eq!(
        (lost, after),
        (Err(Error::Unavailable), Err(Error::NotBuilt))
    );
    assert_eq!(asked(&calls), ["commit", "pull", "pull"]);
}

/// A point armed faults the keep of a signal's last value as it faults a commit, a keep over the
/// value read as a plain keep, and the next of the calls alone.
///
/// Scenario: a store that has built nothing, behind the wrapper: with the point before the call
/// armed, asked to keep a heartbeat's last value and then to commit; then with the point before
/// the answer armed, asked to keep a heartbeat's last value over none twice (§1.3).
///
/// Expected behavior:
/// - the first keep answers `Unavailable` and the store never sees it, and the commit after it
///   reaches the store, which answers its `NotBuilt`;
/// - the keep over none after the point before the answer reaches the store and answers
///   `Unavailable` in place of its `NotBuilt`, and the next reaches it and answers its `NotBuilt`;
/// - the store was asked to commit once and to keep over a value read twice, in that order.
#[test]
fn a_point_armed_faults_the_keep_of_a_signal_s_value_as_it_faults_a_commit() {
    let (faults, calls) = wrapped(&[]);
    let about = Id("h1".to_owned());
    let kept = || Kept {
        at: Time(5),
        value: b"5".to_vec(),
        due: Some(Time(95)),
    };
    let over =
        || ready(faults.keep_over(&space(), (Signal::Heartbeat, &about), kept(), empty(), None));

    faults.arm(Point::BeforeTheCommit);
    let before = ready(faults.keep(&space(), Signal::Heartbeat, &about, kept(), empty()));
    let committed = ready(faults.commit(step()));
    faults.arm(Point::BeforeTheAnswer);
    let lost = over();
    let after = over();

    assert_eq!(
        (before, committed),
        (Err(Error::Unavailable), Err(Error::NotBuilt))
    );
    assert_eq!(
        (lost, after),
        (Err(Error::Unavailable), Err(Error::NotBuilt))
    );
    assert_eq!(asked(&calls), ["commit", "keep_over", "keep_over"]);
}

/// The wrapper passes the read of the turns through to its store, though the port gives that call
/// a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked for the
/// turns that fetched a task; the port's default answers `NotBuilt` too, so only the calls the
/// store was asked tell the two apart (§4.6).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `turns`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_the_turns_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(faults.turns(&space(), TurnBy::Fetched(Id("t1".to_owned()))));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["turns"]);
}

/// The wrapper passes the read of an entry's content through to its store, though the port gives
/// that call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked for the
/// content kept with the entries at two places; the port's default answers `NotBuilt` too, so only
/// the calls the store was asked tell the two apart (§1.2).
///
/// Expected behavior:
/// - the read answers the store's `NotBuilt`;
/// - the store was asked `contents`, once, and nothing else.
#[test]
fn the_wrapper_passes_the_read_of_an_entry_s_content_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);

    let answer = ready(faults.contents(&space(), &[empty(), empty()]));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["contents"]);
}

/// The wrapper passes a keep over a value read through to its store, though the port gives that
/// call a default.
///
/// Scenario: a store that has built nothing, behind the wrapper with no point armed, asked to keep
/// a cursor's value over none; the port's default answers `NotBuilt` too, so only the calls the
/// store was asked tell the two apart (§1.3).
///
/// Expected behavior:
/// - the keep answers the store's `NotBuilt`;
/// - the store was asked `keep_over`, once, and nothing else.
#[test]
fn the_wrapper_passes_a_keep_over_a_value_read_through_to_its_store() {
    let (faults, calls) = wrapped(&[]);
    let kept = Kept {
        at: Time(0),
        value: b"1".to_vec(),
        due: None,
    };
    let about = Id("c".to_owned());

    let answer = ready(faults.keep_over(&space(), (Signal::Cursor, &about), kept, empty(), None));

    assert_eq!(answer, Err(Error::NotBuilt));
    assert_eq!(asked(&calls), ["keep_over"]);
}
