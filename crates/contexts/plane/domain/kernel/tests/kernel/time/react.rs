// SPDX-License-Identifier: Apache-2.0
//! The courier's pass (§8.2): the ends of holds by lease or term, then the expiries of gated acts,
//! then the deadlines of tasks, each the plane's own entry, the same as an act records of what
//! falls due on its way; the order of each kind; its rounds; every reaction it has not built, which
//! stops the whole pass; and the door's clauses of time, its retries and a reply that comes too
//! late; what has fallen due, one thing apart from the next (`apart`); and the reaction to a restore,
//! a decider of its own (`restore`).

mod apart;
mod doors;
mod expired;
mod holds;
mod restore;
mod stops;
mod tasks;
pub(crate) mod wakes;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Effect, Entry, Id, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::{Breaks, Hold, Holder, Lease};

use crate::saying::world::World;
use crate::talk::{declaration, name, principal, seat};

/// A space whose owner declared `agent` under a lease of `silence` that work breaks, kept alive
/// by no heartbeat, and a term of `term` where one is given, in which each of `agents` registered
/// its own agent's seat at 0, in that order.
pub fn leased(silence: u64, term: Option<u64>, agents: &[&str]) -> World {
    let mut world = World::default();
    let mut agent = declaration();
    agent.lease = Some(Lease {
        silence: Time(silence),
        breaks: Breaks::Work,
    });
    agent.keepalive = Some(false);
    agent.term = term.map(Time);
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: agent,
        }),
    );
    for who in agents {
        let take = Take {
            seat: seat("agent", who),
            incarnation: None,
        };
        world.must(who, None, Stated::Take(Taking::Seat(take)));
    }
    world
}

/// The id of `who`'s registration.
pub fn registration(world: &World, who: &str) -> Id {
    world
        .state
        .facts
        .values()
        .filter_map(crate::saying::world::facts::as_hold)
        .find_map(|hold| match hold {
            Hold::Live(live) => {
                (live.holder == Holder::Principal(principal(who))).then(|| live.id.clone())
            }
            Hold::Ended(_) => None,
        })
        .expect("a live registration")
}

/// Each `end` the plane recorded since revision `after`, as its word, when it was due, when it was
/// recorded and what it names.
pub fn ends(world: &World, after: usize) -> Vec<(Said, Outcome, Time, Vec<Effect>)> {
    world.state.entries[after..]
        .iter()
        .filter(|entry| entry.act == Act::Reaction(Reaction::End))
        .map(|entry: &Entry| {
            (
                entry.declared.said[0].clone(),
                entry.outcome,
                entry.time,
                entry.effects.clone(),
            )
        })
        .collect()
}

/// An `end` stating `word`, due at `due`, recorded at `now`, of `fact`.
pub fn end(word: &str, due: u64, now: u64, fact: &Id) -> (Said, Outcome, Time, Vec<Effect>) {
    (
        Said::Name(name(word)),
        Outcome::Applied { due: Time(due) },
        Time(now),
        vec![Effect::from(fact.clone())],
    )
}

/// What falls due by a time is each fact whose due time has come by it, at it and before, and
/// nothing later.
///
/// Scenario: under a lease of 10 that work breaks and a term of 5, ana and bo registered their
/// agents' seats at 0, and ana sent bo `task-1` with a deadline of 8; what falls due is read by 4,
/// 5, 8 and 9 (§5; §8.2).
///
/// Expected behavior:
/// - nothing by 4; the two registrations by 5; they and `task-1` by 8 and by 9.
#[test]
fn what_falls_due_by_a_time_is_each_fact_whose_due_time_has_come_by_it() {
    use munus_kernel::shape::ledger::Fact;
    let mut world = leased(10, Some(5), &["ana", "bo"]);
    let mut stated = crate::saying::acts::send(&seat("agent", "bo"), Vec::new());
    stated.deadline = Some(Time(8));
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let fact = |id: &Id| world.state.facts.get(id).cloned().expect("a fact");
    let held = vec![
        fact(&registration(&world, "ana")),
        fact(&registration(&world, "bo")),
    ];
    let sent = [held.clone(), vec![fact(&crate::saying::acts::one())]].concat();

    let due: Vec<Vec<Fact>> = [4, 5, 8, 9]
        .into_iter()
        .map(|at| munus_kernel::ledger::state::due(&world.state, Time(at)))
        .collect();

    assert_eq!(due, [vec![], held, sent.clone(), sent]);
}

/// What falls due by a time is each fact by the due time the step that last put it keyed, as a
/// store keeps it: a role changed by a step that puts none of its holds leaves each due when it
/// was, and an amendment of the role, which puts each live hold again, moves it.
///
/// Scenario: under a lease of 10, ana and bo registered at 0. In one copy of the state, a step
/// puts `agent` with a lease of 3 and nothing else; in another, the owner amends `agent` to a
/// lease of 3 (§3.3; §8.2).
///
/// Expected behavior:
/// - after the step that puts the role alone, nothing falls due by 5;
/// - after the amendment, both registrations fall due by 5.
#[test]
fn what_falls_due_is_what_the_step_that_last_put_each_fact_keyed() {
    use munus_kernel::ledger::state::{due, stated};
    use munus_kernel::shape::ledger::Fact;
    let world = leased(10, None, &["ana", "bo"]);
    let mut shorter = world
        .state
        .roles
        .get(&name("agent"))
        .cloned()
        .expect("agent");
    shorter.lease = Some(Lease {
        silence: Time(3),
        breaks: Breaks::Work,
    });
    let role_alone = stated(world.state.clone(), &[Fact::Role(shorter)]);
    let mut amended = world;
    let mut agent = declaration();
    agent.lease = Some(Lease {
        silence: Time(3),
        breaks: Breaks::Work,
    });
    agent.keepalive = Some(false);
    amended.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("agent"),
            declaration: agent,
        }),
    );
    let held: Vec<Id> = ["ana", "bo"]
        .iter()
        .map(|who| registration(&amended, who))
        .collect();

    let ids = |facts: Vec<Fact>| -> Vec<Id> {
        let mut ids: Vec<Id> = (facts.iter())
            .filter_map(crate::saying::world::facts::as_hold)
            .map(|hold| match hold {
                Hold::Live(live) => live.id.clone(),
                Hold::Ended(ended) => ended.id.clone(),
            })
            .collect();
        ids.sort();
        ids
    };
    let mut sorted = held;
    sorted.sort();

    assert_eq!(due(&role_alone, Time(5)), Vec::<Fact>::new());
    assert_eq!(ids(due(&amended.state, Time(5))), sorted);
}
