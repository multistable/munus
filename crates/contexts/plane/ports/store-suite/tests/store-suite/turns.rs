// SPDX-License-Identifier: Apache-2.0
//! The suite's own proof of the group of the turns: every clause fails against a store that has
//! built nothing, and a store that lacks a backup is not run on the restore's clause.

use munus_store_suite::ledger::turns::{self, Clause};
use store::Capability;

use crate::ready;
use crate::unbuilt::Unbuilt;

/// Returns the name of every clause of the group, in the order they run.
fn every_name() -> Vec<&'static str> {
    Clause::ALL.iter().map(|clause| clause.name()).collect()
}

/// Every clause of the turns fails against a store that has built nothing.
///
/// Scenario: a factory of stores that answer every call of every group as not built and lack no
/// capability, run through every clause of the turns.
///
/// Expected behavior:
/// - no clause holds, and none is left unrun;
/// - every clause breaks, each once, in the group's order;
/// - each says that a call answered `not_built`.
#[test]
fn every_clause_of_the_turns_fails_against_a_store_that_has_built_nothing() {
    let factory = Unbuilt::lacking(&[]);

    let run = ready(turns::every(&factory));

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

/// Each clause of the turns, run alone by its member, fails under its own name and
/// sentence.
///
/// Scenario: a factory of stores that have built nothing, and each member of the group's closed
/// sum, run alone; what varies is the member.
///
/// Expected behavior:
/// - each breaks under the member's name and the sentence it holds;
/// - the nine names are each distinct.
#[test]
fn each_clause_of_the_turns_run_alone_fails_under_its_own_name_and_sentence() {
    let factory = Unbuilt::lacking(&[]);

    for clause in Clause::ALL {
        let ran = ready(turns::run(*clause, &factory));
        let broken = ran.as_ref().map_err(|broken| (broken.clause, broken.holds));
        assert_eq!(broken, Err((clause.name(), clause.holds())));
    }
    let mut names = every_name();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 9);
}

/// A store that lacks a backup is not run on the restore's clause of the turns, and
/// fails every other.
///
/// Scenario: a factory of stores that have built nothing and say they lack a backup, run through
/// every clause of the turns.
///
/// Expected behavior:
/// - the restore's clause is not run, for the backup it lacks;
/// - no clause holds;
/// - every other clause breaks, in the group's order.
#[test]
fn a_store_that_lacks_a_backup_is_not_run_on_the_restore_s_clause_of_the_turns() {
    let factory = Unbuilt::lacking(&[Capability::Backup]);

    let run = ready(turns::every(&factory));

    let restore = Clause::ARestoreKeepsTheTurnsAsItsBackupHeldThem.name();
    assert_eq!(run.lacked(), [(restore, Capability::Backup)]);
    assert_eq!(run.held(), Vec::<&str>::new());
    let rest: Vec<_> = every_name()
        .into_iter()
        .filter(|name| *name != restore)
        .collect();
    assert_eq!(
        run.broken()
            .iter()
            .map(|broken| broken.clause)
            .collect::<Vec<_>>(),
        rest
    );
}
