// SPDX-License-Identifier: Apache-2.0
//! What the store keeps beside a step that the suite does not ask: a fact found by the regions of
//! its last state alone and once, a guard held to its own space, signal and thing, and a refusal
//! under no rule counted apart from one under a rule of any name.

use kernel::shape::ledger::{Id, Name, Signal, Space, Time};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::seats::{Region, Seat};
use munus_store_embedded::{Embedded, Memory};
use store::{Beside, By, Commit, Fact, Guard, Kept, Keys, Ledger, Moved};

use crate::factory::{Backward, drive, own};
use crate::fixture::{at, author, one, space};

/// Returns a handle on a new store in memory, named by the word given and the calling test.
fn opened(name: &str) -> Embedded<Backward> {
    Memory::new(&own(name), Backward::default())
        .unwrap()
        .open()
        .unwrap()
}

/// Returns the seat of the role `lock` at a point, in space `a`.
fn lock(point: &str) -> Seat {
    Seat {
        space: space(),
        role: Name("lock".to_owned()),
        point: Name(point.to_owned()),
    }
}

/// Returns the fact `h`, whose state says `written`, covering the regions given.
fn hold(written: &str, regions: Vec<Region>) -> Fact {
    Fact {
        id: Id("h".to_owned()),
        made: false,
        written: written.as_bytes().to_vec(),
        keys: Keys {
            regions,
            ..Keys::default()
        },
    }
}

/// Returns the ids a read by region finds, in their order.
fn covering(store: &Embedded<Backward>, region: Region) -> Vec<String> {
    let read = drive(store.read(&space(), By::Region(region))).unwrap();
    read.rows.into_iter().map(|row| row.id.0).collect()
}

/// A read by region finds a fact by the regions of its last state, and once where two of them
/// overlap it.
///
/// Scenario: a fact covers the seat of `lock` at `x` and every seat of `lock`; a second step moves
/// it to cover the seat at `y` alone (§3.1).
///
/// Expected behavior:
/// - after the first step, a read by the seat at `x` and a read by every seat of `lock` each find
///   the fact once;
/// - after the second, a read by the seat at `x` finds nothing, a read by the seat at `y` finds
///   it, and a read by every seat of `lock` finds it once.
#[test]
fn a_read_by_region_finds_a_fact_by_the_regions_of_its_last_state_and_once_where_two_overlap() {
    let store = opened("regions moved");
    let every = Region::All {
        space: space(),
        role: Name("lock".to_owned()),
    };
    let mut first = one(at(0, 0), at(1, 1), 1, "first");
    first.facts = vec![hold("both", vec![Region::Seat(lock("x")), every.clone()])];
    let mut second = one(at(1, 1), at(1, 2), 1, "second");
    second.facts = vec![hold("y", vec![Region::Seat(lock("y"))])];

    let landed = drive(store.commit(first));
    let before = (
        covering(&store, Region::Seat(lock("x"))),
        covering(&store, every.clone()),
    );
    let moved = drive(store.commit(second));
    let after = (
        covering(&store, Region::Seat(lock("x"))),
        covering(&store, Region::Seat(lock("y"))),
        covering(&store, every),
    );

    assert_eq!(
        (landed, moved),
        (Ok(Commit::Landed(at(1, 1))), Ok(Commit::Landed(at(1, 2))))
    );
    assert_eq!(before, (vec!["h".to_owned()], vec!["h".to_owned()]));
    assert_eq!(
        after,
        (Vec::new(), vec!["h".to_owned()], vec!["h".to_owned()])
    );
}

/// A guard is held to the last value of its own signal, about its own thing, in its own space.
///
/// Scenario: a heartbeat about `t` is kept at 5 in the space `b`, a progress about `t` at 5 in
/// `a`, and a heartbeat about `u` at 5 in `a`; a step in `a` rests on the heartbeat about `t` at
/// 5. Then that heartbeat is kept in `a` at 5, and kept again at 5 with other bytes (§1.3).
///
/// Expected behavior:
/// - before it is kept in `a`, the step is told the heartbeat about `t` changed, and writes
///   nothing;
/// - once it is kept at 5, again with other bytes, the step lands: a guard carries the time
///   alone.
#[test]
fn a_guard_is_held_to_the_last_value_of_its_own_signal_about_its_own_thing_in_its_own_space() {
    let store = opened("guards");
    let (t, u, b) = (
        Id("t".to_owned()),
        Id("u".to_owned()),
        Space(Name("b".to_owned())),
    );
    let at_five = |said: &str| Kept {
        at: Time(5),
        value: said.as_bytes().to_vec(),
        due: None,
    };
    let resting = || {
        let mut resting = one(at(0, 0), at(1, 1), 1, "resting");
        resting.signals = vec![Guard {
            signal: Signal::Heartbeat,
            about: t.clone(),
            at: Time(5),
        }];
        resting
    };
    let elsewhere = [
        (b, Signal::Heartbeat, t.clone()),
        (space(), Signal::Progress, t.clone()),
        (space(), Signal::Heartbeat, u),
    ];
    for (home, signal, about) in &elsewhere {
        drive(store.keep(home, *signal, about, at_five("elsewhere"), at(0, 0))).unwrap();
    }

    let before = drive(store.commit(resting()));
    let unwritten =
        drive(store.read(&space(), By::Entries(vec![Id("resting".to_owned())]))).unwrap();
    drive(store.keep(&space(), Signal::Heartbeat, &t, at_five("beat"), at(0, 0))).unwrap();
    drive(store.keep(
        &space(),
        Signal::Heartbeat,
        &t,
        at_five("other bytes"),
        at(0, 0),
    ))
    .unwrap();
    let after = drive(store.commit(resting()));

    let changed = vec![(Signal::Heartbeat, t.clone())];
    assert_eq!(before, Ok(Commit::Moved(Moved::Signal { changed })));
    assert_eq!((unwritten.head, unwritten.rows.len()), (at(0, 0), 0));
    assert_eq!(after, Ok(Commit::Landed(at(1, 1))));
}

/// A refusal under no rule is counted apart from one under a rule of any name, `none` among them.
///
/// Scenario: the refusal `full` by `p` in `a`, counted under no rule, then under the rule
/// `none`, then under no rule again (§9, clause 7).
///
/// Expected behavior:
/// - the counts answered are 1, 1 and 2.
#[test]
fn a_refusal_under_no_rule_is_counted_apart_from_one_under_a_rule_of_any_name() {
    let store = opened("rules");
    let refusal = |rule: Option<&str>| Refusal {
        code: Name("full".to_owned()),
        rule: rule.map(|named| Name(named.to_owned())),
        values: Values::None,
    };

    let counts: Vec<u64> = [None, Some("none"), None]
        .into_iter()
        .map(|rule| drive(store.count(&space(), &refusal(rule), &author())).unwrap())
        .collect();

    assert_eq!(counts, [1, 1, 2]);
}

/// How many writers count one refusal at once, each on a thread and a handle of its own.
const WRITERS: u64 = 8;

/// How many times each of them counts it.
const EACH: u64 = 250;

/// Counts from many writers at once are each answered once, and none is lost.
///
/// Scenario: eight writers, each with a handle of its own on one store in memory and a thread of
/// its own, count one refusal 250 times each, all at once: enough that a count read in one
/// statement and written in another would be overtaken between the two (§9, clause 7).
///
/// Expected behavior:
/// - the counts the writers were answered are each of 1 to 2000 once;
/// - one more count answers 2001.
#[test]
fn counts_from_many_writers_at_once_are_each_answered_once_and_none_is_lost() {
    let place = Memory::new("counts at once", Backward::default()).unwrap();
    let refusal = Refusal {
        code: Name("full".to_owned()),
        rule: None,
        values: Values::None,
    };
    let writers: Vec<_> = (0..WRITERS)
        .map(|_| {
            let (writer, refusal) = (place.open().unwrap(), refusal.clone());
            std::thread::spawn(move || {
                (0..EACH)
                    .map(|_| drive(writer.count(&space(), &refusal, &author())).unwrap())
                    .collect::<Vec<u64>>()
            })
        })
        .collect();

    let mut answered: Vec<u64> = writers
        .into_iter()
        .flat_map(|writer| writer.join().unwrap())
        .collect();
    answered.sort_unstable();
    let after = drive(place.open().unwrap().count(&space(), &refusal, &author())).unwrap();

    assert_eq!(answered, (1..=WRITERS * EACH).collect::<Vec<u64>>());
    assert_eq!(after, WRITERS * EACH + 1);
}
