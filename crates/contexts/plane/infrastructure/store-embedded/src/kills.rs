// SPDX-License-Identifier: Apache-2.0
//! The storage suite's harness that ends a process in the middle of a commit, on the store on a
//! file; its case that must fail of a child that acknowledges a step before its commit; and the
//! pair, a step ended after its rows and before its head on the store as it ships, which holds,
//! and on the store with no journal, which breaks.
//!
//! The child is this test binary, started again with its test's exact name and the place in its
//! environment: each kill test first asks whether it is that child, and if so commits until it
//! is ended. The child says each word of the harness as a line on its standard output, which the
//! parent reads back through the harness's own parser; the binary's own lines are no word. The
//! parent ends the child with a signal it cannot catch, and checks the place with SQLite's own
//! check of the file.
//!
//! The run on every change is three tests of 20 kills, from the seeds 1, 2 and 113, each on a
//! place of its own, at least half of them inside a step, drawn wherever the machine happens to
//! be; each also holds how many of its kills spun from the child's start, which its seed alone
//! decides, so that no two of them run one seed. The long run is any of them with more kills,
//! started by hand: `MUNUS_STORE_KILLS` gives their count, as the store's hub says. The child that
//! acknowledges first holds itself once it has acknowledged the step it never commits, and is
//! ended there, so its case breaks at its first kill on any machine.
//!
//! The pair stands at the one instant the drawn kills seldom reach and a journal is there for:
//! after a step's rows are written and before the space's head moves, with part of the step
//! already out of SQLite's cache. Both halves run one function, [`held_after_the_rows`], that
//! takes the opener of every connection on the place and nothing else: the store's own opener
//! with a cache of one page that spills (`file::spilling`), and the same cache with no journal
//! (`file::unjournalled`). Each child commits three steps through the one write and holds inside
//! its fourth (`src/kills/held.rs`), and the parent reads the store's files when the step begins
//! and when the child holds, so a half that wrote nothing of its step is found
//! (`src/kills/running.rs`).

mod files;
mod held;
mod marked;
mod passing;
mod running;

use std::io::Write;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use kernel::shape::ledger::{Id, Measure, Name, Space, Time, Window};
use store::{By, Ledger};
use store_suite::kills::{self, Acknowledges, Harness, Tally, Word, Workload};
use store_suite::{Broken, Factory, Ran};

use self::files::{Files, Opened, handle};
use self::held::Holding;
use self::running::{Holds, Reached};
use crate::Clock;
use crate::file::{self, Opener};

// jscpd:ignore-start: the kill harness's glue is each store's own, as the store on Postgres's is, until one crate of tests holds it
/// The variable that names the place a child opens; a process started with it is a child.
const PLACE: &str = "MUNUS_STORE_CHILD_PLACE";

/// The variable that says when a child acknowledges a step: `after` or `before` its commit.
const ACKNOWLEDGES: &str = "MUNUS_STORE_CHILD_ACKNOWLEDGES";

/// The variable that gives the count of kills of a long run, started by hand.
const KILLS: &str = "MUNUS_STORE_KILLS";

/// What each step of a child commits: this store builds the reads of what a step carries, so its
/// children carry, and what they carried is read after each kill.
const WORKLOAD: Workload = Workload::Carrying;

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
// jscpd:ignore-end

/// A clock that stands at one time: no clause of the harness reads the store's time.
struct Still;

impl Clock for Still {
    fn now(&self) -> Time {
        Time(1)
    }
}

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

/// Runs as the harness's child when this process was started as one, opening its place as
/// `opened` says and committing until it is ended, held inside its fourth step where it is a
/// child of the pair; returns whether it was a child.
fn child(opened: Opened) -> bool {
    child_held(opened, opened.holds())
}

/// Runs as the harness's child as [`child`] does, held inside its fourth step where `holds`
/// says, whatever its opener; returns whether it was a child.
fn child_held(opened: Opened, holds: Holds) -> bool {
    let Some(path) = std::env::var_os(PLACE) else {
        return false;
    };
    let acknowledges = match std::env::var(ACKNOWLEDGES).as_deref() {
        Ok("before") => Acknowledges::BeforeTheCommit,
        _ => Acknowledges::AfterTheCommit,
    };
    match handle(PathBuf::from(path).as_path(), opened) {
        // Whatever stopped the child, it has said why.
        Ok(store) if holds == Holds::InsideAStep => {
            let holding = Holding::new(&store);
            let says = |word| {
                holding.heard(&word);
                say(&word);
            };
            let _ = drive(kills::child(&holding, WORKLOAD, acknowledges, says));
        }
        Ok(store) => {
            let _ = drive(kills::child(&store, WORKLOAD, acknowledges, |word| {
                say(&word);
            }));
        }
        Err(error) => say(&Word::Stopped(format!(
            "`open` answered `{}`",
            error.code()
        ))),
    }
    true
}

/// Drives a future on the current thread to its end, parking the thread until it is woken, and
/// giving way to the scheduler first where the future woke itself, so that a look of a clause is
/// a turn of the scheduler's and work beside it on another thread runs, as `Factory::patience`
/// counts it.
pub(crate) fn drive<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let unpark = Arc::new(Unpark {
        thread: thread::current(),
        woken: AtomicBool::new(false),
    });
    let waker = Waker::from(Arc::clone(&unpark));
    let mut context = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(given) = future.as_mut().poll(&mut context) {
            return given;
        }
        if unpark.woken.swap(false, Ordering::SeqCst) {
            thread::yield_now();
        }
        thread::park();
    }
}

/// A waker that unparks the thread that drives a future, and keeps that it was woken.
struct Unpark {
    /// The thread that drives the future.
    thread: Thread,
    /// Whether it was woken since the driver last looked.
    woken: AtomicBool,
}

impl Wake for Unpark {
    fn wake(self: Arc<Self>) {
        self.woken.store(true, Ordering::SeqCst);
        self.thread.unpark();
    }
}

/// Holds what one half of the pair gave: its opener's settings read back, how the harness's
/// clause ran, how its kills fell, and what each held step had left in the store's files.
struct Pair {
    /// `journal_mode`, `cache_size` and `cache_spill`, as a connection of the opener answers them.
    settings: [String; 3],
    /// How the harness's one clause ran.
    ran: Result<Ran, Broken>,
    /// How the kills fell, as far as the run went.
    tally: Tally,
    /// What each child's hold reached, in the order the children held.
    reached: Vec<Reached>,
}

/// Runs a half of the pair: the harness's clause on a place whose every connection, the child's
/// and the parent's, `opener` opens, each child held inside its fourth step after its rows and
/// before its head and ended there; the child is this binary running `test`.
fn held_after_the_rows(test: &'static str, opener: Opener) -> Pair {
    let factory = Files::new(test, Opened::Held(opener));
    let place = drive(factory.place()).unwrap();
    let connection = opener(&place.path).unwrap();
    let setting = |name: &str| -> String {
        connection
            .query_row(
                &format!("SELECT CAST({name} AS TEXT) FROM pragma_{name}"),
                [],
                |row| row.get(0),
            )
            .unwrap()
    };
    let settings = ["journal_mode", "cache_size", "cache_spill"].map(setting);
    drop((connection, place));

    let (ran, tally) = drive(kills::tallied(
        &factory,
        &PAIR,
        Acknowledges::AfterTheCommit,
    ));

    Pair {
        settings,
        ran,
        tally,
        reached: factory.reached(),
    }
}

// jscpd:ignore-start: the three tests of the run on every change differ by their seed alone, and the kill harness's glue is each store's own, until one crate of tests holds it
/// Runs the harness's one clause on a place of its own, its children this binary running `test`,
/// from the seed given: the run on every change, or the long run where `MUNUS_STORE_KILLS` gives
/// its count, 30 kills on each place and half of them due inside a step; returns how it ran and
/// how its kills fell.
fn held_from(test: &'static str, seed: u64) -> (Result<Ran, Broken>, Tally) {
    let factory = Files::new(test, Opened::Shipped);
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
    let (ran, tally) = drive(kills::tallied(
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

/// The kill harness holds on the store on a file.
///
/// Scenario: a child process commits workload steps on a store on a file, each of which serves an
/// item, is work under a hold and keys a new fact at a region, and is ended with a
/// signal it cannot catch, 20 times on one place, the seed 1; after each kill SQLite's check of the
/// file runs and the store is read on a new handle, what the steps carried among it (§9, clause 2).
/// The drawn kills end the child
/// wherever the machine happens to be (opening, recovering, inside a step or between steps), so
/// that what the store does at instants no one chose is held too; the instants a kill must reach
/// are held by construction, beside it. With the tests from a second and a third seed it is the
/// run on every change; a long run started by hand gives the count in `MUNUS_STORE_KILLS`, 30 on
/// each place and half of them due inside a step.
///
/// Expected behavior:
/// - the harness's one clause holds: every acknowledged step is there, nothing half-written is,
///   and at least half the kills fell inside a step; it is not left unrun, since a store on a file
///   keeps what it commits;
/// - on every change, all 20 kills were made, 5 of them spun from the child's start, as the seed 1
///   alone decides, and after each of the 20 the harness read what the steps carried.
#[test]
fn the_kill_harness_holds_on_a_file() {
    if child(Opened::Shipped) {
        return;
    }

    let (ran, tally) = held_from("kills::the_kill_harness_holds_on_a_file", 1);

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start, tally.carried);
    assert!(by_hand().is_some() || drawn == (20, 5, 20), "{tally:?}");
}

/// The kill harness holds on the store on a file from a second seed, on a place of its own.
///
/// Scenario: the run of `the_kill_harness_holds_on_a_file` from the seed 2, so that its 20 kills
/// fall at other steps and spins, on a place of its own; with the first seed's test and the third
/// it is the run on every change.
///
/// Expected behavior:
/// - the harness's one clause holds, and is not left unrun;
/// - on every change, all 20 kills were made, 2 of them spun from the child's start, as the seed 2
///   alone decides, and after each of the 20 the harness read what the steps carried.
#[test]
fn the_kill_harness_holds_on_a_file_from_a_second_seed() {
    if child(Opened::Shipped) {
        return;
    }

    let (ran, tally) = held_from(
        "kills::the_kill_harness_holds_on_a_file_from_a_second_seed",
        2,
    );

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start, tally.carried);
    assert!(by_hand().is_some() || drawn == (20, 2, 20), "{tally:?}");
}

/// The kill harness holds on the store on a file from a third seed, on a place of its own.
///
/// Scenario: the run of `the_kill_harness_holds_on_a_file` from the seed 113, so that its 20 kills
/// fall at other steps and spins, on a place of its own; the three seeds were chosen so that their
/// 60 kills aim at as many steps as the 60 of one seed did; with the first two seeds' tests it is
/// the run on every change.
///
/// Expected behavior:
/// - the harness's one clause holds, and is not left unrun;
/// - on every change, all 20 kills were made, 3 of them spun from the child's start, as the seed
///   113 alone decides, and after each of the 20 the harness read what the steps carried.
#[test]
fn the_kill_harness_holds_on_a_file_from_a_third_seed() {
    if child(Opened::Shipped) {
        return;
    }

    let (ran, tally) = held_from(
        "kills::the_kill_harness_holds_on_a_file_from_a_third_seed",
        113,
    );

    assert_eq!(ran, Ok(Ran::Held), "{ran:?}");
    let drawn = (tally.kills, tally.at_start, tally.carried);
    assert!(by_hand().is_some() || drawn == (20, 3, 20), "{tally:?}");
}
// jscpd:ignore-end

/// Returns what broke the harness's one clause in a run, or none where nothing broke.
fn broke(run: &store_suite::Run) -> Option<String> {
    run.broken().first().map(|broken| broken.found.clone())
}

/// A child that ends by itself is judged so, and not as ended by the signal.
///
/// Scenario: a test of the run on every change, 20 kills, on a store on a file whose children are
/// this binary asked for a test of no name it holds, so each runs no test and ends by itself at
/// once.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill;
/// - what it found is that the child ended by itself before it was ended.
#[test]
fn a_child_that_ends_by_itself_is_judged_so() {
    let factory = Files::new("kills::no test of this name", Opened::Shipped);

    // jscpd:ignore-start: the kill harness's glue is each store's own, as the store on Postgres's is, until one crate of tests holds it
    let run = drive(kills::every(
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
    // jscpd:ignore-end
}

/// A child that acknowledges a step before its commit breaks the kill harness at its first kill.
///
/// Scenario: a test of the run on every change, 20 kills with the seed 1, on a store on a file
/// whose child acknowledges its first three steps after their commits, then acknowledges the
/// fourth, never commits it, says that it holds there and waits; the harness ends it once it has
/// said so: one of the suite's two cases that must fail. It proves that what the harness reads
/// after a kill finds a step acknowledged and not kept, where a kill falls inside that fault; it
/// says nothing of where in a step the drawn kills of the run that must hold land.
///
/// Expected behavior:
/// - the harness's clause breaks at its first kill, aimed at the fourth step;
/// - the child's last words are `acknowledged 4` and `held 4`, and it said nothing after them;
/// - what it found is that the store holds step 3, where step 4 was acknowledged.
#[test]
fn a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness() {
    if child(Opened::Shipped) {
        return;
    }
    let factory = Files::new(
        "kills::a_child_that_acknowledges_before_its_commit_breaks_the_kill_harness",
        Opened::Shipped,
    );

    // jscpd:ignore-start: the kill harness's glue is each store's own, as the store on Postgres's is, until one crate of tests holds it
    let run = drive(kills::every(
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
    // jscpd:ignore-end
}

/// A store whose connections keep no journal breaks the kill harness at its first kill.
///
/// Scenario: the half of the pair that must break: a store on a file whose child and checks open
/// every connection with its journal off and a page cache of one page that spills, by an opener
/// only this crate's tests have, run through the one function the other half runs. Each child
/// commits three steps through the one write and, inside its fourth, once the step's rows are
/// written and before the space's head moves, says that it holds and waits; the harness ends it
/// once it has said so. Its 30 kills run with the seed 6, whose first kill spins from the child's
/// start, so that the parent's wait for the hold is what ends the child there. It proves that what
/// the harness reads after a kill finds a step half-written, where a kill falls inside it. A
/// connection of that opener is read first.
///
/// Expected behavior:
/// - the opener's connection keeps no journal, a cache of one page, and spills its cache;
/// - the harness's clause breaks at its first kill, the child's last words `begun 4` and `held 4`;
/// - what it found is the place's own: SQLite's check of the file, or a read by party that is no
///   whole step, as the page SQLite still keeps decides;
/// - at that hold, part of step 4 had reached the store's files.
#[test]
fn a_store_that_keeps_no_journal_breaks_the_kill_harness() {
    if child(Opened::Held(file::unjournalled)) {
        return;
    }

    let pair = held_after_the_rows(
        "kills::a_store_that_keeps_no_journal_breaks_the_kill_harness",
        file::unjournalled,
    );

    assert_eq!(pair.settings, ["off", "1", "1"]);
    let found = pair
        .ran
        .map_or_else(|broken| broken.found, |held| format!("{held:?}"));
    let (at, why) = found.split_once("]: ").unwrap_or_default();
    assert_eq!(
        at,
        "kill 0 of 30, seed 6, aimed at step 0 with 12143 spins, after the child said [`begun 3`, \
         `acknowledged 3`, `begun 4`, `held 4`",
        "{found}"
    );
    let unsound = why == "`sound` answered `unreadable`";
    let not_whole = why.starts_with("a read of the workload's facts by party saw ")
        && why.ends_with(", which is no whole step");
    assert!(unsound || not_whole, "{found}");
    assert_eq!(pair.reached, [Reached::Part(4)]);
}

/// A store that keeps its journal holds a step ended after its rows and before its head, where
/// the store with no journal breaks.
///
/// Scenario: the half of the pair that must hold: a store on a file whose child and checks open
/// every connection by the store's own opener, in the write-ahead log with every commit flushed,
/// and then give it a page cache of one page that spills, run through the one function the half
/// with no journal runs. Each step also serves an item, is work under a hold and keys a new fact at a
/// region, which the harness reads back after each kill. Each child commits three steps through the one write and, inside its
/// fourth, once the step's rows are written and before the space's head moves, says that it holds
/// and waits, frames of its step in the write-ahead log with no commit frame after them; the
/// harness ends it once it has said so. Its 30 kills on one place run with the seed 6. After each
/// kill the harness runs SQLite's check of the file and reads the store on a new handle (§9,
/// clause 2); the next child on the place opens at the step before the one held, which the
/// harness holds, and takes that step again, whose acknowledgment the next check holds. A
/// connection of the opener is read first.
///
/// Expected behavior:
/// - at each of the 30 holds, in steps 4, 7, 10 and on by three, part of the step had reached
///   the store's files, so that the case did not hold by having written nothing;
/// - the harness's clause holds: every acknowledged step is there, nothing of a held step is,
///   SQLite's check passes, and each held step but the last is taken again and lands;
/// - all 30 kills fell inside a step, 6 of them spun from the child's start, and after none
///   did the store hold a step that landed and was never acknowledged;
/// - after each of the 30 the harness read what the steps carried;
/// - the opener's connection is in the write-ahead log, with a cache of one page that spills.
#[test]
fn a_store_that_keeps_its_journal_holds_where_the_store_with_no_journal_breaks() {
    if child(Opened::Held(file::spilling)) {
        return;
    }

    let pair = held_after_the_rows(
        "kills::a_store_that_keeps_its_journal_holds_where_the_store_with_no_journal_breaks",
        file::spilling,
    );

    let held: Vec<Reached> = (0..30).map(|n| Reached::Part(4 + 3 * n)).collect();
    assert_eq!(
        pair.reached, held,
        "a hold at which nothing of its step had reached the store's files shows nothing: {:?}",
        pair.ran
    );
    assert_eq!(pair.ran, Ok(Ran::Held), "{:?}", pair.ran);
    let tally = Tally {
        kills: 30,
        inside: 30,
        at_start: 6,
        landed_unacknowledged: 0,
        carried: 30,
    };
    assert_eq!(pair.tally, tally);
    assert_eq!(pair.settings, ["wal", "1", "1"]);
}

/// A child of the store with no journal that ends, or begins a step past the one it holds
/// inside, before it says that it holds is judged so.
///
/// Scenario: a test of the run on every change, 20 kills, on a store on a file whose connections
/// keep no journal, its children ended only once they say that they hold: in one, the children are
/// this binary asked for a test of no name it holds, so each runs no test and its output ends at
/// once; in the others they are this test's own, which commit through the store itself and so never
/// hold, once with the seed 1, whose first kill waits for step 40, and once with the seed 6, whose
/// first kill spins from the child's start, so that the parent reads every word from the opening
/// on. What varies is the child and the seed.
///
/// Expected behavior:
/// - each breaks at its first kill, saying that the child stopped before it was ended;
/// - the first, that its output ended before it said that it holds;
/// - the second, that it began step 40 without saying that it holds inside step 4;
/// - the third, that it began step 5 without saying that it holds inside step 4.
#[test]
fn a_child_with_no_journal_that_never_holds_is_judged_so() {
    if child_held(Opened::Held(file::unjournalled), Holds::Never) {
        return;
    }
    let own = "kills::a_child_with_no_journal_that_never_holds_is_judged_so";
    let found: Vec<String> = [("kills::no test of this name", 1), (own, 1), (own, 6)]
        .into_iter()
        .map(|(test, seed)| {
            let factory = Files::new(test, Opened::Held(file::unjournalled));
            let harness = Harness {
                seed,
                ..EVERY_CHANGE
            };
            let run = drive(kills::every(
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
}

/// The handle the child with no journal commits through passes every other call of the port to
/// the store.
///
/// Scenario: an empty store in memory, and the handle the child with no journal commits through,
/// made on a handle of it; each is asked a read by the id of a fact, the sum of a measure over a
/// rolling window, and the store's time.
///
/// Expected behavior:
/// - the store answers each, none as not built;
/// - the handle answers each as the store does.
#[test]
fn the_child_with_no_journal_passes_every_other_call_of_the_port_to_the_store() {
    let place = crate::Memory::new("the child's handle", Still).unwrap();
    let store = place.open().unwrap();
    let holding = Holding::new(&store);
    let space = Space(Name("a".to_owned()));
    let measure = Measure {
        name: Name("sends".to_owned()),
    };

    let by_store = (
        drive(store.read(&space, By::Facts(vec![Id("f".to_owned())]))),
        drive(store.sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))),
        drive(store.time()),
    );
    let by_holding = (
        drive(holding.read(&space, By::Facts(vec![Id("f".to_owned())]))),
        drive(holding.sum(&space, &measure, &[], Window::Rolling(Time(10)), Time(1))),
        drive(holding.time()),
    );

    assert!(
        by_store.0.is_ok() && by_store.1.is_ok() && by_store.2.is_ok(),
        "{by_store:?}"
    );
    assert_eq!(by_holding, by_store);
}
