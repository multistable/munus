// SPDX-License-Identifier: Apache-2.0
//! A send through the machine meets the lines its space's setting holds: a task with no parent
//! is never past the line on hops; and an owner's line, once its limit lands, in their place. A
//! space as the machine makes it: the lines of §6.7 at their defaults, and its first generation,
//! made once and never guessed; and the roles a start's charter declares in it (`charter`), whose
//! `rule` the machine then refuses (`chartered`).

mod charter;
mod chartered;
mod limits;

use std::collections::BTreeMap;
use std::thread;

use kernel::acts::Stated;
use kernel::acts::rule::{Limited, Rule};
use kernel::shape::ledger::{Generation, Time};
use kernel::shape::rules::{Bound, Line, Share};
use munus_machine::{Admission, Failed, Setting, Standing};
use store::{Anchor, Anchored};

use crate::moving::Shared;
use crate::space::{
    DAY, World, agent, answered, declare, lines, name, principal, register, send, space,
};

/// A send under no turn passes the line on hops, at a line of 1.
///
/// Scenario: a space whose setting holds the line on hops at 1 alone (§6.7); through the machine,
/// the owner declares `agent`, bo and ana take their seats, and ana sends `x` to `agent/bo` under
/// no turn, which opens a task with no parent (§10).
///
/// Expected behavior:
/// - each act before the send lands;
/// - ana's send lands: a task with no parent is never past the line.
#[test]
fn a_send_under_no_turn_passes_the_line_on_hops() {
    let mut world = World::new(
        "hops",
        vec![Standing {
            guard: name("hops"),
            line: Line {
                bound: Bound::Count(1),
            },
        }],
    );
    let before: Vec<_> = [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ]
    .into_iter()
    .map(|(who, stated)| world.act(who, None, stated))
    .collect();

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "x"));

    assert!(
        before
            .iter()
            .all(|landed| matches!(landed, Ok(Admission::Landed { .. }))),
        "{before:?}"
    );
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
}

/// The owner's limit lands through the machine, and the repeats guard then counts over the
/// owner's window, not the setting's day.
///
/// Scenario: the journey's space, whose `repeats` line counts over a day (§6.7); the owner, with
/// no seat, sets `repeats` to a length of 10; `ana` sends `status?` to `agent/bo` at 0, again at
/// 9, while the first waits unattended, and again at 10 (§6.2: "less than that length before").
///
/// Expected behavior:
/// - the limit lands;
/// - the send at 9 is refused `repeat`, under `repeats`;
/// - the send at 10 lands: the first was recorded no less than 10 seconds before it.
#[test]
fn the_owner_s_limit_lands_and_the_repeats_guard_counts_over_the_owner_s_window() {
    let mut world = World::new("limited", lines());
    let limit = Stated::Rule(Rule::Limit {
        lines: vec![Limited::Line {
            name: name("repeats"),
            line: Line {
                bound: Bound::Length(Time(10)),
            },
        }],
    });
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(
            matches!(world.act(who, None, stated), Ok(Admission::Landed { .. })),
            "{who}'s act did not land"
        );
    }
    let again =
        |world: &mut World| world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let limited = world.act("owner", None, limit);
    let first = again(&mut world);
    world.at(9);
    let within = again(&mut world);
    world.at(10);
    let past = again(&mut world);

    let code = |came: &Result<Admission, munus_machine::Failed>| match came {
        Ok(Admission::Refused { verdict, .. }) => verdict.act.as_ref().err().map(|refusal| {
            (
                refusal.code.0.clone(),
                refusal.rule.clone().map(|rule| rule.0),
            )
        }),
        Ok(
            Admission::Landed { .. }
            | Admission::Retried { .. }
            | Admission::Chartered { .. }
            | Admission::LimitChartered { .. },
        )
        | Err(_) => None,
    };
    assert!(
        matches!(limited, Ok(Admission::Landed { .. })),
        "{limited:?}"
    );
    assert!(matches!(first, Ok(Admission::Landed { .. })), "{first:?}");
    assert_eq!(
        code(&within),
        Some(("repeat".to_owned(), Some("repeats".to_owned())))
    );
    assert!(matches!(past, Ok(Admission::Landed { .. })), "{past:?}");
}

/// A send reads each clause of the charter once, however many of its questions read the rules:
/// the rules themselves, and the window of each count of the repeats guard.
///
/// Scenario: the journey's space, in which the owner, with no seat, sets `repeats` to a length of
/// 10; `ana` sends `status?` to `agent/bo`, whose admission asks the rules and a count of the
/// repeats guard (§6.7).
///
/// Expected behavior:
/// - the send lands;
/// - it reads the clause of each line admission reads once, the three lines on wakes among them,
///   twelve reads by id, and none twice.
#[test]
fn a_send_reads_each_clause_of_the_charter_once() {
    let mut world = World::new("read-once", lines());
    let limit = Stated::Rule(Rule::Limit {
        lines: vec![Limited::Line {
            name: name("repeats"),
            line: Line {
                bound: Bound::Length(Time(10)),
            },
        }],
    });
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
        ("owner", limit),
    ] {
        assert!(
            matches!(world.act(who, None, stated), Ok(Admission::Landed { .. })),
            "{who}'s act did not land"
        );
    }
    world.machine.store().facts_read();

    let sent = world.act("ana", Some(agent("ana")), send(agent("bo"), "status?"));

    let clauses: Vec<String> = world
        .machine
        .store()
        .facts_read()
        .into_iter()
        .map(|id| id.0)
        .filter(|id| id.starts_with("clause "))
        .collect();
    let mut once = clauses.clone();
    once.sort();
    once.dedup();
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    assert_eq!((clauses.len(), once.len()), (12, 12), "{clauses:?}");
}

/// A space as the machine makes it holds each line of §6.7 that a send meets, those on wakes
/// among them, at the default its table gives, and nothing else.
///
/// Scenario: the setting of the space `work`, owned by `owner`, as the machine makes one, with
/// nothing else said (§6.7).
///
/// Expected behavior:
/// - it serves `work`, owned by `owner`;
/// - its lines are, in admission's order: hops at 4; repeats over a window of a day; the rate at
///   30 an hour; the burst at 10 a minute; the limit for a pair at 20 in a day; 20 unattended; 100
///   gated; and a principal's share of one half; 10,000 seats in a selection; then 12 wakes a day,
///   a fold of 15 minutes, and a principal's share of the wakes of one half (§6.7, the row
///   `wakes`).
#[test]
fn a_space_as_the_machine_makes_it_holds_each_line_a_send_meets_at_its_default() {
    let per = |count, window| Bound::PerWindow {
        count,
        window: Time(window),
    };
    let table = [
        ("hops", Bound::Count(4)),
        ("repeats", Bound::Length(Time(DAY))),
        ("rate", per(30, 3_600)),
        ("burst", per(10, 60)),
        ("limit for a pair", per(20, DAY)),
        ("unattended", Bound::Count(20)),
        ("gated", Bound::Count(100)),
        ("share", Bound::Share(Share::new(1, 2).unwrap())),
        ("selections", Bound::Count(10_000)),
        ("wakes", Bound::Count(12)),
        ("fold", Bound::Length(Time(900))),
        ("wakes share", Bound::Share(Share::new(1, 2).unwrap())),
    ];

    let made = Setting::new(space(), principal("owner"));

    assert_eq!((&made.space, &made.owner), (&space(), &principal("owner")));
    assert_eq!(
        made.standing.len(),
        (wire::LINE_DEFAULTS.iter())
            .filter(|(_, default)| default.is_some())
            .count()
    );
    assert_eq!(
        made.standing,
        table.map(|(guard, bound)| Standing {
            guard: name(guard),
            line: Line { bound },
        })
    );
}

/// The machine makes a new space at its first generation, and a space made again keeps what its
/// anchor holds.
///
/// Scenario: a space whose anchor holds nothing and whose ledger is empty; the machine makes it,
/// the owner declares `agent` through it, and the machine makes it again, as at a restart (§1.1).
///
/// Expected behavior:
/// - the first making moves the anchor to generation 1 of `work`, and nothing else;
/// - the declaration then lands;
/// - the second making changes nothing the anchor holds.
#[test]
fn the_machine_makes_a_new_space_at_its_first_generation_and_a_space_made_again_keeps_it() {
    let mut world = World::unanchored("made", lines());

    let first = answered(world.machine.make());
    let after_first = answered(world.anchor().read()).unwrap();
    let declared = world.act("owner", None, declare());
    let before_again = answered(world.anchor().read()).unwrap();
    let again = answered(world.machine.make());

    let generations = BTreeMap::from([(space(), Generation(1))]);
    assert_eq!(first, Ok(()));
    assert_eq!(
        after_first,
        Anchored {
            generations,
            ..Anchored::default()
        }
    );
    assert!(
        matches!(declared, Ok(Admission::Landed { .. })),
        "{declared:?}"
    );
    assert_eq!(again, Ok(()));
    assert_eq!(answered(world.anchor().read()), Ok(before_again));
}

/// A space whose ledger holds entries, and whose anchor holds no generation of it, stops as not
/// built at its making, and the anchor stays empty: no generation is the machine's to guess.
///
/// Scenario: the machine made `work`, and the owner declared `agent` in it; then a machine over
/// the same store and an anchor that holds nothing, as after the anchor was lost, makes it (§1.1).
///
/// Expected behavior:
/// - the making stops as not built, naming the space;
/// - the anchor still holds nothing.
#[test]
fn a_space_with_entries_whose_anchor_holds_no_generation_stops_at_its_making() {
    let mut world = World::new("lost anchor", lines());
    let declared = world.act("owner", None, declare());
    let lost = Shared::default();

    let made = answered(world.over(lost.clone()).make());

    assert!(
        matches!(declared, Ok(Admission::Landed { .. })),
        "{declared:?}"
    );
    assert_eq!(
        made,
        Err(Failed::NotBuilt(
            "the anchor holds no generation of the space `work`, whose ledger holds entries"
                .to_owned()
        ))
    );
    assert_eq!(answered(lost.read()), Ok(Anchored::default()));
}

/// A machine is ready where its anchor and its store answer, and not where its anchor does not.
///
/// Scenario: the machine made `work`; it is asked whether it is ready; then its anchor is armed
/// to refuse its next read as unavailable, and it is asked again; then once more.
///
/// Expected behavior:
/// - the first is ready;
/// - the second fails with the store's `unavailable`, the anchor's refusal;
/// - the third is ready again, the anchor answering.
#[test]
fn a_machine_is_ready_where_its_anchor_and_its_store_answer() {
    let world = World::new("ready", lines());

    let first = answered(world.machine.ready());
    world.anchor().refuse_read(store::Error::Unavailable);
    let refused = answered(world.machine.ready());
    let again = answered(world.machine.ready());

    assert_eq!(
        [first, refused, again],
        [
            Ok(()),
            Err(Failed::Store(store::Error::Unavailable)),
            Ok(())
        ]
    );
}

/// Two tests at once in one process that each make a space under one name keep a store each.
///
/// Scenario: a space made under the name `at once` stands, and its owner has declared `agent`;
/// meanwhile another thread, which is what another test of the same process runs on, makes a space
/// under the same name.
///
/// Expected behavior:
/// - the second is made while the first stands, and its ledger holds no entry of the first's;
/// - the first's holds its one entry still.
#[test]
fn two_tests_that_make_a_space_under_one_name_at_once_keep_a_store_each() {
    let mut first = World::new("at once", lines());
    let declared = first.act("owner", None, declare());

    let second = thread::spawn(|| World::new("at once", lines()).contents().len())
        .join()
        .ok();

    assert!(
        matches!(declared, Ok(Admission::Landed { .. })),
        "{declared:?}"
    );
    assert_eq!((second, first.contents().len()), (Some(0), 1));
}
