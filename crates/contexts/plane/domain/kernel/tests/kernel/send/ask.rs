// SPDX-License-Identifier: Apache-2.0
//! An ask, decided by admission over a space that answers from its own state (§1.5, §4.7, §6.7,
//! §8.1): what it opens, its rounds, its checks in §8.1's order, and what is not built; an answer
//! of it in `answer`, an addition to it in `addition`, and what it is made under in `under`.

mod addition;
mod answer;
mod under;

use munus_kernel::acts::{Asking, Stated};
use munus_kernel::saying::ask::{Ask, Member};
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::{Label, Said};
use munus_kernel::shape::ledger::{Amount, Digest, Fact, Id, Meter, Outcome, Time};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::parties::{Capacity, Party};
use munus_kernel::shape::rules::{Clause, Effect, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::saying::{Asked, ClosingRule, Counted, Of, Rest, Set, SetDefault};
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, by, refusal, send};
use crate::saying::world::World;
use crate::send::selection::twice;
use crate::talk::{kinds, made, name, principal, scope, seat};

/// An ask of `content` by its author to `to`, expecting `expected`, under `line`, with no
/// escalation, deadline, turn or budget, its default `stop`.
pub(crate) fn asking(to: &Seat, expected: &[Member], line: ClosingRule) -> Ask {
    Ask {
        to: to.clone(),
        content: Digest("q".to_owned()),
        expected: expected.to_vec(),
        escalation: Vec::new(),
        line,
        deadline: None,
        default: SetDefault::Stop,
        turn: None,
        budget: Vec::new(),
    }
}

/// The act that states `ask`.
pub(crate) fn stated(ask: Ask) -> Stated {
    Stated::Ask(Asking::Ask(ask))
}

/// The agents' seats of `points`, each a member.
pub(crate) fn members(points: &[&str]) -> Vec<Member> {
    points
        .iter()
        .map(|point| Member::Seat(seat("agent", point)))
        .collect()
}

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The set `set-1`, as the space holds it.
fn set(world: &World) -> Set {
    match world.state.facts.get(&id("set-1")) {
        Some(Fact::Set(found)) => found.clone(),
        Some(
            Fact::Role(_)
            | Fact::Hold(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_),
        )
        | None => panic!("no set `set-1`"),
    }
}

/// The refusal `undeclared`, with `nearest` as its nearest values.
fn undeclared(nearest: &[&str]) -> Refusal {
    Refusal {
        code: name("undeclared"),
        rule: None,
        values: Values::Nearest(nearest.iter().map(|one| name(one)).collect()),
    }
}

/// An ask opens its set and no task: its entry states the seat it is to and names no effect, it
/// leaves a message to that seat about nothing, its set is open with its expected set and nothing
/// answered, `ask` is served at the seat it is to alone, and its receipt names the set with no
/// outcome.
///
/// Scenario: in a space of the agents ana, bo, cy and di, at 50, ana asks `agent/bo`, expecting
/// `agent/cy` and `agent/di`, with the escalation `agent/bo`, under the line `all` and the default
/// `proceed`, stating no deadline (§1.1's table of entries: an ask names none; §4.2: fourteen days from its admission;
/// §4.6: `ask` is served at the seat it is to; §4.7; §13, the reads of a set and a receipt).
///
/// Expected behavior:
/// - one entry, `ask`, by ana as `agent/ana`, stating `agent/bo`, whose effects are none;
/// - `message-1` is to `agent/bo`, said as `agent/ana`, about nothing;
/// - `set-1` is open, its root `message-1`, sent as `agent/ana` by ana, under `all`, its expected
///   set `agent/cy` and `agent/di`, its escalation `agent/bo` and no parent, counting answers with
///   none yet, its deadline fourteen days from 50, its close cancelling and its default `proceed`;
/// - the one thing served is `ask` of `set-1` at `agent/bo`, and nothing at `agent/cy` or
///   `agent/di`;
/// - its receipt refers to `set-1`, with no outcome.
#[test]
fn an_ask_opens_its_set_and_no_task_and_is_served_at_the_seat_it_is_to_alone() {
    let mut world = World::new(&AGENTS, &[]);
    let bo = seat("agent", "bo");
    world.now = Time(50);
    let mut ask = asking(&bo, &members(&["cy", "di"]), ClosingRule::All);
    ask.escalation = members(&["bo"]);
    ask.default = SetDefault::Proceed;

    let came = by(&mut world, "ana", stated(ask));

    let Ok(Ok(verdict)) = came else {
        panic!("not admitted: {came:?}");
    };
    let entry = verdict.act.as_ref().expect("an entry");
    assert_eq!(
        (entry.act, &entry.declared.said, &entry.effects),
        (Act::Ask, &vec![Said::Seat(bo.clone())], &Vec::new())
    );
    let Some(Fact::Message(message)) = world.state.facts.get(&id("message-1")) else {
        panic!("no message");
    };
    assert_eq!(
        (
            &message.to,
            &message.envelope.about,
            &message.envelope.parties
        ),
        (
            &Party::Seat(bo.clone()),
            &None,
            &vec![
                (Label::Creditor, Party::Seat(seat("agent", "ana"))),
                (Label::Debtor, Party::Seat(bo.clone())),
            ]
        )
    );
    let Set::Open(open) = set(&world) else {
        panic!("a closed set");
    };
    assert_eq!(
        (
            open.root,
            open.sender,
            open.principal,
            open.line,
            open.of,
            open.tally.counted,
            open.deadline.0,
            (open.rest, open.default)
        ),
        (
            id("message-1"),
            seat("agent", "ana"),
            principal("ana"),
            ClosingRule::All,
            Of::Ask(Asked {
                expected: vec![seat("agent", "cy"), seat("agent", "di")],
                escalation: vec![bo.clone()],
                parent: None,
            }),
            Counted::Answers(Vec::new()),
            50 + 14 * 24 * 60 * 60,
            (Rest::Cancel, SetDefault::Proceed)
        )
    );
    assert_eq!(
        verdict.heads,
        vec![Served {
            seat: bo,
            word: Item::Ask,
            fact: id("set-1"),
        }]
    );
    assert_eq!(
        verdict.receipt,
        Some(Receipt {
            refers: Referred::One(id("set-1")),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
}

/// An ask names its reads in its first half, and the turn its registration has open once its
/// chain is known.
///
/// Scenario: in a space of the agents ana, bo, cy and di, the rounds of ana's ask of `agent/bo`,
/// expecting `agent/cy`, under the line `one` (§8.1; the kernel's two halves).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`,
///   `Revision`, the `Role` of `agent/bo` and of `agent/cy` (one question of the one role `agent`),
///   `Rules`, and `Made` and `Made`, then `OpenTurn`.
#[test]
fn an_ask_names_its_reads_in_its_first_half() {
    let world = World::new(&AGENTS, &[]);

    let rounds = world.rounds(
        "ana",
        Some(seat("agent", "ana")),
        stated(asking(
            &seat("agent", "bo"),
            &members(&["cy"]),
            ClosingRule::One,
        )),
    );

    assert_eq!(
        kinds(&rounds),
        vec![
            "Principal",
            "Entry",
            "Chain Role Holders Revision Rules Made Made",
            "OpenTurn",
        ]
    );
}

/// An ask's checks come in §8.1's order: its seat, then its lookups (every member that is no seat
/// before any role), then a seat named twice, then its line, and its budget last.
///
/// Scenario: in a space of the agents ana, bo, cy and di, asks of `agent/bo`, a table of cases,
/// each with what it is refused for (§4.7; §8.1, "Which refusal"): made as `agent/bo`, which ana
/// does not attend, and expecting `bo`, a name that is no seat; expecting `agnt/cy`, whose role is
/// not declared, and `bo`; expecting `agnt/cy` alone; to `agnt/bo`; expecting `agent/cy` twice
/// under `k_of_n(3)`; expecting `agent/cy`, with `agent/cy` as its escalation; expecting `agent/cy`
/// and `agent/di` under `k_of_n(3)` with a budget; the same under `k_of_n(0)`; and expecting
/// `agent/cy` under `all` with a budget.
///
/// Expected behavior:
/// - the ask not attended is refused `not_holder`;
/// - a member that is no seat is refused `undeclared` with no nearest value, before a member whose
///   role is not declared;
/// - a member, or the seat it is to, whose role is not declared is refused `undeclared`, with
///   `agent` as the nearest;
/// - a seat named twice, in its expected set or across it and its escalation, is refused
///   `selection_repeats`, naming `agent/cy`, before its line;
/// - a line above the expected set is refused `line_past_copies`, and one below one
///   `line_below_one`, each before its budget;
/// - a budget is refused `budget_without_task`.
#[test]
fn an_ask_s_checks_come_in_the_text_s_order() {
    for (as_point, ask, refused) in ordered() {
        let mut world = World::new(&AGENTS, &[]);
        let said = format!("as {as_point}: {ask:?}");

        let came = world.act("ana", Some(seat("agent", as_point)), stated(ask));

        assert_eq!(came, Ok(Err(refused)), "{said}");
    }
}

/// The cases of [`an_ask_s_checks_come_in_the_text_s_order`]: the agent's seat ana makes each ask
/// as, the ask, and what it is refused for.
fn ordered() -> Vec<(&'static str, Ask, Refusal)> {
    let bo = seat("agent", "bo");
    let agnt = Member::Seat(seat("agnt", "cy"));
    let bo_named = Member::Name(name("bo"));
    let budgeted = |mut ask: Ask| {
        ask.budget = vec![(Meter(name("money")), Amount(1))];
        ask
    };
    let mut escalated = asking(&bo, &members(&["cy"]), ClosingRule::KOfN(3));
    escalated.escalation = members(&["cy"]);
    vec![
        (
            "bo",
            asking(&bo, std::slice::from_ref(&bo_named), ClosingRule::One),
            refusal("not_holder"),
        ),
        (
            "ana",
            asking(&bo, &[agnt.clone(), bo_named], ClosingRule::One),
            undeclared(&[]),
        ),
        (
            "ana",
            asking(&bo, &[agnt], ClosingRule::One),
            undeclared(&["agent"]),
        ),
        (
            "ana",
            asking(&seat("agnt", "bo"), &members(&["cy"]), ClosingRule::One),
            undeclared(&["agent"]),
        ),
        (
            "ana",
            asking(&bo, &members(&["cy", "cy"]), ClosingRule::KOfN(3)),
            twice(seat("agent", "cy")),
        ),
        ("ana", escalated, twice(seat("agent", "cy"))),
        (
            "ana",
            budgeted(asking(&bo, &members(&["cy", "di"]), ClosingRule::KOfN(3))),
            refusal("line_past_copies"),
        ),
        (
            "ana",
            budgeted(asking(&bo, &members(&["cy", "di"]), ClosingRule::KOfN(0))),
            refusal("line_below_one"),
        ),
        (
            "ana",
            budgeted(asking(&bo, &members(&["cy"]), ClosingRule::All)),
            refusal("budget_without_task"),
        ),
    ]
}

/// An ask's line is held to its expected set alone: over one member it may state one, and its
/// number may reach the expected set.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana asks `agent/bo`, a table of cases:
/// expecting `agent/cy` alone under `one`; and under `k_of_n(1)`; and expecting `agent/cy` and
/// `agent/di` under `k_of_n(2)` (§4.7: "an ask's line is held to its expected set alone, so an ask
/// of one member may state one").
///
/// Expected behavior:
/// - each is admitted.
#[test]
fn an_ask_s_line_is_held_to_its_expected_set_alone() {
    let cases = [
        (vec!["cy"], ClosingRule::One),
        (vec!["cy"], ClosingRule::KOfN(1)),
        (vec!["cy", "di"], ClosingRule::KOfN(2)),
    ];
    for (points, line) in cases {
        let mut world = World::new(&AGENTS, &[]);

        let came = by(
            &mut world,
            "ana",
            stated(asking(&seat("agent", "bo"), &members(&points), line)),
        );

        assert!(matches!(came, Ok(Ok(_))), "{points:?} {line:?}: {came:?}");
    }
}

/// An ask that a gating rule or a capacity would decide stops as not built.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana asks `agent/bo`, expecting
/// `agent/cy` under `one`: with a clause of the charter that gates an ask on an approval; and in
/// the capacity of a hold (§5; §2).
///
/// Expected behavior:
/// - with the gating clause, it stops on an ask that a rule gates;
/// - in a capacity, it stops on an act in a capacity it names.
#[test]
fn an_ask_that_a_gate_or_a_capacity_would_decide_stops_as_not_built() {
    let ask = || {
        stated(asking(
            &seat("agent", "bo"),
            &members(&["cy"]),
            ClosingRule::One,
        ))
    };
    let gating = Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(Vec::new())),
    };
    let mut held = World::new(&AGENTS, &[]);
    let mut capacity = made("ana", Some(seat("agent", "ana")), "act-9", ask());
    capacity.capacity = Some(Capacity::Hold(id("hold-1")));

    let mut charter = World::new(&AGENTS, &[]);
    charter.charter = vec![gating];
    let gated = by(&mut charter, "ana", ask());
    let in_capacity = held.decided(&capacity);

    assert_eq!(
        gated,
        Err(NotBuilt(
            "an ask that a rule gates, which waits as a gated act"
        ))
    );
    assert_eq!(
        in_capacity,
        Err(NotBuilt(
            "an act in a capacity it names, on a task or a turn"
        ))
    );
}

/// A message about an ask, or about its message, from a seat that does not see it is refused as
/// one about no fact; from a seat that sees it, it opens a task of its own.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana asks `agent/bo`, expecting `agent/cy`,
/// with the escalation `agent/di` (§4.3, §4.7, §8.1, "Whose before what"). cy and di each say about
/// `set-1` to `agent/ana`; bo and di each say about `message-1`, the ask's message, to `agent/ana`.
///
/// Expected behavior:
/// - cy's, as a member seat of the expected set, and bo's, as the seat the message is to, are
///   admitted, each opening a task of its own;
/// - di's two, from a seat of the escalation, which is put to nobody yet, are refused
///   `no_such_fact`.
#[test]
fn a_message_about_an_ask_or_its_message_from_a_seat_that_does_not_see_it_is_refused_as_about_no_fact()
 {
    let mut world = World::new(&AGENTS, &[]);
    let mut ask = asking(&seat("agent", "bo"), &members(&["cy"]), ClosingRule::One);
    ask.escalation = members(&["di"]);
    world.must("ana", Some(seat("agent", "ana")), stated(ask));
    let mut about = |who: &str, fact: &str| {
        let send = Send {
            about: Some(Topic::Fact(id(fact))),
            ..send(&seat("agent", "ana"), Vec::new())
        };
        by(&mut world, who, Stated::Send(send))
    };

    let seen = [about("cy", "set-1"), about("bo", "message-1")];
    let unseen = [about("di", "set-1"), about("di", "message-1")];

    for came in &seen {
        let Ok(Ok(verdict)) = came else {
            panic!("not admitted: {came:?}");
        };
        assert_eq!(
            verdict.receipt.as_ref().and_then(|receipt| receipt.outcome),
            Some(Outcome::Admitted)
        );
    }
    for came in unseen {
        assert_eq!(came, Ok(Err(refusal("no_such_fact"))));
    }
}
