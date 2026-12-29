// SPDX-License-Identifier: Apache-2.0
//! A courier's pass over one due thing alone: the order such passes are made in (§8.2), that one
//! needs no more rounds for what else waits at the door its thing touches, so that what is due at a
//! door many tasks wait at is done at the cap a machine is made with, and that the next pass starts
//! after a landing that passed something over.

use kernel::react::apart::Part;
use kernel::shape::act::Act;
use kernel::shape::ledger::{Fact, Id, Time};
use kernel::shape::machine::Reaction;
use kernel::shape::task::{Ending, Task};

use super::due::{Due, Passed, RAN_OUT, at};
use crate::converse::ROUNDS;
use crate::machine::{Failed, Pass};
use crate::tests::ready;

/// The tasks `passed` ended at their deadlines, in the order of their ends.
fn expired(passed: &Passed) -> Vec<Id> {
    let mut ended = Vec::new();
    for pass in &passed.landed {
        let Pass::Landed { reacted, .. } = pass else {
            continue;
        };
        for fact in &reacted.facts {
            if let Fact::Task(Task::Closed(closed)) = fact
                && closed.ending == Ending::Expired
                && !ended.contains(&closed.id)
            {
                ended.push(closed.id.clone());
            }
        }
    }
    ended
}

/// Tasks past their deadlines at a door many tasks wait at all end, and a healthy task at another
/// key of the door is handed, at the cap a machine is made with.
///
/// Scenario: a door with one hand at once over three keys, each seat of at most three unattended
/// tasks, and a courier that has not passed since it was opened. Three tasks have a deadline, one at
/// the second key and two at the first; at the first and at the third a task's holder asked its
/// sender a question that stays open, and at the third a task with no deadline is next. More wait
/// behind them, some gated at the cap, most asking for a wake that no card allows. The courier passes
/// once all three deadlines have come, and again once the door answered its bell with `taken`.
///
/// Expected behavior:
/// - the three tasks end `expired`, and no other does;
/// - one of the door's two bells is for the third key's task;
/// - no pass is said to have failed, and nothing is left passed over.
#[test]
fn tasks_past_their_deadlines_at_a_crowded_door_all_end_and_a_healthy_one_there_is_handed() {
    let mut due = Due::new(None, Some(3));
    due.doored("r0");
    let second = due.sent("r0/k2", Some(461));
    let open = due.waking("r0/k1");
    let first = due
        .sends(("ana", "ana"), "r0/k1", |send| {
            send.deadline = Some(Time(391));
            send.wake = true;
        })
        .unwrap();
    let next = due.sent("r0/k1", Some(391));
    due.asked(("r0", "r0/k1"), &open, 9_000_000);
    let other = due.waking("r0/k3");
    let healthy = due.sent("r0/k3", None);
    due.waking("r0/k1");
    due.sent("r0/k2", None);
    due.waking("r0/k2");
    due.waking("r0/k1");
    due.asked(("r0", "r0/k3"), &other, 9_000_000);
    due.waking("r0/k3");
    due.waking("r0/k2");

    let passed = due.passed(571);
    let mut rung = passed.rung();
    passed.bells().iter().for_each(|bell| due.replied(bell));
    rung.extend(due.passed(571).rung());

    let mut ended = expired(&passed);
    ended.sort();
    assert_eq!(ended, [second, first, next]);
    assert_eq!(passed.said, Vec::<String>::new());
    assert!(due.machine.left().tried.is_none());
    assert!(rung.contains(&healthy), "{rung:?}");
}

/// The rounds of a pass over one task's end alone are the same whatever its door's queue holds.
///
/// Scenario: a door with one hand at once, at each of 1, 3 and 30 of whose keys a task passed its
/// deadline in the door's queue, another behind it, and one more key where a task with no deadline
/// waits. The pass over the first of the ends alone is made with each cap from one round up, until
/// one is enough.
///
/// Expected behavior:
/// - the least cap is the same at 1, at 3 and at 30, and is no more than a machine is made with.
#[test]
fn the_rounds_of_a_pass_over_one_end_do_not_grow_with_its_door_s_queue() {
    let rounds = [1, 3, 30].map(|count| {
        let mut due = Due::new(None, None);
        due.doored("r0");
        let ends: Vec<Id> = (0..count)
            .map(|key| due.sent(&format!("r0/k{key}"), Some(80)))
            .collect();
        for key in 0..count {
            due.sent(&format!("r0/k{key}"), None);
        }
        due.sent("r0/healthy", None);
        due.rounds(91, Some(&Part::Task(ends[0].clone())))
    });

    assert!(
        rounds.iter().all(|count| *count == rounds[0]) && rounds[0] <= ROUNDS,
        "{rounds:?}"
    );
}

/// What has fallen due is taken one thing at a time in the order of §8.2: by its step, and within
/// one step by the revision that made it.
///
/// Scenario: one thing of each kind a store holds that the courier has a step for, all due at
/// 90,000, so none of a set, which none holds: ana's registration at its term (step 1); a plan at
/// its expiry (2); a question at the time to reply it names (3); a task at its deadline (4); a task
/// gated at a cap the owner then raised (7); two doors whose bells ran out (8); a task taken at a
/// door a day ago and never fetched (9); a task whose key is tried again at a door, and a door that
/// has rung no bell yet, at which a task waits (10); and two addresses at which a wake is owed, one for
/// a task taken, one for a task waiting, whose bell is the second that ran out (11). They are made in another
/// order than they are due in.
///
/// Expected behavior:
/// - each is given once, in the order of the steps.
#[test]
fn what_is_due_is_taken_one_thing_at_a_time_in_the_order_of_the_steps() {
    let mut due = Due::new(Some(90_000), Some(1));
    let ana = Id("hold-1".to_owned());
    due.at(1_000);
    let woken = due.doored("woken");
    due.wakeable("woken", &woken);
    due.doored("fetches");
    let unfetched = due.sent("fetches", None);
    let bells = due.passed(3_000).bells();
    due.replied(&bells[0]);
    due.at(89_200);
    due.doored("again");
    let again = due.sent("again", None);
    due.passed(89_200);
    due.at(89_240);
    let silent = due.doored("silent");
    due.sent("silent", None);
    let waking = due.waking("woken");
    due.waking("woken/rung");
    for bell in due.passed(89_240).bells() {
        if bell.task == waking {
            due.replied(&bell);
        }
    }
    due.passed(89_240);
    due.at(89_250);
    let fresh = due.doored("fresh");
    due.sent("fresh", None);
    due.sent("full", None);
    let gated = due.sent("full", None);
    due.capped_at(2);
    let late = due.sent("late", Some(89_900));
    due.registered("asks");
    let question = due.sent("asks", None);
    due.asked(("asks", "asks"), &question, 89_900);
    due.sends(("ana", "ana"), "plan", |send| {
        send.plan = true;
        send.expires = Some(Time(89_900));
    });
    due.at(90_000);

    let (_, parts) = ready(due.machine.parts()).unwrap();

    assert_eq!(
        parts,
        [
            Part::Hold(ana),
            Part::Gated(Id("gated-act-1".to_owned())),
            Part::Task(question),
            Part::Task(late),
            Part::Task(gated),
            Part::Door(silent),
            Part::Door(woken),
            Part::Task(unfetched),
            Part::Task(again),
            Part::Door(fresh),
            Part::Wakes(at("woken")),
            Part::Wakes(at("woken/rung")),
        ]
    );
}

/// Passes over one due thing at a time ring in the order of the sends, as one pass over all of it
/// does.
///
/// Scenario: a task was sent to a seat with no door, and a later one to a door that left its bell
/// unanswered; its key is due again when a door is opened at the first seat. In one space the courier
/// passes over everything due, in another over one due thing at a time.
///
/// Expected behavior:
/// - in both the task sent first is rung first.
#[test]
fn bells_rung_one_due_thing_at_a_time_go_in_the_order_of_the_sends() {
    let rung = [false, true].map(|apart| {
        let mut due = Due::new(None, None);
        let first = due.sent("r1/k", None);
        due.doored("r0");
        let second = due.sent("r0/k", None);
        due.passed(0);
        due.at(200);
        due.doored("r1");
        let passed = if apart { due.apart() } else { due.passed(200) };
        (passed.rung(), vec![first, second])
    });

    for (rung, sent) in rung {
        assert_eq!(rung, sent);
    }
}

/// Passes over one due thing at a time ring in the order of the sends where a door has room for more
/// than one bell: each rings one, and what another door owes meanwhile takes its place.
///
/// Scenario: a door with room for two has tasks at two keys, the first and the third sent; another
/// has the second. The courier passes over one due thing at a time.
///
/// Expected behavior:
/// - the three are rung in the order they were sent.
#[test]
fn a_door_with_room_for_two_rings_no_later_task_before_another_door_s_earlier_one() {
    let mut due = Due::new(None, None);
    let wide = due.registered("r0");
    due.opened("r0", &wide, 2);
    due.doored("r1");
    let sent = ["r0/a", "r1/k", "r0/b"].map(|to| due.sent(to, None));

    assert_eq!(due.apart().rung(), sent);
}

/// A pass over one due thing alone does what that thing's own step does, and no more: what it makes
/// due is done by the passes after it.
///
/// Scenario: a seat under a cap of one, a door at it whose card says what runs there is woken when
/// asked; the first task's bell goes unanswered, and its deadline comes; one that asks for a wake is
/// gated behind it. The courier passes over one due thing at a time.
///
/// Expected behavior:
/// - the first pass ends the first task, which starts the second in its place;
/// - the second records the bell that ran out, and the door unreached;
/// - the third rings the second task, once its key is due again, and calls nothing;
/// - the fourth calls the wake it is owed.
#[test]
fn a_pass_over_one_due_thing_does_that_thing_and_no_more() {
    let mut due = Due::new(None, Some(1));
    let registration = due.doored("r0");
    due.wakeable("r0", &registration);
    due.sent("r0", Some(80));
    due.waking("r0");
    due.passed(0);
    due.at(91);

    let passed = due.apart();

    let acts: Vec<Vec<Act>> = (passed.landed.iter())
        .map(|pass| match pass {
            Pass::Landed { reacted, .. } => reacted.due.iter().map(|entry| entry.act).collect(),
            Pass::Quiet | Pass::Held(_) => Vec::new(),
        })
        .collect();
    assert_eq!(
        acts,
        [
            vec![Act::Reaction(Reaction::End), Act::Reaction(Reaction::Pass)],
            vec![
                Act::Reaction(Reaction::Hand),
                Act::Reaction(Reaction::ChangeStatus)
            ],
            vec![Act::Reaction(Reaction::Hand)],
            vec![Act::Reaction(Reaction::Wake)],
        ]
    );
}

/// A wake that waited for a door is called once one opens, though the pass over its task alone hands
/// the task too: no clock of its own would bring it due again.
///
/// Scenario: a seat whose card says what runs there is woken when asked, and which has no door; a
/// task sent to it asks for a wake; the door is opened, and the courier passes over one due thing at
/// a time.
///
/// Expected behavior:
/// - one bell and one call.
#[test]
fn a_wake_that_waited_for_a_door_is_called_by_passes_over_one_due_thing_at_a_time() {
    let mut due = Due::new(None, None);
    let registration = due.registered("r0");
    due.wakeable("r0", &registration);
    due.waking("r0");
    due.opened("r0", &registration, 1);

    let passed = due.apart();

    assert_eq!((passed.bells().len(), passed.called()), (1, 1));
}

/// A pass over one task alone rings it past what stands before it in its door's queue, and reads none
/// of that: what is before it is another key's, for the door's own turn.
///
/// Scenario: a door with one hand at once, whose first bell ran out and whose key is due again. In
/// one space alone; in the other a task sent before it, at another key, was put back in the queue
/// while a third task's bell was out, by a pass that ended a fourth, and is now past its deadline.
///
/// Expected behavior:
/// - in both the pass over the task alone rings it, and takes the same rounds.
#[test]
fn a_pass_over_one_task_rings_it_past_what_its_door_queued_before_it() {
    let rounds = [false, true].map(|behind| {
        let mut due = Due::new(None, None);
        due.doored("r0");
        if behind {
            due.sent("r0/late", Some(100));
            due.sent("none", Some(91));
        }
        let task = due.sent("r0/task", None);
        due.passed(0);
        due.passed(RAN_OUT);
        due.at(70);
        due.sent("r0/third", None);
        let third = due.passed(70).bells();
        due.passed(91);
        due.replied(&third[0]);
        let (rounds, passed) = due.over(150, Some(&Part::Task(task.clone())));
        assert_eq!(passed.rung(), [task]);
        rounds
    });

    assert_eq!(rounds[0], rounds[1]);
}

/// The pass after a landing that passed something over starts at once: the call that says what was
/// passed over nudges the courier's loop, which used the landing's own nudge to make that call.
///
/// Scenario: a task past its deadline at a door another waits at, whose end takes more rounds than
/// the cap of 6 the test sets, and one past its deadline at a seat with no door, whose end does not;
/// the courier is called twice.
///
/// Expected behavior:
/// - the first call lands;
/// - the second fails, saying what the first passed over, and nudges the host once.
#[test]
fn the_call_that_says_what_a_landing_passed_over_starts_the_next_pass() {
    let mut due = Due::new(None, None);
    due.doored("r0");
    due.sent("r0/k", Some(50));
    due.sent("r0/k", None);
    due.sent("none", Some(50));
    due.machine.rounds = 6;
    due.at(60);

    let first = ready(due.machine.react());
    let landed = due.nudged();
    let second = ready(due.machine.react());

    assert!(matches!(first, Ok(Pass::Landed { .. })), "{first:?}");
    assert!(matches!(second, Err(Failed::Fault(_))), "{second:?}");
    assert_eq!(due.nudged(), landed + 1);
}
