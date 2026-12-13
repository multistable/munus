// SPDX-License-Identifier: Apache-2.0
//! What a door journey holds at its end, as properties of what it saw, each broken one said in
//! words that name the seed, so that it replays.

use super::Journey;
use super::model::{Hand, State, backoff};
use super::plan::{KEYS, Outcome, WAIT};

/// Returns each property `journey` broke: every task ended, as the model has it; no hand left
/// outstanding; no hand rung twice; no bell for a task after its end; each key's tasks rung in the
/// order sent; each key tried again, after a hand no reply ended, at its next attempt and no
/// sooner than a minute after the run-out, doubling to an hour; and the program told nothing but
/// that it was ready: no pass failed, nothing held, no bell refused, nothing on its error stream.
pub fn broken(journey: &Journey) -> Vec<String> {
    let seed = journey.model.plan.seed;
    let mut broken = Vec::new();
    let told = journey.running.out_once(|text| text.contains('\n'));
    if told.lines().count() != 1 || !journey.running.err().is_empty() {
        broken.push(format!(
            "seed {seed}: the program told {told}{}",
            journey.running.err()
        ));
    }
    for (task, state) in journey.model.tasks.iter().enumerate() {
        if !matches!(state.state, State::Ended(..)) {
            broken.push(format!("seed {seed}: task {task} has not ended: {state:?}"));
        }
    }
    if !journey.model.hands.is_empty() {
        broken.push(format!(
            "seed {seed}: left outstanding {:?}",
            journey.model.hands
        ));
    }
    let mut hands: Vec<&str> = journey.seen.iter().map(|bell| bell.hand.as_str()).collect();
    hands.sort_unstable();
    hands.dedup();
    if hands.len() != journey.seen.len() {
        broken.push(format!("seed {seed}: a hand rung twice"));
    }
    for bell in &journey.seen {
        let rung = bell.counts_until - WAIT - journey.base;
        let ended = match journey.model.tasks[bell.index].state {
            State::Ended(_, ended) => ended,
            State::Unsent | State::Waiting | State::Taken => u64::MAX,
        };
        if rung > ended {
            broken.push(format!(
                "seed {seed}: rung after its end at {ended}: {bell:?}"
            ));
        }
    }
    for key in 0..KEYS {
        let made: Vec<&Hand> = (journey.model.made.iter())
            .filter(|hand| hand.key == key)
            .collect();
        let order: Vec<usize> = made.iter().map(|hand| hand.task).collect();
        if !order.is_sorted() {
            broken.push(format!("seed {seed}: key {key} rang {order:?}"));
        }
        for pair in made.windows(2) {
            let (before, after) = (pair[0], pair[1]);
            let again = before.counts_until + backoff(before.attempt);
            if !before.outcome.is_some_and(Outcome::counts)
                && (after.attempt != before.attempt + 1 || after.at < again)
            {
                broken.push(format!("seed {seed}: tried again out of time: {pair:?}"));
            }
        }
    }
    broken
}
