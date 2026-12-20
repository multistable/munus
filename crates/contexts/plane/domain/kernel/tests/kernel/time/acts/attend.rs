// SPDX-License-Identifier: Apache-2.0
//! What an attend records first of what fell due on the tasks it names (§8.1, step 4), in §8.2's
//! order; the order it completes them in; and each check it meets and has not built.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::saying::task::{Position, position};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Id, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Match, Seat};
use munus_kernel::shape::task::Task;

use crate::saying::acts::{AGENTS, bare};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{declaration, name, seat};

/// The act, the words and the effects of an entry.
type Words = (Act, Vec<Said>, Vec<Effect>);

/// A send of `x` to the agents' seats `to` by ana, with `deadline`, under the line `all` with
/// `rest` where it states one.
fn sent(to: &[&str], deadline: Option<u64>, rest: Option<Rest>) -> Stated {
    let seats: Vec<Seat> = to.iter().map(|point| seat("agent", point)).collect();
    Stated::Send(Send {
        to: match seats.as_slice() {
            [one] => Addressed::Seat(one.clone()),
            _ => Addressed::Selection(seats),
        },
        content: Digest("x".to_owned()),
        deadline: deadline.map(Time),
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies: 1,
        set: rest.map(|rest| Closing {
            line: ClosingRule::All,
            rest,
            default: SetDefault::Stop,
        }),
        wake: false,
        plan: false,
    })
}

/// A space where ana made each of `sends`, its content its own, and bo took each of `taken` as
/// `agent/bo`, pulled them in the turn `u` and was shown through; the clock reads 150.
fn attending(sends: Vec<Stated>, taken: &[&str]) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    for (made, mut stated) in sends.into_iter().enumerate() {
        if let Stated::Send(send) = &mut stated {
            send.content = Digest(format!("x {made}"));
        }
        world.must("ana", Some(seat("agent", "ana")), stated);
    }
    let bo = seat("agent", "bo");
    let ids: Vec<Id> = taken.iter().map(|task| id(task)).collect();
    for task in &ids {
        world.must(
            "bo",
            Some(bo.clone()),
            Stated::Take(Taking::Task(task.clone())),
        );
    }
    world.pull("bo", &bo, "u", &ids.iter().collect::<Vec<_>>());
    world.shown_through("bo", &bo);
    world.now = Time(150);
    world
}

/// A space where `agent` matches by prefix and bo registered `agent/job`, which covers
/// `agent/job/1`; ana sent `agent/job/1` a task, which bo took as that seat and pulled there in the
/// turn `u`, never shown there; the clock reads 150.
fn covered() -> World {
    let mut world = World::default();
    let mut agent = declaration();
    agent.matching = Some(Match::Prefix);
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: agent,
        }),
    );
    for (who, point) in [("ana", "ana"), ("bo", "job")] {
        let take = Take {
            seat: seat("agent", point),
            incarnation: None,
        };
        world.must(who, None, Stated::Take(Taking::Seat(take)));
    }
    let one = seat("agent", "job/1");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        sent(&["job/1"], None, None),
    );
    world.must(
        "bo",
        Some(one.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    world.pull("bo", &one, "u", &[&id("task-1")]);
    world.now = Time(150);
    world
}

/// The space [`covered`] makes, its turn shown through at `agent/job/1`.
fn shown() -> World {
    let mut world = covered();
    world.shown_through("bo", &seat("agent", "job/1"));
    world
}

/// The task `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// What bo's attend of `u` as `seat` came to, and the words of each entry it appended.
fn attends(world: &mut World, seat: Seat) -> (Came, Vec<Words>) {
    let before = world.state.entries.len();
    let came = world.act("bo", Some(seat), Stated::Attend(name("u")));
    let appended = world.state.entries[before..]
        .iter()
        .map(|entry| {
            (
                entry.act,
                entry.declared.said.clone(),
                entry.effects.clone(),
            )
        })
        .collect();
    (came, appended)
}

/// An entry of `act`, saying `said`, whose effect is `fact`.
fn entry(act: Act, said: &str, fact: &str) -> Words {
    (act, vec![bare(said)], vec![Effect::from(id(fact))])
}

/// The plane's `end` of `task`, saying `said`.
fn end(said: &str, task: &str) -> Words {
    entry(Act::Reaction(Reaction::End), said, task)
}

/// The plane's `close` of `set`, `expired`.
fn close(set: &str) -> Words {
    entry(Act::Reaction(Reaction::Close), "expired", set)
}

/// bo's attend of `u`.
fn attend() -> Words {
    (Act::Attend, vec![bare("u")], Vec::new())
}

/// An attend names no task its agent asked about: to ask is to take the task on, and an attend
/// completes only tasks not taken on, so a question gone unanswered there waits for the plane's
/// own step, and is not lost.
///
/// Scenario: ana sends `agent/bo` two tasks with the deadline 400; bo takes both, pulls them in `u`
/// and is shown through; at 150 he asks ana about `task-1`, to be replied to by 160, and at 170 he
/// attends `u`; then the plane reacts (§4.3; §4.6; §8.1, step 4; §8.2, step 3).
///
/// Expected behavior:
/// - the attend is admitted, completes `task-2` by attention, and records nothing of `task-1`,
///   which stays open with its question;
/// - the pass after it records the `unanswered` of `task-1`.
#[test]
fn an_attend_names_no_task_asked_about_and_the_plane_s_next_step_records_its_question() {
    let one = || sent(&["bo"], Some(400), None);
    let mut world = attending(vec![one(), one()], &["task-1", "task-2"]);
    let asked = Send {
        reply_by: Some(Time(160)),
        ..about(&seat("agent", "ana"), "task-1")
    };
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(asked));

    world.now = Time(170);
    let (came, appended) = attends(&mut world, seat("agent", "bo"));
    let before = world.state.entries.len();
    let read = position(world.task(&id("task-1")).expect("the task"));
    world.react().expect("a pass built");

    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
    assert_eq!(appended, [attend(), end("completed", "task-2")]);
    assert_eq!(read, Position::InputRequired);
    let passed: Vec<Act> = (world.state.entries[before..].iter())
        .map(|entry| entry.act)
        .collect();
    assert_eq!(passed, [Act::Reaction(Reaction::Unanswered)]);
}

/// An attend records first what fell due on the tasks it names in §8.2's order, whatever the order
/// of their deadlines: the end of a task under no line, then the close of a copy's set, which ends
/// its copies.
///
/// Scenario: in two spaces, ana sends `agent/bo` and `agent/cy` a selection under the line `all`
/// and `rest: cancel`, opening the copies `task-1` and `task-2` under `set-1`, then `agent/bo` a
/// task under no line, opening `task-3`; the set's deadline is 110 and the task's 130 in one, and
/// the other way about in the other. bo takes `task-1` and `task-3`, pulls both in `u` and is shown
/// through; at 150 bo attends `u` (§7: `attend`; §8.1, step 4; §8.2, items 4 and 5).
///
/// Expected behavior:
/// - in each, the attend is admitted after the plane's `end` of `task-3`, `expired`, the `close` of
///   `set-1`, `expired`, and the `end` of `task-1` and of `task-2`, `canceled`, in that order;
/// - it completes neither task it names.
#[test]
fn an_attend_records_first_a_task_s_end_and_then_a_set_s_close_whatever_their_deadlines() {
    for (set, task) in [(110, 130), (130, 110)] {
        let mut world = attending(
            vec![
                sent(&["bo", "cy"], Some(set), Some(Rest::Cancel)),
                sent(&["bo"], Some(task), None),
            ],
            &["task-1", "task-3"],
        );

        let (came, appended) = attends(&mut world, seat("agent", "bo"));

        assert!(matches!(came, Ok(Ok(_))), "{set}, {task}: {came:?}");
        assert_eq!(
            appended,
            [
                end("expired", "task-3"),
                close("set-1"),
                end("canceled", "task-1"),
                end("canceled", "task-2"),
                attend(),
            ],
            "{set}, {task}"
        );
    }
}

/// An attend completes the tasks it names in the order of their ids, a copy under a line among
/// them.
///
/// Scenario: ana sends `agent/bo` and `agent/cy` a selection under the line `all`, opening the
/// copies `task-1` and `task-2`, then `agent/bo` a task under no line, opening `task-3`, none with
/// a deadline; bo takes `task-1` and `task-3`, pulls both in `u`, is shown through, and attends `u`
/// (§4.6; §7: `attend`).
///
/// Expected behavior:
/// - the attend is admitted, and records `attend`, then the plane's `end` of `task-1`, then of
///   `task-3`, each `completed`.
#[test]
fn an_attend_completes_a_copy_and_a_task_under_no_line_in_the_order_of_their_ids() {
    let mut world = attending(
        vec![
            sent(&["bo", "cy"], None, Some(Rest::Cancel)),
            sent(&["bo"], None, None),
        ],
        &["task-1", "task-3"],
    );

    let (came, appended) = attends(&mut world, seat("agent", "bo"));

    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
    assert_eq!(
        appended,
        [
            attend(),
            end("completed", "task-1"),
            end("completed", "task-3"),
        ]
    );
}

/// Each check that an attend meets and that is not built stops it as not built, and never passes
/// it.
///
/// Scenario: a table of attends of `u` at 150 (§4.6; §7: `attend`; §8.2; §13):
/// - bo, as `agent/job`, of a turn that showed `task-1`, which bo holds as `agent/job/1`, a seat
///   its registration covers;
/// - bo, as `agent/bo`, of a turn that showed a copy of each of two selections to `agent/bo` and
///   `agent/cy` under `all`, both due at 120, under `rest: detach` and then under `rest: cancel`;
/// - bo, as `agent/bo`, of a turn that showed two tasks under no line, both due at 120.
///
/// Expected behavior:
/// - each stops as not built, in the words that name what it meets, and appends nothing.
#[test]
fn each_check_an_attend_meets_and_that_is_not_built_stops_it_and_never_passes_it() {
    let two = |rest| {
        attending(
            vec![
                sent(&["bo", "cy"], Some(120), Some(rest)),
                sent(&["bo", "cy"], Some(120), Some(rest)),
            ],
            &["task-1", "task-3"],
        )
    };
    let plain = || sent(&["bo"], Some(120), None);
    let cases = [
        (
            shown(),
            seat("agent", "job"),
            "an attend of a turn that showed a task held as another seat its registration covers \
             (§4.6)",
        ),
        (
            two(Rest::Detach),
            seat("agent", "bo"),
            "an attend naming copies of more than one set whose deadline has come, one of which \
             detaches its rest (§8.2)",
        ),
        (
            two(Rest::Cancel),
            seat("agent", "bo"),
            "an attend naming copies of more than one set whose deadline has come, which §8.2 \
             orders by the revisions that made them",
        ),
        (
            attending(vec![plain(), plain()], &["task-1", "task-2"]),
            seat("agent", "bo"),
            "an attend naming more than one task under no line whose deadline has come, which \
             §8.2 orders by the revisions that made them",
        ),
    ];

    for (mut world, at, words) in cases {
        let (came, appended) = attends(&mut world, at);

        assert_eq!(came, Err(NotBuilt(words)), "{words}");
        assert_eq!(appended, Vec::new(), "{words}");
    }
}

/// An attend that meets none of its checks not built is admitted beside each: a task held as
/// another seat that its turn fetched and never showed, the copy of one set due that detaches its
/// rest, and one task under no line due beside another not due.
///
/// Scenario: as the table of checks not built, with one thing changed in each: bo's turn fetched
/// `task-1` at `agent/job/1` and was never shown there; ana sends one selection, under
/// `rest: detach`; the second task under no line has no deadline (§4.6; §7: `attend`; §8.2, items
/// 4 to 6).
///
/// Expected behavior:
/// - the first records `attend` alone, and `task-1` stays in bo's hand;
/// - the second records the `close` of `set-1`, `expired`, and the `end` of its copies, `task-1`
///   and `task-2`, `expired` at its deadline, then `attend`;
/// - the third records the `end` of `task-1`, `expired`, then `attend`, then the `end` of `task-2`,
///   `completed`.
#[test]
fn an_attend_beside_each_check_not_built_and_not_meeting_it_is_admitted() {
    let mut fetched = covered();
    let mut sets = attending(
        vec![sent(&["bo", "cy"], Some(120), Some(Rest::Detach))],
        &["task-1"],
    );
    let mut plain = attending(
        vec![sent(&["bo"], Some(120), None), sent(&["bo"], None, None)],
        &["task-1", "task-2"],
    );

    let fetched_came = attends(&mut fetched, seat("agent", "job"));
    let sets_came = attends(&mut sets, seat("agent", "bo"));
    let plain_came = attends(&mut plain, seat("agent", "bo"));

    assert!(matches!(fetched_came.0, Ok(Ok(_))), "{:?}", fetched_came.0);
    assert_eq!(fetched_came.1, [attend()]);
    assert!(matches!(fetched.task(&id("task-1")), Some(Task::Taken(_))));
    assert_eq!(
        sets_came.1,
        [
            close("set-1"),
            end("expired", "task-1"),
            end("expired", "task-2"),
            attend(),
        ]
    );
    assert_eq!(
        plain_came.1,
        [
            end("expired", "task-1"),
            attend(),
            end("completed", "task-2"),
        ]
    );
}
