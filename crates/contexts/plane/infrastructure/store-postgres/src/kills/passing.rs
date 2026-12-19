// SPDX-License-Identifier: Apache-2.0
//! Each call of the port that the handle the pair's child commits through passes to its store, over
//! a stub that answers each with a marker of its own.

// jscpd:ignore-start: the kill harness's glue is each store's own, as the other store's is, until one crate of tests holds it
use kernel::shape::ledger::{Id, Measure, Name, Time, Window};
use kernel::shape::seats::Region;
use store::{Begun, Commit, Counted, Era, Ledger, SeatHead, Summed, Work};

use super::held::Holding;
use super::marked::{self, Marked};
use super::{BEGIN, runtime};

/// The handle the pair's child commits through passes the read of one group of a measure to its store.
///
/// Scenario: the handle the pair's child commits through, made on a stub that answers each call
/// with a marker of its own and remembers what it was given, is asked for one group of a measure (§1.4).
///
/// Expected behavior:
/// - the answer is the stub's own marker, which the port's default never gives;
/// - the stub was given that call with what the handle was given, once, and nothing else.
#[test]
fn the_pair_s_child_passes_the_read_of_a_measure_to_its_store() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);

    let answer = runtime().block_on(holding.sum(
        &marked::space(),
        &Measure {
            name: Name("sends".to_owned()),
        },
        &[],
        Window::Rolling(Time(10)),
        Time(1),
    ));

    assert_eq!(
        answer,
        Ok(Summed {
            era: Era(1),
            head: marked::HEAD,
            amounts: vec![(Time(1), 1)]
        })
    );
    assert_eq!(marked.calls(), ["sum a sends [] Rolling(Time(10)) 1"]);
}

/// The handle the pair's child commits through passes the read of a seat's head to its store.
///
/// Scenario: the handle the pair's child commits through, made on a stub that answers each call
/// with a marker of its own and remembers what it was given, is asked for a seat's head (§4.6).
///
/// Expected behavior:
/// - the answer is the stub's own marker, which the port's default never gives;
/// - the stub was given that call with what the handle was given, once, and nothing else.
#[test]
fn the_pair_s_child_passes_the_read_of_a_seat_s_head_to_its_store() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);

    let answer = runtime().block_on(holding.served(&marked::space(), &marked::seat()));

    assert_eq!(
        answer,
        Ok(SeatHead {
            era: Era(2),
            head: marked::HEAD,
            served: Vec::new()
        })
    );
    assert_eq!(marked.calls(), ["served a p"]);
}

/// The handle the pair's child commits through passes the read of the holds begun at a region to its store.
///
/// Scenario: the handle the pair's child commits through, made on a stub that answers each call
/// with a marker of its own and remembers what it was given, is asked for the holds begun at a region (§3.3, rule 3).
///
/// Expected behavior:
/// - the answer is the stub's own marker, which the port's default never gives;
/// - the stub was given that call with what the handle was given, once, and nothing else.
#[test]
fn the_pair_s_child_passes_the_read_of_the_holds_begun_to_its_store() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);

    let answer = runtime().block_on(holding.begun(&marked::space(), &Region::Seat(marked::seat())));

    assert_eq!(
        answer,
        Ok(Begun {
            era: Era(3),
            head: marked::HEAD,
            count: 3
        })
    );
    assert_eq!(marked.calls(), ["begun a true"]);
}

/// The handle the pair's child commits through passes the read of the last work under a hold to its store.
///
/// Scenario: the handle the pair's child commits through, made on a stub that answers each call
/// with a marker of its own and remembers what it was given, is asked for the last work under a hold (§3.2).
///
/// Expected behavior:
/// - the answer is the stub's own marker, which the port's default never gives;
/// - the stub was given that call with what the handle was given, once, and nothing else.
#[test]
fn the_pair_s_child_passes_the_read_of_the_work_under_a_hold_to_its_store() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);

    let answer = runtime().block_on(holding.worked(&marked::space(), &Id("h".to_owned())));

    assert_eq!(
        answer,
        Ok(Work {
            era: Era(4),
            head: marked::HEAD,
            at: Some(Time(4))
        })
    );
    assert_eq!(marked.calls(), ["worked a h"]);
}

/// The handle the pair's child commits through gives a step whole to its store's one write.
///
/// Scenario: the handle the pair's child commits through, made on a stub that remembers what it
/// was given, commits one step (§9, clause 2).
///
/// Expected behavior:
/// - the answer is the stub's landing;
/// - the stub's one write was given the step whole, once, and its own commit never.
#[test]
fn the_pair_s_child_gives_a_step_whole_to_its_store_s_one_write() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);

    let answer = runtime().block_on(holding.commit(marked::step()));

    assert_eq!(answer, Ok(Commit::Landed(marked::HEAD)));
    assert_eq!(
        marked.calls(),
        [format!(
            "the one write, opened by `{}`, {:?}",
            BEGIN,
            marked::step()
        )]
    );
}

/// The handle the pair's child commits through passes the read of a measure over live facts to its
/// store.
///
/// Scenario: the handle the pair's child commits through, made on a stub that answers each call
/// with a marker of its own and remembers what it was given, is asked for one group of a measure
/// over live facts, in a window and without one fact (§1.4).
///
/// Expected behavior:
/// - the answer is the stub's own marker, which the port's default never gives;
/// - the stub was given that call with what the handle was given, once, and nothing else.
#[test]
fn the_pair_s_child_passes_the_read_of_a_measure_over_live_facts_to_its_store() {
    let marked = Marked::default();
    let holding = Holding::new(&marked, BEGIN);
    let measure = Measure {
        name: Name("repeats".to_owned()),
    };
    let without = Id("g".to_owned());

    let answer = runtime().block_on(holding.counted(
        &marked::space(),
        (&measure, &[]),
        Some(Window::Rolling(Time(10))),
        Time(1),
        Some(&without),
    ));

    assert_eq!(
        answer,
        Ok(Counted {
            era: Era(6),
            head: marked::HEAD,
            count: 6
        })
    );
    assert_eq!(
        marked.calls(),
        ["counted a repeats [] Some(Rolling(Time(10))) 1 Some(Id(\"g\"))"]
    );
}
// jscpd:ignore-end
