// SPDX-License-Identifier: Apache-2.0
//! A space that answers the kernel's questions from its own state, as a store and the seams
//! would, for the tests of saying and owing: each act goes through admission, and its verdict is
//! folded by the kernel's own `apply`. It decides nothing.

use std::collections::BTreeMap;

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::ledger::{State, apply};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, Missing, NotBuilt, Verdict, decide};
use munus_kernel::shape::ledger::{Bookmark, Digest, Generation, Id, Revision, Time};
use munus_kernel::shape::machine::Refusal;
use munus_kernel::shape::parties::{Credential, Principal};
use munus_kernel::shape::seats::{Eligible, Hold, Holder, Live, Places, Seat};
use munus_kernel::shape::task::Task;

use crate::talk::{declaration, name, seat, space};

mod answers;
pub mod facts;
mod measures;
mod passes;
mod rounds;
mod turns;

use facts::{as_hold, as_task};

/// The most rounds an act is given.
pub(super) const ROUNDS: usize = 16;

/// A space: its state, the ids made of each kind, the lines in force, and the time.
#[derive(Clone, Debug, Default)]
pub struct World {
    /// The fold of every verdict from the start.
    pub state: State,
    /// The ids made of each kind, by its word.
    pub made: BTreeMap<String, u32>,
    /// The acts made, for their ids.
    pub acts: u32,
    /// The time.
    pub now: Time,
    /// The cursors reported, shown through, by registration and seat.
    pub shown: BTreeMap<(Id, Seat), u64>,
    /// The lines of the grammar in force beside the repeats guard, each a clause.
    pub lines: Vec<munus_kernel::shape::rules::Clause>,
    /// The clauses of the charter in force after the grammar's lines, those that gate a send.
    pub charter: Vec<munus_kernel::shape::rules::Clause>,
    /// The registrations that have a door, by their ids; every other has none.
    pub doors: Vec<Id>,
    /// The meters the space declares, each with the parties that may record usage against it;
    /// every other is not declared.
    pub meters:
        BTreeMap<munus_kernel::shape::ledger::Meter, Vec<munus_kernel::shape::parties::Party>>,
}

/// What an act came to: admitted or gated, with its verdict; refused, with its refusal; or a
/// check not built.
pub type Came = Result<Result<Verdict, Refusal>, NotBuilt>;

impl World {
    /// A space whose owner declared `agent`, an agent's role, and `review`, a role of two places,
    /// in which each of `agents` registered its own agent's seat, and each of `reviewers` bound
    /// `review/space` as its agent's seat.
    pub fn new(agents: &[&str], reviewers: &[&str]) -> Self {
        let mut world = Self::default();
        let mut review = declaration();
        review.keys = Some(false);
        review.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
        review.eligible = Some(Eligible::Any);
        let roles = [
            munus_kernel::acts::rule::Rule::Role {
                name: name("agent"),
                declaration: declaration(),
            },
            munus_kernel::acts::rule::Rule::Role {
                name: name("review"),
                declaration: review,
            },
        ];
        for rule in roles {
            world.must("owner", None, Stated::Rule(rule));
        }
        for who in agents {
            let take = Take {
                seat: seat("agent", who),
                incarnation: None,
            };
            world.must(who, None, Stated::Take(Taking::Seat(take)));
        }
        for who in reviewers {
            let take = Take {
                seat: seat("review", "space"),
                incarnation: None,
            };
            world.must(
                who,
                Some(seat("agent", who)),
                Stated::Take(Taking::Seat(take)),
            );
        }
        world
    }

    /// Makes an act that must be admitted.
    pub fn must(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Verdict {
        match self.act(who, seat, stated) {
            Ok(Ok(verdict)) => verdict,
            Ok(Err(refusal)) => panic!("refused {refusal:?}"),
            Err(what) => panic!("not built: {what:?}"),
        }
    }

    /// Makes an act by `who`, as `seat`, under the next id, and folds what it came to.
    pub fn act(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Came {
        let made = self.made(who, seat, stated);
        self.decided(&made)
    }

    /// What a lookup met, where an act by `who`, as `seat`, under the next id, stops at one whose
    /// refusal is not built; none where it does not. A stop folds nothing, so the world is as it was.
    pub fn missed(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Option<Missing> {
        let made = self.made(who, seat, stated);
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<Admit>(&made, self.now, &known).expect("answers that fit") {
                Asked::Missed(missed) => return Some(missed.missing),
                Asked::Output(_) | Asked::NotBuilt(_) => return None,
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("no verdict in {ROUNDS} rounds")
    }

    /// The act by `who`, as `seat`, under the next id.
    fn made(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Made {
        self.acts += 1;
        Made {
            credential: Credential(who.to_owned()),
            space: space(),
            seat,
            capacity: None,
            under: None,
            id: Id(format!("act-{}", self.acts)),
            digest: Digest(format!("act-{}'s", self.acts)),
            stated,
        }
    }

    /// What `who`, reading as `at`, sees of `thing`, decided by projection over the state.
    pub fn seen(
        &self,
        who: &str,
        at: &Seat,
        thing: munus_kernel::project::Thing,
    ) -> munus_kernel::project::Seen {
        match self.reading(who, at, thing) {
            Ok(seen) => seen,
            Err(what) => panic!("not built: {what:?}"),
        }
    }

    /// What `who`, reading as `at`, sees of `thing`, decided by projection over the state; or the
    /// read not built.
    pub fn reading(
        &self,
        who: &str,
        at: &Seat,
        thing: munus_kernel::project::Thing,
    ) -> Result<munus_kernel::project::Seen, NotBuilt> {
        self.read_rounds(who, at, thing).0
    }

    /// Decides `made` and folds its verdict.
    pub fn decided(&mut self, made: &Made) -> Came {
        let mut known = Answers::default();
        let mut handed = BTreeMap::new();
        for _ in 0..ROUNDS {
            match decide::<Admit>(made, self.now, &known).expect("answers that fit") {
                Asked::Output(verdict) => {
                    // An id is made only for what an act that was admitted makes.
                    if verdict.act.is_ok() {
                        for (kind, most) in handed {
                            *self.made.entry(kind).or_default() += most;
                        }
                    }
                    self.state = apply(std::mem::take(&mut self.state), &verdict);
                    return Ok(match &verdict.act {
                        Ok(_) => Ok(verdict),
                        Err(refusal) => Err(refusal.clone()),
                    });
                }
                Asked::NotBuilt(what) => return Err(what),
                Asked::Missed(missed) => return Err(missed.stop),
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut handed, &mut known);
                    }
                }
            }
        }
        panic!("no verdict in {ROUNDS} rounds")
    }

    /// The task `id`, at its last value.
    pub fn task(&self, id: &Id) -> Option<&Task> {
        self.state.facts.get(id).and_then(as_task)
    }

    /// Every task, at its last value.
    pub fn tasks(&self) -> Vec<&Task> {
        self.state.facts.values().filter_map(as_task).collect()
    }

    /// The place of the last entry.
    pub fn head(&self) -> Bookmark {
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

    /// Every live hold.
    fn live(&self) -> impl Iterator<Item = &Live> {
        self.state
            .facts
            .values()
            .filter_map(as_hold)
            .filter_map(|hold| match hold {
                Hold::Live(live) => Some(live),
                Hold::Ended(_) => None,
            })
    }

    /// `who`'s live registration of `at`: one whose region covers it, as the replayer reads one.
    fn registration(&self, who: &Principal, at: &Seat) -> Option<&Live> {
        self.live().find(|live| {
            live.holder == Holder::Principal(who.clone())
                && munus_kernel::seats::region::covers(&live.region, at)
        })
    }
}

/// The digest of a selection: its seats, each as `<role>/<point>`, in their order.
pub fn digest(seats: &[Seat]) -> munus_kernel::shape::ledger::Digest {
    let seats: Vec<String> = seats
        .iter()
        .map(|seat| format!("{}/{}", seat.role.0, seat.point.0))
        .collect();
    munus_kernel::shape::ledger::Digest(format!("selection:{}", seats.join(",")))
}

/// The digest of a plan: every part of what its digest covers, as the test's own text of it.
pub fn plan_digest(form: &munus_kernel::shape::act::Form) -> munus_kernel::shape::ledger::Digest {
    munus_kernel::shape::ledger::Digest(format!("plan:{form:?}"))
}
