// SPDX-License-Identifier: Apache-2.0
//! The storage suite's harness that ends a process in the middle of a commit, on the store on
//! Postgres: the process killed is a client, and the server stays up. Its case that must fail of
//! a child that acknowledges a step before its commit; and the pair, a step ended once its
//! commit's first flight is answered, on the commit as it ships, which holds, and on one whose
//! first flight opens no transaction, which breaks.
//!
//! The child is this test binary, started again with its test's exact name and the place, a
//! schema's name, in its environment: each kill test first asks whether it is that child, and if
//! so opens the store there and commits until it is ended. The child says each word of the
//! harness as a line on its standard output, which the parent reads back through the harness's
//! own parser; the binary's own lines are no word. The parent ends the child with a signal it
//! cannot catch and waits until the server has ended the child's transaction, landed where its
//! `COMMIT` was sent and else rolled back; then it checks the place by one statement of what a
//! store holds whole, on one connection its factory keeps.
//!
//! The run on every change is three tests of 20 kills, from the seeds 1, 2 and 113, each on a
//! place of its own, at least half of them inside a step; each also holds how many of its kills
//! spun from the child's start, which its seed alone decides, so that no two of them run one seed.
//! The long run is any of them with more kills, started by hand: `MUNUS_STORE_KILLS` gives their
//! count, as the store's hub says. A killed server is not held here.
//!
//! The pair stands at an instant the drawn kills reach only by chance: inside a commit, once its
//! first flight has moved the space's head and before any row of the step is written. Both halves
//! run one function, [`held_after_the_first_flight`], and differ by the opening of their child's
//! commits alone: the store's own, which begins its transaction, and the empty opening, under
//! which each statement commits alone. Each child commits three steps through the one write
//! and holds inside its fourth (`src/kills/held.rs`), and when it says so the parent asks the
//! server for the head's lock without waiting (`src/kills/running.rs`), so a half whose step never
//! reached the server is found.

mod held;
mod marked;
mod passing;
mod running;
mod schemas;

use std::io::Write;

use kernel::shape::ledger::{Id, Measure, Name, Space, Time, Window};
use store::{By, Error, Ledger};
use store_suite::kills::{self, Acknowledges, Harness, Tally, Word, Workload};
use store_suite::{Broken, Ran};

use self::held::Holding;
use self::running::{Holds, Probed};
use self::schemas::Schemas;
use crate::Schema;
use crate::commit::BEGIN;
use crate::scratch::{connected, made, named, runtime, url};

/// The variable that names the place a child opens; a process started with it is a child.
const PLACE: &str = "MUNUS_STORE_CHILD_PLACE";

/// The variable that says when a child acknowledges a step: `after` or `before` its commit.
const ACKNOWLEDGES: &str = "MUNUS_STORE_CHILD_ACKNOWLEDGES";

/// The variable that gives the count of kills of a long run, started by hand.
const KILLS: &str = "MUNUS_STORE_KILLS";

/// What each step of a child commits: this store refuses a step that serves, carries work, keys a
/// fact at a region or states what a fact counts in until it builds their reads, so its children
/// commit the plain steps.
const WORKLOAD: Workload = Workload::Plain;

/// The harness of each test of the run on every change: 20 kills on one place, at least half
/// inside a step, the seed its test's own.
const EVERY_CHANGE: Harness = Harness {
    kills: 20,
    per_place: 20,
    spins: 20_000,
    inside: 10,
    seed: 1,
    workload: WORKLOAD,
};

/// How many kills of a long run, started by hand, each place takes before the next.
const LONG_PER_PLACE: u64 = 30;

/// The harness each half of the pair runs: 30 kills on one place, each at the child's hold and so
/// inside a step, with the seed 6, whose first kill spins from the child's start, so that the
/// parent's wait for the hold is what ends the child there.
const PAIR: Harness = Harness {
    kills: 30,
    per_place: 30,
    spins: 20_000,
    inside: 30,
    seed: 6,
    workload: WORKLOAD,
};

/// The opening under which each statement of a commit commits alone: the half of the pair that
/// must break.
const NO_TRANSACTION: &str = "";

/// Names how a child commits: through the store itself, or held inside its fourth step, its
/// commits opened as the pair's half says.
#[derive(Clone, Copy, Debug)]
enum Commits {
    /// Through the store itself.
    Shipped,
    /// Through a handle that holds inside its fourth step, its commits opened so.
    Held(&'static str),
}

// jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
/// Writes one word of the child to its standard output, as the one line the parent reads.
#[expect(
    clippy::disallowed_methods,
    reason = "OUT-001: the harness's child speaks to its parent through its standard output alone, one word a line, which the parent reads back as words"
)]
fn say(word: &Word) {
    let mut out = std::io::stdout().lock();
    // A word the parent cannot read is lost with the child, which is being ended.
    let _ = writeln!(out, "{}", word.line()).and_then(|()| out.flush());
}

/// Runs as the harness's child when this process was started as one, opening its place and
/// committing as `commits` says until it is ended; returns whether it was a child.
fn child(commits: Commits) -> bool {
    let Ok(name) = std::env::var(PLACE) else {
        return false;
    };
    let acknowledges = match std::env::var(ACKNOWLEDGES).as_deref() {
        Ok("before") => Acknowledges::BeforeTheCommit,
        _ => Acknowledges::AfterTheCommit,
    };
    // jscpd:ignore-end
    runtime().block_on(async {
        let opened = Schema::opened(&url(), &name).await.map_err(Error::from);
        // Whatever stopped the child, it has said why.
        match (opened, commits) {
            (Ok(store), Commits::Shipped) => {
                let _ = kills::child(&store, WORKLOAD, acknowledges, |word| say(&word)).await;
            }
            (Ok(store), Commits::Held(opening)) => {
                let holding = Holding::new(&store, opening);
                let says = |word| {
                    holding.heard(&word);
                    say(&word);
                };
                let _ = kills::child(&holding, WORKLOAD, acknowledges, says).await;
            }
            (Err(error), _) => say(&Word::Stopped(format!(
                "`open` answered `{}`",
                error.code()
            ))),
        }
    });
    true
}

// jscpd:ignore-start: the three tests of the run on every change differ by their seed alone, and the kill harness's glue is each store's own, until one crate of tests holds it
/// Runs the harness's one clause on a place of its own, named by `word`, its children this binary
/// running `test`, from the seed given: the run on every change, or the long run where
/// `MUNUS_STORE_KILLS` gives its count, 30 kills on each place and half of them due inside a
/// step; returns how it ran and how its kills fell.
fn held_from(test: &'static str, word: &'static str, seed: u64) -> (Result<Ran, Broken>, Tally) {
    let factory = Schemas::new(test, word, Holds::Never);
    let harness = by_hand().map_or(
        Harness {
            seed,
            ..EVERY_CHANGE
        },
        |kills| Harness {
            kills,
            per_place: LONG_PER_PLACE,
            inside: kills / 2,
            seed,
            ..EVERY_CHANGE
        },
    );
    let (ran, tally) = runtime().block_on(kills::tallied(
        &factory,
        &harness,
        Acknowledges::AfterTheCommit,
    ));
    (ran, tally)
}

/// Returns the count of kills of a long run, where `MUNUS_STORE_KILLS` gives one.
fn by_hand() -> Option<u64> {
    std::env::var(KILLS)
        .ok()
        .and_then(|count| count.parse().ok())
}

/// Holds what one half of the pair gave: how the harness's clause ran, how its kills fell, and
/// what the server answered for the head's lock at each hold.
struct Pair {
    /// How the harness's one clause ran.
    ran: Result<Ran, Broken>,
    /// How the kills fell, as far as the run went.
    tally: Tally,
    /// What each child's hold found, in the order the children held.
    probed: Vec<Probed>,
}

/// Runs a half of the pair: the harness's clause on a place of its own, each child, this binary
/// running `test`, held inside its fourth step once its commit's first flight, opened as the
/// test's child says, is answered, and ended there; its places are named by `word`.
fn held_after_the_first_flight(test: &'static str, word: &'static str) -> Pair {
    let factory = Schemas::new(test, word, Holds::InsideAStep);
    let (ran, tally) = runtime().block_on(kills::tallied(
        &factory,
        &PAIR,
        Acknowledges::AfterTheCommit,
    ));
    Pair {
        ran,
        tally,
        probed: factory.probed(),
    }
}

/// Returns what broke the harness's one clause in a run, or none where nothing broke.
fn broke(run: &store_suite::Run) -> Option<String> {
    run.broken().first().map(|broken| broken.found.clone())
}

/// The kill harness holds on Postgres.
///
/// Scenario: a child process commits workload steps on a store in a schema of a real Postgres, and
/// is ended with a signal it cannot catch, 20 times on one place, the seed 1; after each kill the
/// server rolls back what the child left open, the store's check of what it holds runs, and the
/// store is read on a new handle (§9, clause 2). The drawn kills end the child wherever the machine
/// happens to be (opening, inside a step or between steps). With the tests from a second and a
/// third seed it is the run on every change; a long run started by hand gives the count in
/// `MUNUS_STORE_KILLS`, 30 on each place and half of them due inside a step.
///
/// Expected behavior:
/// - the harness's one clause holds: every acknowledged step is there, nothing half-written is,
///   and at least half the kills fell inside a step; it is not left unrun, since a store on
///   Postgres keeps what it commits;
/// - on every change, all 20 kills were made, 5 of them spun from the child's start, as the seed 1
///   alone decides.
#[test]
fn the_kill_harness_holds_on_postgres() {
    if child(Commits::Shipped) {
        return;
    }

    let (ran, tally) = held_from("kills::the_kill_harness_holds_on_postgres", "holds_one", 1);

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start);
    assert!(by_hand().is_some() || drawn == (20, 5), "{tally:?}");
}

/// The kill harness holds on Postgres from a second seed, on a place of its own.
///
/// Scenario: the run of `the_kill_harness_holds_on_postgres` from the seed 2, so that its 20 kills
/// fall at other steps and spins, on a place of its own; with the first seed's test and the third
/// it is the run on every change.
///
/// Expected behavior:
/// - the harness's one clause holds, and is not left unrun;
/// - on every change, all 20 kills were made, 2 of them spun from the child's start, as the seed 2
///   alone decides.
#[test]
fn the_kill_harness_holds_on_postgres_from_a_second_seed() {
    if child(Commits::Shipped) {
        return;
    }

    let (ran, tally) = held_from(
        "kills::the_kill_harness_holds_on_postgres_from_a_second_seed",
        "holds_two",
        2,
    );

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start);
    assert!(by_hand().is_some() || drawn == (20, 2), "{tally:?}");
}

/// The kill harness holds on Postgres from a third seed, on a place of its own.
///
/// Scenario: the run of `the_kill_harness_holds_on_postgres` from the seed 113, so that its 20
/// kills fall at other steps and spins, on a place of its own; the three seeds were chosen so that
/// their 60 kills aim at as many steps as the two seeds of 30 did; with the first two seeds' tests
/// it is the run on every change.
///
/// Expected behavior:
/// - the harness's one clause holds, and is not left unrun;
/// - on every change, all 20 kills were made, 3 of them spun from the child's start, as the seed
///   113 alone decides.
#[test]
fn the_kill_harness_holds_on_postgres_from_a_third_seed() {
    if child(Commits::Shipped) {
        return;
    }

    let (ran, tally) = held_from(
        "kills::the_kill_harness_holds_on_postgres_from_a_third_seed",
        "holds_three",
        113,
    );

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start);
    assert!(by_hand().is_some() || drawn == (20, 3), "{tally:?}");
}
// jscpd:ignore-end

/// A child that ends by itself is judged so, and not as ended by the signal.
///
/// Scenario: the run of 20 kills on a store on Postgres whose children are this binary asked for
/// a test of no name it holds, so each runs no test and ends by itself at once.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill;
/// - what it found is that the child ended by itself before it was ended.
#[test]
fn a_child_that_ends_by_itself_is_judged_so() {
    let factory = Schemas::new("kills::no test of this name", "ends", Holds::Never);

    let run = runtime().block_on(kills::every(
        &factory,
        &EVERY_CHANGE,
        Acknowledges::AfterTheCommit,
    ));

    let found = broke(&run).unwrap_or_default();
    assert!(found.starts_with("kill 0 of 20"), "{run}");
    assert!(
        found.ends_with("the child ended by itself before it was ended"),
        "{run}"
    );
}

/// A child that acknowledges a step before its commit breaks the kill harness at its first kill.
///
/// Scenario: the run of 20 kills from the seed 1 on a store on Postgres whose child acknowledges
/// its first three steps after their commits, then acknowledges the fourth, never commits it, says
/// that it holds there and waits; the harness ends it once it has said so: one of the suite's two
/// cases that must fail. It proves that what the harness reads after a kill finds a step
/// acknowledged and not kept; it says nothing of where in a step the drawn kills of the run that
/// must hold land.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill, aimed at the fourth step;
/// - the child's last words are `acknowledged 4` and `held 4`, and it said nothing after them;
/// - what it found is that the store holds step 3, where step 4 was acknowledged.
#[test]
fn a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness() {
    if child(Commits::Shipped) {
        return;
    }
    let factory = Schemas::new(
        "kills::a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness",
        "early",
        Holds::Never,
    );

    let run = runtime().block_on(kills::every(
        &factory,
        &EVERY_CHANGE,
        Acknowledges::BeforeTheCommit,
    ));

    assert_eq!(
        broke(&run).unwrap_or_default(),
        "kill 0 of 20, seed 1, aimed at step 4 with 15804 spins, after the child said \
         [`acknowledged 3`, `begun 4`, `acknowledged 4`, `held 4`]: the store holds step 3, where \
         step 4 was acknowledged",
        "{run}"
    );
}

/// A commit whose first flight opens no transaction breaks the kill harness at its first kill.
///
/// Scenario: the half of the pair that must break: a store on Postgres whose child commits through
/// the one write with the empty opening, so that each statement of a commit commits alone, run
/// through the one function the other half runs. Each child commits three steps and, inside its
/// fourth, once the commit's first flight has moved the space's head and before any row of the
/// step is written, says that it holds and waits; the harness ends it once it has said so, and the
/// parent asks the server for the head's lock without waiting. Its 30 kills run with the seed 6,
/// whose first kill spins from the child's start, so that the parent's wait for the hold is what
/// ends the child there. It proves that what the harness reads after a kill finds a step
/// half-written, where a kill falls inside it.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill, the child's last words `begun 4` and `held 4`;
/// - what it found is the store's check of what it holds, which finds a head that names no entry;
/// - at that hold no transaction held the head: the server gave its lock.
#[test]
fn a_commit_that_opens_no_transaction_breaks_the_kill_harness() {
    if child(Commits::Held(NO_TRANSACTION)) {
        return;
    }

    let pair = held_after_the_first_flight(
        "kills::a_commit_that_opens_no_transaction_breaks_the_kill_harness",
        "untransacted",
    );

    let found = pair
        .ran
        .map_or_else(|broken| broken.found, |held| format!("{held:?}"));
    assert_eq!(
        found,
        "kill 0 of 30, seed 6, aimed at step 0 with 12143 spins, after the child said [`begun 3`, \
         `acknowledged 3`, `begun 4`, `held 4`]: `sound` answered `unreadable`"
    );
    assert_eq!(pair.probed, [Probed::Free(4)]);
}

/// A commit in its transaction holds a step ended after its first flight, where the commit that
/// opens none breaks.
///
/// Scenario: the half of the pair that must hold: a store on Postgres whose child commits through
/// the one write as it ships, its first flight opening its `READ COMMITTED` transaction, run
/// through the one function the half with no transaction runs. Each child commits three steps
/// and, inside its fourth, once the first flight has moved the space's head inside that
/// transaction and before any row of the step is written, says that it holds and waits; the
/// parent asks the server for the head's lock without waiting, and the harness ends the child. Its
/// 30 kills on one place run with the seed 6. After each kill the server rolls the step back, the
/// harness runs the store's check and reads the store on a new handle (§9, clause 2); the next
/// child opens at the step before the one held, and takes that step again, whose acknowledgment
/// the next check holds.
///
/// Expected behavior:
/// - at each of the 30 holds, in steps 4, 7, 10 and on by three, the server answered that the
///   head's lock was not available, so the step had reached it and the case did not hold by
///   having sent nothing;
/// - the harness's clause holds: every acknowledged step is there, nothing of a held step is, the
///   check passes, and each held step but the last is taken again and lands;
/// - all 30 kills fell inside a step, 6 of them spun from the child's start, and after none did
///   the store hold a step that landed and was never acknowledged.
#[test]
fn a_commit_in_its_transaction_holds_where_the_commit_that_opens_none_breaks() {
    if child(Commits::Held(BEGIN)) {
        return;
    }

    let pair = held_after_the_first_flight(
        "kills::a_commit_in_its_transaction_holds_where_the_commit_that_opens_none_breaks",
        "transacted",
    );

    let held: Vec<Probed> = (0..30).map(|n| Probed::Locked(4 + 3 * n)).collect();
    assert_eq!(pair.probed, held, "{:?}", pair.ran);
    assert_eq!(pair.ran, Ok(Ran::Held), "{:?}", pair.ran);
    // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
    let tally = Tally {
        kills: 30,
        inside: 30,
        at_start: 6,
        landed_unacknowledged: 0,
        carried: 0,
    };
    assert_eq!(pair.tally, tally);
    // jscpd:ignore-end
}

/// A child of the pair that ends, or begins a step past the one it holds inside, before it says
/// that it holds is judged so.
///
/// Scenario: the run of 20 kills on a store on Postgres whose children are ended only once they
/// say that they hold: in one, the children are this binary asked for a test of no name it holds,
/// so each runs no test and its output ends at once; in the others they are this test's own, which
/// commit through the store itself and so never hold, once with the seed 1, whose first kill waits
/// for step 40, and once with the seed 6, whose first kill spins from the child's start, so that
/// the parent reads every word from the opening on. What varies is the child and the seed.
///
/// Expected behavior:
/// - each breaks at its first kill, saying that the child stopped before it was ended;
/// - the first, that its output ended before it said that it holds;
/// - the second, that it began step 40 without saying that it holds inside step 4;
/// - the third, that it began step 5 without saying that it holds inside step 4.
#[test]
fn a_child_of_the_pair_that_never_holds_is_judged_so() {
    if child(Commits::Shipped) {
        return;
    }
    let own = "kills::a_child_of_the_pair_that_never_holds_is_judged_so";
    let found: Vec<String> = [
        ("kills::no test of this name", "unheld_ends", 1),
        (own, "unheld_one", 1),
        (own, "unheld_six", 6),
    ]
    .into_iter()
    // jscpd:ignore-start: the kill harness's glue is each store's own, as the embedded store's is, until one crate of tests holds it
    .map(|(test, word, seed)| {
        let factory = Schemas::new(test, word, Holds::InsideAStep);
        let harness = Harness {
            seed,
            ..EVERY_CHANGE
        };
        let run = runtime().block_on(kills::every(
            &factory,
            &harness,
            Acknowledges::AfterTheCommit,
        ));
        broke(&run).unwrap_or_default()
    })
    .collect();

    let ends = [
        "the child stopped before it was ended: the child's output ended before it said that it \
         holds",
        "the child stopped before it was ended: the child began step 40 without saying that it \
         holds inside step 4",
        "the child stopped before it was ended: the child began step 5 without saying that it \
         holds inside step 4",
    ];
    for (found, end) in found.iter().zip(ends) {
        assert!(found.starts_with("kill 0 of 20"), "{found}");
        assert!(found.ends_with(end), "{found}");
    }
    // jscpd:ignore-end
}

/// The handle the pair's child commits through passes every other call of the port to the store.
///
/// Scenario: a new store on Postgres, and the handle the pair's child commits through, made on a
/// handle of it; each is asked a read by the id of a fact, the sum of a measure over a rolling
/// window, and the store's time.
///
/// Expected behavior:
/// - the store answers each, none as not built;
/// - the handle answers the read and the sum as the store does, and a time that is not before
///   the store's.
#[test]
fn the_pair_s_handle_passes_every_other_call_of_the_port_to_the_store() {
    runtime().block_on(async {
        let place = made(&connected().await, &named("passing", 0)).await;
        let store = place.open().await.unwrap();
        let holding = Holding::new(&store, BEGIN);
        let space = Space(Name("a".to_owned()));
        let measure = Measure {
            name: Name("sends".to_owned()),
        };
        let fact = || By::Facts(vec![Id("f".to_owned())]);

        let by_store = (
            store.read(&space, fact()).await,
            store
                .sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))
                .await,
            store.time().await,
        );
        let by_holding = (
            holding.read(&space, fact()).await,
            holding
                .sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))
                .await,
            holding.time().await,
        );

        assert!(
            by_store.0.is_ok() && by_store.1.is_ok() && by_store.2.is_ok(),
            "{by_store:?}"
        );
        assert_eq!((&by_holding.0, &by_holding.1), (&by_store.0, &by_store.1));
        assert!(
            matches!((by_holding.2, by_store.2), (Ok(later), Ok(before)) if later >= before),
            "{by_holding:?}"
        );
    });
}
