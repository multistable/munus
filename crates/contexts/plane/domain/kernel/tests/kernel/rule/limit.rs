// SPDX-License-Identifier: Apache-2.0
//! The owner's limit (§6.1, §6.7, §8.1): a `rule` that sets lines of §6.7 to other values, each a
//! clause of the scope's charter, in force for the acts after it; who may make one; and the names
//! and values it may set.

use munus_kernel::acts::Stated;
use munus_kernel::acts::rule::{Limited, Rule};
use munus_kernel::rules::guards::{self, Guard};
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Fact, Time};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::rules::{
    Bound, Clause, Effect, Gate, Installation, Layer, Line, Modal, Reads, RolloutState, Scope,
};
use munus_kernel::shape::seats::Seat;

use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::{Came, World};
use crate::send::hops::{asked_under_the_fourth, chain, depth, hops, task, under};
use crate::send::selection::{capped, seats, selected};
use crate::talk::{line, lined, name, principal, scope};

/// A limit that sets each of `lines`, by its name, to its bound, in the order given.
fn limit(lines: &[(&str, Bound)]) -> Stated {
    Stated::Rule(Rule::Limit {
        lines: lines
            .iter()
            .map(|(named, bound)| Limited::Line {
                name: name(named),
                line: Line {
                    bound: bound.clone(),
                },
            })
            .collect(),
    })
}

/// What the owner's `stated` came to, made with no seat.
fn owner(world: &mut World, stated: Stated) -> Came {
    world.act("owner", None, stated)
}

/// The clause of the charter that an owner's line of `guard` at `bound` is.
fn charter(guard: &str, bound: Bound) -> Clause {
    Clause {
        name: name(guard),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::MustNot,
        rollout: RolloutState::Enforce,
        reads: Reads::Line(Line { bound }),
        effect: Guard::named(guard)
            .and_then(guards::effect)
            .unwrap_or(Effect::Refuse),
    }
}

/// The clauses of the charter the space holds.
fn clauses(world: &World) -> Vec<Clause> {
    munus_kernel::ledger::state::clauses(&world.state, &scope())
        .cloned()
        .collect()
}

/// The owner's limit is admitted with no seat, says `limit` and its lines, names no fact, and
/// puts one clause of the charter for each line, at the grammar's effect for its guard.
///
/// Scenario: in a space of the agents, the owner, acting with no seat, sets `unattended` to 1 and
/// `gated` to 1, in that order, as the kit's own step does (§1.1, §6.7).
///
/// Expected behavior:
/// - it is admitted; its entry is by the owner with no seat, says `limit` and, as `lines`, the two
///   lines in the order named, and names no fact;
/// - its facts are two clauses of the charter, `unattended` gating on the cap and `gated`
///   refusing, each reading a count of 1, and the space holds both;
/// - the installation's scope holds none of them: a clause is found by its scope and its name.
#[test]
fn the_owner_s_limit_puts_one_clause_of_the_charter_for_each_line_and_names_no_fact() {
    let mut world = World::new(&AGENTS, &[]);
    let lines = [("unattended", Bound::Count(1)), ("gated", Bound::Count(1))];

    let came = owner(&mut world, limit(&lines));

    let Ok(Ok(verdict)) = came else {
        panic!("not admitted: {came:?}");
    };
    let entry = verdict.act.clone().expect("an entry");
    assert_eq!(
        (
            entry.author,
            entry.declared.said,
            entry.declared.fields,
            entry.effects
        ),
        (
            Author::Owner(principal("owner")),
            vec![Said::Name(name("limit"))],
            vec![(
                name("lines"),
                Said::Lines(vec![
                    (
                        name("unattended"),
                        Line {
                            bound: Bound::Count(1)
                        }
                    ),
                    (
                        name("gated"),
                        Line {
                            bound: Bound::Count(1)
                        }
                    ),
                ])
            )],
            Vec::new()
        )
    );
    let unattended = charter("unattended", Bound::Count(1));
    let gated = charter("gated", Bound::Count(1));
    assert_eq!(
        (&unattended.effect, &gated.effect),
        (&Effect::Gate(Gate::Cap), &Effect::Refuse)
    );
    assert_eq!(
        verdict.facts,
        [
            Fact::Clause(unattended.clone()),
            Fact::Clause(gated.clone())
        ]
    );
    assert_eq!(clauses(&world), [gated, unattended]);
    let installation = Scope::Installation(Installation(name("plane")));
    assert_eq!(
        munus_kernel::ledger::state::clauses(&world.state, &installation).count(),
        0
    );
}

/// An owner's line replaces the grammar's for the acts after it, and may widen it.
///
/// Scenario: a chain of one task under the grammar's line on hops at 4; the owner sets hops to 1,
/// and bo sends under `u1`, which fetched `task-1`. Apart, a chain of four tasks under the same
/// line; the owner sets hops to 5, and ana sends under `u4`, which fetched `task-4` (§6.1: a
/// guard's value reaches an open turn at once; §6.7: the owner "sets another value").
///
/// Expected behavior:
/// - at 1, bo's send is refused `hops`, though the grammar's line of 4 stands beside it;
/// - at 5, ana's send, which the grammar's line refuses, is admitted, and `task-5` is stamped
///   depth 5.
#[test]
fn an_owner_s_line_replaces_the_grammar_s_at_once_and_may_widen_it() {
    let mut narrow = chain(1, vec![line("hops")]);
    let mut wide = chain(4, vec![line("hops")]);

    let narrowed = owner(&mut narrow, limit(&[("hops", Bound::Count(1))]));
    let refused = by(&mut narrow, "bo", Stated::Send(under(1, "cy", "y")));
    let widened = owner(&mut wide, limit(&[("hops", Bound::Count(5))]));
    let admitted = by(&mut wide, "ana", Stated::Send(under(4, "bo", "past")));

    assert!(matches!(narrowed, Ok(Ok(_))), "{narrowed:?}");
    assert_eq!(refused, Ok(Err(hops())));
    assert!(matches!(widened, Ok(Ok(_))), "{widened:?}");
    assert!(matches!(admitted, Ok(Ok(_))), "{admitted:?}");
    assert_eq!(depth(&wide, &task(5)), Some(5));
}

/// A party other than the owner has no power to set a line as a seat it attends, and with no seat
/// holds none; neither puts a clause.
///
/// Scenario: ana, attending `agent/ana`, sets hops to 1 as that seat; then ana sets it with no seat
/// (§1.1, §2, §6.1: the owner sets the lines).
///
/// Expected behavior:
/// - as her seat, refused `no_power`, under no rule; with no seat, refused `not_holder`;
/// - the space holds no clause of the charter.
#[test]
fn a_party_other_than_the_owner_has_no_power_to_set_a_line() {
    let mut world = World::new(&AGENTS, &[]);
    let hops_at_one = [("hops", Bound::Count(1))];

    let as_seat = by(&mut world, "ana", limit(&hops_at_one));
    let seatless = world.act("ana", None, limit(&hops_at_one));

    assert_eq!(as_seat, Ok(Err(refusal("no_power"))));
    assert_eq!(seatless, Ok(Err(refusal("not_holder"))));
    assert_eq!(clauses(&world), Vec::new());
}

/// Whose power comes before what a limit names: a party other than the owner is refused
/// `no_power` whatever it names.
///
/// Scenario: ana, attending `agent/ana`, sets `hopz`, no line of §6.7, to 1 as that seat (§8.1:
/// the author's power before the lookup of what it names).
///
/// Expected behavior:
/// - it is refused `no_power`, not `undeclared`.
#[test]
fn a_party_other_than_the_owner_is_refused_no_power_before_the_names_it_sets() {
    let mut world = World::new(&AGENTS, &[]);

    let refused = by(&mut world, "ana", limit(&[("hopz", Bound::Count(1))]));

    assert_eq!(refused, Ok(Err(refusal("no_power"))));
}

/// A name that is no line of §6.7 is refused `undeclared`, with the nearest lines' names, even
/// after a line that is one and before a line that is not built; nothing is put.
///
/// Scenario: the owner sets `hops` to 1 and `hopz` to 2, in that order; then `turns` to a length of
/// 10 and `slections` to 1, in that order (§8.1: a lookup that missed, with the nearest valid
/// values).
///
/// Expected behavior:
/// - the first is refused `undeclared`, with the nearest name `hops`, and puts no clause of hops;
/// - the second is refused `undeclared`, with the nearest name `selections`, though `turns`, named
///   first, is a line no admission reads.
#[test]
fn a_name_that_is_no_line_of_six_seven_is_refused_undeclared_with_the_nearest() {
    let mut world = World::new(&AGENTS, &[]);

    let after_a_line = owner(
        &mut world,
        limit(&[("hops", Bound::Count(1)), ("hopz", Bound::Count(2))]),
    );
    let before_one_not_built = owner(
        &mut world,
        limit(&[
            ("turns", Bound::Length(Time(10))),
            ("slections", Bound::Count(1)),
        ]),
    );

    assert_eq!(
        after_a_line,
        Ok(Err(Refusal {
            values: Values::Nearest(vec![name("hops")]),
            ..refusal("undeclared")
        }))
    );
    assert_eq!(
        before_one_not_built,
        Ok(Err(Refusal {
            values: Values::Nearest(vec![name("selections")]),
            ..refusal("undeclared")
        }))
    );
    assert_eq!(clauses(&world), Vec::new());
}

/// Of two names that are no line of §6.7, the first named is refused, with its nearest names.
///
/// Scenario: the owner sets `hopz` to 1, then `ratez` to 1 per minute, in that order (§8.1: the
/// first check that fails decides).
///
/// Expected behavior:
/// - it is refused `undeclared`, with the nearest name `hops`, `hopz`'s, not `rate`.
#[test]
fn of_two_names_that_are_no_line_the_first_is_refused() {
    let mut world = World::new(&AGENTS, &[]);
    let per_minute = Bound::PerWindow {
        count: 1,
        window: Time(60),
    };

    let refused = owner(
        &mut world,
        limit(&[("hopz", Bound::Count(1)), ("ratez", per_minute)]),
    );

    assert_eq!(
        refused,
        Ok(Err(Refusal {
            values: Values::Nearest(vec![name("hops")]),
            ..refusal("undeclared")
        }))
    );
}

/// An owner's line on hops holds an ask as it holds a send: it may narrow the grammar's line and
/// widen it.
///
/// Scenario: a chain of four tasks under the grammar's line on hops at 5, the owner setting hops
/// to 4; and a chain of four under the grammar's 4, the owner setting hops to 5; in each ana asks
/// `agent/bo`, expecting `agent/cy`, under `u4`, which fetched `task-4` (§6.7, §8.1).
///
/// Expected behavior:
/// - at 4 the ask is refused `hops`, though the grammar's 5 stands beside it;
/// - at 5 the ask, which the grammar's 4 refuses, is admitted.
#[test]
fn an_owner_s_line_on_hops_holds_an_ask() {
    let mut narrow = chain(4, vec![lined("hops", Bound::Count(5))]);
    let mut wide = chain(4, vec![line("hops")]);
    let ask = || asked_under_the_fourth(Vec::new(), Some(Turned::Turn(name("u4"))));

    let narrowed = owner(&mut narrow, limit(&[("hops", Bound::Count(4))]));
    let refused = by(&mut narrow, "ana", ask());
    let widened = owner(&mut wide, limit(&[("hops", Bound::Count(5))]));
    let admitted = by(&mut wide, "ana", ask());

    assert!(matches!(narrowed, Ok(Ok(_))), "{narrowed:?}");
    assert_eq!(refused, Ok(Err(hops())));
    assert!(matches!(widened, Ok(Ok(_))), "{widened:?}");
    assert!(matches!(admitted, Ok(Ok(_))), "{admitted:?}");
}

/// A line no admission reads, a value of another shape than its guard's, and one line named twice
/// each stop the limit as not built.
///
/// Scenario: the owner sets `turns` to a length of 10; `hops` to a length of a day; and `hops` to
/// 1 twice (§6.7; §8.2: a line by the clock has a reaction, which is not built).
///
/// Expected behavior:
/// - the line by the clock stops as not built, as one no admission reads;
/// - the line of another shape stops as not built, as one the text gives no code;
/// - the line named twice stops as not built, as a limit that names one line twice;
/// - nothing is put.
#[test]
fn a_line_no_admission_reads_or_of_another_shape_or_named_twice_stops_the_limit() {
    let mut world = World::new(&AGENTS, &[]);

    let by_the_clock = owner(&mut world, limit(&[("turns", Bound::Length(Time(10)))]));
    let shaped = owner(&mut world, limit(&[("hops", Bound::Length(Time(86_400)))]));
    let twice = owner(
        &mut world,
        limit(&[("hops", Bound::Count(1)), ("hops", Bound::Count(1))]),
    );

    assert_eq!(
        (by_the_clock, shaped, twice),
        (
            Err(NotBuilt(
                "an owner's line that no admission reads: one by the clock, or the spend on wakes"
            )),
            Err(NotBuilt(
                "an owner's line of another shape than its guard's, which the text gives no code"
            )),
            Err(NotBuilt("a limit that names one line twice"))
        )
    );
    assert_eq!(clauses(&world), Vec::new());
}

/// A later limit of one line replaces the earlier owner's line, which no longer holds.
///
/// Scenario: a chain of one task under the grammar's line on hops; the owner sets hops to 1, then
/// to 4; bo sends under `u1`, which fetched `task-1` (§6.7).
///
/// Expected behavior:
/// - bo's send is admitted, as under 4;
/// - the space holds one clause of hops, at 4.
#[test]
fn a_later_limit_replaces_the_earlier_owner_s_line() {
    let mut world = chain(1, vec![line("hops")]);

    let first = owner(&mut world, limit(&[("hops", Bound::Count(1))]));
    let second = owner(&mut world, limit(&[("hops", Bound::Count(4))]));
    let sent = by(&mut world, "bo", Stated::Send(under(1, "cy", "y")));

    assert!(
        matches!((&first, &second), (Ok(Ok(_)), Ok(Ok(_)))),
        "{first:?} {second:?}"
    );
    assert!(matches!(sent, Ok(Ok(_))), "{sent:?}");
    assert_eq!(clauses(&world), [charter("hops", Bound::Count(4))]);
}

/// The line on a selection's size is the rules' to give: with none, a selection of any size meets
/// no line, and the owner's line of 1 refuses a selection of two.
///
/// Scenario: in a space of the agents under no line on a selection's size, ana sends to the
/// selection of `agent/bo` and `agent/cy`; the owner sets `selections` to 1, and ana sends to that
/// selection again (§4.7, §6.7).
///
/// Expected behavior:
/// - with no line, the selection of two is admitted;
/// - at 1, it is refused `selection_cap`, under the guard `selections`, carrying its line, 1.
#[test]
fn the_line_on_a_selection_s_size_is_a_line_the_owner_sets() {
    let mut world = World::new(&AGENTS, &[]);
    let two = seats(&["bo", "cy"]);

    let unlined = by(&mut world, "ana", selected(&two, None, 0, None::<Turned>));
    let limited = owner(&mut world, limit(&[("selections", Bound::Count(1))]));
    let past = by(&mut world, "ana", selected(&two, None, 0, None::<Turned>));

    assert!(matches!(unlined, Ok(Ok(_))), "{unlined:?}");
    assert!(matches!(limited, Ok(Ok(_))), "{limited:?}");
    assert_eq!(past, Ok(Err(capped(1))));
}

/// An owner's line raised past the grammar's on a selection's size holds as many seats as it
/// counts, once the rules are known, though no seat is read ahead of them past the grammar's line.
///
/// Scenario: in a space of the agents under the grammar's line on a selection's size, 10,000, the
/// owner sets `selections` to 10,050; ana sends to a selection of 10,050 agents' seats, then of
/// 10,051 (§4.7, §6.7; `guards::READ_AHEAD`).
///
/// Expected behavior:
/// - the selection of 10,050 is admitted, opening a task at each seat;
/// - the selection of 10,051 is refused `selection_cap`, under the guard `selections`, carrying
///   its line, 10,050.
#[test]
fn an_owner_s_line_raised_past_the_grammar_s_holds_a_selection_up_to_it() {
    let mut world = World::new(&AGENTS, &[]);
    world.lines = vec![line("selections")];
    let many = |size: usize| -> Vec<Seat> {
        (0..size)
            .map(|n| crate::talk::seat("agent", &format!("s{n}")))
            .collect()
    };

    let raised = owner(&mut world, limit(&[("selections", Bound::Count(10_050))]));
    let at = by(
        &mut world,
        "ana",
        selected(&many(10_050), None, 0, None::<Turned>),
    );
    let past = by(
        &mut world,
        "ana",
        selected(&many(10_051), None, 0, None::<Turned>),
    );

    assert!(matches!(raised, Ok(Ok(_))), "{raised:?}");
    assert!(
        matches!(&at, Ok(Ok(verdict)) if verdict.facts.len() > 10_050),
        "not admitted"
    );
    assert_eq!(past, Ok(Err(capped(10_050))));
}
