// SPDX-License-Identifier: Apache-2.0
//! What reads the kernel's own state after each step holds: the fold from the start finds a
//! fault planted before the steps it reads, and a turn no verdict opened; a law its caller gives
//! is read after every step; and
//! a step that is no act is read by the laws alone, a signal's two states by clause 7.

use kernel::ledger::State;
use kernel::shape::ledger::Kept;
use kernel::shape::ledger::{Fact, Generation, Id, Name, Signal, Time};
use kernel::shape::turn::{Open, Turn};
use replay::driver::{Built, Driver, Fault, Observation};
use replay::form::Query;
use replay::kernel::{self as driver, Kernel, KernelDriver};
use replay::names::Mismatch;
use replay::replay::Replayed;
use replay::walk::checked::{Checked, Laws, judged};
use serde_json::{Map, Value, json};

use crate::walk::{Planted, laws, recorded};

/// Makes the role `agent` one whose seats are not keys.
fn agent_not_keys(space: &mut Kernel) {
    if let Some(role) = space.state.roles.get_mut(&Name("agent".to_owned())) {
        role.keys = false;
    }
}

/// A fault planted before the first step the walk reads is found at that step, by the fold of the
/// verdicts from the start.
///
/// Scenario: the walk recorded with the seed 15, its state planted after step 1 with `agent` as
/// a role whose seats are not keys, and the kernel's state read from step 5 on alone, as a live
/// walk reads only the step it has not replayed before (§13).
///
/// Expected behavior:
/// - the walk fails at its line 6, step 5's state: its roles are not the fold of its verdicts
///   from the start.
#[test]
fn a_fault_planted_before_the_steps_read_is_found_by_the_fold_from_the_start() {
    let found = judged(
        &mut Checked::<Planted>::new(Planted::state(1, agent_not_keys), laws::all(), 5),
        &recorded(15),
    );

    assert_eq!(
        found,
        Replayed::Failed {
            line: 6,
            mismatch: Mismatch {
                at: "step 5 state".to_owned(),
                why: "the kernel's state is not the fold of its verdicts from the start: its roles differ".to_owned(),
            },
        }
    );
}

/// Keeps a turn that no verdict opened: `u1`, pulled by the first hold.
fn stray_turn(space: &mut Kernel) {
    let turn = Turn::Open(Open {
        name: Name("u1".to_owned()),
        registration: Id("hold-1".to_owned()),
        incarnation: Generation(1),
        opened: Time(0),
        fetched: Vec::new(),
    });
    space.state.turns.insert(
        (
            Id("hold-1".to_owned()),
            Generation(1),
            Name("u1".to_owned()),
        ),
        turn,
    );
}

/// A turn in the kernel's state that no verdict opened is found at the step that leaves it, by
/// the fold of the verdicts.
///
/// Scenario: the walk recorded with the seed 15, its state planted after step 8, p4's take of
/// `agent/k4`, with a turn `u1` that the registration pulled and no verdict carried; a turn is no
/// fact and no read of the walk shows it (§4.6, §10).
///
/// Expected behavior:
/// - the walk fails at its line 9, step 8's state: its turns are not the fold of its verdicts
///   from the start.
#[test]
fn a_turn_no_verdict_opened_is_found_by_the_fold() {
    let found = judged(
        &mut Checked::<Planted>::new(Planted::state(8, stray_turn), laws::all(), 1),
        &recorded(15),
    );

    assert_eq!(
        found,
        Replayed::Failed {
            line: 9,
            mismatch: Mismatch {
                at: "step 8 state".to_owned(),
                why: "the kernel's state is not the fold of its verdicts from the start: its turns differ".to_owned(),
            },
        }
    );
}

/// A law that holds no fact: broken by the first step that makes one.
fn no_fact(state: &State) -> Result<(), String> {
    if state.facts.is_empty() {
        Ok(())
    } else {
        Err("no fact: a fact is held".to_owned())
    }
}

/// A law the caller gives is read after every step, and the first step that breaks it is the
/// walk's difference there.
///
/// Scenario: the walk recorded with the seed 15, whose first fact is the hold that p4's take of
/// `agent/k4` begins at step 8, read against a law that no fact is held.
///
/// Expected behavior:
/// - the walk fails at its line 9, step 8's state, with what the law says, its name first.
#[test]
fn a_law_the_caller_gives_is_read_after_every_step() {
    let laws = Laws {
        after: vec![no_fact],
        signal: Vec::new(),
    };

    let found = judged(
        &mut Checked::<KernelDriver>::new(KernelDriver, laws, 1),
        &recorded(15),
    );

    assert_eq!(
        found,
        Replayed::Failed {
            line: 9,
            mismatch: Mismatch {
                at: "step 8 state".to_owned(),
                why: "no fact: a fact is held".to_owned(),
            },
        }
    );
}

/// The kernel's driver, but that it takes a signal and makes `moved` of the state.
#[derive(Clone, Copy, Debug)]
struct Signals {
    moved: fn(&mut Kernel),
}

impl Driver for Signals {
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        driver::new(settings)
    }

    fn step(
        &mut self,
        mut space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        if input.get("do").and_then(Value::as_str) != Some("signal") {
            return KernelDriver.step(space, input);
        }
        (self.moved)(&mut space);
        let observed = Observation {
            outcome: "ok".to_owned(),
            refusal: None,
            receipt: None,
            entries: Vec::new(),
        };
        Ok(Built::Answered((space, observed)))
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        KernelDriver.read(space, query)
    }
}

/// Keeps a heartbeat's value for the first hold, as a signal does.
fn keep_heartbeat(space: &mut Kernel) {
    space.state.signals.insert(
        (Signal::Heartbeat, Id("hold-1".to_owned())),
        Kept {
            at: Time(0),
            due: None,
        },
    );
}

/// Drops every fact, as a signal must never.
fn every_fact(space: &mut Kernel) {
    space
        .state
        .facts
        .retain(|_, fact| !matches!(fact, Fact::Hold(_)));
}

/// A step that is no act is read by the laws alone, the fold starting again from the state it
/// leaves, and a signal that moves what only an entry moves breaks clause 7 at its step.
///
/// Scenario: the first 3 steps of the walk recorded with the seed 2, whose step 3, p2's take of
/// `agent/k2`, begins `@hold1`; then a heartbeat on it as step 4, taken by a driver that keeps the
/// heartbeat's value and moves nothing else, or by one that drops every hold; then the walk's own
/// step 4, p3's send, refused `not_holder`, as step 5 (§1.3, §9, clause 7).
///
/// Expected behavior:
/// - with the heartbeat's value kept, the walk passes its 5 steps, the act after the signal
///   read against the fold from the state the signal left;
/// - with every hold dropped, it fails at its line 5, step 4's state, by clause 7.
#[test]
fn a_signal_is_read_by_the_laws_and_one_that_moves_what_an_entry_moves_breaks_clause_7() {
    let mut vector = recorded(2);
    vector.steps.truncate(3);
    let mut heartbeat = vector.steps[2].clone();
    heartbeat.line = 5;
    heartbeat.number = 4;
    heartbeat.input = json!({"do": "signal", "signal": "heartbeat", "by": "p2", "hold": "@hold1"})
        .as_object()
        .cloned()
        .unwrap();
    heartbeat.expect = json!({"outcome": "ok", "entries": []})
        .as_object()
        .cloned()
        .unwrap();
    vector.steps.push(heartbeat);
    let mut send = recorded(2).steps[3].clone();
    send.line = 6;
    send.number = 5;
    vector.steps.push(send);

    let kept = judged(
        &mut Checked::<Signals>::new(
            Signals {
                moved: keep_heartbeat,
            },
            laws::all(),
            1,
        ),
        &vector,
    );
    let dropped = judged(
        &mut Checked::<Signals>::new(Signals { moved: every_fact }, laws::all(), 1),
        &vector,
    );

    assert_eq!(kept, Replayed::Passed { steps: 5 });
    assert_eq!(
        dropped,
        Replayed::Failed {
            line: 5,
            mismatch: Mismatch {
                at: "step 4 state".to_owned(),
                why: "clause 7: a signal moved what only an entry moves".to_owned(),
            },
        }
    );
}
