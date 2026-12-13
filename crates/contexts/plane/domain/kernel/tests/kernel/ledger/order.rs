// SPDX-License-Identifier: Apache-2.0
//! The order of a space's entries (§1.1, §9, clause 4) on a walk drawn from a seed: P8, the half
//! of P10 the ledger owns, and the place a restore takes.

use munus_kernel::ledger::budget::given;
use munus_kernel::ledger::order::{next, older, restored};
use munus_kernel::ledger::signal::kept;
use munus_kernel::ledger::{State, apply};
use munus_kernel::seats::take::begun;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::Verdict;
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{
    Amount, Appended, Bookmark, Budget, Digest, Effect, Entry, Fact, Generation, Grouped, Id, Kept,
    Measure, Meter, Outcome, Revision, Signalled, Time,
};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::parties::{Author, Party, Plane};
use munus_kernel::shape::seats::{Ending, Hold, Holder, Lapse};
use munus_kernel::shape::turn::{Item, Served};

use crate::ledger::properties::{p8, p10};
use crate::ledger::seeded::Seeded;
use crate::talk::{agent, name, principal, seat};

/// How many walks, and how many moves each makes.
const WALKS: u64 = 300;
const MOVES: usize = 50;

/// What one move of a walk was.
pub enum Move {
    /// A verdict, admitted or refused, was applied.
    Verdict,
    /// A signal was kept; the state before it, and the signal.
    Signal(Box<State>, Signalled),
    /// A backup was taken.
    Backup,
    /// The last backup was restored; the highest revision issued before it.
    Restore(Revision),
}

/// A space walked by verdicts stamped with the ledger's order, signals, backups and restores.
pub struct Walk {
    /// The space.
    pub state: State,
    backup: Option<State>,
    highest: Revision,
    now: Time,
    taken: u64,
}

impl Walk {
    /// Returns a space at its start.
    pub fn new() -> Self {
        Self {
            state: State::default(),
            backup: None,
            highest: Revision(0),
            now: Time(0),
            taken: 0,
        }
    }

    /// Returns the place of the space's last entry, or its start.
    fn head(&self) -> Bookmark {
        self.state.entries.last().map_or(
            Bookmark {
                generation: Generation(1),
                revision: Revision(0),
            },
            |entry| Bookmark {
                generation: entry.generation,
                revision: entry.revision,
            },
        )
    }

    /// Makes one move drawn from `seeded`, with the clock moved on by less than 5 seconds.
    pub fn step(&mut self, seeded: &mut Seeded) -> Move {
        self.now = Time(self.now.0 + seeded.below(5));
        match seeded.below(10) {
            0..=3 => self.take(seeded),
            4 | 5 => self.refused(seeded),
            6 | 7 => self.signal(seeded),
            8 => {
                self.backup = Some(self.state.clone());
                Move::Backup
            }
            _ => self.restore(),
        }
    }

    /// Returns the plane's entries that fall due on a step's way, from `at`, and where the next
    /// entry stands.
    fn due(&self, seeded: &mut Seeded, at: Bookmark) -> (Vec<Entry>, Bookmark) {
        let mut place = at;
        let mut due = Vec::new();
        for _ in 0..seeded.below(3) {
            place = next(place);
            let when = Time(self.now.0.saturating_sub(seeded.below(3)));
            due.push(entry(
                place,
                self.now,
                Act::Reaction(Reaction::End),
                Outcome::Applied { due: when },
                Vec::new(),
            ));
        }
        (due, place)
    }

    /// A take of a seat not taken before, after what falls due on its way: its hold's token is
    /// the place of its entry. Its verdict also declares a role, serves a head, gives a budget and
    /// appends to a measure, so that the state holds every part a signal must leave as it is.
    fn take(&mut self, seeded: &mut Seeded) -> Move {
        let (due, place) = self.due(seeded, self.head());
        self.taken += 1;
        let at = next(place);
        let hold = Id(format!("hold-{}", self.taken));
        let fact = begun(
            hold.clone(),
            Holder::Principal(principal("ana")),
            seat("agent", &format!("k{}", self.taken)),
            &agent(),
            0,
            at,
            self.now,
        );
        let act = entry(
            at,
            self.now,
            Act::Take,
            Outcome::Admitted,
            vec![hold.clone()],
        );
        let taken = seat("agent", &format!("k{}", self.taken));
        let task = Id(format!("task-{}", self.taken));
        self.fold(&Verdict {
            due,
            act: Ok(act),
            facts: vec![Fact::Role(agent()), Fact::Hold(fact)],
            measures: vec![Appended {
                measure: Measure {
                    name: name("taken"),
                },
                group: vec![Grouped::Party(Party::Seat(taken.clone()))],
                amount: 1,
            }],
            budgets: vec![given(
                task,
                Budget {
                    meter: Meter(name("money")),
                    amount: Amount(i64::try_from(self.taken).unwrap()),
                    drawn_on: None,
                },
            )],
            heads: vec![Served {
                seat: taken,
                word: Item::Task,
                fact: hold,
            }],
            receipt: None,
            landed: None,
            follows: Vec::new(),
            turns: Vec::new(),
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: false,
        });
        Move::Verdict
    }

    /// An act refused after what falls due on its way.
    fn refused(&mut self, seeded: &mut Seeded) -> Move {
        let (due, _) = self.due(seeded, self.head());
        let refusal = Refusal {
            code: name("repeat"),
            rule: None,
            values: Values::None,
        };
        self.apply(due, Err(refusal), Vec::new());
        Move::Verdict
    }

    /// A heartbeat about a hold, kept beside the ledger.
    fn signal(&mut self, seeded: &mut Seeded) -> Move {
        let signalled = Signalled::Heartbeat {
            hold: Id(format!("hold-{}", seeded.below(self.taken + 1))),
            kept: Kept {
                at: self.now,
                due: Some(Time(self.now.0 + 30)),
            },
        };
        let before = self.state.clone();
        self.state = kept(std::mem::take(&mut self.state), &signalled);
        Move::Signal(Box::new(before), signalled)
    }

    /// The last backup restored: its own entry, one generation on and past every revision
    /// issued, then the end of each hold live in it, each an entry of its own.
    fn restore(&mut self) -> Move {
        let Some(backup) = self.backup.clone() else {
            return Move::Backup;
        };
        let highest = self.highest;
        let mut place = restored(self.head().generation, highest);
        self.state = backup;
        let mut due = vec![entry(
            place,
            self.now,
            Act::Reaction(Reaction::Restore),
            Outcome::Applied { due: self.now },
            Vec::new(),
        )];
        let mut facts = Vec::new();
        for fact in self.state.facts.values() {
            let Fact::Hold(Hold::Live(live)) = fact else {
                continue;
            };
            place = next(place);
            due.push(entry(
                place,
                self.now,
                Act::Reaction(Reaction::End),
                Outcome::Applied { due: self.now },
                vec![live.id.clone()],
            ));
            facts.push(Fact::Hold(Hold::Ended(munus_kernel::shape::seats::Ended {
                id: live.id.clone(),
                holder: live.holder.clone(),
                region: live.region.clone(),
                units: live.units,
                generation: live.generation,
                ended: self.now,
                ending: Ending::Lapse(Lapse::Restore),
            })));
        }
        let last = due.pop().unwrap();
        self.apply(due, Ok(last), facts);
        Move::Restore(highest)
    }

    /// Applies a verdict of `due`, then `act`, carrying `facts`, and keeps the highest revision.
    fn apply(&mut self, due: Vec<Entry>, act: Result<Entry, Refusal>, facts: Vec<Fact>) {
        self.fold(&Verdict {
            due,
            act,
            facts,
            measures: Vec::new(),
            budgets: Vec::new(),
            heads: Vec::new(),
            receipt: None,
            landed: None,
            follows: Vec::new(),
            turns: Vec::new(),
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: false,
        });
    }

    /// Folds `verdict`, and keeps the highest revision issued.
    fn fold(&mut self, verdict: &Verdict) {
        self.state = apply(std::mem::take(&mut self.state), verdict);
        self.highest = Revision(self.highest.0.max(self.head().revision.0));
    }
}

/// Returns an entry at `at`, by the plane but for a take, whose effects name `effects`.
fn entry(at: Bookmark, time: Time, act: Act, outcome: Outcome, effects: Vec<Id>) -> Entry {
    let author = if act == Act::Take {
        Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        }
    } else {
        Author::Plane(Plane)
    };
    Entry {
        generation: at.generation,
        revision: at.revision,
        time,
        author,
        act,
        declared: Declared::default(),
        id: Id(format!("e{}.{}", at.generation.0, at.revision.0)),
        digest: Digest(String::new()),
        outcome,
        effects: effects.into_iter().map(Effect::from).collect(),
    }
}

/// On a walk of takes, refusals, what falls due on their way, signals, backups and restores, the
/// order never runs back and no hold of an earlier generation stays live.
///
/// Scenario: 300 walks of 50 moves each, drawn from the seeds 0 to 299, each entry placed by the
/// ledger's order after the head, the clock moving on by less than 5 seconds a move: takes of a
/// seat of one place, each fixing its hold's token; refused acts; up to two of the plane's
/// reactions falling due on a step's way; heartbeats; backups; and restores of the
/// last backup, each its own entry then the end of each hold live in it (§1.1, §9, clause 4, P8,
/// P10).
///
/// Expected behavior:
/// - after every move, P8 holds: each entry's place is after the last, the time never runs
///   back, and no reaction is recorded before it was due;
/// - after every move, P10's half holds: no live hold shows a token older than the head's
///   generation, and each token of one place is the place of its take;
/// - a restore's own entry stands one generation on, past every revision issued before it.
#[test]
fn on_a_walk_the_order_never_runs_back_and_no_hold_of_an_earlier_generation_stays_live() {
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut walk = Walk::new();
        for step in 0..MOVES {
            let generation = walk.head().generation;
            let moved = walk.step(&mut seeded);
            p8(&walk.state).unwrap_or_else(|broke| panic!("seed {seed}, move {step}: {broke}"));
            p10(&walk.state).unwrap_or_else(|broke| panic!("seed {seed}, move {step}: {broke}"));
            if let Move::Restore(highest) = moved {
                let own = walk
                    .state
                    .entries
                    .iter()
                    .rev()
                    .find(|entry| entry.act == Act::Reaction(Reaction::Restore))
                    .unwrap();
                assert!(
                    own.revision > highest && own.generation > generation,
                    "seed {seed}, move {step}"
                );
                assert!(older(generation, walk.head()), "seed {seed}, move {step}");
            }
        }
    }
}

/// A token or a cursor is older, and refused, only where its generation is earlier than the
/// head's.
///
/// Scenario: a head at generation 2, revision 9, after a restore; tokens of the generations 1,
/// 2 and 3 shown against it (§9, clause 4).
///
/// Expected behavior:
/// - the token of generation 1 is older;
/// - those of generations 2 and 3 are not.
#[test]
fn a_token_is_older_only_where_its_generation_is_earlier_than_the_head_s() {
    let head = Bookmark {
        generation: Generation(2),
        revision: Revision(9),
    };

    assert_eq!(
        [1, 2, 3].map(|generation| older(Generation(generation), head)),
        [true, false, false]
    );
}
