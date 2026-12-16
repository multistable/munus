// SPDX-License-Identifier: Apache-2.0
//! What a task read as after each step that changed that (§4.5): noted on the task at the step's
//! act, or its last entry where it is the plane's alone, so that its last note is what it reads as. Held over walks of acts and passes of the
//! courier drawn from a seed, and on one task's course, step by step.

use std::collections::BTreeSet;

use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::ledger::State;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::Send;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Fact, Revision, Time};
use munus_kernel::shape::task::{Noted, Position, Task};

use super::react::leased;
use crate::ledger::seeded::Seeded;
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::joined::about;
use crate::saying::walk::{self, step};
use crate::saying::world::World;
use crate::talk::seat;

/// How many walks, and how many steps each makes.
const WALKS: u64 = 60;
const STEPS: usize = 60;

/// Holds that every task of `after`, the state one step made of `before`, notes what it reads as:
/// its notes in the order of their revisions, each at another position than the note before it,
/// the last at its position; the notes it had before kept as they were; and one note more, at a
/// revision of the step, where the step made it or changed its position, and none where it did not.
fn noted(before: &State, after: &State) -> Result<(), String> {
    let since = before.entries.last().map(|entry| entry.revision);
    let head = after.entries.last().map(|entry| entry.revision);
    let of_the_step = |at: Revision| Some(at) > since && Some(at) <= head;
    for (id, fact) in &after.facts {
        let Fact::Task(found) = fact else {
            continue;
        };
        let notes = &task::history(found).positions;
        let now = task::position(found);
        if notes.last().map(|last| last.position) != Some(now) {
            return Err(format!("{id:?} reads as {now:?} and noted {notes:?}"));
        }
        let ordered =
            |pair: &[Noted]| pair[0].at < pair[1].at && pair[0].position != pair[1].position;
        if !notes.windows(2).all(ordered) {
            return Err(format!("{id:?} noted {notes:?}"));
        }
        let was = match before.facts.get(id) {
            Some(Fact::Task(was)) => Some(was),
            _ => None,
        };
        let kept: &[Noted] = was.map_or(&[], |was| &task::history(was).positions);
        let Some(added) = notes.strip_prefix(kept) else {
            return Err(format!(
                "{id:?} noted {notes:?} where it had noted {kept:?}"
            ));
        };
        let changed = was.map(task::position) != Some(now);
        match (changed, added) {
            (true, [one]) if of_the_step(one.at) => {}
            (false, []) => {}
            _ => return Err(format!("{id:?} noted {added:?} at a step to {head:?}")),
        }
    }
    Ok(())
}

/// On walks of acts and passes of the courier drawn from a seed, every task's last note is what it
/// reads as, after every step.
///
/// Scenario: 60 walks of 60 steps, each from its own seed, half in a space of three agents two of
/// which hold `review/space`, half in one whose agents hold leases that work breaks after 300; each
/// step is an act of the walk of `saying::walk`, or, one in four, the clock moved on by up to 400
/// and a pass of the courier, after which, where leases are held, each agent takes its seat again
/// (§3.3, §4.3 to §4.6, §5, §8.2).
///
/// Expected behavior:
/// - after each step, every task notes what it reads as, as `noted` says;
/// - the walks note each of `waiting`, `taken`, `working`, `input-required` and `closed`, a task
///   taken going back to waiting, and a question left for another open position.
#[test]
fn on_walks_of_acts_and_passes_every_task_s_last_note_is_what_it_reads_as() {
    let mut reached = BTreeSet::new();
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut world = if seed % 2 == 0 {
            World::new(&walk::AGENTS, &walk::AGENTS[..2])
        } else {
            leased(300, None, &walk::AGENTS)
        };
        let leases = seed % 2 == 1;
        for at in 0..STEPS {
            let before = world.state.clone();
            let passed = seeded.one_in(4);
            if passed {
                world.now = Time(world.now.0 + seeded.below(400));
                let _ = world.react();
            } else {
                step(&mut world, &mut seeded);
            }
            assert_eq!(
                noted(&before, &world.state),
                Ok(()),
                "seed {seed}, step {at}"
            );
            for who in walk::AGENTS.iter().filter(|_| leases && passed) {
                let before = world.state.clone();
                let take = Take {
                    seat: seat("agent", who),
                    incarnation: None,
                };
                let _ = world.act(who, None, Stated::Take(Taking::Seat(take)));
                assert_eq!(
                    noted(&before, &world.state),
                    Ok(()),
                    "seed {seed}, step {at}, {who} takes its seat again"
                );
            }
        }
        for found in world.tasks() {
            let notes = &task::history(found).positions;
            reached.extend(notes.iter().map(|noted| (None, noted.position)));
            reached
                .extend((notes.windows(2)).map(|pair| (Some(pair[0].position), pair[1].position)));
        }
    }
    for position in [
        Position::Waiting,
        Position::Taken,
        Position::Working,
        Position::InputRequired,
        Position::Closed,
    ] {
        assert!(
            reached.contains(&(None, position)),
            "{position:?}: {reached:?}"
        );
    }
    assert!(reached.contains(&(Some(Position::Taken), Position::Waiting)));
    let left = [Position::Waiting, Position::Taken, Position::Working]
        .map(|open| reached.contains(&(Some(Position::InputRequired), open)));
    assert!(left.contains(&true), "{reached:?}");
}

/// A task notes each change of what it reads as at the act of the step that made it, and nothing at
/// a step that leaves it as it was.
///
/// Scenario: ana sends bo `x` with a deadline of 100, and bo takes it; bo reports on it twice; bo
/// asks ana a question about it, to be replied to by 50; ana replies; bo answers (§4.3 to §4.5).
///
/// Expected behavior:
/// - it notes `waiting` at the send, `taken` at the take, `working` at the first report and nothing
///   at the second, `input-required` at the question, `working` at ana's reply, and `closed` at the
///   answer, where its message is said, before the plane's `end` that follows it in its step;
/// - each note is at the revision of its step's act.
#[test]
fn a_task_notes_each_change_of_what_it_reads_as_at_the_step_that_made_it() {
    let mut world = World::new(&AGENTS, &[]);
    let mut heads = Vec::new();
    let mut act = |world: &mut World, who: &str, stated: Stated| {
        let verdict = world.must(who, Some(seat("agent", who)), stated);
        heads.push(verdict.act.ok().map(|entry| entry.revision));
    };
    let question = Stated::Send(Send {
        reply_by: Some(Time(50)),
        copies: 1,
        set: None,
        ..about(&seat("agent", "ana"), "task-1")
    });
    let reply = Stated::Send(Send {
        copies: 1,
        set: None,
        ..about(&seat("agent", "bo"), "task-1")
    });
    let report = || {
        Stated::Report(Report {
            task: one(),
            completion: false,
        })
    };
    let sent = Send {
        deadline: Some(Time(100)),
        ..send(&seat("agent", "bo"), Vec::new())
    };

    act(&mut world, "ana", Stated::Send(sent));
    act(&mut world, "bo", Stated::Take(Taking::Task(one())));
    act(&mut world, "bo", report());
    act(&mut world, "bo", report());
    act(&mut world, "bo", question);
    act(&mut world, "ana", reply);
    act(&mut world, "bo", Stated::Answer(Answering::Task(one())));

    let positions = (world.task(&one()).map(task::history))
        .map_or_else(Vec::new, |history| history.positions.clone());
    let notes: Vec<(Option<Revision>, Position)> = (positions.iter())
        .map(|noted| (Some(noted.at), noted.position))
        .collect();
    let at = |step: usize| heads.get(step).copied().flatten();
    assert_eq!(
        notes,
        [
            (at(0), Position::Waiting),
            (at(1), Position::Taken),
            (at(2), Position::Working),
            (at(4), Position::InputRequired),
            (at(5), Position::Working),
            (at(6), Position::Closed),
        ]
    );
    assert!(matches!(world.task(&one()), Some(Task::Closed(_))));
}
