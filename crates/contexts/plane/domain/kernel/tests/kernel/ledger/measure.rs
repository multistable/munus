// SPDX-License-Identifier: Apache-2.0
//! The measures (§1.4): each one's law on runs drawn from a seed, what each reads, which entries a
//! window holds, which facts a window over live facts holds, and the count of one group of them.

use std::collections::BTreeSet;

use munus_kernel::ledger::measure::{
    Fraction, Kind, Summary, counted, folded, frees, held, holds, summed, within,
};
use munus_kernel::shape::ledger::{Counts, Grouped, Id, Keys, Measure, Name, Time, Window};
use munus_kernel::shape::parties::Principal;

use crate::ledger::properties::joins;
use crate::ledger::seeded::Seeded;

/// Every kind of §1.4's closed list.
const KINDS: [Kind; 8] = [
    Kind::Exists,
    Kind::Count,
    Kind::Distinct,
    Kind::Sum,
    Kind::Ratio,
    Kind::Depth,
    Kind::Age,
    Kind::Position,
];

/// Returns the summary of one entry of `kind`, drawn from `seeded`.
fn one(kind: Kind, seeded: &mut Seeded) -> Summary {
    match kind {
        Kind::Exists => Summary::Exists(1),
        Kind::Count => Summary::Count(1),
        Kind::Distinct => Summary::Distinct(BTreeSet::from([Principal(Name(format!(
            "p{}",
            seeded.below(5)
        )))])),
        Kind::Sum => Summary::Sum(seeded.amount(50)),
        Kind::Ratio => Summary::Ratio {
            passed: seeded.amount(2),
            all: 1,
        },
        Kind::Depth => Summary::Depth(Some(seeded.amount(9))),
        Kind::Age => Summary::Age(Some(Time(seeded.below(1000)))),
        Kind::Position => {
            let at = Time(seeded.below(1000));
            if seeded.one_in(2) {
                Summary::entered(at)
            } else {
                Summary::left(at)
            }
        }
    }
}

/// Each measure's summary of two runs joined is the two runs' summaries combined.
///
/// Scenario: for each of the eight kinds of §1.4's closed list, 500 runs drawn from the seeds 0
/// to 499, each of up to 12 entries of that kind, split at a point drawn from the same seed: a
/// count, a sum, distinct principals among five, ratios of one count, depths, ages and entries
/// into and out of a position (§1.4).
///
/// Expected behavior:
/// - for every kind and every run, the summary of the run joined is the two parts' summaries
///   combined, and the empty summary changes it on neither side.
#[test]
fn each_measure_s_summary_of_two_runs_joined_is_the_two_combined() {
    for kind in KINDS {
        for seed in 0..500 {
            let mut seeded = Seeded::new(seed);
            let run: Vec<_> = (0..seeded.below(13))
                .map(|_| one(kind, &mut seeded))
                .collect();
            let split =
                usize::try_from(seeded.below(u64::try_from(run.len()).unwrap() + 1)).unwrap();
            let (earlier, later) = run.split_at(split);
            assert_eq!(joins(kind, earlier, later), Ok(()), "seed {seed}");
        }
    }
}

/// Summaries of two kinds do not combine.
///
/// Scenario: a count and a sum, of the same number, each a run of one entry (§1.4).
///
/// Expected behavior:
/// - neither combines with the other, and a run that holds both folds to nothing.
#[test]
fn summaries_of_two_kinds_do_not_combine() {
    let (count, sum) = (Summary::Count(3), Summary::Sum(3));

    assert_eq!((count.combine(&sum), sum.combine(&count)), (None, None));
    assert_eq!(folded(Kind::Count, &[count, sum]), None);
}

/// Each measure reads what §1.4 says it counts.
///
/// Scenario: a table of runs read at time 100, one for each kind: two records of a kind; three
/// entries counted; ana, bo and ana; amounts 4 and 6; one of two passed, and a ratio of none;
/// depths 2 and 5; starts at 30 and 70; a stay in a position from 10 to 40 and one open since
/// 90 (§1.4).
///
/// Expected behavior:
/// - each reads, with no rounding: exists 1; 3; 2 principals; 10; 1 over 2, and 0 where none
///   was counted; 5; an age of 70; and 40 in the position.
#[test]
fn each_measure_reads_what_it_counts() {
    let principal = |name: &str| Principal(Name(name.to_owned()));
    let whole = |over| Fraction { over, under: 1 };
    let cases = [
        (
            Kind::Exists,
            vec![Summary::Exists(1), Summary::Exists(1)],
            whole(1),
        ),
        (Kind::Count, vec![Summary::Count(1); 3], whole(3)),
        (
            Kind::Distinct,
            ["ana", "bo", "ana"]
                .map(|name| Summary::Distinct(BTreeSet::from([principal(name)])))
                .to_vec(),
            whole(2),
        ),
        (Kind::Sum, vec![Summary::Sum(4), Summary::Sum(6)], whole(10)),
        (
            Kind::Ratio,
            vec![
                Summary::Ratio { passed: 1, all: 1 },
                Summary::Ratio { passed: 0, all: 1 },
            ],
            Fraction { over: 1, under: 2 },
        ),
        (Kind::Ratio, Vec::new(), whole(0)),
        (
            Kind::Depth,
            vec![Summary::Depth(Some(2)), Summary::Depth(Some(5))],
            whole(5),
        ),
        (
            Kind::Age,
            vec![Summary::Age(Some(Time(70))), Summary::Age(Some(Time(30)))],
            whole(70),
        ),
        (
            Kind::Position,
            vec![
                Summary::entered(Time(10)),
                Summary::left(Time(40)),
                Summary::entered(Time(90)),
            ],
            whole(40),
        ),
    ];

    for (kind, run, read) in cases {
        assert_eq!(
            folded(kind, &run).map(|run| run.read(Time(100))),
            Some(read),
            "{kind:?}"
        );
    }
}

/// A window holds what was recorded less than its length before, or from its start and before
/// its end, and the read of a group sums what it holds.
///
/// Scenario: amounts 1, 2, 4 and 8 appended to one group at the times 0, 40, 99 and 100, read at
/// time 100 over a rolling window of 60 seconds and one of 100, and over the fixed window from
/// 40 to 100 (§1.4, §6.2).
///
/// Expected behavior:
/// - the rolling window of 60 holds 99 and 100, and not 40, recorded exactly its length before,
///   nor 0: its sum is 12;
/// - the rolling window of 100 holds 40, 99 and 100, and not 0, recorded exactly its length
///   before: its sum is 14;
/// - the fixed window holds 40 and 99, and not its end, 100: its sum is 6.
#[test]
fn a_window_holds_what_was_recorded_less_than_its_length_before_and_the_read_sums_it() {
    let rows = [(Time(0), 1), (Time(40), 2), (Time(99), 4), (Time(100), 8)];
    let now = Time(100);
    let fixed = Window::Fixed {
        from: Time(40),
        to: Time(100),
    };

    assert_eq!(summed(&held(&rows, Window::Rolling(Time(60)), now)), 12);
    assert!(!holds(Window::Rolling(Time(100)), now, Time(0)));
    assert_eq!(summed(&held(&rows, Window::Rolling(Time(100)), now)), 14);
    assert_eq!(summed(&held(&rows, fixed, now)), 6);
}

/// A rolling window frees when the newest amount that has to leave it does, and never where the
/// line is below 0.
///
/// Scenario: amounts 1, 2 and 1 appended at the times 10, 30 and 30, then 3 at 50, read over a
/// rolling window of 60 seconds (§1.4, §6.7), to hold at most 7, 6, 4, 3, 2, 0 and -1, and the same
/// amounts given in another order.
///
/// Expected behavior:
/// - at most 7, the window holds no more already: it frees at none;
/// - at most 6, the amount at 10 has to leave: at 70;
/// - at most 4 and 3, the two at 30 too, which leave together, whichever is counted first: at 90;
/// - at most 2 and 0, the one at 50 too: at 110;
/// - at most -1, never;
/// - the order the amounts are given in changes none of these.
#[test]
fn a_rolling_window_frees_when_the_newest_amount_that_has_to_leave_it_does() {
    let rows = [(Time(10), 1), (Time(30), 2), (Time(30), 1), (Time(50), 3)];
    let mut shuffled = rows;
    shuffled.reverse();
    let length = Time(60);

    for given in [rows, shuffled] {
        let freed = [7, 6, 4, 3, 2, 0, -1].map(|most| frees(&given, length, most));
        let at = |time| Some(Time(time));
        assert_eq!(
            freed,
            [None, at(70), at(90), at(90), at(110), at(110), None]
        );
    }
}

/// A read holds nothing recorded after the time it is read at, in either kind of window.
///
/// Scenario: amounts 1 and 2 appended to one group at the times 50 and 70, read at time 60,
/// behind the second row, as a replay or a decider given an earlier time reads: over a rolling
/// window of 60 seconds, and over the fixed window from 0 to 100, whose end is past both rows
/// (§1.4, §6.2).
///
/// Expected behavior:
/// - neither window holds the row at 70;
/// - each sums 1, the row at 50 alone.
#[test]
fn a_read_holds_nothing_recorded_after_the_time_it_is_read_at() {
    let rows = [(Time(50), 1), (Time(70), 2)];
    let now = Time(60);
    let windows = [
        Window::Rolling(Time(60)),
        Window::Fixed {
            from: Time(0),
            to: Time(100),
        },
    ];

    for window in windows {
        assert!(!holds(window, now, Time(70)), "{window:?}");
        assert_eq!(summed(&held(&rows, window, now)), 1, "{window:?}");
    }
}

/// A fact counts in a window over live facts as the reference model counts it, at both edges and
/// after the time of the read, where a window over entries holds nothing recorded after it.
///
/// Scenario: a fact began to count at 10; it is held to rolling windows of 11, 10, 1 and 0 and to
/// fixed windows, read at 20, at 10 and at 9; and the same fact held as a row over a rolling
/// window of 1 read at 9 (§1.4, §6.7).
///
/// Expected behavior:
/// - read at 20, a rolling window of 11 holds it and one of 10 does not;
/// - read at 10, a rolling window of 1 holds it and one of 0 does not;
/// - read at 9, before it began, a rolling window of 1 holds it, as the model counts it, and the
///   window over entries does not;
/// - a fixed window from 10 to 11 holds it, one from 11 and one up to 10 do not, read at 20 or 9.
#[test]
fn a_fact_counts_in_a_window_as_the_reference_model_counts_it() {
    let rolling = |length| Window::Rolling(Time(length));
    let fixed = |from, to| Window::Fixed {
        from: Time(from),
        to: Time(to),
    };
    let held = [
        (rolling(11), 20),
        (rolling(10), 20),
        (rolling(1), 10),
        (rolling(0), 10),
        (rolling(1), 9),
        (fixed(10, 11), 20),
        (fixed(10, 11), 9),
        (fixed(11, 20), 20),
        (fixed(0, 10), 9),
    ]
    .map(|(window, now)| within(window, Time(now), Time(10)));

    assert_eq!(
        held,
        [true, false, true, false, true, true, true, false, false]
    );
    assert!(!holds(rolling(1), Time(9), Time(10)));
}

/// What a fact counts in the group about nothing: the measure, the id counted once, and since
/// when.
type Counting<'a> = (&'a str, &'a str, u64);

/// The facts `(id, counts)` with the keys that count each of `counts` in one group.
fn keyed(facts: &[(&str, &[Counting<'_>])]) -> Vec<(Id, Keys)> {
    facts
        .iter()
        .map(|(id, counts)| {
            let counts = counts
                .iter()
                .map(|(measure, once, since)| Counts {
                    measure: Measure {
                        name: Name((*measure).to_owned()),
                    },
                    group: vec![Grouped::About(None)],
                    once: Id((*once).to_owned()),
                    since: Time(*since),
                })
                .collect();
            (
                Id((*id).to_owned()),
                Keys {
                    counts,
                    ..Keys::default()
                },
            )
        })
        .collect()
}

/// A group of a measure over live facts counts each id once, whatever facts count it, within the
/// window where one is given, every one where none is, and leaves out what one fact counts.
///
/// Scenario: in the group of `repeats` about nothing, `task-1` and `task-2` count the message
/// `m1` since 0 and 5, `task-3` counts `m2` since 8, `gated-1` counts itself since 9, and `task-4`
/// counts `m3` in `unattended` since 9; read at 10 with no window, over a rolling window of 3, and
/// with no window leaving out `task-1`, then `task-3` (§1.4: a measure over live facts; §6.7).
///
/// Expected behavior:
/// - with no window it is 3: `m1` once, `m2` and `gated-1`, and nothing of `unattended`;
/// - over a window of 3 it is 2: `m1` last began at 5, not less than 3 before 10;
/// - without `task-1` it is still 3, `task-2` counting `m1`; without `task-3` it is 2.
#[test]
fn a_group_counts_each_id_once_within_its_window_and_leaves_out_what_one_fact_counts() {
    let facts = keyed(&[
        ("task-1", &[("repeats", "m1", 0)]),
        ("task-2", &[("repeats", "m1", 5)]),
        ("task-3", &[("repeats", "m2", 8)]),
        ("gated-1", &[("repeats", "gated-1", 9)]),
        ("task-4", &[("unattended", "m3", 9)]),
    ]);
    let repeats = Measure {
        name: Name("repeats".to_owned()),
    };
    let group = [Grouped::About(None)];
    let count = |window: Option<u64>, without: Option<&str>| {
        let without = without.map(|id| Id(id.to_owned()));
        counted(
            facts.iter().map(|(id, keys)| (id, keys)),
            (&repeats, &group),
            window.map(|length| Window::Rolling(Time(length))),
            Time(10),
            without.as_ref(),
        )
    };

    assert_eq!((count(None, None), count(Some(3), None)), (3, 2));
    assert_eq!(
        (count(None, Some("task-1")), count(None, Some("task-3"))),
        (3, 2)
    );
}
