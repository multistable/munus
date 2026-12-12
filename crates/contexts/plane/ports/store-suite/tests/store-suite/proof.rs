// SPDX-License-Identifier: Apache-2.0
//! The suite's own proof: every clause fails against a store that has built nothing, and a store
//! that lacks a capability is not run on the clauses that need it, and fails every other.

use munus_store_suite::{beside, ledger};
use store::Capability;

use crate::ready;
use crate::unbuilt::Unbuilt;

/// The clauses that need a capability, each with it.
const NEEDING: [(&str, Capability); 3] = [
    ("racing_connections_one_lands", Capability::SeveralWriters),
    (
        "retrying_writers_are_serialised",
        Capability::SeveralWriters,
    ),
    (
        "refusals_and_signals_from_writers_at_once_are_each_kept",
        Capability::SeveralWriters,
    ),
];

/// Returns the name of every clause of the two groups, in the order they run.
fn every_name() -> Vec<&'static str> {
    let steps = ledger::Clause::ALL.iter().map(|clause| clause.name());
    let besides = beside::Clause::ALL.iter().map(|clause| clause.name());
    steps.chain(besides).collect()
}

/// Every clause fails against a store that has built nothing, and none holds.
///
/// Scenario: a factory of stores that answer every call of every group as not built and lack
/// no capability, run through every clause of a step and of what takes no revision.
///
/// Expected behavior:
/// - no clause holds, and none is left unrun;
/// - every clause breaks, each once, in the order of the two groups;
/// - each says that a call answered `not_built`.
#[test]
fn every_clause_fails_against_a_store_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = ready(ledger::every(&factory)).and(ready(beside::every(&factory)));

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

/// Each clause run alone by its member fails under its own name and sentence.
///
/// Scenario: a factory of stores that have built nothing, and each member of the two closed
/// sums of clauses, run alone; what varies is the member.
///
/// Expected behavior:
/// - each breaks under the member's name and the sentence it holds;
/// - the thirty-one names are each distinct.
#[test]
fn each_clause_run_alone_fails_under_its_own_name_and_sentence() {
    let factory = Unbuilt::lacking(&[]);

    let steps: Vec<_> = ledger::Clause::ALL
        .iter()
        .map(|clause| (*clause, ready(ledger::run(*clause, &factory))))
        .collect();
    let besides: Vec<_> = beside::Clause::ALL
        .iter()
        .map(|clause| (*clause, ready(beside::run(*clause, &factory))))
        .collect();

    for (clause, ran) in &steps {
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((clause.name(), clause.holds())));
    }
    for (clause, ran) in &besides {
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((clause.name(), clause.holds())));
    }
    let mut names = every_name();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 31);
}

/// A store that lacks every capability is not run on the clauses that need one, and fails every
/// other.
///
/// Scenario: a factory of stores that have built nothing and say they lack durability,
/// failover, a backup and several writers at once, run through every clause of the two groups.
///
/// Expected behavior:
/// - the three clauses of several writers at once, two of a step and one of what takes no
///   revision, are not run, each with the capability it needs;
/// - no clause holds;
/// - every other clause breaks, in the order of the two groups.
#[test]
fn a_store_that_lacks_every_capability_is_not_run_on_the_clauses_that_need_one() {
    let factory = Unbuilt::lacking(Capability::ALL);

    let run = ready(ledger::every(&factory)).and(ready(beside::every(&factory)));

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
/// - lacking several writers at once, only its three clauses are not run; lacking durability,
///   failover or a backup, none is, since no clause of these two groups needs one;
/// - no clause holds;
/// - every clause that is run breaks.
#[test]
fn each_capability_lacked_alone_keeps_from_running_only_the_clauses_that_need_it() {
    for capability in Capability::ALL {
        let factory = Unbuilt::lacking(std::slice::from_ref(capability));

        let run = ready(ledger::every(&factory)).and(ready(beside::every(&factory)));

        let due: Vec<_> = NEEDING
            .iter()
            .filter(|(_, needs)| needs == capability)
            .copied()
            .collect();
        assert_eq!(run.lacked(), due, "{capability:?}");
        assert_eq!(run.held(), Vec::<&str>::new(), "{capability:?}");
        assert_eq!(run.broken().len() + due.len(), 31, "{capability:?}");
    }
}
