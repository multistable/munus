// SPDX-License-Identifier: Apache-2.0
//! What a seat that holds a task's seat sees of the task (§8.3): "each seat that holds it, which
//! may take it", by a live hold of its own that covers the seat, a region's included, with no
//! capacity named, but not its budget; and nothing by an ended hold, a hold of a neighbouring
//! region, or a principal's registration, which no seat holds.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing, unseen};
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Generation, Id, Meter, Revision, Time};
use munus_kernel::shape::parties::{Chain, Credential};
use munus_kernel::shape::seats::{Ended, Ending, Hold, Holder, Live, Region, Seat, Token};

use super::sent;
use crate::talk::{converse, kinds, name, principal, registration, scope, seat, space, world};

/// The region of the seats of `review` under `prefix`.
fn under(prefix: &str) -> Region {
    Region::Prefix {
        space: space(),
        role: name("review"),
        prefix: name(prefix),
    }
}

/// A live hold `hold-7` of `region`, held by `holder`.
fn hold(holder: Holder, region: Region) -> Live {
    Live {
        id: Id("hold-7".to_owned()),
        holder,
        region,
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(4)),
        },
        began: Time(0),
        taken: Revision(4),
        renewed: Time(0),
        source: None,
    }
}

/// The seat `review/cases/case-1`.
fn key() -> Seat {
    seat("review", "cases/case-1")
}

/// A world in which ana attends `agent/ana`, whose seat holds `held`; bo holds a registration of
/// every seat under `review/cases` and reads as that seat or as `review/cases/case-1`; cy's send
/// to `review/cases/case-1` opened `key-task`; and `owner` owns the space.
fn holding(held: Vec<Hold>) -> Answers {
    let mut world = world(&["ana", "bo", "cy"], "none", &[]);
    let ana = seat("agent", "ana");
    let cases = Live {
        id: Id("bo's hold".to_owned()),
        region: under("cases"),
        ..registration("bo", &key(), 3)
    };
    for (who, at, registration) in [
        ("ana", ana.clone(), registration("ana", &ana, 2)),
        ("bo", seat("review", "cases"), cases.clone()),
        ("bo", key(), cases),
    ] {
        world.put::<kind::Chain>(
            (principal(who), at, None),
            Some(Chain {
                registration,
                binding: None,
            }),
        );
    }
    world.put::<kind::Held>(ana, held);
    world.put::<kind::Held>(seat("review", "cases"), Vec::new());
    let opened = sent("key", &seat("agent", "cy"), &key());
    world.put::<kind::Task>(Id("key-task".to_owned()), Some(opened.task));
    world.put::<kind::Shown>(Id("key-task".to_owned()), Vec::new());
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world
}

/// A read of `key-task` by `who`, as `at`, naming no capacity.
fn read(who: &str, at: Seat) -> Read {
    Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: at,
            capacity: None,
        },
        of: Thing::Task(Id("key-task".to_owned())),
    }
}

/// What a reader sees of `key-task` once it sees the task whole.
fn whole() -> Seen {
    Seen::Task {
        task: sent("key", &seat("agent", "cy"), &key()).task,
        position: Position::Waiting,
        unattended: true,
        showings: 0,
    }
}

/// A seat that holds a task's seat by a live hold of a region over it sees the task, naming no
/// capacity.
///
/// Scenario: `agent/ana` holds `hold-7`, live, of every seat under `review/cases`; cy's send
/// to `review/cases/case-1` opened `key-task`, whose envelope names cy's seat and the key's
/// alone; ana reads it as `agent/ana`, naming no capacity (§3.1, §8.3).
///
/// Expected behavior:
/// - the rounds are, by kind, `Principal`, then `Chain`, `Task` and `Shown`, then `Held`, the
///   holds of the seat she reads as, asked once the task names it as neither of its two;
/// - she sees the task whole, waiting and unattended, shown in no turn.
#[test]
fn a_seat_that_holds_a_task_s_seat_by_a_live_region_sees_it_naming_no_capacity() {
    let ana = seat("agent", "ana");
    let held = vec![Hold::Live(hold(Holder::Seat(ana.clone()), under("cases")))];

    let (seen, rounds) = converse::<Project>(&read("ana", ana), &holding(held));

    assert_eq!(kinds(&rounds), ["Principal", "Chain Task Shown", "Held"]);
    assert_eq!(seen, Ok(whole()));
}

/// A seat that holds a task's seat reads none of the task's budget, which the task's stakeholders
/// alone read.
///
/// Scenario: `agent/ana` holds `hold-7`, live, of every seat under `review/cases`; ana reads, as
/// `agent/ana`, the budget of `key-task`, at `review/cases/case-1`, on `money` (§1.5, §8.3).
///
/// Expected behavior:
/// - the read stops as not built, as no stakeholder's.
#[test]
fn a_seat_that_holds_a_task_s_seat_reads_none_of_its_budget() {
    let ana = seat("agent", "ana");
    let held = vec![Hold::Live(hold(Holder::Seat(ana.clone()), under("cases")))];
    let mut world = holding(held);
    let money = (Id("key-task".to_owned()), Meter(name("money")));
    world.put::<kind::Budget>(money.clone(), None);
    let mut budget = read("ana", ana);
    budget.of = Thing::Budget(money.0, money.1);

    let (seen, _) = converse::<Project>(&budget, &world);

    assert_eq!(
        seen,
        Err(NotBuilt("a reader that is no stakeholder of what it reads"))
    );
}

/// A seat sees nothing of a task by a hold that has ended, nor by a live hold of a neighbouring
/// region.
///
/// Scenario: a table of what `agent/ana` holds, as `hold-7`: every seat under `review/cases`,
/// ended by its release; every seat under `review/spaces`, live; and every seat under
/// `review/case`, live, whose prefix the key's point starts with by its letters and not by a
/// whole segment. Each time ana reads `key-task`, at `review/cases/case-1`, as `agent/ana`
/// (§3.1, §8.3). What varies is the hold.
///
/// Expected behavior:
/// - each read stops as not built, as no stakeholder's, which a caller answers as an id that
///   names nothing.
#[test]
fn a_seat_sees_nothing_of_a_task_by_an_ended_hold_or_a_neighbouring_region() {
    let ana = seat("agent", "ana");
    let ended = Hold::Ended(Ended {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(ana.clone()),
        region: under("cases"),
        units: 1,
        generation: Generation(1),
        ended: Time(0),
        ending: Ending::Release,
    });
    let live = |prefix| Hold::Live(hold(Holder::Seat(ana.clone()), under(prefix)));
    let none = "a reader that is no stakeholder of what it reads";

    for (held, why) in [
        (ended, "ended"),
        (live("spaces"), "review/spaces"),
        (live("case"), "review/case"),
    ] {
        let (seen, _) = converse::<Project>(&read("ana", ana.clone()), &holding(vec![held]));
        assert_eq!(seen, Err(NotBuilt(none)), "{why}");
        assert!(unseen(none), "{why}");
    }
}

/// A principal that registered a region reads a task under it as the task's own seat, and
/// nothing of it as the region's seat, which holds no hold of its own.
///
/// Scenario: bo holds a registration of every seat under `review/cases`; bo reads `key-task`,
/// at `review/cases/case-1`, as that seat, then as `review/cases`, naming no capacity
/// (§2, §3.1, §8.3).
///
/// Expected behavior:
/// - as `review/cases/case-1`, bo sees the task whole;
/// - as `review/cases`, the read stops as not built, as no stakeholder's.
#[test]
fn a_region_s_registration_reads_a_task_under_it_as_the_task_s_own_seat() {
    let world = holding(Vec::new());

    let (as_key, _) = converse::<Project>(&read("bo", key()), &world);
    let (as_region, _) = converse::<Project>(&read("bo", seat("review", "cases")), &world);

    assert_eq!(as_key, Ok(whole()));
    assert_eq!(
        as_region,
        Err(NotBuilt("a reader that is no stakeholder of what it reads"))
    );
}
