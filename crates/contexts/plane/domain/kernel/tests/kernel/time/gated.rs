// SPDX-License-Identifier: Apache-2.0
//! A send that a rule gates (§5; §8.1, step 5): what its admission records, when it expires, and
//! which clause gates it. The kernel's send states no gate: an act waits because a rule says so.

use munus_kernel::admit::Admit;
use munus_kernel::rules::gate;
use munus_kernel::rules::guards::{self, Guard};
use munus_kernel::saying::send::Addressed;
use munus_kernel::shape::act::{Act, Waits};
use munus_kernel::shape::ask::{NotBuilt, Verdict, kind};
use munus_kernel::shape::envelope::{Declared, Said};
use munus_kernel::shape::ledger::{Digest, Entry, Fact, Generation, Id, Outcome, Revision, Time};
use munus_kernel::shape::machine::{Receipt, Referred};
use munus_kernel::shape::parties::Author;
use munus_kernel::shape::rules::RolloutState;
use munus_kernel::time::expiry;

use crate::send::messages::said;
use crate::talk::{converse, gated, kinds, line, name, principal, refusal, seat, sending};
use crate::time::waits::{gated_world, gating, send};

/// A send that a charter's clause gates is recorded gated, as a gated act that waits, and nothing
/// of it is in effect.
///
/// Scenario: ana sends `x` to bo, stating no deadline and no expiry, in the world where the rules
/// in force are the line of the repeats guard, which no message counts in, and the charter's clause
/// `two eyes`, which gates a send on an approval and names no witness; the plane makes `gated-1`
/// for a gated act (§5; §8.1, step 5; §9, clause 3).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then the send's reads, then those that its
///   chain and the rules let it name, the id of a gated act among them;
/// - its verdict is whole: its entry at revision 6, `gated`, stating its address and
///   `[waits, approval]` and naming `gated-1`; the gated act waiting from 0, expiring 24 hours
///   after its admission and opening at its pass a task whose deadline is fourteen days from it;
///   no message, no task, no head and no budget; the receipt `gated-1`, `gated`;
/// - it appends 1 to ana's group of the rate and of the burst, and 1 to the pair of `agent/ana`
///   and `agent/bo`: a message counts when its act is admitted, gated or not (§6.7).
#[test]
fn a_send_that_a_charter_s_clause_gates_waits_as_a_gated_act_and_nothing_of_it_is_in_effect() {
    let world = gated_world(vec![line("repeats"), gating(&[])]);

    let (decided, rounds) = converse::<Admit>(&send(), &world);

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Holders Revision Made Made",
            "Made OpenTurn Door Card Keyed",
        ]
    );
    let entry = Entry {
        generation: Generation(1),
        revision: Revision(6),
        time: Time(0),
        author: Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        },
        act: Act::Send,
        declared: Declared {
            said: vec![Said::Seat(seat("agent", "bo"))],
            fields: vec![(name("waits"), Said::Waits(Waits::Approval(Vec::new())))],
            budgets: Vec::new(),
        },
        id: Id("s1".to_owned()),
        digest: Digest("s1's".to_owned()),
        outcome: Outcome::Gated,
        effects: vec![Id("gated-1".to_owned()).into()],
    };
    assert_eq!(
        decided,
        Ok(Verdict {
            due: Vec::new(),
            landed: None,
            act: Ok(entry),
            follows: Vec::new(),
            facts: vec![Fact::Gated(gated("gated-1"))],
            measures: said("ana", 1, &[("agent/ana", "agent/bo")]),
            budgets: Vec::new(),
            heads: Vec::new(),
            turns: Vec::new(),
            receipt: Some(Receipt {
                refers: Referred::One(Id("gated-1".to_owned())),
                outcome: Some(Outcome::Gated),
                wake: None,
                incarnation: None,
            }),
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: false,
        })
    );
}

/// A send that the repeats guard refuses is refused, though a clause would gate it: the grammar's
/// checks come before a charter's line.
///
/// Scenario: ana sends `x` to bo where one message already counts in her group of the repeats
/// guard to bo, and the charter's clause `two eyes` gates a send on an approval (§6.7; §8.1, which
/// refusal: a charter's lines follow the grammar's, and an act is gated only where none refuses).
///
/// Expected behavior:
/// - it is refused `repeat`, under the rule `repeats`;
/// - it makes no fact.
#[test]
fn a_send_the_repeats_guard_refuses_is_refused_though_a_clause_would_gate_it() {
    let mut world = sending(vec![line("repeats"), gating(&[])], 1);
    world.put::<kind::Made>((name("gated act"), 1), Id("gated-1".to_owned()));

    let (decided, _) = converse::<Admit>(&send(), &world);
    let verdict = decided.unwrap();

    assert_eq!(refusal(&verdict), Some(("repeat", Some("repeats"))));
    assert_eq!(verdict.facts, Vec::new());
}

/// A gated send that states a deadline and an expiry opens at its pass a task with that deadline,
/// and expires when its author said.
///
/// Scenario: ana sends `x` to bo stating the deadline 500 and the expiry 90, where the charter's
/// clause `two eyes` gates it on an approval (§5: it expires at the time its author stated; §4.2: a
/// task's deadline is its sender's).
///
/// Expected behavior:
/// - the gated act waits, expiring at 90;
/// - what it opens at its pass is a task whose deadline is 500.
#[test]
fn a_gated_send_s_task_keeps_the_deadline_its_author_stated_and_it_expires_when_it_said() {
    let world = gated_world(vec![line("repeats"), gating(&[])]);
    let mut stating = send();
    if let munus_kernel::acts::Stated::Send(sent) = &mut stating.stated {
        sent.deadline = Some(Time(500));
        sent.expires = Some(Time(90));
    }

    let (decided, _) = converse::<Admit>(&stating, &world);

    let facts = decided.unwrap().facts;
    let [Fact::Gated(munus_kernel::shape::act::Gated::Waiting(waiting))] = facts.as_slice() else {
        panic!("no act waits: {facts:?}");
    };
    let munus_kernel::shape::act::Opens::Send(opens) = &waiting.opens else {
        panic!("the act opens no send: {waiting:?}");
    };
    assert_eq!(waiting.expires, Time(90));
    assert_eq!(opens.deadline, Time(500));
}

/// A send that a clause gates draws its budget at its admission: past what is left above it, it is
/// refused, and within it the gated act holds what it drew.
///
/// Scenario: ana sent bo `x` giving its task `task-1` 10 on `money`; bo took it and pulled it in
/// its turn `u`; the charter's clause `two eyes` gates every send on an approval. bo sends `part`
/// to cy under `u`, first giving 11 on `money`, then 4 (§1.5: the draw is made in the step that
/// admits the send, gated or not; a gated send holds what it drew while it waits; §8.1: its budget
/// comes before a charter's line).
///
/// Expected behavior:
/// - giving 11 is refused `over_budget`, with 10 left;
/// - giving 4 is gated, and the gated act it waits as holds 4 on `money`, drawn on `task-1`;
/// - `task-1` then has 4 allotted under it.
#[test]
fn a_gated_send_draws_its_budget_at_its_admission_and_is_refused_past_what_is_left() {
    use munus_kernel::acts::{Stated, Taking};
    use munus_kernel::saying::parent::Said;
    use munus_kernel::shape::ledger::{Amount, Meter};
    use munus_kernel::shape::machine::{Refusal, Values};

    let bo = seat("agent", "bo");
    let money = || Meter(name("money"));
    let sent = |to: &str, content: &str, amount: i64, turn: Option<Said>| {
        Stated::Send(munus_kernel::saying::send::Send {
            to: Addressed::Seat(seat("agent", to)),
            content: Digest(content.to_owned()),
            deadline: None,
            expires: None,
            budget: vec![(money(), Amount(amount))],
            turn,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        })
    };
    let mut world = crate::saying::world::World::new(&["ana", "bo", "cy"], &[]);
    world.must("ana", Some(seat("agent", "ana")), sent("bo", "x", 10, None));
    world.must(
        "bo",
        Some(bo.clone()),
        Stated::Take(Taking::Task(Id("task-1".to_owned()))),
    );
    world.pull("bo", &bo, "u", &[&Id("task-1".to_owned())]);
    world.charter = vec![gating(&[])];

    let past = world.act(
        "bo",
        Some(bo.clone()),
        sent("cy", "part", 11, Some(Said::Turn(name("u")))),
    );
    let within = world.must(
        "bo",
        Some(bo),
        sent("cy", "part", 4, Some(Said::Turn(name("u")))),
    );

    assert_eq!(
        past,
        Ok(Err(Refusal {
            code: name("over_budget"),
            rule: None,
            values: Values::Left(Amount(10)),
        }))
    );
    assert_eq!(within.act.map(|entry| entry.outcome), Ok(Outcome::Gated));
    let held = world
        .state
        .budgets
        .get(&(Id("gated-act-1".to_owned()), money()))
        .cloned();
    assert_eq!(
        held.map(|held| (held.budget.amount, held.budget.drawn_on, held.open)),
        Some((Amount(4), Some(Id("task-1".to_owned())), true))
    );
    let above = world
        .state
        .budgets
        .get(&(Id("task-1".to_owned()), money()))
        .cloned();
    assert_eq!(above.map(|above| above.allotted), Some(Amount(4)));
}

/// A gated act expires at the time its author stated, else at the deadline it stated for what it
/// would open, else 24 hours after its admission.
///
/// Scenario: a gated act admitted at 5, whose author stated in turn an expiry of 10 and a deadline
/// of 20, a deadline of 20 alone, and neither (§5).
///
/// Expected behavior:
/// - with both stated it expires at 10;
/// - with a deadline alone, at 20;
/// - with neither, at 86405, a day after its admission.
#[test]
fn a_gated_act_expires_when_its_author_said_else_at_its_deadline_else_a_day_on() {
    let admitted = Time(5);

    assert_eq!(
        expiry::expires(Some(Time(10)), Some(Time(20)), admitted),
        Time(10)
    );
    assert_eq!(expiry::expires(None, Some(Time(20)), admitted), Time(20));
    assert_eq!(expiry::expires(None, None, admitted), Time(86_405));
}

/// What a clause makes a send wait for: an approval by the witnesses a charter's clause in force
/// names, in the order of their names; a clause that gates is no guard; and what is not built stops.
///
/// Scenario: the clauses that may match a send, in turn: the grammar's line of repeats alone; with
/// the charter's clause `two eyes` naming cy and bo; with it in `log`; with a grammar's line that
/// gates; and with two clauses that gate (§5, §6.1, §6.5, §8.1).
///
/// Expected behavior:
/// - the line alone gates nothing, and the guard met is repeats;
/// - `two eyes` makes the send wait for an approval by bo and cy, in that order, and the guards met
///   leave it out;
/// - in `log` it stops as not built, as a rule that gates in a rollout state other than `enforce`;
/// - a line of the grammar that gates stops as not built, as of a layer other than the charter;
/// - two clauses that gate stop as not built, as a send that more than one rule gates.
#[test]
fn a_charter_s_clause_in_force_makes_a_send_wait_for_its_witnesses_and_no_other_clause_does() {
    let two_eyes = gating(&["cy", "bo"]);
    let mut logged = two_eyes.clone();
    logged.rollout = RolloutState::Log;
    let mut lined = line("repeats");
    lined.effect = gating(&[]).effect;

    assert_eq!(gate::waits(&[line("repeats")]), Ok(None));
    assert_eq!(guards::met(&[line("repeats")]), Ok(vec![Guard::Repeats]));
    assert_eq!(
        gate::waits(&[line("repeats"), two_eyes.clone()]),
        Ok(Some(Waits::Approval(vec![
            principal("bo"),
            principal("cy")
        ])))
    );
    assert_eq!(
        guards::met(&[line("repeats"), two_eyes.clone()]),
        Ok(vec![Guard::Repeats])
    );
    assert_eq!(
        gate::waits(&[logged]),
        Err(NotBuilt(
            "a rule that gates a send, in a rollout state other than `enforce`"
        ))
    );
    assert_eq!(
        gate::waits(&[lined]),
        Err(NotBuilt(
            "a rule that gates a send, of a layer other than the charter"
        ))
    );
    assert_eq!(
        gate::waits(&[two_eyes, gating(&[])]),
        Err(NotBuilt("a send that more than one rule gates"))
    );
}
