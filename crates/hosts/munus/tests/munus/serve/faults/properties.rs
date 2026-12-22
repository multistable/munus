// SPDX-License-Identifier: Apache-2.0
//! What a door journey holds at its end, as properties of what it saw, each broken one said in
//! words that name the seed, so that it replays.

use serde_json::Value;

use super::model::{Hand, State, backoff};
use super::plan::{KEYS, Outcome, WAIT};
use super::{Journey, view};

/// What the log of a journey said: each ending, as [`view`] writes one after its task's id, in
/// their order; each line of a bell that got no reply, by its task's id and its attempt, in their
/// order, so that a bell told twice is there twice; and how many of its lines say none of these nor an act that landed.
struct Said {
    /// Each ending.
    ended: Vec<String>,
    /// Each bell that got no reply.
    unanswered: Vec<(String, String)>,
    /// How many lines say something else.
    other: usize,
}

/// Returns what the log `told` said.
fn said(told: &str) -> Said {
    let lines: Vec<Value> = (told.lines())
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut ended: Vec<String> = (lines.iter())
        .filter(|line| line["event"] == "task.ended")
        .map(|line| {
            let word = |key: &str| line[key].as_str().unwrap_or("-").to_owned();
            format!(
                "{} closed {} {}",
                word("task"),
                word("ending"),
                word("detail")
            )
        })
        .collect();
    ended.sort_unstable();
    let landed = (lines.iter())
        .filter(|line| line["event"] == "act.landed")
        .count();
    let unanswered: Vec<(String, String)> = (lines.iter())
        .filter(|line| line["event"] == "bell.unanswered")
        .map(|line| {
            let word = |key: &str| line[key].as_str().unwrap_or("-").to_owned();
            (word("task"), word("attempt"))
        })
        .collect();
    let other = lines.len() - ended.len() - landed - unanswered.len();
    let mut unanswered = unanswered;
    unanswered.sort_unstable();
    Said {
        ended,
        unanswered,
        other,
    }
}

/// Whether the plane's ring of a hand the door met with `outcome`, none while it was away, comes
/// back with no reply: the door away, a status other than 200, a body that is no reply or one past
/// the cap. A door that holds the call past the wait answers `taken` once the journey has moved the
/// held clock past the hand's time, so its reply comes back and decides nothing; on a clock that is
/// not held, the port gives up when the hand's time runs out, and says so as `timed_out`.
const fn unreplied(outcome: Option<Outcome>) -> bool {
    match outcome {
        None | Some(Outcome::Status | Outcome::Garbled | Outcome::Oversized | Outcome::Stale) => {
            true
        }
        Some(
            Outcome::Silent | Outcome::Slow | Outcome::Taken(_) | Outcome::Refused | Outcome::Gone,
        ) => false,
    }
}

/// Returns each hand of `journey` whose ring came back with no reply ([`unreplied`]), by its task's
/// id and its attempt, in their order: one line is owed for each.
fn unanswered(journey: &Journey) -> Vec<(String, String)> {
    let mut unanswered: Vec<(String, String)> = (journey.model.made.iter())
        .filter(|hand| unreplied(hand.outcome))
        .map(|hand| (journey.ids[hand.task].clone(), hand.attempt.to_string()))
        .collect();
    unanswered.sort_unstable();
    unanswered
}

/// Returns each property `journey` broke: every task ended, as the model has it; no hand left
/// outstanding; no hand rung twice; no bell for a task after its end; each key's tasks rung in the
/// order sent; each key tried again, after a hand no reply ended, at its next attempt and no
/// sooner than a minute after the run-out, doubling to an hour; and the program told nothing but
/// that it was ready, what landed, each task's ending once, as the model has it, and each hand
/// whose ring came back with no reply ([`unreplied`]), by its task and its attempt, as the model
/// has them: no
/// pass failed, nothing held, no bell refused, nothing on its error stream.
pub fn broken(journey: &Journey) -> Vec<String> {
    let seed = journey.model.plan.seed;
    let mut broken = Vec::new();
    let ends = |text: &str| text.matches(r#""event":"task.ended""#).count();
    let told = (journey.running).out_when(|text| ends(text) == journey.model.tasks.len());
    let said = said(&told);
    if said.other != 1 || !journey.running.err().is_empty() {
        broken.push(format!(
            "seed {seed}: the program told {told}{}",
            journey.running.err()
        ));
    }
    let mut ended: Vec<String> = (journey.ids.iter().zip(&journey.model.tasks))
        .map(|(id, task)| format!("{id} {}", view(task.state)))
        .collect();
    ended.sort_unstable();
    if said.ended != ended {
        broken.push(format!(
            "seed {seed}: the log ended {:?}, not {ended:?}",
            said.ended
        ));
    }
    let unanswered = unanswered(journey);
    if said.unanswered != unanswered {
        broken.push(format!(
            "seed {seed}: the log told no reply to {:?}, not {unanswered:?}",
            said.unanswered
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
