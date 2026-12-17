// SPDX-License-Identifier: Apache-2.0
//! The fixes of the refusals `not_custodian`, of an act of a task's holder, and `not_owed`, of a
//! `cancel`: their words, and what comes of an agent that gives the act up, as both say, in each
//! case the kernel gives the code in. Neither has a second branch: no read of its seat would tell
//! the agent which case it met, and the one thing safe in all of them is to do nothing more.

use kernel::acts::{Canceling, Stated};
use kernel::project::Thing;
use kernel::shape::ledger::{Id, Time};
use wire::{Reason, Refusal};

use super::{
    assert_in_hand, assert_live, at_a_held_seat, at_one_seat, his, ids, landed, lock, refused_as,
    release,
};
use crate::space::{agent, answer, declare, register, send, take};

/// The message, the causes and the fix of `not_custodian` are these words.
///
/// Scenario: the refusal `not_custodian` as the wire makes it, and its reason. The tests below give
/// the act up, as the fix says.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_not_custodian_are_these_words() {
    let refusal = Refusal::not_custodian();

    assert_eq!(
        (
            refusal.message(),
            Reason::NotCustodian.causes(),
            refusal.fix()
        ),
        (
            "The principal does not have the task in custody as the seat the act is made as.",
            "The task has ended, as by a `cancel` or its deadline. It was released, or the hold it was taken under ended, and another may have taken it since. Another principal took it, or the same principal as another seat. It is at a seat that the act's seat neither is nor holds. A `refuse` came before its take, at a seat that parties hold. A `send` that may only join it is made as neither of its two seats, the one that sent it and the one it is at, or to another seat than the other of the two. Or its id was mistyped, and names another's.",
            "Give the act up. Where it is a `send` that may only join a task, send it again only as one of that task's two seats, to the other.",
        )
    );
}

/// The message, the causes and the fix of `not_owed` are these words.
///
/// Scenario: the refusal `not_owed` as the wire makes it, and its reason. The tests below give the
/// act up, as the fix says.
///
/// Expected behavior:
/// - its message, its reason's causes and its fix are the texts below, whole.
#[test]
fn the_texts_of_not_owed_are_these_words() {
    let refusal = Refusal::not_owed();

    assert_eq!(
        (refusal.message(), Reason::NotOwed.causes(), refusal.fix()),
        (
            "The principal did not send the task that the act would cancel.",
            "The act is a `cancel` by the party the task was sent to, by a principal that took the sender's seat since, by a third party, or by the space's owner as `owner`; or the task's id was mistyped, and names another's.",
            "Give the act up.",
        )
    );
}

/// A `cancel` of the task `id`.
fn cancel(id: &str) -> Stated {
    Stated::Cancel(Canceling::Task(Id(id.to_owned())))
}

/// A send of `four` to `agent/bo`, which opens a task that ends at 100.
fn until_100() -> Stated {
    let mut stated = send(agent("bo"), "four");
    if let Stated::Send(send) = &mut stated {
        send.deadline = Some(Time(100));
    }
    stated
}

/// The acts of a task's holder that the wire carries, each by its word and what it states before
/// the task, in the order that each case takes the first of: a `refuse`; what is never recorded as
/// late once the task ended; a completion, which is late only from who held it; an answer (§4.5).
const ACTS: [(&str, &str); 5] = [
    ("refuse", r#"["reason","declined"],"#),
    ("release", ""),
    ("report", ""),
    ("report", r#""completion","#),
    ("answer", ""),
];

/// The line of the act `word` of the task `task`, made as `agent/bo`, stating `states` before it.
fn on(task: &str, (word, states): (&str, &str)) -> String {
    format!(
        r#"{{"id":"r1","act":"{word}","as":{{"seat":"agent/bo"}},"declared":[{states}["task","{task}"]]}}"#
    )
}

/// A case in which the kernel refuses bo `not_custodian`: the task in words, what is done before
/// the act, each by its maker, as its own seat or in its own name, the task's id, and how many of
/// [`ACTS`], from the first, are refused so there.
type Case = (
    &'static str,
    Vec<(&'static str, bool, Stated)>,
    &'static str,
    usize,
);

/// Each case in which the kernel refuses `not_custodian` an act that bo makes as `agent/bo`, where
/// his seat holds `lock/r` still (§4.4, §4.5, §8.1). `task-2` is at `agent/cy`; ana sends `task-4`
/// on the way.
fn cases() -> Vec<Case> {
    let four = || ("ana", true, send(agent("bo"), "four"));
    vec![
        ("waits at another's seat", Vec::new(), "task-2", 5),
        (
            "is in another's hand",
            vec![("cy", true, take("task-2"))],
            "task-2",
            5,
        ),
        (
            "ended at another's seat",
            vec![("ana", true, cancel("task-2"))],
            "task-2",
            5,
        ),
        (
            "was canceled at his seat before he took it",
            vec![four(), ("ana", true, cancel("task-4"))],
            "task-4",
            4,
        ),
        (
            "was canceled in his hand",
            vec![
                four(),
                ("bo", true, take("task-4")),
                ("ana", true, cancel("task-4")),
            ],
            "task-4",
            3,
        ),
        (
            "was answered by him",
            vec![four(), ("bo", true, answer("task-4"))],
            "task-4",
            3,
        ),
        (
            "is past its deadline, in his hand",
            vec![("ana", true, until_100()), ("bo", true, take("task-4"))],
            "task-4",
            3,
        ),
        (
            "waits at a seat that his seat holds, and he has not taken it",
            vec![("ana", true, send(lock(), "four"))],
            "task-4",
            1,
        ),
    ]
}

/// An agent at work, refused `not_custodian`, gives the act up and keeps all it has.
///
/// Scenario: bo attends `agent/bo`, with the turn `u` open, `lock/r` held by his seat, and `task-1`
/// and `task-3` in hand. In a space of its own for each case of [`cases`], at 200, he makes as
/// `agent/bo` each act of a task's holder that the kernel refuses there, one after another, and
/// gives each up.
///
/// Expected behavior:
/// - each is refused `not_custodian`, by no guard;
/// - the ledger gains nothing, the end of a task past its deadline being left to the plane's own
///   step (§8.1);
/// - his registration, his turn, still open, `task-1` and his hold of `lock/r` read as they did
///   before;
/// - `task-1` and `task-3` are in his hand.
#[test]
fn an_agent_at_work_refused_not_custodian_gives_the_act_up_and_keeps_all_it_has() {
    for (at, (what, before, task, refused)) in cases().into_iter().enumerate() {
        let mut world = at_a_held_seat(&format!("followed-custody-{at}"), declare());
        landed(&mut world, before);
        world.at(200);
        let had = his(&world, "hold-2", "u", Some("hold-5"));
        let recorded = ids(&world);

        for act in ACTS.into_iter().take(refused) {
            refused_as(&world, "bo", &on(task, act), Refusal::not_custodian());
        }

        assert_eq!(ids(&world), recorded, "the task {what}");
        let has = his(&world, "hold-2", "u", Some("hold-5"));
        assert_eq!(has, had, "the task {what}");
        assert_in_hand(&world, "task-3", what);
        assert_in_hand(&world, "task-1", what);
    }
}

/// An agent whose custody of a task went with the hold it was taken under, or that has the task in
/// hand as another of its seats, refused `not_custodian`, gives the act up and keeps the rest.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open and `task-1` in hand. In one
/// space his seat held `lock/r`, where he took `task-3`, and he has released that hold. In another
/// he attends `agent/di` too, and took `task-3`, sent there, as that seat. In each he makes every
/// act of a task's holder on `task-3` as `agent/bo`, and gives each up.
///
/// Expected behavior:
/// - each is refused `not_custodian`, by no guard, and the ledger gains nothing;
/// - his registration, his turn, still open, and `task-1` read as they did before;
/// - `task-3` is as it was: it reads the same to ana, who sent it;
/// - `task-1` is in his hand.
#[test]
fn an_agent_refused_over_a_task_of_another_seat_of_its_own_gives_the_act_up() {
    let mut given_back = at_a_held_seat("followed-custody-given-back", declare());
    landed(&mut given_back, vec![("bo", true, release("hold-5"))]);
    let mut elsewhere = at_one_seat("followed-custody-elsewhere", declare());
    landed(
        &mut elsewhere,
        vec![
            ("bo", false, register("di")),
            ("ana", true, send(agent("di"), "three")),
        ],
    );
    let taken = elsewhere.act("bo", Some(agent("di")), take("task-3"));
    assert!(taken.is_ok(), "{taken:?}");

    for (what, world) in [("given back", given_back), ("elsewhere", elsewhere)] {
        let sent = || world.read("ana", agent("ana"), Thing::Task(Id("task-3".to_owned())));
        let had = (his(&world, "hold-2", "u", None), sent());
        let recorded = ids(&world);

        for act in ACTS {
            refused_as(&world, "bo", &on("task-3", act), Refusal::not_custodian());
        }

        assert_eq!(ids(&world), recorded, "{what}");
        assert_eq!((his(&world, "hold-2", "u", None), sent()), had, "{what}");
        assert_in_hand(&world, "task-1", what);
    }
}

/// A principal that took a seat after another, refused `not_custodian` over a task that the other
/// took as that seat, gives the act up and keeps the seat.
///
/// Scenario: bo took `task-3` as `agent/bo`, which holds `lock/r`, where it is, and then left his
/// seat; eve took `agent/bo`, whose hold of `lock/r` stands. A custody is the principal's that took
/// it, as the seat it took it as (§4.4). Eve makes every act of a task's holder on `task-3` as
/// `agent/bo`, and gives each up.
///
/// Expected behavior:
/// - each is refused `not_custodian`, by no guard, and the ledger gains nothing;
/// - eve's registration is live.
#[test]
fn a_principal_refused_over_what_another_took_as_its_seat_gives_the_act_up() {
    let mut world = at_a_held_seat("followed-custody-taken-over", declare());
    landed(
        &mut world,
        vec![
            ("bo", true, release("hold-2")),
            ("eve", false, register("bo")),
        ],
    );
    let recorded = ids(&world);

    for act in ACTS {
        refused_as(&world, "eve", &on("task-3", act), Refusal::not_custodian());
    }

    assert_eq!(ids(&world), recorded);
    assert_live(&world, "eve", "bo", "hold-6");
}

/// A principal refused `not_owed` gives the act up, and the task it would have canceled stands.
///
/// Scenario: bo is at work at `agent/bo`, with the turn `u` open and `task-1`, which ana sent him,
/// in hand; `task-2`, which she sent to `agent/cy`, waits. In a space of its own each time, one who
/// did not send the task makes a `cancel` of it (§4.5), and gives it up: bo, of the task in his
/// hand; bo, of `task-2`, while it waits and once ana canceled it; eve, who took `agent/ana` after
/// ana left it, of `task-1`, as that seat; and the owner of the space, of `task-1`, as `owner`.
///
/// Expected behavior:
/// - each is refused `not_owed`, by no guard, and the ledger gains nothing;
/// - bo's registration, his turn, still open, and `task-1` read as they did before, and `task-1` is
///   in his hand;
/// - eve attends the seat she took still.
#[test]
fn a_principal_refused_not_owed_gives_the_act_up_and_the_task_stands() {
    let eve = vec![
        ("ana", true, release("hold-3")),
        ("eve", false, register("ana")),
    ];
    let cases = [
        ("bo", r#"{"seat":"agent/bo"}"#, "task-1", Vec::new()),
        ("bo", r#"{"seat":"agent/bo"}"#, "task-2", Vec::new()),
        (
            "bo",
            r#"{"seat":"agent/bo"}"#,
            "task-2",
            vec![("ana", true, cancel("task-2"))],
        ),
        ("eve", r#"{"seat":"agent/ana"}"#, "task-1", eve),
        ("owner", r#""owner""#, "task-1", Vec::new()),
    ];

    for (at, (who, made_as, task, before)) in cases.into_iter().enumerate() {
        let mut world = at_one_seat(&format!("followed-owed-{at}"), declare());
        landed(&mut world, before);
        let had = his(&world, "hold-2", "u", None);
        let recorded = ids(&world);
        let line = format!(
            r#"{{"id":"r1","act":"cancel","as":{made_as},"declared":[["task","{task}"]]}}"#
        );

        refused_as(&world, who, &line, Refusal::not_owed());

        assert_eq!(ids(&world), recorded, "{who}: {line}");
        assert_eq!(his(&world, "hold-2", "u", None), had, "{who}: {line}");
        assert_in_hand(&world, "task-1", &line);
        if who == "eve" {
            assert_live(&world, "eve", "ana", "hold-5");
        }
    }
}
