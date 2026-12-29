// SPDX-License-Identifier: Apache-2.0
//! A line and its set (§4.7), decided by admission over a space that answers from its own state:
//! what a send under a line opens, how a copy's ending reaches its set, and the close, once; the
//! refusals of a line and of what is owed under one in `refusals`; the set's deadline and what
//! waits on its close in `due`; P6 held on walks in `walk`.

mod due;
mod refusals;
mod walk;

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::machine::{Reaction, Receipt, Referred};
use munus_kernel::shape::saying::{ClosingRule, Counted, Ending, Of, Rest, Set, SetDefault};
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::task::{Canceled, Ending as Ended, Task};
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, bare, words};
use crate::saying::world::World;
use crate::talk::{principal, seat};

/// The seat that parties hold, of two places, which ana and bo bind.
pub fn review() -> Seat {
    seat("review", "space")
}

/// The id `text`.
pub fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// A send of `x` to `to` in `copies` copies under `line`, with `rest`, its default `stop`.
pub fn lined(to: &Seat, copies: u32, line: ClosingRule, rest: Rest) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to.clone()),
        content: Digest("x".to_owned()),
        deadline: Some(Time(1_000)),
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies,
        set: Some(Closing {
            line,
            rest,
            default: SetDefault::Stop,
        }),
        wake: false,
        plan: false,
    })
}

/// A space where ana and bo bind `review/space`, and cy sent `x` there in two copies under `line`
/// with `rest`, its deadline 1000: `task-1` and `task-2`, and their set `set-1`.
pub fn under(line: ClosingRule, rest: Rest) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        lined(&review(), 2, line, rest),
    );
    world
}

/// The set `id` as the space holds it.
pub fn set(world: &World, id: &Id) -> Option<Set> {
    match world.state.facts.get(id) {
        Some(Fact::Set(found)) => Some(found.clone()),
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
        | None => None,
    }
}

/// How the task `id` ended, where it has.
pub fn ended(world: &World, id: &Id) -> Option<Ended> {
    match world.task(id) {
        Some(Task::Closed(closed)) => Some(closed.ending),
        Some(Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_)) | None => None,
    }
}

/// What the head of `at` was served.
pub fn head(world: &World, at: &Seat) -> Vec<Served> {
    world.state.heads.get(at).cloned().unwrap_or_default()
}

/// A take of `task` by `who`, as its agent's seat, that must be admitted.
pub fn takes(world: &mut World, who: &str, task: &str) {
    world.must(
        who,
        Some(seat("agent", who)),
        Stated::Take(Taking::Task(id(task))),
    );
}

/// A completion report on `task` by `who`, as its agent's seat.
pub fn completes(world: &mut World, who: &str, task: &str) -> crate::saying::world::Came {
    world.act(
        who,
        Some(seat("agent", who)),
        Stated::Report(Report {
            task: id(task),
            completion: true,
        }),
    )
}

/// A send under a line opens, in one entry, its message, a task for each copy and the set they
/// close as, which its receipt names.
///
/// Scenario: ana and bo bind `review/space`, a seat of two places, and cy sends `x` there in two
/// copies under the line `one`, with the deadline 1000 (§4.7, §1.1's table of entries).
///
/// Expected behavior:
/// - its one entry names `message-1`, `task-1`, `task-2` and `set-1`, in that order;
/// - its receipt is `set-1`, with the outcome `admitted`;
/// - `set-1` is open, of the root `message-1`, sent as `agent/cy` by cy, under `one`, `cancel` and
///   `stop`, with the deadline 1000, the copies `task-1` and `task-2`, and nothing served, counted
///   or late;
/// - each copy names `set-1` as the set it is under, and is served to `review/space` as a `task`;
/// - nothing is served to cy's head.
#[test]
fn a_send_under_a_line_opens_its_set_beside_its_copies_and_its_receipt_names_the_set() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);

    let sent = world.must(
        "cy",
        Some(seat("agent", "cy")),
        lined(&review(), 2, ClosingRule::One, Rest::Cancel),
    );

    let entry = sent.act.as_ref().unwrap();
    let effects: Vec<&str> = entry
        .effects
        .iter()
        .map(|effect| effect.fact.0.as_str())
        .collect();
    assert_eq!(effects, ["message-1", "task-1", "task-2", "set-1"]);
    assert_eq!(
        sent.receipt,
        Some(Receipt {
            refers: Referred::One(id("set-1")),
            outcome: Some(munus_kernel::shape::ledger::Outcome::Admitted),
            wake: None,
            incarnation: None,
        })
    );
    let Some(Set::Open(open)) = set(&world, &id("set-1")) else {
        panic!("no set open");
    };
    assert_eq!(
        (
            open.root,
            open.sender,
            open.principal,
            open.line,
            open.rest,
            open.default,
            open.deadline,
            open.of,
            open.tally,
        ),
        (
            id("message-1"),
            seat("agent", "cy"),
            principal("cy"),
            ClosingRule::One,
            Rest::Cancel,
            SetDefault::Stop,
            Time(1_000),
            Of::Copies(vec![id("task-1"), id("task-2")]),
            munus_kernel::shape::saying::Tally::default(),
        )
    );
    for copy in ["task-1", "task-2"] {
        let found = world.task(&id(copy)).unwrap();
        assert_eq!(
            munus_kernel::saying::task::history(found).set,
            Some(id("set-1"))
        );
    }
    assert_eq!(
        head(&world, &review()),
        [
            Served {
                seat: review(),
                word: Item::Task,
                fact: id("task-1"),
            },
            Served {
                seat: review(),
                word: Item::Task,
                fact: id("task-2"),
            },
        ]
    );
    assert_eq!(head(&world, &seat("agent", "cy")), Vec::new());
}

/// A copy's ending that meets the line closes the set in its step, ends the copies still open at
/// the close, and tells the sender one ending, the set's.
///
/// Scenario: cy sent two copies to `review/space` under the line `one` with `rest: cancel`; ana
/// takes `task-1` and completes it by a report (§4.5, §4.7, §8.2; §1.1, an answer that meets the
/// line of a set of two copies).
///
/// Expected behavior:
/// - the report's step records the report, the plane's `end` of `task-1` `completed`, its `close`
///   of `set-1` `completed`, and its `end` of `task-2` `canceled`, in that order;
/// - `set-1` is closed `completed`, with ana counted and both copies served to its tally, in order;
/// - `task-2` ended `canceled` at the close;
/// - cy's head was served one thing, the `ending` of `set-1`, and nothing of either copy.
#[test]
fn a_copy_s_ending_that_meets_the_line_closes_the_set_and_ends_the_rest_at_the_close() {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    takes(&mut world, "ana", "task-1");

    let report = completes(&mut world, "ana", "task-1");

    assert_eq!(
        words(&report),
        [
            (Act::Report, vec![bare("report")]),
            (Act::Reaction(Reaction::End), vec![bare("completed")]),
            (Act::Reaction(Reaction::Close), vec![bare("completed")]),
            (Act::Reaction(Reaction::End), vec![bare("canceled")]),
        ]
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Completed);
    assert_eq!(
        closed.tally.counted,
        Counted::Principals(vec![principal("ana")])
    );
    assert_eq!(closed.tally.served, [id("task-1"), id("task-2")]);
    assert_eq!(
        ended(&world, &id("task-2")),
        Some(Ended::Canceled(Canceled::Close))
    );
    assert_eq!(
        head(&world, &seat("agent", "cy")),
        [Served {
            seat: seat("agent", "cy"),
            word: Item::Ending,
            fact: id("set-1"),
        }]
    );
}

/// Under `detach` the close leaves the copies still open, and a later ending is served to the set
/// and changes neither what it counted nor its ending.
///
/// Scenario: cy sent two copies to `review/space` under the line `one` with `rest: detach`; ana
/// takes `task-1` and completes it; then bo takes `task-2` and completes it after the close (§4.7).
///
/// Expected behavior:
/// - after ana's completion `set-1` is closed `completed` and `task-2` is still open;
/// - after bo's, `task-2` ended `completed`, both copies were served to the set's tally, it counted
///   ana alone, and its ending stands;
/// - cy was told one ending, the set's.
#[test]
fn under_detach_the_close_leaves_the_rest_open_and_a_later_ending_counts_nothing() {
    let mut world = under(ClosingRule::One, Rest::Detach);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();
    let after_close = set(&world, &id("set-1"));
    let rest_open = world.task(&id("task-2")).cloned();
    takes(&mut world, "bo", "task-2");

    completes(&mut world, "bo", "task-2").unwrap().unwrap();

    assert!(
        matches!(after_close, Some(Set::Closed(ref closed)) if closed.ending == Ending::Completed)
    );
    assert!(matches!(rest_open, Some(Task::Waiting(_))));
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert!(matches!(
        ended(&world, &id("task-2")),
        Some(Ended::Completed(_))
    ));
    assert_eq!(closed.tally.served, [id("task-1"), id("task-2")]);
    assert_eq!(
        closed.tally.counted,
        Counted::Principals(vec![principal("ana")])
    );
    assert_eq!(closed.ending, Ending::Completed);
    assert_eq!(head(&world, &seat("agent", "cy")).len(), 1);
}

/// A line counts the distinct principals whose copies were completed, and `all` needs every copy.
///
/// Scenario: cy sent two copies to `review/space` under the line `all`; ana takes `task-1` and
/// completes it, then bo takes `task-2` and completes it (§4.7, P6).
///
/// Expected behavior:
/// - after ana's completion `set-1` is open, with ana counted;
/// - after bo's it is closed `completed`, with ana and bo counted, each once.
#[test]
fn a_line_counts_distinct_principals_and_all_needs_every_copy() {
    let mut world = under(ClosingRule::All, Rest::Cancel);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();
    let after_one = set(&world, &id("set-1"));
    takes(&mut world, "bo", "task-2");

    completes(&mut world, "bo", "task-2").unwrap().unwrap();

    let Some(Set::Open(open)) = after_one else {
        panic!("no set open after one completion");
    };
    assert_eq!(
        open.tally.counted,
        Counted::Principals(vec![principal("ana")])
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Completed);
    assert_eq!(
        closed.tally.counted,
        Counted::Principals(vec![principal("ana"), principal("bo")])
    );
}

/// A majority of an even number of copies is more than half of them: half counted holds the set
/// open, and one more closes it.
///
/// Scenario: cy sent two copies to `review/space` under the line `majority` with `rest: detach`;
/// ana takes `task-1` and completes it, then bo takes `task-2` and completes it (§4.7: `majority`
/// is more than half of the copies).
///
/// Expected behavior:
/// - after ana's completion `set-1` is open, with ana counted, half of its two copies;
/// - after bo's it is closed `completed`, with ana and bo counted.
#[test]
fn a_majority_of_an_even_number_of_copies_holds_open_at_half_and_closes_at_one_more() {
    let mut world = under(ClosingRule::Majority, Rest::Detach);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();
    let at_half = set(&world, &id("set-1")).unwrap();
    takes(&mut world, "bo", "task-2");

    completes(&mut world, "bo", "task-2").unwrap().unwrap();

    assert!(
        munus_kernel::saying::set::open(&at_half),
        "half of two copies counted is no majority"
    );
    assert_eq!(
        munus_kernel::saying::set::tally(&at_half).counted,
        Counted::Principals(vec![principal("ana")])
    );
    let Some(Set::Closed(closed)) = set(&world, &id("set-1")) else {
        panic!("no set closed");
    };
    assert_eq!(closed.ending, Ending::Completed);
    assert_eq!(
        closed.tally.counted,
        Counted::Principals(vec![principal("ana"), principal("bo")])
    );
}

/// Every copy ended with the line not met closes the set `refused` with its default, at once; under
/// `none` it stays open, to run to its deadline.
///
/// Scenario: two spaces where cy sent two copies to `review/space`, under the line `all` in one and
/// `none` in the other; in each ana takes `task-1` and refuses it, and bo takes `task-2` and
/// refuses it (§4.7, the table of how a set ends).
///
/// Expected behavior:
/// - under `all`, bo's refusal is followed by the plane's `close` of `set-1` `refused`, which is
///   closed `refused` with its default `stop`, and nothing counted;
/// - under `none`, `set-1` is still open after both refusals.
#[test]
fn every_copy_ended_with_the_line_unmet_refuses_the_set_and_under_none_it_runs_on() {
    let refuse = |task: &str| {
        Stated::Refuse(Refuse {
            task: id(task),
            reason: None,
        })
    };
    let mut ends = Vec::new();
    for line in [ClosingRule::All, ClosingRule::None] {
        let mut world = under(line, Rest::Cancel);
        takes(&mut world, "ana", "task-1");
        world.must("ana", Some(seat("agent", "ana")), refuse("task-1"));
        takes(&mut world, "bo", "task-2");
        let last = world.act("bo", Some(seat("agent", "bo")), refuse("task-2"));
        ends.push((words(&last), set(&world, &id("set-1"))));
    }

    let (all, none) = (&ends[0], &ends[1]);
    assert_eq!(
        all.0.last(),
        Some(&(Act::Reaction(Reaction::Close), vec![bare("refused")]))
    );
    let Some(Set::Closed(closed)) = &all.1 else {
        panic!("no set closed under all");
    };
    assert_eq!(closed.ending, Ending::Refused(SetDefault::Stop));
    assert_eq!(closed.tally.counted, Counted::Principals(Vec::new()));
    assert!(matches!(none.1, Some(Set::Open(_))));
}

/// A set counts each principal once, however many of its copies that principal held to their end.
///
/// Scenario: cy sent two copies to `review/space` under `all`; ana takes `task-1` and completes it;
/// the set as it then stands is told the ending of a second copy that ana also held to its end,
/// `task-1`'s ending under the id `task-2`, which one copy each keeps any act from making (§4.7,
/// P6), by `saying::set::told`.
///
/// Expected behavior:
/// - ana is counted once;
/// - both copies were served to the set's tally.
#[test]
fn a_set_counts_a_principal_once_however_many_of_its_copies_it_completed() {
    let mut world = under(ClosingRule::All, Rest::Cancel);
    takes(&mut world, "ana", "task-1");
    completes(&mut world, "ana", "task-1").unwrap().unwrap();
    let mut second = world.task(&id("task-1")).cloned().unwrap();
    if let Task::Closed(closed) = &mut second {
        closed.id = id("task-2");
    }

    let told = munus_kernel::saying::set::told(set(&world, &id("set-1")).unwrap(), &second);

    let tally = munus_kernel::saying::set::tally(&told);
    assert_eq!(tally.counted, Counted::Principals(vec![principal("ana")]));
    assert_eq!(tally.served, [id("task-1"), id("task-2")]);
}

/// The copies a close ends move the budget above them as the ending that closed it left it.
///
/// Scenario: ana sends bo `x` giving it 10 on `money`; bo takes it, pulls it in its turn `u`, and
/// under that turn sends two copies to `review/space`, which cy binds, under `one`, giving each 4;
/// cy takes `task-2` and completes it, which closes the set and ends `task-3` at the close (§1.5,
/// §4.7).
///
/// Expected behavior:
/// - `task-3` ended `canceled` at the close;
/// - nothing is allotted, and nothing used, under `task-1`'s budget.
#[test]
fn the_copies_a_close_ends_move_the_budget_above_as_the_ending_that_closed_it_left_it() {
    use munus_kernel::saying::parent::Said as Turned;
    use munus_kernel::shape::ledger::{Amount, Meter};
    let mut world = World::new(&["ana", "bo", "cy"], &["cy"]);
    let bo = seat("agent", "bo");
    let money = || Meter(crate::talk::name("money"));
    let given = crate::saying::acts::send(&bo, vec![(money(), Amount(10))]);
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(given));
    takes(&mut world, "bo", "task-1");
    world.pull("bo", &bo, "u", &[&id("task-1")]);
    let mut copies = lined(&review(), 2, ClosingRule::One, Rest::Cancel);
    if let Stated::Send(send) = &mut copies {
        send.turn = Some(Turned::Turn(crate::talk::name("u")));
        send.budget = vec![(money(), Amount(4))];
    }
    world.must("bo", Some(bo), copies);
    takes(&mut world, "cy", "task-2");

    completes(&mut world, "cy", "task-2").unwrap().unwrap();

    assert_eq!(
        ended(&world, &id("task-3")),
        Some(Ended::Canceled(Canceled::Close))
    );
    let above = world.state.budgets.get(&(id("task-1"), money())).unwrap();
    assert_eq!((above.allotted, above.used), (Amount(0), Amount(0)));
}
