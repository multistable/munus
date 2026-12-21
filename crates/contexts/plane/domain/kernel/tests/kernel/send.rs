// SPDX-License-Identifier: Apache-2.0
//! A `send` to one seat, decided by admission (§8.1): its rounds, its verdict, its refusals,
//! and each check it meets that is not built; its budget, its copies (§4.7), a send to a
//! selection (§4.7), a plan (§5), and an ask, beside a send among the acts that begin (§4.7, §7).

use munus_kernel::acts::Stated;
use munus_kernel::admit::Admit;
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::shape::ask::{Answers, NotBuilt, Verdict, kind};
use munus_kernel::shape::envelope::{Declared, End, Said};
use munus_kernel::shape::ledger::{
    Digest, Effect, Entry, Fact, Generation, Grouped, Id, Measure, Outcome, Revision, Signal, Time,
};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::parties::{Author, Party};
use munus_kernel::shape::seats::{Breaks, Lease};
use munus_kernel::shape::task::Task;
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{
    agent, converse, kinds, line, made, name, principal, refusal, refused_whole, seat, sending,
};

pub(crate) mod ask;
mod budget;
mod caps;
mod copies;
pub(crate) mod hops;
pub(crate) mod messages;
mod plan;
pub(crate) mod selection;
mod sight;
pub(crate) mod wakes;

/// ana's send to bo, under the id `s1`.
pub fn send() -> munus_kernel::acts::Made {
    made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        Stated::Send(Send {
            to: Addressed::Seat(seat("agent", "bo")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
    )
}

/// A send to one seat is admitted in four rounds, and opens a message and its task, served
/// to the address's head.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to `agent/bo` at time 0 under no turn
/// (§10), in a world whose rules in force are the repeats guard alone, where nothing she
/// said counts in her group of it, bo's registration has no door, and the answers are read
/// at revision 5.
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   `Measure`, `Holders`, `Revision`, `Made` and `Made`, then `OpenTurn`, `Door`, `Card` and
///   `Keyed`;
/// - its entry is admitted at revision 6, by ana as `agent/ana`, a `send` stating `agent/bo`,
///   whose effects are `message-1` and `task-1`;
/// - it makes the message `message-1` to bo, and the task `task-1` waiting at bo, whose
///   deadline is fourteen days from time 0;
/// - it serves `task-1` to bo's head as a `task`, and its receipt is `task-1`, admitted.
#[test]
fn a_send_to_one_seat_is_admitted_in_four_rounds_and_opens_a_message_and_its_task() {
    let (verdict, rounds) = converse::<Admit>(&send(), &sending(vec![line("repeats")], 0));

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Holders Revision Made Made",
            "OpenTurn Door Card Keyed"
        ]
    );
    assert_eq!(
        verdict.act,
        Ok(Entry {
            generation: Generation(1),
            revision: Revision(6),
            time: Time(0),
            author: Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            act: munus_kernel::shape::act::Act::Send,
            declared: Declared {
                said: vec![Said::Seat(seat("agent", "bo"))],
                ..Declared::default()
            },
            id: Id("s1".to_owned()),
            digest: Digest("s1's".to_owned()),
            outcome: Outcome::Admitted,
            effects: vec![
                Effect::from(Id("message-1".to_owned())),
                Effect::from(Id("task-1".to_owned()))
            ],
        })
    );
    let [Fact::Message(message), Fact::Task(Task::Waiting(task))] = verdict.facts.as_slice() else {
        panic!("{:?}", verdict.facts);
    };
    assert_eq!(
        (
            message.id.0.as_str(),
            task.id.0.as_str(),
            &task.to,
            &task.message
        ),
        ("message-1", "task-1", &seat("agent", "bo"), &message.id)
    );
    assert_eq!(
        task.envelope.lifetime.ends,
        [End::Deadline(Time(1_209_600))]
    );
    assert_eq!(
        (verdict.heads, verdict.receipt),
        (
            vec![Served {
                seat: seat("agent", "bo"),
                word: Item::Task,
                fact: Id("task-1".to_owned()),
            }],
            Some(Receipt {
                refers: Referred::One(Id("task-1".to_owned())),
                outcome: Some(Outcome::Admitted),
                wake: None,
                incarnation: None,
            })
        )
    );
}

/// A message said again while the first counts for the repeats guard is refused, under the
/// guard's name.
///
/// Scenario: ana's send of `x` to bo, as above, in a world where one message from her seat to
/// bo, with the same content's digest and about nothing, already counts in her group of the
/// repeats guard (§6.7).
///
/// Expected behavior:
/// - it is refused `repeat`, under the rule `repeats`, naming `agent/bo`, the one address that
///   holds the first, of a count of 1;
/// - it makes no fact, serves nothing and answers no receipt.
#[test]
fn a_message_said_again_while_the_first_counts_is_refused_under_the_guard_s_name() {
    let (verdict, _) = converse::<Admit>(&send(), &sending(vec![line("repeats")], 1));

    let verdict = verdict.unwrap();
    assert_eq!(
        verdict.act,
        Err(Refusal {
            code: name("repeat"),
            rule: Some(name("repeats")),
            values: Values::Unattended {
                address: Box::new(seat("agent", "bo")),
                count: 1,
            },
        })
    );
    assert!(verdict.facts.is_empty() && verdict.heads.is_empty() && verdict.receipt.is_none());
}

/// A send made as a seat its principal does not attend, or as no seat, is refused
/// `not_holder`.
///
/// Scenario: two sends of `x` to bo in the world above: cy's, as `agent/ana`, which cy does
/// not attend; and ana's, naming no seat (§2).
///
/// Expected behavior:
/// - each is refused `not_holder`, with no rule;
/// - the one that names no seat is refused after two rounds, `Principal` and `Entry`, since
///   nothing else is needed to refuse it.
#[test]
fn a_send_as_a_seat_not_attended_or_as_none_is_refused_not_holder() {
    let world = sending(vec![line("repeats")], 0);
    let stated = send().stated;

    let (by_cy, _) = converse::<Admit>(
        &made("cy", Some(seat("agent", "ana")), "s1", stated.clone()),
        &world,
    );
    let (as_none, rounds) = converse::<Admit>(&made("ana", None, "s1", stated), &world);

    for verdict in [by_cy.unwrap(), as_none.unwrap()] {
        assert_eq!(refusal(&verdict), Some(("not_holder", None)));
    }
    assert_eq!(kinds(&rounds), ["Principal", "Entry"]);
}

/// Each check of §8.1 that a send to one seat meets and that is not built stops it as not
/// built, and never passes it.
///
/// Scenario: a table of ana's send of `x` to bo, each in the world above with one thing
/// changed: her agent's role states a lease that presence breaks after a silence, which the
/// model starts counting when its courier first looks; and the rules hold, beside repeats, a
/// clause that is none of the grammar's guards. What varies is that thing.
///
/// Expected behavior:
/// - each stops as not built, at the check it changed, in the specification's words, and
///   gives no verdict.
#[test]
fn each_check_a_send_meets_and_that_is_not_built_stops_it_and_never_passes_it() {
    for (world, act, why) in not_built() {
        let (decided, _) = converse::<Admit>(&act, &world);
        assert_eq!(decided.map(|_| ()), Err(NotBuilt(why)), "{why}");
    }
}

/// A send to a seat of a role not declared is refused `undeclared`, with the nearest names of the
/// roles that are.
///
/// Scenario: ana sends `x` to `nobody/bo`, where `nobody` is not declared and `agent` and
/// `nobodies` are (§3.1; §8.1, "Which refusal").
///
/// Expected behavior:
/// - it is refused `undeclared`, with no rule, naming the address `nobody/bo` and `nobodies` as
///   the nearest valid name.
#[test]
fn a_send_to_a_role_not_declared_is_refused_undeclared_with_the_nearest_names() {
    let (verdict, _) = converse::<Admit>(&to_nobody(), &with(nobody));

    assert_eq!(
        verdict.unwrap().act.err(),
        Some(Refusal {
            code: name("undeclared"),
            rule: None,
            values: Values::Missed {
                address: Box::new(seat("nobody", "bo")),
                nearest: vec![name("nobodies")],
            },
        })
    );
}

/// Each world and act of the table of sends that meet a check not built, with the check.
fn not_built() -> Vec<(Answers, munus_kernel::acts::Made, &'static str)> {
    let guard = |guard: &str| sending(vec![line("repeats"), line(guard)], 0);
    let mut leased = agent();
    leased.lease = Some(Lease {
        silence: Time(90),
        breaks: Breaks::Presence,
    });
    vec![
        (
            with(|world| {
                world.put::<kind::Role>(name("agent"), Some(leased.clone()));
                world.put::<kind::Signal>((Signal::Heartbeat, Id("ana's hold".to_owned())), None);
            }),
            send(),
            "a lease broken by presence, with a silence",
        ),
        (
            guard("a judged clause"),
            send(),
            "a rule that may match a send",
        ),
    ]
}

/// The world of [`sending`] with the repeats guard in force, changed by `change`.
fn with(change: impl FnOnce(&mut Answers)) -> Answers {
    let mut world = sending(vec![line("repeats")], 0);
    change(&mut world);
    world
}

/// The world above, where the role `nobody` is not declared, the roles `agent` and `nobodies`
/// are, and nothing is at its seat `bo`.
fn nobody(world: &mut Answers) {
    let to = seat("nobody", "bo");
    world.put::<kind::Role>(name("nobody"), None);
    world.put::<kind::Roles>((), vec![name("agent"), name("nobodies")]);
    world.put::<kind::Holders>(to.clone(), Vec::new());
    world.put::<kind::Measure>(
        (
            Measure {
                name: name("repeats"),
            },
            vec![
                Grouped::Party(Party::Seat(seat("agent", "ana"))),
                Grouped::Party(Party::Seat(to)),
                Grouped::Digest(Digest("x".to_owned())),
                Grouped::About(None),
            ],
            Time(0),
        ),
        0,
    );
}

/// ana's send to a seat of a role not declared.
fn to_nobody() -> munus_kernel::acts::Made {
    let mut act = send();
    act.stated = Stated::Send(Send {
        to: Addressed::Seat(seat("nobody", "bo")),
        content: Digest("x".to_owned()),
        deadline: None,
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    });
    act
}

/// A refused send's verdict carries nothing of its own.
///
/// Scenario: two of the sends above that admission refuses, with nothing falling due on their
/// way: ana's `x` to bo while one such message already counts for the repeats guard (§6.7), and
/// cy's, made as `agent/ana`, which cy does not attend (§2). What varies is the refusal (§1.1).
///
/// Expected behavior:
/// - each verdict is its refusal whole, `repeat` under `repeats`, naming `agent/bo` of a count
///   of 1, and `not_holder` under no rule: no entry, and no fact, budget, measure, head, receipt or
///   signal.
#[test]
fn a_refused_send_s_verdict_carries_nothing_of_its_own() {
    let cases = [
        (
            send(),
            sending(vec![line("repeats")], 1),
            Verdict {
                act: Err(Refusal {
                    code: name("repeat"),
                    rule: Some(name("repeats")),
                    values: Values::Unattended {
                        address: Box::new(seat("agent", "bo")),
                        count: 1,
                    },
                }),
                ..refused_whole("repeat", Some("repeats"))
            },
        ),
        (
            made("cy", Some(seat("agent", "ana")), "s1", send().stated),
            sending(vec![line("repeats")], 0),
            refused_whole("not_holder", None),
        ),
    ];

    for (act, world, whole) in cases {
        let (verdict, _) = converse::<Admit>(&act, &world);
        assert_eq!(verdict, Ok(whole));
    }
}
