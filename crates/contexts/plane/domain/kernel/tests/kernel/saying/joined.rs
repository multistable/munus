// SPDX-License-Identifier: Apache-2.0
//! Joining (§4.3), decided by admission: a message about a task joins it by the task's two seats or
//! opens a task of its own, what a joined message meets and what it does not, and the lookups it
//! makes first. In `held`, a send that says which kind of fact it is about, or that it may only join.

mod held;

use munus_kernel::acts::{Answering, Canceling, Stated, Taking};
use munus_kernel::saying::ending;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::{Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Missing, NotBuilt};
use munus_kernel::shape::ledger::{Amount, Digest, Fact, Id, Meter, Name, Outcome};
use munus_kernel::shape::machine::{Receipt, Referred};
use munus_kernel::shape::parties::{Author, Capacity};
use munus_kernel::shape::rules::{Clause, Effect, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::saying::Message;
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::task::{Custodian, Task};
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, bare, by, one, refusal, send, sent, words};
use crate::saying::world::{Came, World};
use crate::talk::{line, lined, name, per, scope, seat};

/// A message of `x` to `to` about the fact `about`.
pub fn about(to: &Seat, about: &str) -> Send {
    Send {
        about: Some(Topic::Fact(Id(about.to_owned()))),
        ..send(to, Vec::new())
    }
}

/// The message `id` the world holds.
pub fn message(world: &World, id: &str) -> Message {
    match world.state.facts.get(&Id(id.to_owned())) {
        Some(Fact::Message(found)) => found.clone(),
        other => panic!("no message {id}: {other:?}"),
    }
}

/// The receipt and the effects of the act's own entry, where it was admitted.
fn landed(came: &Came) -> (Option<Receipt>, Vec<Id>) {
    let verdict = came.clone().expect("built").expect("admitted");
    let entry = verdict.act.as_ref().expect("its own entry");
    let effects = entry
        .effects
        .iter()
        .map(|effect| effect.fact.clone())
        .collect();
    (verdict.receipt, effects)
}

/// A space in which ana, who also attends `agent/ana2`, sent `x` to bo.
fn two_seats() -> World {
    let mut world = World::new(&AGENTS, &[]);
    let take = Take {
        seat: seat("agent", "ana2"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );
    world
}

/// A message about a task said by one of the task's two seats to the other joins it.
///
/// Scenario: ana sends `x` to bo (§4.3). bo, as `agent/bo`, says about the task to `agent/ana`;
/// ana, as `agent/ana`, says about it to `agent/bo`.
///
/// Expected behavior:
/// - bo's message lands its take first, then `send` stating `about` and naming the task alone; its
///   receipt is its message, `message-2`, with no outcome, served to `agent/ana` as `joined`;
/// - the task is then bo's, `working`, and bo's message is the one act on it kept for its turns;
/// - ana's message as `agent/ana` joins too: its `send` states `about`, names the task alone, and
///   `message-3` is served to `agent/bo` as `joined`;
/// - the task holds the two messages that joined it, in order.
#[test]
fn a_message_about_a_task_said_by_one_of_its_two_seats_to_the_other_joins_it() {
    let mut world = two_seats();

    let bo = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    let ana = by(
        &mut world,
        "ana",
        Stated::Send(about(&seat("agent", "bo"), "task-1")),
    );

    assert_eq!(
        words(&bo),
        [
            (Act::Take, vec![bare("bo")]),
            (Act::Send, vec![bare("about")])
        ]
    );
    let receipt = Receipt {
        refers: Referred::Message(Id("message-2".to_owned())),
        outcome: None,
        wake: None,
        incarnation: None,
    };
    assert_eq!(landed(&bo), (Some(receipt), vec![one()]));
    let joined = |to: &str, id: &str| Served {
        seat: seat("agent", to),
        word: Item::Joined,
        fact: Id(id.to_owned()),
    };
    assert!(world.state.heads[&seat("agent", "ana")].contains(&joined("ana", "message-2")));
    let found = world.task(&one()).expect("the task");
    assert_eq!(task::position(found), task::Position::Working);
    assert!(matches!(
        task::custody(found).map(|held| &held.custodian),
        Some(Custodian::Runtime(runtime)) if runtime.principal.0 .0 == "bo"
    ));
    let sent_as = bo.clone().unwrap().unwrap().act.unwrap().revision;
    let acts: Vec<_> = task::history(found)
        .acts
        .iter()
        .map(|acted| acted.revision)
        .collect();
    assert_eq!(acts, [sent_as]);
    assert_eq!(words(&ana), [(Act::Send, vec![bare("about")])]);
    assert_eq!(landed(&ana).1, [one()]);
    assert!(world.state.heads[&seat("agent", "bo")].contains(&joined("bo", "message-3")));
    let found = world.task(&one()).expect("the task");
    assert_eq!(
        task::history(found).joined,
        [Id("message-2".to_owned()), Id("message-3".to_owned())]
    );
}

/// The answer that ended a task is the joined message of the kind `answer`, where an answer ended
/// it, and no message where anything else did, whatever joined the task before.
///
/// Scenario: three spaces in each of which ana sent `x` to bo, bo said about the task to ana, and
/// ana about it to bo, so that two messages joined it (§4.3). bo answers the first task, then
/// answers it again, late; he reports the second complete; ana cancels the third (§4.5).
///
/// Expected behavior:
/// - before its end, no joined message answers the first task;
/// - the first task's answer is the third that joined it, `message-4`, and neither message that
///   joined it before, nor the message it is the copy of; the late answer joins nothing;
/// - of the second and the third no message is the answer, though two joined each;
/// - the answer of the first task is no answer of the third.
#[test]
fn the_answer_that_ended_a_task_is_the_one_of_its_kind_and_none_where_another_act_ended_it() {
    let talked = || {
        let mut world = two_seats();
        let said = |to| Stated::Send(about(&seat("agent", to), "task-1"));
        world.must("bo", Some(seat("agent", "bo")), said("ana"));
        world.must("ana", Some(seat("agent", "ana")), said("bo"));
        world
    };
    let ids = |ids: &[&str]| -> Vec<Id> { ids.iter().map(|id| Id((*id).to_owned())).collect() };
    let answering = |world: &World| -> Vec<Id> {
        let found = world.task(&one()).expect("the task");
        ids(&["message-1"])
            .iter()
            .chain(&task::history(found).joined)
            .filter(|id| ending::answers(&message(world, &id.0), found))
            .cloned()
            .collect()
    };
    let completed = Stated::Report(Report {
        task: one(),
        completion: true,
    });
    let (mut answered, mut reported, mut canceled) = (talked(), talked(), talked());

    let open = answering(&answered);
    by(&mut answered, "bo", Stated::Answer(Answering::Task(one())))
        .expect("built")
        .expect("admitted");
    by(&mut answered, "bo", Stated::Answer(Answering::Task(one())))
        .expect("built")
        .expect("recorded late");
    by(&mut reported, "bo", completed)
        .expect("built")
        .expect("admitted");
    by(&mut canceled, "ana", Stated::Cancel(Canceling::Task(one())))
        .expect("built")
        .expect("admitted");

    let joined = |world: &World| {
        task::history(world.task(&one()).expect("the task"))
            .joined
            .clone()
    };
    assert_eq!(open, Vec::<Id>::new());
    assert_eq!(
        joined(&answered),
        ids(&["message-2", "message-3", "message-4"])
    );
    assert_eq!(answering(&answered), ids(&["message-4"]));
    for other in [&reported, &canceled] {
        assert_eq!(joined(other), ids(&["message-2", "message-3"]));
        assert_eq!(answering(other), Vec::<Id>::new());
    }
    let canceled = canceled.task(&one()).expect("the task");
    assert!(!ending::answers(&message(&answered, "message-4"), canceled));
}

/// A message about a task from one of its two seats to a third party opens a task of its own; one
/// from a seat that does not see the task is refused as about no fact, never by principal: the
/// sender's principal at another of its seats sees nothing of it.
///
/// Scenario: ana, who also attends `agent/ana2`, sends `x` to bo (§4.3, §2, §8.1). Four messages
/// about the task: ana as `agent/ana` to `agent/cy`, bo to `agent/cy`, ana as `agent/ana2` to
/// `agent/bo`, and cy to `agent/bo`.
///
/// Expected behavior:
/// - the first two each open a task of their own, admitted, each message about the task and in its
///   thread;
/// - the last two are refused `no_such_fact`;
/// - the task holds no message joined.
#[test]
fn a_message_about_a_task_to_a_third_party_opens_a_task_of_its_own_and_one_from_a_seat_that_does_not_see_it_is_refused()
 {
    let mut world = two_seats();
    let mut said = |who: &str, at: &str, to: &str| {
        world.act(
            who,
            Some(seat("agent", at)),
            Stated::Send(about(&seat("agent", to), "task-1")),
        )
    };

    let seen: Vec<Came> = vec![said("ana", "ana", "cy"), said("bo", "bo", "cy")];
    let unseen: Vec<Came> = vec![said("ana", "ana2", "bo"), said("cy", "cy", "bo")];

    let mut opened = Vec::new();
    for came in &seen {
        let (receipt, _) = landed(came);
        let receipt = receipt.expect("a receipt");
        assert_eq!(receipt.outcome, Some(Outcome::Admitted));
        let Referred::One(refers) = &receipt.refers else {
            panic!("one task: {:?}", receipt.refers);
        };
        opened.push(refers.clone());
        let owed = world.task(refers).expect("its own task");
        let said = message(&world, &task::message(owed).0);
        assert_eq!(said.thread, name("task-1"));
        assert_eq!(said.envelope.about.map(|about| about.fact), Some(one()));
    }
    opened.sort();
    opened.dedup();
    assert_eq!(opened.len(), 2);
    assert!(!opened.contains(&one()));
    for came in &unseen {
        assert_eq!(came, &Ok(Err(refusal("no_such_fact"))));
    }
    let found = world.task(&one()).expect("the task");
    assert_eq!(task::history(found).joined, Vec::<Id>::new());
}

/// A joined message needs no turn, meets neither the repeats guard nor the caps nor the guard on
/// hops, and carries no budget; it counts against the rate, and a rule that gates it stops it as
/// not built.
///
/// Scenario: ana sends `x` to bo, who takes it and pulls a turn that fetches it (§4.3, §6.7, §10,
/// §1.5, §5). With lines on the guard on hops and the caps beside the repeats guard, bo says the
/// same words about the task to `agent/ana` twice, naming no turn, and then once with a budget of
/// 1 on `money`. With the rate's line at 2 an hour, bo says about it again; and with no line but a
/// charter's clause in force that gates a send on an approval, again.
///
/// Expected behavior:
/// - both messages are admitted, each joining the task;
/// - the one with a budget is refused `budget_without_task`;
/// - under the rate's line of 2 the third message is refused `rate`, under the guard `rate`: the
///   two joined messages counted, and the refused one did not;
/// - under the clause that gates it, it stops as not built.
#[test]
fn a_joined_message_needs_no_turn_meets_no_repeats_cap_or_hops_and_carries_no_budget() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Take(Taking::Task(one())),
    );
    world.pull("bo", &seat("agent", "bo"), "u", &[&one()]);
    world.lines = ["hops", "unattended", "gated", "share"].map(line).to_vec();

    let first = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    let again = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    let budgeted = Send {
        budget: vec![(Meter(name("money")), Amount(1))],
        ..about(&seat("agent", "ana"), "task-1")
    };
    let with_budget = by(&mut world, "bo", Stated::Send(budgeted));
    world.lines = vec![lined("rate", per(2, 3_600))];
    let rated = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    world.lines = Vec::new();
    world.charter = vec![Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(Vec::new())),
    }];
    let gated = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );

    for came in [&first, &again] {
        assert_eq!(words(came), [(Act::Send, vec![bare("about")])]);
    }
    assert_eq!(with_budget, Ok(Err(refusal("budget_without_task"))));
    assert_eq!(
        rated,
        Ok(Err(crate::send::messages::past(
            "rate",
            (2, 3_600),
            Some(3_600)
        )))
    );
    assert_eq!(gated, Err(NotBuilt("a joined message that a rule gates")));
}

/// A message about a fact is no repeat of the same words about nothing, nor about another fact.
///
/// Scenario: ana sends `x` to bo; bo sends `x` to cy; then bo says `x` to cy about ana's task, a
/// third party of which cy is (§4.3, §6.7).
///
/// Expected behavior:
/// - bo's message about the task opens a task of its own, though bo's `x` to cy is still
///   unattended.
#[test]
fn a_message_about_a_fact_is_no_repeat_of_the_same_words_about_nothing() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "bo",
        Some(seat("agent", "bo")),
        Stated::Send(send(&seat("agent", "cy"), Vec::new())),
    );

    let came = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "cy"), "task-1")),
    );

    assert_eq!(
        landed(&came).0.and_then(|receipt| receipt.outcome),
        Some(Outcome::Admitted)
    );
}

/// A holder's message about a task that nobody holds lands its take first; another holder's,
/// while one holds the task, joins it and waits, taking nothing on.
///
/// Scenario: ana sends `x` to `review/space`, which bo and cy hold by bindings of their agent's
/// seats (§4.3, §4.4, §8.4, rule 3). cy says about the task to `agent/ana`; then bo does.
///
/// Expected behavior:
/// - cy's lands its take in the capacity of `review/space`, then `send` stating `about` in no
///   capacity, and is work under cy's binding of `review/space` (§3.2); the task is cy's,
///   `working`;
/// - bo's records its `send` alone, is no work, and is served to `agent/ana` as `joined`;
/// - the task stays cy's as it was, with the two messages joined.
#[test]
fn a_holder_s_message_lands_the_take_first_and_another_holder_s_joins_and_waits() {
    let mut world = World::new(&AGENTS, &["bo", "cy"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );

    let cy = by(
        &mut world,
        "cy",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );
    let held = world.task(&one()).cloned().expect("the task");
    let bo = by(
        &mut world,
        "bo",
        Stated::Send(about(&seat("agent", "ana"), "task-1")),
    );

    let capacities: Vec<Option<Capacity>> = cy
        .clone()
        .expect("built")
        .expect("admitted")
        .entries()
        .map(|entry| match &entry.author {
            Author::Principal { capacity, .. } => capacity.clone(),
            Author::Owner(_) | Author::Plane(_) => None,
        })
        .collect();
    assert_eq!(
        capacities,
        [Some(Capacity::Seat(seat("review", "space"))), None]
    );
    let worked = |came: &Came| came.clone().expect("built").expect("admitted").worked;
    assert_eq!(
        worked(&cy).map(|work| work.hold),
        Some(Id("hold-6".to_owned()))
    );
    assert_eq!(worked(&bo), None);
    assert_eq!(task::position(&held), task::Position::Working);
    assert!(matches!(
        task::custody(&held).map(|custody| &custody.custodian),
        Some(Custodian::Seat { principal, .. }) if principal.0 .0 == "cy"
    ));
    assert_eq!(words(&bo), [(Act::Send, vec![bare("about")])]);
    let served = Served {
        seat: seat("agent", "ana"),
        word: Item::Joined,
        fact: Id("message-3".to_owned()),
    };
    assert!(world.state.heads[&seat("agent", "ana")].contains(&served));
    let found = world.task(&one()).expect("the task");
    assert_eq!(task::custody(found), task::custody(&held));
    assert_eq!(task::position(found), task::Position::Working);
    assert_eq!(task::history(found).joined.len(), 2);
}

/// A message about a task that has ended opens a task of its own, in the task's thread.
///
/// Scenario: ana sends `x` to bo, and cancels it; then ana says about it to `agent/bo` (§4.3).
///
/// Expected behavior:
/// - the message opens `task-2`, served to `agent/bo` as `task`, its message about the ended
///   task, in its thread;
/// - the ended task holds no message joined.
#[test]
fn a_message_about_a_task_that_has_ended_opens_a_task_of_its_own_in_its_thread() {
    let mut world = sent(&seat("agent", "bo"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Cancel(Canceling::Task(one())),
    );

    by(
        &mut world,
        "ana",
        Stated::Send(about(&seat("agent", "bo"), "task-1")),
    )
    .unwrap()
    .unwrap();

    let opened = Id("task-2".to_owned());
    let served = Served {
        seat: seat("agent", "bo"),
        word: Item::Task,
        fact: opened.clone(),
    };
    assert!(world.state.heads[&seat("agent", "bo")].contains(&served));
    let owed = world.task(&opened).expect("its own task");
    let said = message(&world, &task::message(owed).0);
    assert_eq!(said.thread, name("task-1"));
    assert_eq!(said.envelope.about.map(|about| about.fact), Some(one()));
    let ended = world.task(&one()).expect("the ended task");
    assert!(matches!(ended, Task::Closed(_)));
    assert_eq!(task::history(ended).joined, Vec::<Id>::new());
}

/// A message about no fact is refused `no_such_fact`, after its address is looked up; one about a
/// message opens a task of its own; one about a hold stops as not built, having met a fact that
/// no message is about.
///
/// Scenario: ana sends `x` to bo (§4.3, §8.1). ana says about `task-9`, which no fact has, first to
/// `nobody/x`, a seat of no declared role, then to `agent/bo`; then `y` about `message-1`, the
/// message it sent; then about `hold-1`, its own registration.
///
/// Expected behavior:
/// - the first is refused `undeclared`, its address looked up before the fact;
/// - the second is refused `no_such_fact`;
/// - the one about the message opens a task of its own, its message about `message-1`;
/// - the one about the hold stops as not built, its lookup having met a fact that is no task, set
///   or message.
#[test]
fn a_message_about_no_fact_is_refused_after_its_address_and_one_about_a_hold_is_not_built() {
    let mut world = sent(&seat("agent", "bo"));

    let undeclared = by(
        &mut world,
        "ana",
        Stated::Send(about(&seat("nobody", "x"), "task-9")),
    );
    let missed = by(
        &mut world,
        "ana",
        Stated::Send(about(&seat("agent", "bo"), "task-9")),
    );
    let on_message = by(
        &mut world,
        "ana",
        Stated::Send(Send {
            content: Digest("y".to_owned()),
            ..about(&seat("agent", "bo"), "message-1")
        }),
    );
    let on_hold = by(
        &mut world,
        "ana",
        Stated::Send(about(&seat("agent", "bo"), "hold-1")),
    );

    assert!(
        matches!(&undeclared, Ok(Err(refused)) if refused.code == Name("undeclared".to_owned()))
    );
    assert_eq!(missed, Ok(Err(refusal("no_such_fact"))));
    let Referred::One(opened) = landed(&on_message).0.expect("a receipt").refers else {
        panic!("one task");
    };
    let owed = world.task(&opened).expect("its own task");
    assert_eq!(
        message(&world, &task::message(owed).0)
            .envelope
            .about
            .map(|about| about.fact),
        Some(Id("message-1".to_owned()))
    );
    assert_eq!(
        on_hold,
        Err(NotBuilt(
            "a message about a fact that is no task, set or message"
        ))
    );
    assert_eq!(
        world.missed(
            "ana",
            Some(seat("agent", "ana")),
            Stated::Send(about(&seat("agent", "bo"), "hold-1"))
        ),
        Some(Missing::Thread)
    );
}
