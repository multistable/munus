// SPDX-License-Identifier: Apache-2.0
//! The storage suite's clauses on a real Postgres, each a test of its own, so that each is timed
//! alone and nextest runs them side by side; the test that the list is whole, read from the eight
//! modules' own text by the suite's `census`; the test that the kill harness's clauses are each
//! run by the crate's kill tests, read from `src/kills.rs`; and the test that no two clauses name
//! their places alike, so that tests in one process never meet.
//!
//! | Module | Its tests |
//! |---|---|
//! | `ledger` | one for each member of `store_suite::ledger::Clause`, the clauses of a step |
//! | `carried` | one for each member of `store_suite::ledger::carried::Clause`, what a step carries |
//! | `counted` | one for each member of `store_suite::ledger::counted::Clause`, what counts |
//! | `turns` | one for each member of `store_suite::ledger::turns::Clause`, the turns |
//! | `beside` | one for each member of `store_suite::beside::Clause`, what takes no revision |
//! | `courier` | one for each member of `store_suite::courier::Clause`, the courier |
//! | `followers` | one for each member of `store_suite::followers::Clause`, followers |
//! | `operator` | one for each member of `store_suite::operator::Clause`, the operator |
//!
//! A test of these modules is named as its clause, its doc opens with the clause's sentence, and
//! its body is one form: it runs the clause by its member through the suite's runner for one
//! clause, on places named by the clause's word, and asserts that the clause held. The kill
//! harness's clauses start children of the crate's own test binary, so they are run by its unit
//! tests, `src/kills.rs`, beside the cases that must fail.

mod beside;
mod carried;
mod counted;
mod courier;
mod followers;
mod ledger;
mod operator;
mod turns;

use std::collections::BTreeSet;

use store_suite::beside::Clause as Beside;
use store_suite::census::{Form, Group, Sum};
use store_suite::courier::Clause as Courier;
use store_suite::followers::Clause as Followers;
use store_suite::kills::Clause as Kills;
use store_suite::ledger::Clause as Step;
use store_suite::ledger::carried::Clause as Carried;
use store_suite::ledger::counted::Clause as Counted;
use store_suite::ledger::turns::Clause as Turned;
use store_suite::operator::Clause as Operator;

/// The text of the crate's kill tests, which name each clause of the kill harness they run.
const KILLS: &str = include_str!("../../src/kills.rs");

/// How the eight modules write the one form: places that are each a schema of a real Postgres,
/// each clause driven on a runtime of its own.
const FORM: Form = Form {
    on: "on Postgres",
    factory: "Schemas::named",
    drive: "runtime().block_on",
};

/// Returns the eight groups whose clauses are each a test of their own, each with the tests its
/// module writes: the four of a step, then the four beside it.
fn groups() -> Vec<Group> {
    of_a_step().into_iter().chain(beside_it()).collect()
}

/// Returns the groups of a step, of what it carries, of what counts and of the turns.
fn of_a_step() -> [Group; 4] {
    [
        Group::new(
            FORM,
            Sum {
                group: "a step",
                runner: "ledger::run",
                all: Step::ALL,
                name: Step::name,
                holds: Step::holds,
            },
            "clauses/ledger.rs",
            ledger::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "what a step carries",
                runner: "carried::run",
                all: Carried::ALL,
                name: Carried::name,
                holds: Carried::holds,
            },
            "clauses/carried.rs",
            carried::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "what counts",
                runner: "counted::run",
                all: Counted::ALL,
                name: Counted::name,
                holds: Counted::holds,
            },
            "clauses/counted.rs",
            counted::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "the turns",
                runner: "turns::run",
                all: Turned::ALL,
                name: Turned::name,
                holds: Turned::holds,
            },
            "clauses/turns.rs",
            turns::TEXT,
        ),
    ]
}

/// Returns the groups of what takes no revision, of the courier, of followers and of the
/// operator.
fn beside_it() -> [Group; 4] {
    [
        Group::new(
            FORM,
            Sum {
                group: "what takes no revision",
                runner: "beside::run",
                all: Beside::ALL,
                name: Beside::name,
                holds: Beside::holds,
            },
            "clauses/beside.rs",
            beside::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "the courier",
                runner: "courier::run",
                all: Courier::ALL,
                name: Courier::name,
                holds: Courier::holds,
            },
            "clauses/courier.rs",
            courier::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "followers",
                runner: "followers::run",
                all: Followers::ALL,
                name: Followers::name,
                holds: Followers::holds,
            },
            "clauses/followers.rs",
            followers::TEXT,
        ),
        Group::new(
            FORM,
            Sum {
                group: "the operator",
                runner: "operator::run",
                all: Operator::ALL,
                name: Operator::name,
                holds: Operator::holds,
            },
            "clauses/operator.rs",
            operator::TEXT,
        ),
    ]
}

/// Every member of the eight groups has its test on Postgres under its name, and every test of
/// theirs names one.
///
/// Scenario: the members of the storage suite's closed sums of the clauses of a step, of what a
/// step carries, of what counts, of the turns, of what takes no revision, of the courier, of
/// followers and of the operator, each with its clause's name and sentence; and the tests of the
/// modules `ledger`, `carried`, `counted`, `turns`, `beside`, `courier`, `followers` and
/// `operator` as the crate holds them, each read as its name, its body and its doc's first
/// paragraph.
///
/// Expected behavior:
/// - each member has a test, named as its clause, whose body runs it through its group's runner
///   and asserts that it held;
/// - each test is named as a clause of its group, and its body is that one form;
/// - each test's doc opens with its clause's sentence.
#[test]
fn every_member_of_the_eight_groups_has_its_test_under_its_name_and_every_test_names_one() {
    let groups = groups();

    let untested: Vec<String> = groups.iter().flat_map(Group::untested).collect();
    let unnamed: Vec<String> = groups.iter().flat_map(Group::unnamed).collect();
    let unsaid: Vec<String> = groups.iter().flat_map(Group::unsaid).collect();

    assert_eq!(untested, Vec::<String>::new());
    assert_eq!(unnamed, Vec::<String>::new());
    assert_eq!(unsaid, Vec::<String>::new());
}

/// Returns whether the crate's kill tests call a clause of the kill harness, under the suite's
/// module `kills`: by its function, or by `tallied`, which runs the one clause and gives its tally.
fn called(clause: Kills) -> bool {
    let by = |function: &str| KILLS.contains(&format!("kills::{function}("));
    match clause {
        Kills::AcknowledgedStepsOutliveTheEndOfTheirProcess => by(clause.name()) || by("tallied"),
    }
}

/// Every clause of the kill harness is run by the crate's kill tests.
///
/// Scenario: the members of the storage suite's closed sum of the kill harness's clauses, and the
/// text of the crate's kill tests, `src/kills.rs`, which start children of the crate's own test
/// binary and so are its unit tests. The harness's one clause may be run through the suite's
/// `tallied`, which runs it as its function does and gives the tally of its kills beside it.
///
/// Expected behavior:
/// - the kill tests call each member's clause under the suite's module `kills`, by its function
///   or, for the one clause, by `tallied`.
#[test]
fn every_clause_of_the_kill_harness_is_run_by_the_crate_s_kill_tests() {
    let unrun: Vec<&str> = Kills::ALL
        .iter()
        .filter(|clause| !called(**clause))
        .map(|clause| clause.name())
        .collect();

    assert_eq!(unrun, Vec::<&str>::new());
}

/// Each clause's places are named by a word that no other clause's are.
///
/// Scenario: every member of the eight groups, and the word that opens the name of each schema
/// its test makes, as when every test runs in one process at once.
///
/// Expected behavior:
/// - no two members, of one group or of the eight, have one word.
#[test]
fn each_clause_s_places_are_named_by_a_word_that_no_other_clause_s_are() {
    let steps = Step::ALL.iter().map(|clause| ledger::word(*clause));
    let carries = Carried::ALL.iter().map(|clause| carried::word(*clause));
    let counts = Counted::ALL.iter().map(|clause| counted::word(*clause));
    let turned = Turned::ALL.iter().map(|clause| turns::word(*clause));
    let besides = Beside::ALL.iter().map(|clause| beside::word(*clause));
    let couriers = Courier::ALL.iter().map(|clause| courier::word(*clause));
    let following = Followers::ALL.iter().map(|clause| followers::word(*clause));
    let operators = Operator::ALL.iter().map(|clause| operator::word(*clause));
    let words: Vec<String> = steps
        .chain(carries)
        .chain(counts)
        .chain(turned)
        .chain(besides)
        .chain(couriers)
        .chain(following)
        .chain(operators)
        .collect();

    let distinct: BTreeSet<&String> = words.iter().collect();

    assert_eq!(distinct.len(), words.len(), "{words:?}");
}
