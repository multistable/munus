// SPDX-License-Identifier: Apache-2.0
//! The walk with a model that answers from a script of the lines a model gives: a step kept, a
//! step withdrawn where the kernel has not built it, a read left unread, a read answered once
//! and lost, and a difference that ends the walk.

use std::collections::{BTreeMap, VecDeque};

use kernel::shape::ledger::Id;
use replay::driver::Fault;
use replay::form::Vector;
use replay::replay::Replayed;
use replay::walk::checked::Laws;
use replay::walk::live::{Census, Ended, Model, Walked, walk};
use serde_json::{Value, json};

use crate::walk::{Planted, WALKS, judge, kernel_driver};

/// A model that gives the lines of its script in order, whatever it is told, and keeps what it
/// was told.
struct Script {
    lines: VecDeque<Value>,
    told: Vec<Value>,
}

impl Model for Script {
    fn say(&mut self, line: &Value) -> Result<(), Fault> {
        self.told.push(line.clone());
        Ok(())
    }

    fn hear(&mut self) -> Result<Value, Fault> {
        self.lines
            .pop_front()
            .ok_or_else(|| Fault("the script ran out".to_owned()))
    }
}

/// The head and the first `steps` lines of the walk recorded with `seed`.
fn lines(seed: u64, steps: usize) -> Vec<Value> {
    let text = WALKS
        .iter()
        .find(|(walked, _)| *walked == seed)
        .map_or("", |(_, text)| *text);
    text.lines()
        .take(steps + 1)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// Walks the script `lines` from `seed` with `judge`; returns the walk and what the model was
/// told.
fn walked(
    seed: u64,
    lines: Vec<Value>,
    judge: &mut impl FnMut(&Vector) -> Replayed,
) -> (Walked, Vec<Value>) {
    let mut script = Script {
        lines: lines.into(),
        told: Vec::new(),
    };
    let walked = walk(&mut script, judge, seed, 60).unwrap();
    (walked, script.told)
}

/// The kernel's driver with every standing read and the fold, as a run of walks replays.
fn against_the_kernel(vector: &Vector) -> Replayed {
    judge(kernel_driver(), Laws::default(), vector)
}

/// A step the kernel has not built is withdrawn and counted, and the walk goes on with the
/// model's next step.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, its
/// first step, a grant as step 2, which the kernel has not built, then the walk's own step 2,
/// and the end (§2, §13).
///
/// Expected behavior:
/// - the model is told the walk, then that step 1 is kept, the grant withdrawn and step 2 kept;
/// - the walk ends with the head and the two steps kept, no difference, and a census of two steps
///   kept and one withdrawn, the grant.
#[test]
fn a_step_the_kernel_has_not_built_is_withdrawn_and_the_walk_goes_on() {
    let recorded = lines(15, 2);
    let grant = json!({"step": 2, "do": "act", "act": "grant", "by": "ana", "as": "agent/ana",
                       "to": "eli", "acts": ["send"],
                       "expect": {"outcome": "admitted", "entries": []}});
    let mut script = recorded.clone();
    script.insert(2, grant);
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true}),
            json!({"withdrawn": true}),
            json!({"kept": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: recorded,
            ended: Ended::Walked,
            census: Census {
                kept: 2,
                withdrawn: BTreeMap::from([("act grant".to_owned(), 1)]),
                unread: BTreeMap::new(),
                answered: BTreeMap::new(),
                known: BTreeMap::new(),
            },
        }
    );
}

/// A read not built at the step that first states it is taken out of the step, named to the
/// model as unread, and counted.
///
/// Scenario: a model whose script gives the walk recorded with the seed 15, its step 2 stating
/// beside its own reads a read of `agent/k9`, a seat no party attends, which the kernel's driver
/// reads as no party it has built, then the end (§8.3, §13).
///
/// Expected behavior:
/// - the model is told that step 2 is kept, with the read of `agent/k9` unread;
/// - the step kept states no read of `agent/k9`, and the census counts one read unread, stated
///   first at that step, and none answered before.
#[test]
fn a_read_not_built_at_its_first_asking_is_left_unread_and_named_to_the_model() {
    let recorded = lines(15, 2);
    let mut script = recorded.clone();
    if let Some(Value::Array(reads)) = script
        .get_mut(2)
        .and_then(|line| line.pointer_mut("/expect/reads"))
    {
        reads.push(json!({"read": {"seat": "agent/k9"}, "answer": {"unattended": 0, "gated": 0, "vacant": true}}));
    }
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told.last(),
        Some(&json!({"kept": true, "unread": [{"seat": "agent/k9"}]}))
    );
    assert_eq!(walk.lines, recorded);
    assert_eq!(
        walk.census.unread,
        BTreeMap::from([(
            "read seat: a thing that no party attends to read".to_owned(),
            1
        )])
    );
    assert_eq!(walk.census.answered, BTreeMap::new());
}

/// Forgets the first hold the kernel made, as a state that lost it would hold.
fn forget_hold(space: &mut replay::kernel::Kernel) {
    space.state.facts.remove(&Id("hold-1".to_owned()));
}

/// The lines `kept`, with the reads named by `queries` taken out of each.
fn without(kept: &[Value], queries: &[Value]) -> Vec<Value> {
    let mut out = kept.to_vec();
    for line in out.iter_mut().skip(1) {
        if let Some(Value::Array(reads)) = line.pointer_mut("/expect/reads") {
            reads.retain(|read| !queries.iter().any(|query| read.get("read") == Some(query)));
        }
    }
    out
}

/// A read answered at an earlier step and stopped now as not built, by the state the driver
/// meets, is left unread and counted apart, and the walk goes on.
///
/// Scenario: a model whose script gives the first 16 steps of the walk recorded with the seed 33,
/// whose step 5 is p4's take of `agent/k4`, `@hold1`, read at that step with the seat, and whose
/// step 13 is p4's send that opens `@task1` and `@message1`, read at that step; the kernel's
/// state that step 14 leaves has lost that hold, so the driver finds no party that attends
/// `agent/k4` to read the hold, the seat, the task or the message by; step 15 is p2's answer,
/// refused, and step 16 the clock moving on (§13).
///
/// Expected behavior:
/// - the walk runs to its end, its lines the 16 steps with those four reads taken out of each;
/// - the model is told thirteen steps kept, then step 14 kept with the four reads unread in the
///   order they were first stated, then two steps kept;
/// - the census counts the four apart, as answered before, by their words, and none in the plain
///   group.
#[test]
fn a_read_answered_once_and_stopped_by_the_state_later_is_unread_and_counted_apart() {
    let mut script = lines(33, 16);
    script.push(json!({"end": true}));
    let (walk, told) = walked(33, script, &mut |vector| {
        replay::replay::vector(&mut Planted::state(14, forget_hold), vector)
    });
    let lost = [
        json!({"hold": "@hold1"}),
        json!({"seat": "agent/k4"}),
        json!({"task": "@task1"}),
        json!({"message": "@message1"}),
    ];
    let attends = "a thing that no party attends to read";

    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(walk.lines, without(&lines(33, 16), &lost));
    assert_eq!(
        told.get(13..),
        Some(
            &[
                json!({"kept": true}),
                json!({"kept": true, "unread": lost}),
                json!({"kept": true}),
                json!({"kept": true}),
            ][..]
        )
    );
    assert_eq!(walk.census.unread, BTreeMap::new());
    assert_eq!(
        walk.census.answered,
        BTreeMap::from([
            (format!("read hold: {attends}"), 1),
            (format!("read message: {attends}"), 1),
            (format!("read seat: {attends}"), 1),
            (format!("read task: {attends}"), 1),
        ])
    );
}

/// A read answered before that the newest step states again, with a new answer, and that the
/// state stops there is taken out of that step too, counted once, and the walk goes on.
///
/// Scenario: a model whose script gives the first 16 steps of the walk recorded with the seed 33,
/// whose step 5 states the read of `agent/k4`, and whose step 14 states it again with a new answer,
/// as the model does where an answer changed; the kernel's state that step 14 leaves has lost
/// p4's hold, so the driver finds no party to read `agent/k4` by at that step (§13).
///
/// Expected behavior:
/// - the walk runs to its end, step 14 kept without the read of `agent/k4`;
/// - the model is told that read unread once, at step 14;
/// - the census counts it once among the reads answered before, and none in the plain group.
#[test]
fn a_read_answered_before_and_stated_again_by_the_step_that_stops_it_is_taken_out_of_that_step() {
    let seat = json!({"seat": "agent/k4"});
    let mut script = lines(33, 16);
    if let Some(Value::Array(reads)) = script
        .get_mut(14)
        .and_then(|line| line.pointer_mut("/expect/reads"))
    {
        reads.push(json!({"read": seat, "answer": {"unattended": 5, "gated": 0, "vacant": false}}));
    }
    script.push(json!({"end": true}));

    let (walk, told) = walked(33, script, &mut |vector| {
        replay::replay::vector(&mut Planted::state(14, forget_hold), vector)
    });
    let unread_seat = told
        .iter()
        .filter_map(|said| said.get("unread").and_then(Value::as_array))
        .flatten()
        .filter(|query| **query == seat)
        .count();
    let step_14_states_it = walk
        .lines
        .get(14)
        .and_then(|line| line.pointer("/expect/reads"))
        .and_then(Value::as_array)
        .is_some_and(|reads| reads.iter().any(|read| read.get("read") == Some(&seat)));

    assert_eq!(walk.ended, Ended::Walked);
    assert_eq!(walk.lines.len(), 17);
    assert!(!step_14_states_it);
    assert_eq!(unread_seat, 1);
    assert_eq!(
        walk.census
            .answered
            .get("read seat: a thing that no party attends to read"),
        Some(&1)
    );
    assert_eq!(walk.census.unread, BTreeMap::new());
}

/// A read stopped as not built at an earlier step, on a later replay of the lines kept, is a
/// difference: those lines no longer replay.
///
/// Scenario: a model whose script gives the head and the first two steps of the walk recorded
/// with the seed 15; a kernel that replays the vector of one step to its end, and the vector of
/// two steps out of scope at step 1's read of `agent/k4`, where `a reader` is not built (§13).
///
/// Expected behavior:
/// - the walk differs at its line 2, step 1's read: a step kept before is now not built.
#[test]
fn a_read_stopped_at_an_earlier_step_on_a_later_replay_is_a_difference() {
    let (walk, _) = walked(15, lines(15, 2), &mut |vector| {
        if vector.steps.len() < 2 {
            Replayed::Passed { steps: 1 }
        } else {
            Replayed::OutOfScope {
                line: 2,
                at: "step 1 read {\"seat\": \"agent/k4\"}".to_owned(),
                not_built: "a reader".to_owned(),
            }
        }
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 2,
            at: "step 1 read {\"seat\": \"agent/k4\"}".to_owned(),
            why: "an earlier step, kept before, is now not built: a reader".to_owned(),
        }
    );
}

/// Hides every task from the space, as a store that forgot them would answer.
fn forget_tasks(space: &mut replay::kernel::Kernel) {
    space
        .state
        .facts
        .retain(|_, fact| !matches!(fact, kernel::shape::ledger::Fact::Task(_)));
}

/// A difference ends the walk at its step, with the observation and both answers, and the walk
/// asks the model nothing more.
///
/// Scenario: a model whose script gives the first 49 steps of the walk recorded with the seed 15,
/// whose step 49 is a send that the model refuses `repeat`; at that step the kernel is answered
/// from a space that has forgotten every task (§6.7).
///
/// Expected behavior:
/// - the walk differs at its line 50, step 49's outcome: the model observed `refused`, and the
///   kernel gave `admitted`;
/// - its lines are the head and the 49 steps, the last the one that differs;
/// - the model is told the walk and 48 steps kept, and nothing of step 49.
#[test]
fn a_difference_ends_the_walk_at_its_step_with_both_answers() {
    let (walk, told) = walked(15, lines(15, 49), &mut |vector| {
        judge(Planted::answers(49, forget_tasks), Laws::default(), vector)
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 50,
            at: "step 49 outcome".to_owned(),
            why: "expected \"refused\", got \"admitted\"".to_owned(),
        }
    );
    assert_eq!(walk.lines, lines(15, 49));
    assert_eq!(told.len(), 49);
}

/// A step kept before, which the kernel answers as not built on a later replay, is a difference
/// at that step, and is never withdrawn.
///
/// Scenario: a model whose script gives the head and the first two steps of the walk recorded
/// with the seed 15; a kernel that replays the vector of one step to its end, and the vector of
/// two steps out of scope at step 1, the step it kept before, where `a check` is not built (§13).
///
/// Expected behavior:
/// - the walk differs at its line 2, step 1: a step kept before is now not built;
/// - the model is told the walk and that step 1 is kept, and nothing of step 2.
#[test]
fn a_step_kept_before_and_not_built_on_a_later_replay_is_a_difference() {
    let (walk, told) = walked(15, lines(15, 2), &mut |vector| {
        if vector.steps.len() < 2 {
            Replayed::Passed { steps: 1 }
        } else {
            Replayed::OutOfScope {
                line: 2,
                at: "step 1".to_owned(),
                not_built: "a check".to_owned(),
            }
        }
    });

    assert_eq!(
        walk.ended,
        Ended::Differed {
            line: 2,
            at: "step 1".to_owned(),
            why: "an earlier step, kept before, is now not built: a check".to_owned(),
        }
    );
    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true})
        ]
    );
}

/// Each step of a space whose settings the kernel has not built is withdrawn, counted by the
/// setting.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, with the
/// attribute the guards count by set to `team`, which the kernel's driver does not build (§6.7);
/// then the walk's first step, and the end.
///
/// Expected behavior:
/// - the model is told the walk, then that the step is withdrawn;
/// - the walk ends with its head alone, no difference, and one step withdrawn, by the setting.
#[test]
fn each_step_of_a_space_whose_settings_are_not_built_is_withdrawn() {
    let mut script = lines(15, 1);
    if let Some(settings) = script
        .first_mut()
        .and_then(|head| head.get_mut("settings"))
        .and_then(Value::as_object_mut)
    {
        settings.insert("attribute".to_owned(), json!("team"));
    }
    let head = script[0].clone();
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"withdrawn": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: vec![head],
            ended: Ended::Walked,
            census: Census {
                kept: 0,
                withdrawn: BTreeMap::from([("new: the setting `attribute`".to_owned(), 1)]),
                unread: BTreeMap::new(),
                answered: BTreeMap::new(),
                known: BTreeMap::new(),
            },
        }
    );
}

/// A step the model gives as a known difference is counted by its clause and withdrawn, and never
/// replayed.
///
/// Scenario: a model whose script gives the head of the walk recorded with the seed 15, its first
/// step, then in place of a step a known difference, a release that applies first what is due
/// on the fact it names, which the model does not (§8.1, step 4), then the walk's step 2, and
/// the end.
///
/// Expected behavior:
/// - the model is told the walk, then that step 1 is kept, the known step withdrawn and step 2
///   kept;
/// - the walk ends with the head and the two steps, no difference, and a census of two steps kept
///   and one known difference, by its clause.
#[test]
fn a_known_difference_is_counted_by_its_clause_and_never_replayed() {
    let recorded = lines(15, 2);
    let clause = "§8.1, step 4: a release applies first what is due on the fact it names";
    let mut script = recorded.clone();
    script.insert(2, json!({"known": clause}));
    script.push(json!({"end": true}));

    let (walk, told) = walked(15, script, &mut against_the_kernel);

    assert_eq!(
        told,
        [
            json!({"walk": {"seed": 15, "steps": 60}}),
            json!({"kept": true}),
            json!({"withdrawn": true}),
            json!({"kept": true}),
        ]
    );
    assert_eq!(
        walk,
        Walked {
            lines: recorded,
            ended: Ended::Walked,
            census: Census {
                kept: 2,
                withdrawn: BTreeMap::new(),
                unread: BTreeMap::new(),
                answered: BTreeMap::new(),
                known: BTreeMap::from([(clause.to_owned(), 1)]),
            },
        }
    );
}

/// A read left unread that the replay still asks is a fault of the walk, never a loop.
///
/// Scenario: a model whose script gives the first two steps of the walk recorded with the seed 10,
/// whose step 2, p4's take of `agent/k4`, states the read of `@hold1`; a kernel that replays one
/// step to its end, and two steps out of scope at step 2's read of `@hold1`, however often the
/// read is taken out (§13).
///
/// Expected behavior:
/// - the walk fails: the read is left unread, and the replay still asks it.
#[test]
fn a_read_left_unread_that_the_replay_still_asks_is_a_fault() {
    let mut script = Script {
        lines: lines(10, 2).into(),
        told: Vec::new(),
    };

    let walked = walk(
        &mut script,
        &mut |vector| {
            if vector.steps.len() < 2 {
                Replayed::Passed { steps: 1 }
            } else {
                Replayed::OutOfScope {
                    line: 3,
                    at: "step 2 read {\"hold\": \"@hold1\"}".to_owned(),
                    not_built: "a reader".to_owned(),
                }
            }
        },
        10,
        60,
    );

    assert_eq!(
        walked,
        Err(Fault(
            "the read {\"hold\":\"@hold1\"} is left unread, and the replay still asks it"
                .to_owned()
        ))
    );
}
