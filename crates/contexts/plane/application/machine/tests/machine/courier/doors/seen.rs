// SPDX-License-Identifier: Apache-2.0
//! What the simulated door saw, and what it is held to: each pass's bells and run-outs and take
//! backs, each reply and each fetch, against what the plane must do with them (§8.2, §8.4).

use std::collections::{BTreeMap, BTreeSet};

use kernel::project::{Seen as Shown, Thing};
use kernel::saying::task::{self, Position};
use kernel::shape::act::Act;
use kernel::shape::ask::Replied;
use kernel::shape::hand::{Outstanding, Reply};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::Reaction;
use kernel::shape::seats::Seat;
use munus_machine::Pass;

use super::{AT_ONCE, at};
use crate::space::World;

/// The line on a task taken at a door and never fetched.
const DAY: u64 = 86_400;

/// When a key's next attempt is due after its attempt `n` ran out at `ran_out`.
fn retried(n: u32, ran_out: Time) -> u64 {
    ran_out.0 + (60_u64 << (n - 1).min(16)).min(3_600)
}

/// What the door saw, and what the plane holds of the tasks it saw.
#[derive(Debug, Default)]
pub struct Seen {
    /// The clock.
    pub now: u64,
    /// Each task sent, with its key.
    keys: BTreeMap<Id, Seat>,
    /// Each task that waits to be handed.
    waiting: BTreeSet<Id>,
    /// Each task the door took, with when, and whether a turn fetched it.
    taken: BTreeMap<Id, (u64, bool)>,
    /// Each bell rung, and whether its hand has ended.
    rung: Vec<(Outstanding, bool)>,
    /// The last run-out at each key: its attempt and the time by which its reply counted.
    unanswered: BTreeMap<Seat, (u32, Time)>,
    /// Each key where the door said `gone`.
    gone: BTreeSet<Seat>,
}

impl Seen {
    /// Returns how many tasks were sent.
    pub fn sent(&self) -> usize {
        self.keys.len()
    }

    /// Notes that `task` was sent to `key`.
    pub fn sent_to(&mut self, task: Id, key: Seat) {
        self.waiting.insert(task.clone());
        self.keys.insert(task, key);
    }

    /// Returns the `at`-th hand outstanding at the door, counted round.
    pub fn open(&self, at: usize) -> Option<Outstanding> {
        let open: Vec<&Outstanding> = (self.rung.iter())
            .filter(|(_, ended)| !ended)
            .map(|(hand, _)| hand)
            .collect();
        open.get(at % open.len().max(1)).map(|hand| (*hand).clone())
    }

    /// Returns the `at`-th task the door took and nothing fetched, counted round, with its key.
    pub fn unfetched(&self, at: usize) -> Option<(Id, Seat)> {
        let unfetched: Vec<&Id> = (self.taken.iter())
            .filter(|(_, (_, fetched))| !fetched)
            .map(|(task, _)| task)
            .collect();
        let task = unfetched.get(at % unfetched.len().max(1))?;
        Some(((*task).clone(), self.keys.get(*task)?.clone()))
    }

    /// Notes that a turn fetched `task`.
    pub fn fetched(&mut self, task: &Id) {
        if let Some((_, fetched)) = self.taken.get_mut(task) {
            *fetched = true;
        }
    }

    /// Takes what a pass came to, with the ids its ledger holds after it, and holds it to the
    /// properties.
    pub fn passed(&mut self, pass: &Pass, ledger: &BTreeSet<Id>) {
        let now = self.now;
        if let Pass::Landed { reacted, .. } = pass {
            for ended in reacted.ended.iter().filter(|ended| ended.reply.is_none()) {
                self.end(&ended.id);
                (self.unanswered).insert(ended.key.clone(), (ended.attempt, ended.ended));
            }
            for entry in &reacted.due {
                let Some(task) = entry.effects.first().map(|effect| effect.fact.clone()) else {
                    continue;
                };
                if entry.act == Act::Reaction(Reaction::TakeBack) {
                    let (taken, fetched) =
                        self.taken.remove(&task).expect("a take back of no take");
                    assert!(!fetched, "a task taken back once a turn fetched it");
                    assert!(now >= taken + DAY, "a task taken back before its day");
                    self.waiting.insert(task);
                } else if entry.act == Act::Reaction(Reaction::End) {
                    self.waiting.remove(&task);
                    self.taken.remove(&task);
                }
            }
        }
        for hand in pass.bells() {
            assert!(
                ledger.contains(&hand.id),
                "a bell rung for a hand the ledger does not hold"
            );
            assert!(
                self.rung.iter().all(|(rung, _)| rung.id != hand.id),
                "a hand rung twice: {hand:?}"
            );
            assert!(
                (self.rung.iter()).all(|(rung, ended)| *ended || rung.key != hand.key),
                "two hands outstanding at one key: {hand:?}"
            );
            assert!(!self.gone.contains(&hand.key), "a hand at a key gone there");
            if let Some((n, ran_out)) = self.unanswered.get(&hand.key) {
                assert!(
                    now >= retried(*n, *ran_out),
                    "a key tried again before attempt {n}'s retry"
                );
            }
            self.rung.push((hand, false));
        }
        self.held();
    }

    /// Holds what stands after a pass: no more hands outstanding than at once, none past its
    /// wait, every key that may be handed at now with a hand there, and every task taken and not
    /// fetched for a day taken back.
    fn held(&self) {
        let now = self.now;
        let open: Vec<&Outstanding> = (self.rung.iter())
            .filter(|(_, ended)| !ended)
            .map(|(hand, _)| hand)
            .collect();
        assert!(
            open.len() <= AT_ONCE as usize,
            "more hands outstanding than at once"
        );
        for hand in &open {
            assert!(
                hand.counts_until.0 > now,
                "a hand outstanding past its wait: {hand:?}"
            );
        }
        if open.len() < AT_ONCE as usize {
            for task in &self.waiting {
                let key = &self.keys[task];
                let due =
                    (self.unanswered.get(key)).map_or(0, |(n, ran_out)| retried(*n, *ran_out));
                assert!(
                    self.gone.contains(key)
                        || open.iter().any(|hand| hand.key == *key)
                        || now < due,
                    "a key whose attempt was due at {due} was not tried by {now}: {task:?}"
                );
            }
        }
        for (task, (taken, fetched)) in &self.taken {
            assert!(
                *fetched || now < taken + DAY,
                "a task not taken back a day on: {task:?}"
            );
        }
    }

    /// Takes a reply to `hand`, `reply`, and what the plane decided of it.
    pub fn replied(&mut self, hand: &Outstanding, reply: Option<Reply>, replied: &Replied) {
        let open = self
            .rung
            .iter()
            .any(|(rung, ended)| rung.id == hand.id && !ended);
        let Some(reply) = reply.filter(|_| open && self.now <= hand.counts_until.0) else {
            assert!(
                replied.entries.is_empty(),
                "a reply that counts for nothing recorded"
            );
            return;
        };
        assert!(replied.refused.is_none(), "a reply refused: {replied:?}");
        assert!(replied.ended.is_some(), "a reply that counts ended no hand");
        self.end(&hand.id);
        self.unanswered.remove(&hand.key);
        self.waiting.remove(&hand.task);
        match reply {
            Reply::Taken => {
                self.taken.insert(hand.task.clone(), (self.now, false));
            }
            Reply::Refused => {}
            Reply::Gone => {
                self.gone.insert(hand.key.clone());
            }
        }
    }

    /// Returns whether nothing is outstanding at the door, nothing waits but at a key gone there,
    /// and everything the door took was fetched.
    pub fn quiet(&self) -> bool {
        self.rung.iter().all(|(_, ended)| *ended)
            && (self.waiting.iter()).all(|task| self.gone.contains(&self.keys[task]))
            && self.taken.values().all(|(_, fetched)| *fetched)
    }

    /// Holds what every task came to, read as ana: each waits only at a key gone at the door, and
    /// none was given back or offered again.
    pub fn ended(&self, world: &World) {
        for (task, key) in &self.keys {
            let seen = world.read("ana", at("ana"), Thing::Task(task.clone()));
            let Ok(Shown::Task {
                task: found,
                position,
                ..
            }) = seen
            else {
                panic!("ana does not see {task:?}: {seen:?}");
            };
            assert!(
                position != Position::Waiting || self.gone.contains(key),
                "a task still waits at a key a door serves: {task:?}"
            );
            let history = task::history(&found);
            assert_eq!((history.releases, history.redrives), (0, 0));
        }
    }

    /// Marks the bell of the hand `id` ended.
    fn end(&mut self, id: &Id) {
        for (_, ended) in self.rung.iter_mut().filter(|(rung, _)| rung.id == *id) {
            *ended = true;
        }
    }
}
