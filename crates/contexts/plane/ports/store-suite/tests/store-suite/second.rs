// SPDX-License-Identifier: Apache-2.0
//! The proof of the courier's, the followers' and the operator's clauses and of the harness that
//! ends a process: every one fails against a store that has built nothing, and a store that lacks
//! a capability is not run on the clauses that need it and is asked nothing for them.

use std::sync::PoisonError;

use munus_store_suite::{Broken, Ran, Run, courier, followers, operator};
use store::Capability;

use crate::ready;
use crate::unbuilt::Unbuilt;

/// The clauses of these groups that need a capability, each with it.
const NEEDING: [(&str, Capability); 10] = [
    (
        "a_restore_puts_back_what_a_backup_holds_and_begins_its_era",
        Capability::Backup,
    ),
    (
        "a_backup_is_at_one_revision_beside_a_writer",
        Capability::Backup,
    ),
    (
        "after_a_restore_the_order_and_the_time_go_on_and_never_back",
        Capability::Backup,
    ),
    (
        "a_restore_of_an_era_not_after_the_store_s_is_refused_and_puts_nothing_back",
        Capability::Backup,
    ),
    (
        "what_the_sink_or_the_supply_answers_stops_a_backup_or_a_restore",
        Capability::Backup,
    ),
    (
        "a_restore_puts_back_what_takes_no_revision_but_never_a_count",
        Capability::Backup,
    ),
    (
        "a_signal_decided_at_a_place_a_restore_lost_moves_no_due_time",
        Capability::Backup,
    ),
    (
        "a_lost_place_restored_into_a_new_one_goes_on_past_the_highest_revision_issued",
        Capability::Backup,
    ),
    (
        "a_backup_is_read_without_its_restore_at_the_heads_and_the_time_it_holds",
        Capability::Backup,
    ),
    (
        "each_count_is_the_highest_made_id_of_its_kind",
        Capability::Backup,
    ),
];

/// Returns each clause of these groups by its name and its sentence, with how it ran alone.
fn each_alone(factory: &Unbuilt) -> Vec<(&'static str, &'static str, Result<Ran, Broken>)> {
    let couriers = courier::Clause::ALL.iter().map(|clause| {
        (
            clause.name(),
            clause.holds(),
            ready(courier::run(*clause, factory)),
        )
    });
    let followed = followers::Clause::ALL.iter().map(|clause| {
        let ran = ready(followers::run(*clause, factory));
        (clause.name(), clause.holds(), ran)
    });
    let operated = operator::Clause::ALL.iter().map(|clause| {
        let ran = ready(operator::run(*clause, factory));
        (clause.name(), clause.holds(), ran)
    });
    couriers.chain(followed).chain(operated).collect()
}

/// Returns the name of every clause of these groups, in the order they run.
fn every_name() -> Vec<&'static str> {
    let couriers = courier::Clause::ALL.iter().map(|clause| clause.name());
    let followed = followers::Clause::ALL.iter().map(|clause| clause.name());
    let operated = operator::Clause::ALL.iter().map(|clause| clause.name());
    couriers.chain(followed).chain(operated).collect()
}

/// Returns a run of every clause of these groups on the stores the factory makes.
fn every(factory: &Unbuilt) -> Run {
    ready(courier::every(factory))
        .and(ready(followers::every(factory)))
        .and(ready(operator::every(factory)))
}

/// Every clause of these groups fails against a store that has built nothing, and none holds.
///
/// Scenario: a factory of stores that answer every call of every group as not built and lack no
/// capability, run through every clause of the courier, of followers and of the operator.
///
/// Expected behavior:
/// - no clause holds, and none is left unrun;
/// - every clause breaks, each once, in the order of the groups;
/// - each says that a call answered `not_built`.
#[test]
fn every_clause_of_these_groups_fails_against_a_store_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = every(&factory);

    assert_eq!(run.held(), Vec::<&str>::new());
    assert_eq!(run.lacked(), Vec::new());
    let broken = run.broken();
    assert_eq!(
        broken
            .iter()
            .map(|broken| broken.clause)
            .collect::<Vec<_>>(),
        every_name()
    );
    assert!(
        broken
            .iter()
            .all(|broken| broken.found.ends_with("answered `not_built`")),
        "{run}"
    );
}

/// Each clause of these groups run alone by its member fails under its own name and sentence.
///
/// Scenario: a factory of stores that have built nothing, and each member of the closed sums of
/// the courier's, the followers' and the operator's clauses, run alone; what varies is the
/// member.
///
/// Expected behavior:
/// - each breaks under the member's name and the sentence it holds;
/// - the twenty-nine names are each distinct.
#[test]
fn each_clause_of_these_groups_run_alone_fails_under_its_own_name_and_sentence() {
    let factory = Unbuilt::lacking(&[]);

    let ran = each_alone(&factory);

    for (name, holds, ran) in &ran {
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((*name, *holds)));
    }
    let mut names = every_name();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 29);
}

/// A store that lacks every capability is not run on the clauses that need one, asks it nothing
/// for them, and fails every other.
///
/// Scenario: a factory of stores that have built nothing and say they lack durability,
/// failover, a backup and several writers at once, whose stores keep every call they are asked
/// in one list; first each clause that needs a backup, run alone, then every clause of the
/// groups.
///
/// Expected behavior:
/// - the ten clauses of a backup are not run, each with the capability, and the store was asked
///   no call for them;
/// - no clause holds;
/// - every other clause breaks, in the order of the groups.
#[test]
fn a_store_that_lacks_every_capability_is_not_run_on_the_clauses_that_need_one_nor_asked() {
    let factory = Unbuilt::lacking(Capability::ALL);
    let asked = factory.asked();

    let alone: Vec<_> = operator::Clause::ALL
        .iter()
        .filter(|clause| NEEDING.iter().any(|(name, _)| *name == clause.name()))
        .map(|clause| ready(operator::run(*clause, &factory)))
        .collect();
    let calls = asked.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let run = every(&factory);

    assert_eq!(alone, vec![Ok(Ran::Lacked(Capability::Backup)); 10]);
    assert_eq!(calls, Vec::<&str>::new());
    assert_eq!(run.lacked(), NEEDING);
    assert_eq!(run.held(), Vec::<&str>::new());
    let rest: Vec<_> = every_name()
        .into_iter()
        .filter(|name| NEEDING.iter().all(|(needing, _)| needing != name))
        .collect();
    assert_eq!(
        run.broken()
            .iter()
            .map(|broken| broken.clause)
            .collect::<Vec<_>>(),
        rest
    );
}

/// Each capability lacked alone keeps from running only the clauses that need it.
///
/// Scenario: factories of stores that have built nothing, each saying it lacks one capability:
/// durability, failover, a backup, or several writers at once. What varies is the capability.
///
/// Expected behavior:
/// - lacking a backup, only its ten clauses are not run; lacking durability, failover or
///   several writers at once, none of these groups' clauses is;
/// - no clause holds;
/// - every clause that is run breaks.
#[test]
fn each_capability_lacked_alone_keeps_from_running_only_the_clauses_that_need_it() {
    for capability in Capability::ALL {
        let factory = Unbuilt::lacking(std::slice::from_ref(capability));

        let run = every(&factory);

        let due: Vec<_> = NEEDING
            .iter()
            .filter(|(_, needs)| needs == capability)
            .copied()
            .collect();
        assert_eq!(run.lacked(), due, "{capability:?}");
        assert_eq!(run.held(), Vec::<&str>::new(), "{capability:?}");
        assert_eq!(run.broken().len() + due.len(), 29, "{capability:?}");
    }
}
