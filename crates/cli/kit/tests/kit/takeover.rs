// SPDX-License-Identifier: Apache-2.0
//! The journey `a-session-taken-over` through the driver in memory: it holds where the driver does
//! what the kit expects, comes to what each flaw makes of it, and is the one journey that some
//! flaws break.

use munus_kit::journey::{JOURNEYS, Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn takeover() -> &'static Journey {
    journey("a-session-taken-over")
}

/// The journey holds three invariants, and runs under nothing and each fault.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `nothing-lost`, `shown-before-done` and `endings-reach-the-sender`;
/// - it runs under nothing, under the answer lost and under the write failed, in that order.
#[test]
fn the_takeover_journey_holds_three_invariants_under_nothing_and_each_fault() {
    assert_eq!(
        takeover().holds,
        [
            Invariant::NothingLost,
            Invariant::ShownBeforeDone,
            Invariant::EndingsReachTheSender,
        ]
    );
    assert_eq!(
        takeover().under,
        [
            Under::Nothing,
            Under::Fault(Fault::LoseTheNextAnswer),
            Under::Fault(Fault::FailTheNextCommit),
        ]
    );
}

/// Through a driver that does what the kit expects, the journey holds under each condition.
///
/// Scenario: the driver in memory with no flaw; the journey run under nothing, and under each
/// fault armed for the second session's pull.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_takeover_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(takeover(), Flaw::None), [("held", ""); 3]);
}

/// A pull that leaves out what was reported shown breaks the journey at the second session's pull.
///
/// Scenario: the driver in memory whose pull leaves out of what it shows each task reported shown,
/// whichever session reported it; the journey run under each condition. The first session, which
/// died before it attended, reported each of the three.
///
/// Expected behavior:
/// - with no fault, the run breaks at the second session's pull, which shows nothing where two
///   tasks were due;
/// - under each fault, it breaks at that pull made again.
#[test]
fn a_pull_that_leaves_out_what_was_reported_breaks_the_journey_at_the_second_session_s_pull() {
    assert_eq!(
        ran(takeover(), Flaw::PullLeavesOutWhatWasReported),
        [
            ("broke", "the second session's pull"),
            ("broke", "the second session's pull again"),
            ("broke", "the second session's pull again")
        ]
    );
}

/// A second session that loses what the first had in hand breaks the journey at its start.
///
/// Scenario: the driver in memory that forgets, when a session starts where another was, each task
/// that one had taken; the journey run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read of what waits at the second session's start, where none of the
///   three does.
#[test]
fn a_start_that_loses_what_was_in_hand_breaks_the_journey_at_the_second_session_s_start() {
    assert_eq!(
        ran(takeover(), Flaw::StartLosesWhatWasInHand),
        [("broke", "read what waits at the second session's start"); 3]
    );
}

/// An attend that ends what its turn never showed breaks the journey at the read of what that
/// turn left out.
///
/// Scenario: the driver in memory whose attend ends each task in its agent's hands that was
/// reported shown, whether or not the turn showed it; the journey run under each condition. The
/// first session reported the middle one of the three too, which the second session's turn left
/// out.
///
/// Expected behavior:
/// - each run breaks at the read of what the attended turn left out, where no task waits and one
///   was due.
#[test]
fn an_attend_that_ends_what_its_turn_never_showed_breaks_the_journey_at_what_it_left_out() {
    assert_eq!(
        ran(takeover(), Flaw::AttendEndsWhatWasReported),
        [("broke", "read what the attended turn left out"); 3]
    );
}

/// A turn that outlives its session breaks the journey at the second session's pull.
///
/// Scenario: the driver in memory that takes the second session's turn for the first session's of
/// the same name; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the run breaks at the second session's pull, which shows all three tasks
///   where the two it names were due;
/// - under each fault, it breaks at that pull made again.
#[test]
fn a_turn_that_outlives_its_session_breaks_the_journey_at_the_second_session_s_pull() {
    assert_eq!(
        ran(takeover(), Flaw::TurnsOutliveTheirSession),
        [
            ("broke", "the second session's pull"),
            ("broke", "the second session's pull again"),
            ("broke", "the second session's pull again")
        ]
    );
}

/// A start, a pull, a turn or an attend that fails only where a session takes over from another
/// breaks only the journeys in which one does.
///
/// Scenario: every journey the kit lists, each under each thing it runs under, through the driver
/// in memory with one of four flaws: a pull that leaves out what was reported shown; a start that
/// loses what was in hand; an attend that ends what was reported shown; a turn that outlives its
/// session. Six journeys start a session where another was: this one, three whose sessions die
/// showing a task until it is set aside, one whose sessions die showing a task around a turn that
/// finished, and one whose sessions die showing a task after a turn that pulled it earlier
/// finished later; none reports a cursor until its last.
///
/// Expected behavior:
/// - with the pull that leaves out what was reported shown, and with the attend that ends it, the
///   journeys with a run that does not hold are this one alone;
/// - with the start that loses what was in hand, and with the turn that outlives its session, they
///   are this one and the four journeys whose sessions die showing a task until it is set aside,
///   `a-task-set-aside`, `two-tasks-set-aside-in-one-pull`,
///   `a-pull-whose-tasks-are-all-set-aside` and `a-turn-that-pulled-earlier-finished-later`: the
///   first flaw loses the task their sessions die showing, and the second makes their turns one,
///   which never ends unfinished, so the task is never set aside;
/// - with the start that loses what was in hand, they are also
///   `a-finished-turn-starts-the-count-again`, whose second session finds nothing to pull; the turn
///   that outlives its session leaves it held, since its task is shown in every turn and set aside
///   in none.
#[test]
fn what_fails_only_across_two_sessions_breaks_only_journeys_where_a_session_takes_over() {
    let alone: &[&str] = &["a-session-taken-over"];
    let both: &[&str] = &[
        "a-session-taken-over",
        "a-task-set-aside",
        "two-tasks-set-aside-in-one-pull",
        "a-pull-whose-tasks-are-all-set-aside",
        "a-turn-that-pulled-earlier-finished-later",
    ];
    let again: &[&str] = &["a-finished-turn-starts-the-count-again"];
    let lost: &[&str] = &[&both[..4], again, &both[4..]].concat();
    for (flaw, due) in [
        (Flaw::PullLeavesOutWhatWasReported, alone),
        (Flaw::StartLosesWhatWasInHand, lost),
        (Flaw::AttendEndsWhatWasReported, alone),
        (Flaw::TurnsOutliveTheirSession, both),
    ] {
        let breaks: Vec<&str> = JOURNEYS
            .iter()
            .filter(|journey| ran(journey, flaw).iter().any(|(came, _)| *came != "held"))
            .map(|journey| journey.word)
            .collect();
        assert_eq!(breaks, due, "{flaw:?}");
    }
}

/// A pull that shows less than what was said, or less than it names, breaks the journey at the
/// first pull that shows it.
///
/// Scenario: the driver in memory that gives what was said of a task at its first showing alone;
/// then the one whose pull fetches the first task it names alone; the journey run under each
/// condition.
///
/// Expected behavior:
/// - what is said once breaks each run whose second session is shown a task the first was shown:
///   at its pull with no fault, and at that pull made again under each fault;
/// - the pull that fetches one task breaks each run at the first session's pull, which names
///   three.
#[test]
fn a_pull_that_says_or_fetches_less_breaks_the_journey_at_the_first_pull_that_shows_it() {
    assert_eq!(
        ran(takeover(), Flaw::SaysItOnce),
        [
            ("broke", "the second session's pull"),
            ("broke", "the second session's pull again"),
            ("broke", "the second session's pull again")
        ]
    );
    assert_eq!(
        ran(takeover(), Flaw::PullFetchesTheFirstAlone),
        [("broke", "the first session's pull"); 3]
    );
}

/// A pull made again that fetches its tasks again breaks the run whose lost keep is made again.
///
/// Scenario: the driver in memory whose pull, made again in its turn, fetches again a task the
/// turn fetched; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, each turn pulls once, and the run holds;
/// - with the second session's pull's answer lost, its keep landed, and the pull made again breaks:
///   it shows each task twice;
/// - with that pull's write failed, nothing was kept, the pull made again shows each once, and the
///   run holds.
#[test]
fn a_pull_made_again_that_fetches_twice_breaks_the_run_with_the_lost_keep() {
    assert_eq!(
        ran(takeover(), Flaw::PullCountedTwice),
        [
            ("held", ""),
            ("broke", "the second session's pull again"),
            ("held", "")
        ]
    );
}

/// An ending served twice, or an attend that ends nothing, breaks the journey at the read of what
/// the attended turn showed.
///
/// Scenario: the driver in memory that serves each ending twice; then the one that keeps no
/// cursor, so that the second session's attend, which only the first session's cursors let end
/// anything, completes nothing; the journey run under each condition.
///
/// Expected behavior:
/// - each run of each breaks at the read of what the attended turn showed: the ending comes twice
///   where it was due once, and then not at all.
#[test]
fn an_ending_served_twice_or_never_breaks_the_journey_at_what_the_attended_turn_showed() {
    for flaw in [Flaw::ServesTwice, Flaw::CursorKeepsNothing] {
        assert_eq!(
            ran(takeover(), flaw),
            [("broke", "read what the attended turn showed"); 3],
            "{flaw:?}"
        );
    }
}

/// A fault the driver accepts and never injects leaves each faulted run not built.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; the journey run under
/// each condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the second session's pull is answered, and the run is not built at that
///   pull under the fault.
#[test]
fn a_fault_never_injected_leaves_the_takeover_s_faulted_runs_not_built() {
    assert_eq!(
        ran(takeover(), Flaw::DropsTheFault),
        [
            ("held", ""),
            ("not built", "the second session's pull under the fault"),
            ("not built", "the second session's pull under the fault")
        ]
    );
}
