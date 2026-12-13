// SPDX-License-Identifier: Apache-2.0
//! A step on the task at its line that lands while the pull that sets it aside is made: its
//! sender's cancel, or its expiry by the courier. Wherever it lands, what the pull answers and the
//! turn it keeps agree, and the showing that a session's death then counts follows the answer.

use std::collections::BTreeMap;

use kernel::project::{Seen, Thing};
use kernel::saying::turn;
use kernel::shape::ledger::{Id, Name};
use munus_machine::{Acted, Failed, Heard};
use wire::Refusal;

use super::super::super::moved::{acting, lands, position};
use super::super::super::signals::{pulling, signalled};
use super::super::super::who;
use super::{SECOND, die, poisoned, session};
use crate::moving::Point;
use crate::space::{World, agent, answered};

/// What lands on `task-1` while the pull is made, through another machine on the same store.
#[derive(Clone, Copy, Debug)]
enum Landing {
    /// Ana's `cancel` of it.
    Cancel,
    /// A courier's pass past its deadline, which ends it `expired`.
    Expiry,
}

/// A space at the time `at` where two of bo's sessions in a row died showing `task-1`, ana sent
/// bo `task-2`, which he took, and his third session died showing both.
fn three_died(place: &str, at: u64) -> World {
    let world = poisoned(place);
    die(&world, 1..3, &["task-1"]);
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    die(&world, 3..4, &["task-1", "task-2"]);
    world.at(at);
    world
}

/// Arms `landing` on `world`'s store at `point`, made through another machine on that store.
fn arm(world: &World, point: Point, landing: Landing) {
    let another = world.another();
    world.machine.store().arm(point, move || match landing {
        Landing::Cancel => {
            let line = acting("ana", "m1", "cancel", "task-1", "");
            let cancel = serde_json::from_str(&line).unwrap();
            let canceled = answered(another.act(&who("ana"), &BTreeMap::new(), &cancel));
            assert!(matches!(canceled, Ok(Acted::Receipt(_))), "{canceled:?}");
        }
        Landing::Expiry => {
            let passed = answered(another.react());
            assert!(passed.is_ok(), "{passed:?}");
        }
    });
}

/// The pull of both tasks into `fourth`.
fn fourth() -> String {
    pulling("fourth", &["task-1", "task-2"])
}

/// The tasks a pull's answer shows, by their ids, in its order; none for a refusal `not_held`.
fn shown_by(heard: &Result<Heard, Failed>) -> Vec<String> {
    match heard {
        Ok(Heard::Kept(kept)) => {
            let line = serde_json::to_value(kept).unwrap();
            let shown = line["pull"]["shown"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            (shown.iter())
                .filter_map(|each| each["task"].as_str().map(str::to_owned))
                .collect()
        }
        Ok(Heard::Refused { refusal, rule }) => {
            assert_eq!((refusal, rule), (&Refusal::not_held(), &None));
            Vec::new()
        }
        Err(failed) => panic!("the pull failed: {failed:?}"),
    }
}

/// The tasks the turn `fourth` fetched, as the store keeps it; none where no such turn fetched
/// `task-2`, the one task it may fetch.
fn kept_by_fourth(world: &World) -> Vec<String> {
    (world.shown("task-2").iter())
        .filter(|kept| turn::key(kept).2 == Name("fourth".to_owned()))
        .flat_map(|kept| {
            turn::fetched(kept)
                .iter()
                .map(|fetched| fetched.task.0.clone())
        })
        .collect()
}

/// The showings in a row of `task-2`, as ana, who sent it, reads them.
fn showings(world: &World) -> u32 {
    match world.read("ana", agent("ana"), Thing::Task(Id("task-2".to_owned()))) {
        Ok(Seen::Task { showings, .. }) => showings,
        other => panic!("task-2 did not read: {other:?}"),
    }
}

/// One pull of both tasks into `fourth` with a step on `task-1` landing in one window, and what
/// came of it.
struct Run {
    /// The window, in words.
    place: String,
    /// Where the step landed.
    window: Point,
    /// How `task-1` reads after the pull, to ana.
    position: String,
    /// The tasks the pull's answer shows.
    shown: Vec<String>,
    /// The tasks its turn keeps.
    kept: Vec<String>,
    /// The showings in a row of `task-2` once bo's fourth session has died.
    showings: u32,
}

impl Run {
    /// Whether the step landed, the answer shows what the turn keeps, and `task-2` counts the
    /// third session's showing, and one more only where the answer showed it.
    fn agrees(&self) -> bool {
        self.position == "closed"
            && self.shown == self.kept
            && self.showings == 1 + u32::from(!self.shown.is_empty())
    }
}

/// Which half of a pull's windows a test lands a step in: the first half of its reads, or the
/// rest of them and its commit, so that each test takes about half the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Half {
    /// The first half of the windows.
    First,
    /// The rest, the commit the last.
    Second,
}

/// Returns the halves of `windows`, a pull's windows in their order: the first takes half of them,
/// rounded down, and the second the rest, so that each window is in one half alone.
fn halves(windows: &[Point]) -> (&[Point], &[Point]) {
    windows.split_at(windows.len() / 2)
}

/// What an undisturbed pull of both tasks at the time `at` shows, and each run with `landing`
/// landing in a window of its own of `half`, from all of them: before each of the reads that pull
/// makes, then before its commit, the last.
fn raced(landing: Landing, at: u64, half: Half) -> (Vec<String>, Vec<Run>) {
    let quiet = three_died(&format!("raced-quiet-{landing:?}"), at);
    let before = quiet.machine.store().reads();
    let undisturbed = shown_by(&signalled(&quiet, "bo", &fourth()));
    let reads = quiet.machine.store().reads() - before;
    let windows: Vec<Point> = ((0..reads).map(Point::Read).chain([Point::Commit])).collect();
    let (first, second) = halves(&windows);
    let chosen = match half {
        Half::First => first,
        Half::Second => second,
    };
    let runs = (chosen.iter().copied())
        .map(|window| {
            let place = format!("raced-{landing:?}-{window:?}");
            let world = three_died(&place, at);
            arm(&world, window, landing);
            let shown = shown_by(&signalled(&world, "bo", &fourth()));
            let kept = kept_by_fourth(&world);
            lands(&world, "bo", &session(5));
            Run {
                position: position(&world, "task-1"),
                showings: showings(&world),
                place,
                window,
                shown,
                kept,
            }
        })
        .collect();
    (undisturbed, runs)
}

/// The places of the runs that do not agree.
fn disagreeing(runs: &[Run]) -> Vec<&str> {
    (runs.iter())
        .filter(|run| !run.agrees())
        .map(|run| run.place.as_str())
        .collect()
}

/// Whether the last run's step landed before the commit, and its pull was refused.
fn refused_at_the_commit(runs: &[Run]) -> bool {
    runs.last()
        .is_some_and(|run| run.window == Point::Commit && run.shown.is_empty())
}

/// Wherever its sender's cancel of the task at the line lands in the first half of the pull's
/// windows, the pull's answer and the turn it keeps agree, and the showings counted follow the
/// answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: through the wire, two of bo's sessions in a row die showing `task-1`, and his third
/// session dies showing `task-1` and `task-2`. His fourth pulls both into `fourth`, and ana's
/// `cancel` of `task-1` lands, through another machine, before one of the first half of that
/// pull's reads. Then his fourth session dies too.
///
/// Expected behavior:
/// - where nothing lands, the pull shows `task-2`;
/// - the half holds a window;
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not.
#[test]
fn the_answer_and_the_turn_agree_wherever_a_cancel_lands_in_the_first_half() {
    let (undisturbed, runs) = raced(Landing::Cancel, 0, Half::First);

    assert_eq!(undisturbed, ["task-2"]);
    assert!(!runs.is_empty());
    assert_eq!(disagreeing(&runs), Vec::<&str>::new());
}

/// Wherever its sender's cancel of the task at the line lands in the second half of the pull's
/// windows, the pull's answer and the turn it keeps agree, and the showings counted follow the
/// answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: as in the first half, ana's `cancel` of `task-1` landing before one of the rest of
/// that pull's reads, or before its commit.
///
/// Expected behavior:
/// - where nothing lands, the pull shows `task-2`;
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not;
/// - landing before the pull's commit, after it was decided, the cancel moves the pull, which is
///   refused `not_held` and keeps no turn.
#[test]
fn the_answer_and_the_turn_agree_wherever_a_cancel_lands_in_the_second_half() {
    let (undisturbed, runs) = raced(Landing::Cancel, 0, Half::Second);

    assert_eq!(undisturbed, ["task-2"]);
    assert_eq!(disagreeing(&runs), Vec::<&str>::new());
    assert!(refused_at_the_commit(&runs));
}

/// Wherever the courier's pass that ends the task at the line `expired` lands in the first half of
/// the pull's windows, the pull's answer and the turn it keeps agree, and the showings counted
/// follow the answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: as for a cancel, but at the deadline of `task-1`, and in the cancel's place a
/// courier's pass, through another machine, which ends `task-1` `expired`, landing before one of
/// the first half of the pull's reads.
///
/// Expected behavior:
/// - where nothing lands, the pull shows `task-2`;
/// - the half holds a window;
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not.
#[test]
fn the_answer_and_the_turn_agree_wherever_an_expiry_lands_in_the_first_half() {
    let (undisturbed, runs) = raced(Landing::Expiry, 7_200, Half::First);

    assert_eq!(undisturbed, ["task-2"]);
    assert!(!runs.is_empty());
    assert_eq!(disagreeing(&runs), Vec::<&str>::new());
}

/// Wherever the courier's pass that ends the task at the line `expired` lands in the second half
/// of the pull's windows, the pull's answer and the turn it keeps agree, and the showings counted
/// follow the answer.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: as in the first half, the pass landing before one of the rest of the pull's reads, or
/// before its commit.
///
/// Expected behavior:
/// - where nothing lands, the pull shows `task-2`;
/// - wherever it lands, `task-1` reads `closed` after the pull;
/// - the tasks the pull's answer shows are the tasks its turn `fourth` keeps: `task-2`, or none
///   where the pull is refused `not_held`;
/// - once the fourth session has died, `task-2` counts one showing more than the third session's
///   where the answer showed it, and none more where it did not;
/// - landing before the pull's commit, the pass moves the pull, which is refused `not_held` and
///   keeps no turn.
#[test]
fn the_answer_and_the_turn_agree_wherever_an_expiry_lands_in_the_second_half() {
    let (undisturbed, runs) = raced(Landing::Expiry, 7_200, Half::Second);

    assert_eq!(undisturbed, ["task-2"]);
    assert_eq!(disagreeing(&runs), Vec::<&str>::new());
    assert!(refused_at_the_commit(&runs));
}

/// The two halves of a pull's windows take each window once, the commit the second's last.
///
/// Scenario: the windows of a pull of eleven reads, then its commit, and of one of no read.
///
/// Expected behavior:
/// - the first half holds the first six reads, and the second the rest and the commit;
/// - with no read, the first half is empty and the second holds the commit.
#[test]
fn the_halves_of_a_pull_s_windows_take_each_window_once() {
    let windows: Vec<Point> = ((0..11).map(Point::Read).chain([Point::Commit])).collect();
    let (first, second) = halves(&windows);
    let commit = [Point::Commit];

    assert_eq!([first, second].concat(), windows);
    assert_eq!((first.len(), second.last()), (6, Some(&Point::Commit)));
    assert_eq!(halves(&commit), (&[][..], &commit[..]));
}
