// SPDX-License-Identifier: Apache-2.0
//! The journeys `a-question-shown-and-answered` and `a-question-back-and-its-reply` through the
//! driver in memory: each holds where the driver does what the kit expects, and comes to what each
//! flaw makes of it.

use munus_kit::journey::{Journey, Under};
use munus_kit::{Fault, Invariant};

use crate::ideal::{Flaw, journey, ran};

/// The journey.
fn question() -> &'static Journey {
    journey("a-question-shown-and-answered")
}

/// The journey holds three invariants, and runs under nothing and each fault.
///
/// Scenario: the journey as the kit lists it.
///
/// Expected behavior:
/// - it holds `shown-before-done`, `endings-reach-the-sender` and `nothing-lost`;
/// - it runs under nothing, under the answer lost and under the write failed, in that order.
#[test]
fn the_question_journey_holds_three_invariants_under_nothing_and_each_fault() {
    assert_eq!(
        question().holds,
        [
            Invariant::ShownBeforeDone,
            Invariant::EndingsReachTheSender,
            Invariant::NothingLost,
        ]
    );
    assert_eq!(
        question().under,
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
/// fault armed for the pull's keep and again for the answer's write.
///
/// Expected behavior:
/// - each run holds.
#[test]
fn the_question_journey_holds_through_a_driver_that_does_what_the_kit_expects() {
    assert_eq!(ran(question(), Flaw::None), [("held", ""); 3]);
}

/// A pull that ends the task it shows breaks the journey before the answer.
///
/// Scenario: the driver in memory whose pull ends each task it fetches, completed; the journey
/// run under each condition.
///
/// Expected behavior:
/// - with no fault, and with the pull's write failed, the run breaks at the sender's read while
///   the task is shown, which is served an ending where none was due;
/// - with the pull's answer lost, its keep landed and ended the task, so the pull made again is
///   refused, and the run breaks there.
#[test]
fn a_pull_that_ends_the_task_breaks_the_journey_before_the_answer() {
    assert_eq!(
        ran(question(), Flaw::ShownIsDone),
        [
            ("broke", "read while shown"),
            ("broke", "pull again"),
            ("broke", "read while shown")
        ]
    );
}

/// A pull made again that fetches the task again breaks the run whose lost keep is made again.
///
/// Scenario: the driver in memory whose pull, made again in its turn, fetches again a task the
/// turn fetched; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the one pull fetches the task once, and the run holds;
/// - with the pull's answer lost, its keep landed, and the pull made again breaks: the turn has
///   fetched the task twice;
/// - with the pull's write failed, nothing was kept, the pull made again fetches it once, and the
///   run holds.
#[test]
fn a_pull_made_again_that_fetches_twice_breaks_the_run_with_the_lost_keep() {
    assert_eq!(
        ran(question(), Flaw::PullCountedTwice),
        [("held", ""), ("broke", "pull again"), ("held", "")]
    );
}

/// A pull answered from what it names never meets the fault, so a faulted run is not built.
///
/// Scenario: the driver in memory that answers a pull with the tasks it names, whatever its turn
/// holds; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the run holds, as the answer and the turn agree;
/// - under each fault, the pull is answered, and the run is not built at the pull under the
///   fault.
#[test]
fn a_pull_answered_from_what_it_names_never_meets_the_fault() {
    assert_eq!(
        ran(question(), Flaw::PullFromMemory),
        [
            ("held", ""),
            ("not built", "pull under the fault"),
            ("not built", "pull under the fault")
        ]
    );
}

/// An answer made again under its id and refused breaks the run whose answer was lost after its
/// write.
///
/// Scenario: the driver in memory that refuses an answer made again under its id whose first
/// landed, as on a task that has ended; the journey run under each condition.
///
/// Expected behavior:
/// - with no fault, the answer is made once, and the run holds;
/// - with the answer's answer lost, the answer landed and the task ended, and the answer made
///   again is refused: the run breaks there;
/// - with the answer's write failed, nothing landed, the answer made again is the first to land,
///   and the run holds.
#[test]
fn an_answer_made_again_and_refused_breaks_the_run_with_the_lost_answer() {
    assert_eq!(
        ran(question(), Flaw::RefusesAnAnswerMadeAgain),
        [("held", ""), ("broke", "answer again"), ("held", "")]
    );
}

/// An ending served without what the answer says breaks the journey at its last read.
///
/// Scenario: the driver in memory that serves the ending an answer made and tells the sender
/// nothing of what it says; the journey run under each condition.
///
/// Expected behavior:
/// - each run breaks at the read of what the answer says, every step before it held.
#[test]
fn an_ending_served_without_what_the_answer_says_breaks_the_journey_at_its_last_read() {
    assert_eq!(
        ran(question(), Flaw::TellsNoAnswer),
        [("broke", "read what the answer says"); 3]
    );
}

/// An ending answered from the deadline breaks the journey at the first read that shows it.
///
/// Scenario: the driver in memory that answers an ending from the deadline it was told, not
/// from what has ended; the journey run under each condition, all before the deadline.
///
/// Expected behavior:
/// - with no fault, and with the answer's write failed, the run breaks at the read after the
///   answer, which is served nothing where the completed ending was due;
/// - with the answer's answer lost, it breaks at the read in between, before the answer is made
///   again.
#[test]
fn an_ending_answered_from_the_deadline_breaks_the_journey() {
    assert_eq!(
        ran(question(), Flaw::Remembers),
        [
            ("broke", "read after the answer"),
            ("broke", "read after the answer under the fault"),
            ("broke", "read after the answer")
        ]
    );
}

/// A fault the driver accepts and never injects leaves each faulted run not built.
///
/// Scenario: the driver in memory that accepts a fault and never injects it; the journey run
/// under each condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the pull is answered, and the run is not built at the pull under the
///   fault.
#[test]
fn a_fault_never_injected_leaves_the_faulted_runs_not_built() {
    assert_eq!(
        ran(question(), Flaw::DropsTheFault),
        [
            ("held", ""),
            ("not built", "pull under the fault"),
            ("not built", "pull under the fault")
        ]
    );
}

/// An answer that never meets the fault armed for it leaves each faulted run not built at the
/// answer under the fault.
///
/// Scenario: the driver in memory whose answer lands and is answered as done over a fault armed
/// for it, while its pull meets the fault armed for the pull; the journey run under each
/// condition.
///
/// Expected behavior:
/// - with no fault, the run holds;
/// - under each fault, the pull meets it and is made again, and the run is not built at the
///   answer under the fault, which was answered.
#[test]
fn an_answer_that_never_meets_its_fault_leaves_the_faulted_runs_not_built_at_the_answer() {
    assert_eq!(
        ran(question(), Flaw::AnswersOverTheFault),
        [
            ("held", ""),
            ("not built", "answer under the fault"),
            ("not built", "answer under the fault")
        ]
    );
}

/// A question asked back holds three invariants under nothing and each fault, and holds through a
/// driver that does what the kit expects.
///
/// Scenario: the journey `a-question-back-and-its-reply` as the kit lists it; and run through the
/// driver in memory with no flaw, under nothing, and under each fault armed for the question.
///
/// Expected behavior:
/// - it holds `one-act-per-id`, `nothing-lost` and `endings-reach-the-sender`, under nothing, the
///   answer lost and the write failed;
/// - each run holds.
#[test]
fn a_question_asked_back_holds_through_a_driver_that_does_what_the_kit_expects() {
    let back = journey("a-question-back-and-its-reply");

    assert_eq!(
        back.holds,
        [
            Invariant::OneActPerId,
            Invariant::NothingLost,
            Invariant::EndingsReachTheSender,
        ]
    );
    assert_eq!(back.under, question().under);
    assert_eq!(ran(back, Flaw::None), [("held", ""); 3]);
}

/// A question taken twice for one id breaks the journey where its answer was lost, and one that
/// makes no task wait breaks it at once.
///
/// Scenario: the journey run through the driver in memory, which takes a retry under an id for a new
/// act; and through one that keeps the recipient's question as any remark.
///
/// Expected behavior:
/// - the first holds with no fault and with the write failed, and breaks at the sender's read after
///   the question where the question's answer was lost, which then reads it twice;
/// - the second breaks at that read under each condition.
#[test]
fn a_question_kept_twice_or_that_waits_for_no_reply_breaks_the_journey() {
    let back = journey("a-question-back-and-its-reply");
    let read = ("broke", "read after the question");

    assert_eq!(
        ran(back, Flaw::RetriesAsNew),
        [("held", ""), read, ("held", "")]
    );
    assert_eq!(ran(back, Flaw::TakesNoQuestion), [read; 3]);
}
