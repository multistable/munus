// SPDX-License-Identifier: Apache-2.0
//! Step 3 of the courier's pass (§8.2): the clocks of questions whose time to reply ran out (§5),
//! after the ends of holds and before any deadline, in the order the questions were asked, each the
//! same entry as an act records of the same question on its way (§8.1, step 4).

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Effect, Entry, Id, Outcome, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, Set};
use munus_kernel::shape::task::{Ending, Task};
use munus_kernel::shape::turn::Item;

use super::{sent, task as id};
use crate::saying::acts::sets::{set, under};
use crate::saying::acts::{AGENTS, by, one};
use crate::saying::joined::about;
use crate::saying::world::World;
use crate::talk::seat;
use crate::time::react::leased;

/// A word the plane records of a fact: the word its entry states, the fact, when it was due and
/// when it was recorded.
type Word = (String, Id, u64, u64);

/// Each entry of the plane recorded since revision `after`, in order.
fn plane(world: &World, after: usize) -> Vec<Word> {
    let word = |entry: &Entry| match (entry.act, entry.outcome, entry.effects.as_slice()) {
        (Act::Reaction(_), Outcome::Applied { due }, [Effect { fact, .. }, ..]) => {
            let said = match entry.declared.said.first() {
                Some(Said::Name(said)) => said.0.clone(),
                other => panic!("the plane stated {other:?}"),
            };
            Some((said, fact.clone(), due.0, entry.time.0))
        }
        _ => None,
    };
    world.state.entries[after..]
        .iter()
        .filter_map(word)
        .collect()
}

/// `word` of `fact`, due at `due` and recorded at `now`.
fn word(word: &str, fact: &Id, due: u64, now: u64) -> Word {
    (word.to_owned(), fact.clone(), due, now)
}

/// `who` takes `task`.
fn take(world: &mut World, who: &str, task: &Id) {
    by(world, who, Stated::Take(Taking::Task(task.clone())))
        .unwrap()
        .unwrap();
}

/// `who` asks ana about `task` at `at`, to be replied to by `reply_by`.
fn ask(world: &mut World, who: &str, task: &Id, (at, reply_by): (u64, u64)) {
    world.now = Time(at);
    let question = Send {
        reply_by: Some(Time(reply_by)),
        content: Digest(format!("about {} at {at}", task.0)),
        ..about(&seat("agent", "ana"), &task.0)
    };
    by(world, who, Stated::Send(question)).unwrap().unwrap();
}

/// A space where cy sent `review/space` two copies under a line at 0, their set's deadline 1,000,
/// and bo took `task-1` and asked cy about it at 10, to be replied to by 500.
fn questioned() -> World {
    let mut world = under(ClosingRule::One, Rest::Cancel);
    take(&mut world, "bo", &one());
    world.now = Time(10);
    let question = Send {
        reply_by: Some(Time(500)),
        ..about(&seat("agent", "cy"), "task-1")
    };
    by(&mut world, "bo", Stated::Send(question))
        .unwrap()
        .unwrap();
    world
}

/// The clocks of questions run again before any deadline is read, in the order the questions were
/// asked, whatever their tasks and their times to reply; and a pass after it records nothing more.
///
/// Scenario: ana sends bo `task-1` and cy `task-2`, each with a deadline of 100, and then bo
/// `task-3` with a deadline of 30. bo takes `task-1` and cy `task-2`. cy asks on `task-2` at 10, to
/// be replied to by 50, and bo on `task-1` at 20, by 40. The courier passes at 60, and again (§5;
/// §8.2, steps 3 and 4).
///
/// Expected behavior:
/// - the pass records cy's question unanswered, due at 50, bo's, due at 40, and then the end of
///   `task-3`, due at 30, and holds nothing;
/// - `task-1` and `task-2` read `working`, their deadlines 120 and 140, and bo's head and cy's are
///   each told of their own task;
/// - the second pass records nothing.
#[test]
fn the_clocks_of_questions_run_again_before_any_deadline_in_the_order_they_were_asked() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    sent(&mut world, "bo", "first", 100, Vec::new());
    sent(&mut world, "cy", "second", 100, Vec::new());
    sent(&mut world, "bo", "third", 30, Vec::new());
    take(&mut world, "bo", &id(1));
    take(&mut world, "cy", &id(2));
    ask(&mut world, "cy", &id(2), (10, 50));
    ask(&mut world, "bo", &id(1), (20, 40));
    let before = world.state.entries.len();
    world.now = Time(60);

    let reacted = world.react().expect("a pass built");
    let after = world.state.entries.len();
    world.react().expect("a pass built");

    assert_eq!(
        plane(&world, before),
        [
            word("unanswered", &id(2), 50, 60),
            word("unanswered", &id(1), 40, 60),
            word("expired", &id(3), 30, 60),
        ]
    );
    assert_eq!(reacted.held, Vec::new());
    assert_eq!(world.state.entries.len(), after);
    for (who, task_id, deadline) in [("bo", id(1), 120), ("cy", id(2), 140)] {
        let standing = world.task(&task_id).expect("the task");
        assert_eq!(task::position(standing), task::Position::Working);
        assert_eq!(
            task::deadline(task::envelope(standing)),
            Some(Time(deadline))
        );
        let told = (world.state.heads[&seat("agent", who)].iter())
            .filter(|served| served.word == Item::Unanswered)
            .map(|served| served.fact.clone())
            .collect::<Vec<_>>();
        assert_eq!(told, [task_id]);
    }
}

/// A pass late for both runs a question's clock again from its own time, and then ends its task at
/// the deadline so moved, in one pass.
///
/// Scenario: ana sends bo `task-1` at 0 with a deadline of 100; bo takes it, and at 10 asks, to be
/// replied to by 50. The courier passes at 200 (§5; §8.2).
///
/// Expected behavior:
/// - the pass records the question unanswered, due at 50, and the end, due at 140;
/// - `task-1` is closed `expired` at 140; ana is served its ending.
#[test]
fn a_late_pass_runs_a_question_s_clock_again_and_then_expires_its_task_at_the_moved_deadline() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    sent(&mut world, "bo", "x", 100, Vec::new());
    take(&mut world, "bo", &one());
    ask(&mut world, "bo", &one(), (10, 50));
    let before = world.state.entries.len();
    world.now = Time(200);

    world.react().expect("a pass built");

    assert_eq!(
        plane(&world, before),
        [
            word("unanswered", &one(), 50, 200),
            word("expired", &one(), 140, 200)
        ]
    );
    assert!(matches!(world.task(&one()), Some(Task::Closed(closed))
        if closed.ending == Ending::Expired && closed.ended == Time(140)));
    let last = world.state.heads[&seat("agent", "ana")].last().cloned();
    assert_eq!(last.map(|served| served.word), Some(Item::Ending));
}

/// A task whose holder's hold ended in the same pass goes back to its seat first, and its clock runs
/// again as it stands there.
///
/// Scenario: under a lease of 30 that work breaks, ana and bo registered at 0, and ana sent bo
/// `task-1` with a deadline of 100; bo takes it, and at 10 asks, to be replied to by 20, which is
/// the last work under its hold. The courier passes at 50 (§3.3, rule 5; §5; §8.2, steps 1 and 3).
///
/// Expected behavior:
/// - the pass records the ends of the two holds and then the question unanswered, due at 20;
/// - `task-1` waits at its seat, bo's custody of it over, its deadline 110 and no question open.
#[test]
fn a_task_its_holder_s_end_returned_waits_at_its_seat_with_its_clock_running_again() {
    let mut world = leased(30, None, &["ana", "bo"]);
    sent(&mut world, "bo", "x", 100, Vec::new());
    take(&mut world, "bo", &one());
    ask(&mut world, "bo", &one(), (10, 20));
    let before = world.state.entries.len();
    world.now = Time(50);

    world.react().expect("a pass built");

    let words: Vec<String> = plane(&world, before)
        .into_iter()
        .map(|(word, ..)| word)
        .collect();
    assert_eq!(words, ["lapsed", "lapsed", "unanswered"]);
    let standing = world.task(&one()).expect("the task");
    assert_eq!(task::position(standing), task::Position::Waiting);
    assert_eq!(task::history(standing).formers.len(), 1);
    assert_eq!(task::history(standing).pause.unanswered, 1);
    assert_eq!(task::deadline(task::envelope(standing)), Some(Time(110)));
}

/// A question on a copy under a line runs that copy's clock again, and moves nothing of its set.
///
/// Scenario: cy sent `review/space` two copies under a line at 0, their set's deadline 1,000; bo
/// takes `task-1`, and at 10 asks cy, to be replied to by 500. The courier passes at 600 (§4.3,
/// §4.7; §8.2, step 3).
///
/// Expected behavior:
/// - the pass records the question unanswered, due at 500, and nothing else, and holds nothing;
/// - the set stands open with its deadline at 1,000.
#[test]
fn a_copy_s_question_gone_unanswered_runs_its_clock_again_and_leaves_its_set_alone() {
    let mut world = questioned();
    let before = world.state.entries.len();
    world.now = Time(600);

    let reacted = world.react().expect("a pass built");

    assert_eq!(
        plane(&world, before),
        [word("unanswered", &one(), 500, 600)]
    );
    assert_eq!(reacted.held, Vec::new());
    let Some(Set::Open(open)) = set(&world, &Id("set-1".to_owned())) else {
        panic!("the set has closed");
    };
    assert_eq!(open.deadline, Time(1_000));
}

/// A pass late for a copy's question and for its set's deadline runs the copy's clock again, and
/// holds the set, whose close it has not built, with every copy under it open.
///
/// Scenario: cy sent `review/space` two copies under a line at 0, their set's deadline 1,000; bo
/// takes `task-1`, and at 10 asks cy, to be replied to by 500. The courier passes at 1,100 (§4.7;
/// §8.2, steps 3, 5 and 6).
///
/// Expected behavior:
/// - the pass records the question unanswered, due at 500, and nothing else;
/// - it holds the set and the copy nobody asked on, and not the one whose clock it ran again;
/// - the set and both copies stand open.
#[test]
fn a_pass_late_for_a_copy_s_question_and_its_set_runs_the_clock_again_and_holds_the_set() {
    let mut world = questioned();
    let before = world.state.entries.len();
    world.now = Time(1_100);

    let reacted = world.react().expect("a pass built");

    assert_eq!(
        plane(&world, before),
        [word("unanswered", &one(), 500, 1_100)]
    );
    let mut held: Vec<&str> = (reacted.held.iter())
        .map(|held| held.fact.0.as_str())
        .collect();
    held.sort_unstable();
    assert_eq!(held, ["set-1", "task-2"]);
    assert!(matches!(
        set(&world, &Id("set-1".to_owned())),
        Some(Set::Open(_))
    ));
    for copy in [one(), id(2)] {
        assert!(task::open(world.task(&copy).expect("the copy")));
    }
}
