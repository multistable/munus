// SPDX-License-Identifier: Apache-2.0
//! Step 1 of the courier's pass (§8.2): the ends of holds by lease or term, each returning what
//! was in hand to its seat, in the order of the takes that began them, until none is left, each
//! the same entry as an act records of the same end on its way (§8.1, step 4); who attends a seat,
//! which such an end may leave unattended (§3.2); and a send in the capacity of a binding, whose
//! chain's ends come by the same path.

use std::collections::BTreeMap;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::react::React;
use munus_kernel::saying::task::{self, Position};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, Question, decide, kind};
use munus_kernel::shape::ledger::{Digest, Entry, Fact, Id, Time};
use munus_kernel::shape::parties::{Capacity, Credential};
use munus_kernel::shape::seats::{Breaks, Hold, Holder, Lease, Places, Region, Seat};
use munus_kernel::shape::task::Changed;

use super::{end, ends, leased, registration};
use crate::saying::acts::{one, send};
use crate::saying::world::World;
use crate::talk::{declaration, name, seat, space};

/// A hold whose lease ran out ends at the courier's pass, each in the order of the takes that
/// began them, and what was in hand under it returns to its seat.
///
/// Scenario: under a lease of 10 that work breaks, ana and then bo registered their agents' seats
/// at 0; ana sent bo `task-1` and bo took it, both at 0; the courier passes at 15 (§3.2; §3.3,
/// rule 5; §5; §8.2, step 1).
///
/// Expected behavior:
/// - the pass records the plane's `end` of ana's registration and then of bo's, each `lapsed`, due
///   at 10 and recorded at 15, and nothing else;
/// - `task-1` is back with the plane at bo's seat, waiting.
#[test]
fn a_hold_whose_lease_ran_out_ends_at_the_pass_in_the_order_of_the_takes_and_returns_its_tasks() {
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    let before = world.state.entries.len();
    world.now = Time(15);

    let reacted = world.react().expect("a pass built");

    assert_eq!(
        ends(&world, before),
        [end("lapsed", 10, 15, &ana), end("lapsed", 10, 15, &bo)]
    );
    assert_eq!(reacted.due.len(), 2);
    let back = world.task(&one()).expect("task-1");
    assert_eq!(task::position(back), Position::Waiting);
}

/// A hold ends at the first of its ends, and at its lease's where its lease and its term end at
/// one instant.
///
/// Scenario: under a lease of 10 that work breaks, bo registered his agent's seat at 0, under a
/// term of 5, of 10 and of 20 in turn; the courier passes at 25 (§3.2; §5; §8.2, step 1). What
/// varies is the term.
///
/// Expected behavior:
/// - the pass records one `end` of bo's registration: `expired` due at 5 under a
///   term of 5; `lapsed` due at 10 under a term of 10 and under one of 20.
#[test]
fn a_hold_ends_at_the_first_of_its_ends_and_at_its_lease_s_where_both_end_at_one_instant() {
    for (term, word, due) in [(5, "expired", 5), (10, "lapsed", 10), (20, "lapsed", 10)] {
        let mut world = leased(10, Some(term), &["bo"]);
        let bo = registration(&world, "bo");
        let before = world.state.entries.len();
        world.now = Time(25);

        world.react().expect("a pass built");

        assert_eq!(
            ends(&world, before),
            [end(word, due, 25, &bo)],
            "a term of {term}"
        );
    }
}

/// Holds whose ends fall due in one pass end in the order of the takes that began them, whatever
/// the order of their ids.
///
/// Scenario: under a lease of 10 that work breaks, twelve principals registered their agents'
/// seats at 0, one after another, so that their holds' ids, `hold-1` to `hold-12`, do not sort as
/// their takes do; the courier passes at 15 (§8.2: "Within one kind, reactions follow the order of
/// the revisions that made the facts").
///
/// Expected behavior:
/// - the pass records twelve `end`s, one of each registration, in the order of
///   the takes.
#[test]
fn holds_that_end_in_one_pass_end_in_the_order_of_their_takes_whatever_their_ids() {
    let agents: Vec<String> = (1..=12).map(|n| format!("p{n}")).collect();
    let named: Vec<&str> = agents.iter().map(String::as_str).collect();
    let mut world = leased(10, None, &named);
    let taken: Vec<_> = named.iter().map(|who| registration(&world, who)).collect();
    let before = world.state.entries.len();
    world.now = Time(15);

    world.react().expect("a pass built");

    let ended: Vec<_> = ends(&world, before)
        .into_iter()
        .map(|(_, _, _, effects)| effects[0].fact.clone())
        .collect();
    assert_eq!(ended, taken);
}

/// Holds that end in one pass end in the order of their takes' bookmarks, the generation first,
/// as tasks end in the order of the bookmarks of the entries that made them.
///
/// Scenario: under a lease of 10 that work breaks, ana and then bo registered their agents' seats
/// at 0; ana's registration is then put back as shown under a token of the space's generation 2,
/// so that the generations of the two takes order them otherwise than their revisions do, which
/// no ledger makes, since a restore ends every hold made under an earlier generation; the courier
/// passes at 15 (§1.1: "Pairs are ordered by the generation first"; §8.2; §9, clause 4).
///
/// Expected behavior:
/// - the pass records the `end` of bo's registration, then of ana's.
#[test]
fn holds_that_end_in_one_pass_end_in_the_order_of_their_takes_by_generation_first() {
    use munus_kernel::shape::ledger::{Fact, Generation};
    let mut world = leased(10, None, &["ana", "bo"]);
    let (ana, bo) = (registration(&world, "ana"), registration(&world, "bo"));
    let Some(Fact::Hold(Hold::Live(mut later))) = world.state.facts.get(&ana).cloned() else {
        panic!("ana's live registration");
    };
    later.token.generation = Generation(2);
    let facts = [Fact::Hold(Hold::Live(later))];
    world.state = munus_kernel::ledger::state::stated(core::mem::take(&mut world.state), &facts);
    let before = world.state.entries.len();
    world.now = Time(15);

    world.react().expect("a pass built");

    let ended: Vec<_> = ends(&world, before)
        .into_iter()
        .map(|(_, _, _, effects)| effects[0].fact.clone())
        .collect();
    assert_eq!(ended, [bo, ana]);
}

/// The end of a hold recorded by the courier is the very entry an act records of it on its way,
/// but for its place in the order: its id is derived from the hold and the space's generation.
///
/// Scenario: under a lease of 10 that work breaks, bo registered his agent's seat at 0. At 15,
/// in one space, the courier passes; in another, bo releases a task he does not hold as his
/// agent's seat, an act that names his chain and so records first what fell due on it (§8.1, step
/// 4; §8.2).
///
/// Expected behavior:
/// - each records one `end` of bo's registration, and the two are the same in
///   all but their revision: id, time, author, act, what it states, its outcome and its effects.
#[test]
fn the_end_of_a_hold_at_the_pass_is_the_entry_an_act_records_of_it_on_its_way() {
    let mut passed = leased(10, None, &["bo"]);
    let mut acted = passed.clone();
    passed.now = Time(15);
    acted.now = Time(15);

    let reacted = passed.react().expect("a pass built");
    let came = acted.act(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    assert!(matches!(came, Ok(Err(_))), "{came:?}");
    let on_its_way = acted.state.entries.last().cloned().expect("an end");
    assert_eq!(reacted.due.len(), 1);
    assert_eq!(but_its_place(&reacted.due[0]), but_its_place(&on_its_way));
}

/// An entry with its revision set apart.
fn but_its_place(entry: &Entry) -> Entry {
    Entry {
        revision: munus_kernel::shape::ledger::Revision(0),
        ..entry.clone()
    }
}

/// A space whose owner declared `agent` under a term of 50 and `review`, of two places, held for
/// `term` where it is given, and otherwise under a lease that presence breaks, with no silence. bo
/// registered `agent/bo` at 0 and, as it, bound each of `points` of `review` in turn; where
/// `deadline` is given, bo sent `review/<first>` `task-1` with that deadline and took it as
/// `agent/bo`, under the first binding. Returns the space at 0, bo's registration and the
/// bindings, in the order of their takes.
fn bound(term: Option<u64>, points: &[&str], deadline: Option<u64>) -> (World, Id, Vec<Id>) {
    let mut world = World::default();
    let mut agent = declaration();
    agent.term = Some(Time(50));
    let mut review = declaration();
    review.keys = Some(false);
    review.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    review.term = term.map(Time);
    review.lease = term.is_none().then_some(Lease {
        silence: Time(0),
        breaks: Breaks::Presence,
    });
    review.keepalive = Some(false);
    for (role, declaration) in [("agent", agent), ("review", review)] {
        let name = name(role);
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role { name, declaration }),
        );
    }
    let bo = Some(seat("agent", "bo"));
    world.must("bo", None, Stated::Take(Taking::Seat(taken("agent", "bo"))));
    let registered = registration(&world, "bo");
    let mut bindings = Vec::new();
    for point in points {
        let take = Stated::Take(Taking::Seat(taken("review", point)));
        world.must("bo", bo.clone(), take);
        bindings.push(held(&world, &seat("review", point)));
    }
    if let (Some(deadline), Some(first)) = (deadline, points.first()) {
        let mut stated = send(&seat("review", first), Vec::new());
        stated.deadline = Some(Time(deadline));
        world.must("bo", bo.clone(), Stated::Send(stated));
        world.must("bo", bo, Stated::Take(Taking::Task(one())));
    }
    (world, registered, bindings)
}

/// As `bound`; then at 60, his registration run out, bo registers `agent/bo` again, until 110,
/// after the bindings, and nobody else attends `agent/bo`. Returns the space at 115, that
/// registration and the bindings.
fn registered_after(
    term: Option<u64>,
    points: &[&str],
    deadline: Option<u64>,
) -> (World, Id, Vec<Id>) {
    let (mut world, _, bindings) = bound(term, points, deadline);
    world.now = Time(60);
    world.must("bo", None, Stated::Take(Taking::Seat(taken("agent", "bo"))));
    let registered = registration(&world, "bo");
    world.now = Time(115);
    (world, registered, bindings)
}

/// A take of the seat `point` of `role`, presenting no incarnation.
fn taken(role: &str, point: &str) -> Take {
    Take {
        seat: seat(role, point),
        incarnation: None,
    }
}

/// The id of the live hold of exactly `at`.
fn held(world: &World, at: &Seat) -> Id {
    (world.state.facts.values())
        .filter_map(crate::saying::world::facts::as_hold)
        .find_map(|hold| match hold {
            Hold::Live(live) => (live.region == Region::Seat(at.clone())).then(|| live.id.clone()),
            Hold::Ended(_) => None,
        })
        .expect("a live hold of the seat")
}

/// The courier's step 1 goes on until no end is left: a registration's end leaves its seat
/// unattended, so a binding that seat holds, whose lease presence breaks, lapses at the same pass,
/// though it was taken first and brought while the registration stood; and the task held under
/// it returns to its seat before its own deadline ends it.
///
/// Scenario: as `registered_after`, bo's one binding of `review/space`, under which he took
/// `task-1`, its deadline at 112. At 115 the courier passes, and again at once (§3.2; §3.3, rule
/// 5; §8.2, step 1: in the order of the takes, until none is left; then step 4; "a registration
/// that lapses as its task's deadline passes returns the task to its seat before the task
/// expires").
///
/// Expected behavior:
/// - the first pass records the `end` of bo's registration, `expired` due at 110, then of the
///   binding, `lapsed` due at 115, then of `task-1`, `expired` due at 112, and nothing else;
/// - `task-1`'s custody under the binding ended at 115, returned;
/// - the second pass records nothing.
#[test]
fn a_hold_a_registration_s_end_lapses_ends_at_the_same_pass_and_returns_its_task_first() {
    let (mut world, registered, bindings) = registered_after(None, &["space"], Some(112));
    let before = world.state.entries.len();

    world.react().expect("a pass built");
    let after = world.state.entries.len();
    world.react().expect("a pass built");

    let expected = [
        end("expired", 110, 115, &registered),
        end("lapsed", 115, 115, &bindings[0]),
        end("expired", 112, 115, &one()),
    ];
    assert_eq!(ends(&world, before), expected);
    assert_eq!(world.state.entries.len(), after);
    let closed = world.task(&one()).expect("task-1");
    let former = task::history(closed).formers.last();
    assert_eq!(
        former.map(|former| (&former.custody.source, former.ended, former.changed)),
        Some((&bindings[0], Time(115), Changed::Returned))
    );
}

/// Every hold that one registration's end lapses ends at the same pass, in the order of the takes
/// that began them, after the registration's.
///
/// Scenario: as `registered_after`, bo's bindings of `review/space` and then `review/back`, both
/// taken before the registration. At 115 the courier passes (§3.2; §8.2, step 1: in the order of
/// the takes, until none is left; "Within one kind, reactions follow the order of the revisions
/// that made the facts").
///
/// Expected behavior:
/// - the pass records the `end` of bo's registration, `expired` due at 110, then of the binding of
///   `review/space`, `lapsed` due at 115, then of the binding of `review/back`, `lapsed` due at
///   115, and nothing else.
#[test]
fn every_hold_a_registration_s_end_lapses_ends_at_the_same_pass_in_the_order_of_their_takes() {
    let (mut world, registered, bindings) = registered_after(None, &["space", "back"], None);
    let before = world.state.entries.len();

    world.react().expect("a pass built");

    let expected = [
        end("expired", 110, 115, &registered),
        end("lapsed", 115, 115, &bindings[0]),
        end("lapsed", 115, 115, &bindings[1]),
    ];
    assert_eq!(ends(&world, before), expected);
}

/// A seat attends nothing: a live hold of exactly the seat that holds a binding, held by another
/// seat, keeps no binding whose lease presence breaks from lapsing once no principal attends that
/// seat, since no principal acts as a seat through a seat it holds.
///
/// Scenario: as `bound`, bo's one binding of `review/space`; then a live hold of `agent/bo` held by
/// `agent/cy` is put, taken at 60 after the binding, as an amendment of `agent` from a role whose
/// seats parties hold to one whose seats are keys would leave it. At 60, bo's registration run out
/// at 50, the courier passes (§2: a principal attends a seat through a registration of it or of a
/// region of its role that covers it; §3.2: for a binding, presence is that some principal attends
/// the seat that holds it; §8.2, step 1).
///
/// Expected behavior:
/// - the pass records the `end` of bo's registration, `expired` due at 50, then of the binding,
///   `lapsed` due at 60, and nothing else.
#[test]
fn a_seat_s_hold_of_the_seat_that_holds_a_binding_keeps_it_from_lapsing_no_more() {
    let (mut world, registered, bindings) = bound(None, &["space"], None);
    let Some(Fact::Hold(Hold::Live(mut by_a_seat))) = world.state.facts.get(&registered).cloned()
    else {
        panic!("bo's live registration");
    };
    by_a_seat.id = Id("cy's seat's hold".to_owned());
    by_a_seat.holder = Holder::Seat(seat("agent", "cy"));
    by_a_seat.taken = (world.state.entries.last()).map_or(by_a_seat.taken, |entry| entry.revision);
    (by_a_seat.began, by_a_seat.renewed) = (Time(60), Time(60));
    let facts = [Fact::Hold(Hold::Live(by_a_seat))];
    world.state = munus_kernel::ledger::state::stated(core::mem::take(&mut world.state), &facts);
    world.now = Time(60);
    let before = world.state.entries.len();

    world.react().expect("a pass built");

    let expected = [
        end("expired", 50, 60, &registered),
        end("lapsed", 60, 60, &bindings[0]),
    ];
    assert_eq!(ends(&world, before), expected);
}

/// A hold that a store answers twice among what falls due ends once: one already ended on the way
/// is passed over wherever it comes.
///
/// Scenario: under a lease of 10 that work breaks, bo registered his agent's seat at 0; the
/// courier passes at 15, the store answering what falls due by then with bo's registration twice
/// (§8.2, step 1: an end never un-ends).
///
/// Expected behavior:
/// - the pass records one `end` of bo's registration, `lapsed` due at 10, and nothing else.
#[test]
fn a_hold_answered_twice_among_what_falls_due_ends_once() {
    let mut world = leased(10, None, &["bo"]);
    let bo = registration(&world, "bo");
    world.now = Time(15);
    let (mut known, mut handed) = (Answers::default(), BTreeMap::new());

    let mut reacted = None;
    for _ in 0..8 {
        match decide::<React>(&space(), world.now, &known).expect("answers that fit") {
            Asked::Output(done) => {
                reacted = Some(done);
                break;
            }
            Asked::NotBuilt(what) => panic!("not built: {what:?}"),
            Asked::Missed(missed) => panic!("missed: {missed:?}"),
            Asked::Questions(questions) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                    if let Question::Due(at) = question {
                        let due = known.get::<kind::Due>(at).cloned().unwrap_or_default();
                        known.put::<kind::Due>(*at, [due.clone(), due].concat());
                    }
                }
            }
        }
    }

    let reacted = reacted.expect("a pass decided");
    let ended: Vec<_> = (reacted.due.iter())
        .map(|entry| {
            let said = entry.declared.said[0].clone();
            (said, entry.outcome, entry.time, entry.effects.clone())
        })
        .collect();
    assert_eq!(ended, [end("lapsed", 10, 15, &bo)]);
}

/// A send in the capacity of a binding brings the ends of its chain by the path every act's step 4
/// takes, in the order of the takes that began them, until none is left: a binding taken before
/// its seat's registration ends first where it ran out first, and after it where the
/// registration's end lapses it.
///
/// Scenario: as `registered_after`, bo's one binding of `review/space`, `review` held for a term
/// of 100, or under its lease that presence breaks. At 115, as `agent/bo`, bo sends `review/space`
/// `x` in the capacity of that binding (§2: a chain of holds, each link live; §3.2; §8.1, step 4:
/// "in the order of the takes that began them", until none is left). What varies is `review`.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - under the term, it records the `end` of the binding, `expired` due at 100, then of bo's
///   registration, `expired` due at 110, and nothing else;
/// - under the lease, the `end` of bo's registration, `expired` due at 110, then of the binding,
///   `lapsed` due at 115, and nothing else.
#[test]
fn a_send_in_a_binding_s_capacity_brings_its_chain_s_ends_in_the_order_of_their_takes() {
    for term in [Some(100), None] {
        let (mut world, registered, bindings) = registered_after(term, &["space"], None);
        let binding = bindings[0].clone();
        let before = world.state.entries.len();
        world.acts += 1;
        let made = Made {
            credential: Credential("bo".to_owned()),
            space: space(),
            seat: Some(seat("agent", "bo")),
            capacity: Some(Capacity::Hold(binding.clone())),
            under: None,
            id: Id(format!("act-{}", world.acts)),
            digest: Digest(format!("act-{}'s", world.acts)),
            stated: Stated::Send(send(&seat("review", "space"), Vec::new())),
        };

        let came = world.decided(&made);

        let expected = match term {
            Some(_) => [
                end("expired", 100, 115, &binding),
                end("expired", 110, 115, &registered),
            ],
            None => [
                end("expired", 110, 115, &registered),
                end("lapsed", 115, 115, &binding),
            ],
        };
        assert!(
            matches!(&came, Ok(Err(refusal)) if refusal.code == name("not_holder")),
            "{came:?}"
        );
        assert_eq!(ends(&world, before), expected, "a term of {term:?}");
    }
}
