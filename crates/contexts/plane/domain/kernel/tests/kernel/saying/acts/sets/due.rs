// SPDX-License-Identifier: Apache-2.0
//! A set's deadline and what follows its close (§4.7, §8.1, step 4; §8.2, steps 5 and 6): the set
//! closes `expired` on an act's way; a late answer of a copy is kept in its set's tally; a close on
//! which an act waits stops; its sender reads it; the questions a set's acts name at once; and a
//! copy whose hold ended and whose question ran out on the way its set closes (`together`).

mod together;

use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::project::{Seen, Thing};
use munus_kernel::shape::act::{Gated, Waits};
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Fact, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::saying::{ClosingRule, Counted, Ending, Rest, Set, SetDefault};
use munus_kernel::shape::task::{Canceled, Ending as Ended};

use super::{completes, ended, id, lined, review, set, takes, under};
use crate::saying::acts::{AGENTS, bare, refusal};
use crate::saying::world::World;
use crate::talk::{gated, kinds, principal, seat};

/// A set whose deadline has come on the way of an act admitted on a copy closes `expired` first,
/// with its default, due at its deadline, and its copies end at the close, `canceled` at the act's
/// time, or, detached, `expired` at the deadline.
///
/// Scenario: two spaces where cy sent two copies to `review/space` under `one` with the deadline
/// 1000, with `rest: cancel` in one and `rest: detach` in the other; at 1200, ana, who holds
/// `review/space`, answers `task-1`, a copy, which names its set (§4.5: an answer after the end by
/// a party that holds its seat is late; §4.7; §8.1, step 4; §8.2, steps 5 and 6; §1.1, a
/// reaction's `due`).
///
/// Expected behavior:
/// - the answer is admitted, late, after the plane's `close` of `set-1` `expired`, due at 1000,
///   and the `end` of each copy;
/// - `set-1` is closed `expired` with its default `stop`;
/// - under `cancel` each copy ended `canceled` at the close, its `end` due at 1200, the act's time;
/// - under `detach` each copy ended `expired`, its `end` due at 1000, the set's deadline.
#[test]
fn a_set_whose_deadline_came_closes_expired_on_an_act_s_way_and_ends_its_copies() {
    let close = munus_kernel::shape::act::Act::Reaction(Reaction::Close);
    let end = munus_kernel::shape::act::Act::Reaction(Reaction::End);
    for (rest, ending, said, due) in [
        (
            Rest::Cancel,
            Ended::Canceled(Canceled::Close),
            "canceled",
            Time(1_200),
        ),
        (Rest::Detach, Ended::Expired, "expired", Time(1_000)),
    ] {
        let mut world = under(ClosingRule::One, rest);
        world.now = Time(1_200);

        let before = world.state.entries.len();
        let answered = world.act(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Answer(munus_kernel::acts::Answering::Task(id("task-1"))),
        );

        assert!(matches!(answered, Ok(Ok(_))), "{rest:?}: {answered:?}");
        let fell: Vec<_> = world.state.entries[before..before + 3]
            .iter()
            .map(|entry| (entry.act, entry.declared.said.clone(), entry.outcome))
            .collect();
        let at = |time| Outcome::Applied { due: time };
        assert_eq!(
            fell,
            [
                (close, vec![bare("expired")], at(Time(1_000))),
                (end, vec![bare(said)], at(due)),
                (end, vec![bare(said)], at(due)),
            ],
            "{rest:?}"
        );
        let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
            panic!("no set closed under {rest:?}");
        };
        assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
        for copy in ["task-1", "task-2"] {
            assert_eq!(ended(&world, &id(copy)), Some(ending), "{rest:?}");
        }
    }
}

/// A copy returned to its seat on a refused act's way, by the end of the hold it was in hand under,
/// stays with its seat as that return left it: the set's close is what the act acts on, and is not
/// recorded by a refusal.
///
/// Scenario: the owner declares `team`, a seat that parties hold, of two places, whose holds end at
/// a term of 500; ana binds `team/space` as `agent/ana`; cy sends two copies there under `one` with
/// the deadline 1000; ana takes `task-2`; then at 1000 ana takes `task-1`, and on its way her binding
/// ends at its term, returning `task-2` to its seat, and the set's deadline comes (§3.3, rule 5;
/// §4.7; §8.1, step 4).
///
/// Expected behavior:
/// - the take is refused `not_holder`: ana's binding ended on its way, whose before what state
///   (§8.1);
/// - `task-2` has not ended, its custody under ana's binding ended by the return, its own fact,
///   and the set's close not recorded (§8.1, "Whose before what").
#[test]
fn a_copy_returned_on_a_refused_act_s_way_stays_with_its_seat_as_its_return_left_it() {
    let mut world = World::new(&AGENTS, &[]);
    let mut team = crate::talk::declaration();
    team.keys = Some(false);
    team.places = Some(munus_kernel::shape::seats::Places {
        lower: 1,
        upper: Some(2),
    });
    team.eligible = Some(munus_kernel::shape::seats::Eligible::Any);
    team.term = Some(Time(500));
    world.must(
        "owner",
        None,
        Stated::Rule(munus_kernel::acts::rule::Rule::Role {
            name: crate::talk::name("team"),
            declaration: team,
        }),
    );
    let space = seat("team", "space");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Seat(munus_kernel::seats::take::Take {
            seat: space.clone(),
            incarnation: None,
        })),
    );
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        lined(&space, 2, ClosingRule::One, Rest::Cancel),
    );
    takes(&mut world, "ana", "task-2");
    world.now = Time(1_000);

    let took = world.act(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );

    assert_eq!(took, Ok(Err(refusal("not_holder"))));
    let found = world.task(&id("task-2")).unwrap();
    assert_eq!(ended(&world, &id("task-2")), None);
    let changed: Vec<_> = munus_kernel::saying::task::history(found)
        .formers
        .iter()
        .map(|former| former.changed)
        .collect();
    assert_eq!(changed, [munus_kernel::shape::task::Changed::Returned]);
}

/// An answer of a copy that ended keeps its principal in its set's `late`, and counts for nothing.
///
/// Scenario: cy sent two copies to `review/space` under `one`; ana takes `task-1` and completes it,
/// which closes the set and ends `task-2` at the close; then bo, who holds `review/space`, answers
/// `task-2` (§4.5, §4.7).
///
/// Expected behavior:
/// - bo's answer records one entry, `answer` stating `late`;
/// - `set-1` keeps bo as late, counted ana alone, and is still closed `completed`.
#[test]
fn a_late_answer_of_a_copy_is_kept_in_its_set_s_late() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();

    let answered = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(Answering::Task(id("task-2"))),
    );

    assert_eq!(
        crate::saying::acts::words(&answered),
        [(munus_kernel::shape::act::Act::Answer, vec![bare("late")])]
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.tally.late, [principal("bo")]);
    assert_eq!(
        closed.tally.counted,
        Counted::Principals(vec![principal("ana")])
    );
    assert_eq!(closed.ending, Ending::Completed);
}

/// An answer of a copy refused `not_custodian` keeps nothing in its set; one that comes as the set
/// closes at its deadline on the answer's way is late, and is kept in the set as that close left it.
///
/// Scenario: cy sent two copies to `review/space` under `one`, its deadline 1000; di, who holds
/// neither `task-2` nor its seat, answers it; then at 1000 bo, who holds `review/space`, answers it,
/// and the set's deadline comes on the way (§4.5, §4.7; §8.1, step 4).
///
/// Expected behavior:
/// - di's answer is refused `not_custodian`, and `set-1` stays open with nothing late;
/// - bo's answer records the plane's `close` of `set-1` `expired`, the `end` of each copy, and its
///   own `answer` stating `late`;
/// - `set-1` is closed `expired` with bo late.
#[test]
fn a_refused_answer_keeps_nothing_and_one_late_on_the_close_s_way_is_kept_as_the_close_left_it() {
    let mut world = under(ClosingRule::One, Rest::Cancel);

    let stranger = world.act(
        "di",
        Some(seat("agent", "di")),
        Stated::Answer(Answering::Task(id("task-2"))),
    );
    let before = set(&world, &id("set-1"));
    world.now = Time(1_000);
    let answered = world.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Answer(Answering::Task(id("task-2"))),
    );

    assert_eq!(stranger, Ok(Err(refusal("not_custodian"))));
    let Some(Set::Open(open)) = before else {
        panic!("no set open");
    };
    assert_eq!(open.tally.late, Vec::new());
    assert_eq!(
        crate::saying::acts::words(&answered),
        [
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::Close),
                vec![bare("expired")]
            ),
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::End),
                vec![bare("canceled")]
            ),
            (
                munus_kernel::shape::act::Act::Reaction(Reaction::End),
                vec![bare("canceled")]
            ),
            (munus_kernel::shape::act::Act::Answer, vec![bare("late")]),
        ]
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
    assert_eq!(closed.tally.late, [principal("bo")]);
}

/// A cancel of a set whose deadline came is refused `closed`, and records nothing of the set, whose
/// close is the plane's own step; one made as another seat of its sender's principal stops as not
/// built.
///
/// Scenario: cy sent two copies to `review/space` under `one`, its deadline 1000; cy registers a
/// second agent's seat, `agent/cy2`, and cancels `set-1` as it; then at 1000 cy cancels `set-1` as
/// `agent/cy` (§4.7; §8.1, step 4; §2, an act is made as the seat it names).
///
/// Expected behavior:
/// - the cancel as `agent/cy2` stops as an act on a set made as another seat than it was sent as;
/// - the cancel at 1000 is refused `closed`, and records nothing (§8.1, "Whose before what");
/// - `set-1` still stands open: neither closed `expired` nor `canceled`.
#[test]
fn a_cancel_of_a_set_whose_deadline_came_is_refused_closed_recording_nothing_and_another_seat_s_stops()
 {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let cy2 = seat("agent", "cy2");
    world.must(
        "cy",
        None,
        Stated::Take(Taking::Seat(munus_kernel::seats::take::Take {
            seat: cy2.clone(),
            incarnation: None,
        })),
    );
    let cancel = || Stated::Cancel(munus_kernel::acts::Canceling::Set(id("set-1")));

    let other = world.act("cy", Some(cy2), cancel());
    world.now = Time(1_000);
    let before = world.state.entries.len();
    let late = world.act("cy", Some(seat("agent", "cy")), cancel());

    assert_eq!(
        other,
        Err(NotBuilt(
            "an act on a set made as a seat other than the one it was sent as"
        ))
    );
    assert_eq!(late, Ok(Err(refusal("closed"))));
    assert_eq!(world.state.entries.len(), before);
    assert!(!matches!(set(&world, &id("set-1")), Some(Set::Closed(_))));
}

/// A close of a set on which an act waits stops as not built: what follows is its default's.
///
/// Scenario: cy sent two copies to `review/space` under `one`, and the space holds a gated act that
/// waits on the close of `set-1`; ana takes `task-1` and completes it, which would close the set
/// (§4.7; §5, an act gated after a set's close).
///
/// Expected behavior:
/// - the completion stops as a close of a set on which an act waits;
/// - `set-1` stays open.
#[test]
fn a_close_of_a_set_on_which_an_act_waits_stops_as_not_built() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    let mut waiting = match gated("gated-1") {
        Gated::Waiting(waiting) => waiting,
        Gated::Passed(_) | Gated::Ended(_) => panic!("no gated act waiting"),
    };
    waiting.waits = Waits::Set(id("set-1"));
    world
        .state
        .facts
        .insert(id("gated-1"), Fact::Gated(Gated::Waiting(waiting)));
    takes(&mut world, "ana", "task-1");

    let closing = completes(&mut world, "ana", "task-1");

    assert_eq!(
        closing,
        Err(NotBuilt(
            "a close of a set on which an act waits, which its default decides (§4.7, §5)"
        ))
    );
    assert!(matches!(set(&world, &id("set-1")), Some(Set::Open(_))));
}

/// A set is read by its sender, as the seat it sent as, as the space holds it.
///
/// Scenario: cy sent two copies to `review/space` under `one`; cy reads `set-1` as `agent/cy`
/// (§8.3, a fact's stakeholders; §4.7).
///
/// Expected behavior:
/// - cy sees `set-1` whole, as the space holds it.
#[test]
fn a_set_is_read_by_its_sender() {
    let world = under(ClosingRule::One, Rest::Cancel);

    let seen = world.seen("cy", &seat("agent", "cy"), Thing::Set(id("set-1")));

    assert_eq!(seen, Seen::Set(set(&world, &id("set-1")).unwrap()));
}

/// A set is read by no seat but its sender's: another stakeholder's read stops as not built.
///
/// Scenario: cy sent two copies to `review/space` under `one`; ana, who binds `review/space`,
/// reads `set-1` as `agent/ana` (§8.3; §4.7, a set is owed to its sender).
///
/// Expected behavior:
/// - the read stops as one of a seat other than the reader's own.
#[test]
#[should_panic(expected = "a reader that reads a seat other than its own")]
fn a_set_is_read_by_no_seat_but_its_sender_s() {
    let world = under(ClosingRule::One, Rest::Cancel);

    world.seen("ana", &seat("agent", "ana"), Thing::Set(id("set-1")));
}

/// A send under a line names its set's id in its first half, and an act on a copy names the set,
/// its root's copies and what waits on it once the copy is known.
///
/// Scenario: ana and bo bind `review/space`; the rounds of cy's send of two copies there under
/// `one`; then, the send made, the rounds of ana's take of `task-1` and of cy's cancel of it (the
/// kernel's two halves; §4.7).
///
/// Expected behavior:
/// - the send's fourth round names the ids of its second copy and of its set, once the address's
///   role is known, beside the turn its registration has open;
/// - the take's fourth round names `Copies`, `Set` and `Waiting` beside the reads of the holds
///   `agent/ana` holds, and the count of tasks gated at the copy's seat, where the take frees a
///   place; and its fifth `Hands`, the hands at the door of the hold it is made under, beside
///   `Holders`, the holds of the copy's seat, at whose door its entry would leave the queue;
/// - the cancel's fourth round names `Set`, `Copies` and `Waiting`.
#[test]
fn a_send_under_a_line_and_an_act_on_a_copy_name_the_set_s_reads_in_their_first_half() {
    let fresh = World::new(&AGENTS, &AGENTS[..2]);

    let sending = fresh.rounds(
        "cy",
        Some(seat("agent", "cy")),
        lined(&review(), 2, ClosingRule::One, Rest::Cancel),
    );
    let sent = under(ClosingRule::One, Rest::Cancel);
    let taking = sent.rounds(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    let canceling = sent.rounds(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Cancel(munus_kernel::acts::Canceling::Task(id("task-1"))),
    );

    assert_eq!(
        kinds(&sending),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Role Rules Measure Holders Revision Made Made",
            "Made Made OpenTurn"
        ]
    );
    assert_eq!(
        kinds(&taking),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Task Revision",
            "Copies Set Waiting Role Held Measure",
            "Holders Hands"
        ]
    );
    assert_eq!(
        kinds(&canceling),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Task Revision",
            "Set Copies Waiting"
        ]
    );
}
