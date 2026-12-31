// SPDX-License-Identifier: Apache-2.0
//! A space of one role walked by the kernel's own admission: each act decided by `Admit`, every
//! question it asks answered from the state as a store would answer it, and each verdict folded by
//! `apply`. What the walk answers is the store's part and no oracle: the properties that judge the
//! walk read the state with their own terms.

use std::collections::BTreeMap;

use munus_kernel::acts::{Made, Stated};
use munus_kernel::admit::Admit;
use munus_kernel::ledger::{State, apply};
use munus_kernel::seats::region;
use munus_kernel::shape::ask::{Answers, Asked, Question, Verdict, decide, kind};
use munus_kernel::shape::ledger::{Bookmark, Fact, Generation, Id, Name, Revision, Time};
use munus_kernel::shape::parties::{Attributes, Chain, Principal};
use munus_kernel::shape::seats::{Ending, Hold, Holder, Region, Role, Seat};

use crate::talk::{made, principal};

/// The most rounds one act takes before the walk fails.
const ROUNDS: usize = 16;

/// One act that admission decided: the role of the seat it names as it stood before the act,
/// who made it, what it stated and its verdict.
pub struct Decided {
    /// The role, where it was declared.
    pub role: Option<Role>,
    /// Who made it.
    pub by: Principal,
    /// What it stated.
    pub stated: Stated,
    /// Its verdict.
    pub verdict: Verdict,
}

/// A space walked by admission.
pub struct Walk {
    /// The space.
    pub state: State,
    /// The clock.
    pub now: Time,
    /// Every act decided, in order.
    pub run: Vec<Decided>,
    begun: BTreeMap<Region, u64>,
    holds: u64,
    acts: u64,
}

impl Walk {
    /// Returns a space at its start, `role` declared in it.
    pub fn new(role: Role) -> Self {
        let mut state = State::default();
        state.roles.insert(role.name.clone(), role);
        Self {
            state,
            now: Time(0),
            run: Vec::new(),
            begun: BTreeMap::new(),
            holds: 0,
            acts: 0,
        }
    }

    /// Moves the clock on by `seconds`.
    pub const fn wait(&mut self, seconds: u64) {
        self.now = Time(self.now.0.saturating_add(seconds));
    }

    /// Returns each live hold of the space, in the order of its id.
    pub fn live(&self) -> Vec<&munus_kernel::shape::seats::Live> {
        self.state
            .facts
            .values()
            .filter_map(|fact| match fact {
                Fact::Hold(Hold::Live(live)) => Some(live),
                Fact::Hold(Hold::Ended(_))
                | Fact::Role(_)
                | Fact::Message(_)
                | Fact::Task(_)
                | Fact::Gated(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_) => None,
            })
            .collect()
    }

    /// Has `who`, as `seat`, make `stated`, decided by admission and folded into the space; returns
    /// its verdict, or none where admission has not built what it meets.
    pub fn act(&mut self, who: &str, seat: Option<Seat>, stated: Stated) -> Option<Verdict> {
        self.acts += 1;
        let made: Made = made(who, seat, &format!("act-{}", self.acts), stated.clone());
        let named = match &stated {
            Stated::Take(munus_kernel::acts::Taking::Seat(take)) => Some(take.seat.role.clone()),
            Stated::Take(
                munus_kernel::acts::Taking::Task(_) | munus_kernel::acts::Taking::Amendment(_),
            )
            | Stated::Rule(_)
            | Stated::Send(_)
            | Stated::Ask(_)
            | Stated::Release(_)
            | Stated::Revoke(_)
            | Stated::Report(_)
            | Stated::Answer(_)
            | Stated::Refuse(_)
            | Stated::Cancel(_)
            | Stated::Amend(_)
            | Stated::Attend(_)
            | Stated::Witness(_)
            | Stated::Assign(_)
            | Stated::Apply(_) => None,
        };
        let role = named.and_then(|name| self.state.roles.get(&name).cloned());
        let mut known = Answers::default();
        for _ in 0..ROUNDS {
            match decide::<Admit>(&made, self.now, &known).unwrap() {
                Asked::Output(verdict) => {
                    self.fold(&verdict);
                    self.run.push(Decided {
                        role,
                        by: principal(who),
                        stated,
                        verdict: verdict.clone(),
                    });
                    return Some(verdict);
                }
                Asked::NotBuilt(_) | Asked::Missed(_) => return None,
                Asked::Questions(questions) => {
                    for question in &questions {
                        self.answer(question, &mut known);
                    }
                }
            }
        }
        panic!("no verdict after {ROUNDS} rounds")
    }

    /// Folds `verdict`, counting each hold it begins at its region, as the store keeps the count.
    fn fold(&mut self, verdict: &Verdict) {
        for fact in &verdict.facts {
            if let Fact::Hold(Hold::Live(live)) = fact
                && !self.state.facts.contains_key(&live.id)
            {
                self.holds += 1;
                *self.begun.entry(live.region.clone()).or_default() += 1;
            }
        }
        self.state = apply(std::mem::take(&mut self.state), verdict);
    }

    /// The place of the space's last entry, or its start.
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

    /// Each hold of the space, live or ended.
    fn holds(&self) -> impl Iterator<Item = &Hold> {
        self.state.facts.values().filter_map(|fact| match fact {
            Fact::Hold(hold) => Some(hold),
            Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
    }

    /// The holds the store keys by a region that overlaps `place`: each live one, and each that
    /// lapsed inside its role's delay.
    fn overlapping(&self, place: &Region) -> Vec<Hold> {
        let delay = |region: &Region| {
            self.state
                .roles
                .get(region::of(region).1)
                .and_then(|role| role.delay)
                .unwrap_or_default()
        };
        self.holds()
            .filter(|hold| match hold {
                Hold::Live(live) => region::overlaps(place, &live.region),
                Hold::Ended(ended) => match ended.ending {
                    Ending::Lapse(_) => {
                        region::overlaps(place, &ended.region)
                            && self.now.0 < ended.ended.0.saturating_add(delay(&ended.region).0)
                    }
                    Ending::Release | Ending::Hand(_) => false,
                },
            })
            .cloned()
            .collect()
    }

    /// The chain of `who` at `seat`: its live registration that covers the seat.
    fn chain(&self, who: &Principal, seat: &Seat) -> Option<Chain> {
        self.live()
            .into_iter()
            .find(|live| {
                live.holder == Holder::Principal(who.clone()) && region::covers(&live.region, seat)
            })
            .map(|registration| Chain {
                registration: registration.clone(),
                binding: None,
            })
    }

    /// The tasks a holder has in hand under the hold `id`: the walk opens none.
    fn sourced(&self, id: &Id) -> Vec<munus_kernel::shape::task::Task> {
        self.state
            .facts
            .values()
            .filter_map(|fact| match fact {
                Fact::Task(found) => Some(found),
                Fact::Role(_)
                | Fact::Message(_)
                | Fact::Hold(_)
                | Fact::Gated(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_) => None,
            })
            .filter(|found| {
                munus_kernel::saying::task::custody(found).is_some_and(|held| held.source == *id)
            })
            .cloned()
            .collect()
    }

    /// Returns the hold of the id `id`, where the space holds one.
    fn hold(&self, id: &Id) -> Option<Hold> {
        match self.state.facts.get(id) {
            Some(Fact::Hold(hold)) => Some(hold.clone()),
            Some(
                Fact::Role(_)
                | Fact::Message(_)
                | Fact::Task(_)
                | Fact::Gated(_)
                | Fact::Offer(_)
                | Fact::Set(_)
                | Fact::Clause(_)
                | Fact::PlanIndex(_)
                | Fact::Wakes(_),
            )
            | None => None,
        }
    }

    /// Every live hold of the walk that covers `seat`.
    fn covering(&self, seat: &Seat) -> Vec<Hold> {
        self.live()
            .into_iter()
            .filter(|live| region::covers(&live.region, seat))
            .map(|live| Hold::Live(live.clone()))
            .collect()
    }

    /// The name of every role the space holds.
    fn roles(&self) -> Vec<Name> {
        self.state.roles.keys().cloned().collect()
    }

    /// The principal that declared each role the space holds.
    fn declarers(&self) -> Vec<Principal> {
        let roles = self.state.roles.values();
        roles.map(|role| role.declarer.clone()).collect()
    }

    /// The `n`th id the space makes next of what is named `word`.
    fn made(&self, (word, n): &(Name, u32)) -> Id {
        Id::made(word, self.holds + u64::from(*n))
    }

    /// Puts the answer to `question`, read from the space, into `known`.
    fn answer(&self, question: &Question, known: &mut Answers) {
        match question {
            Question::Principal(credential) => known.put::<kind::Principal>(
                credential.clone(),
                (principal(&credential.0), Attributes::new()),
            ),
            Question::Entry(key) => known.put::<kind::Entry>(key.clone(), None),
            Question::Owner(scope) => {
                known.put::<kind::Owner>(scope.clone(), Some(principal("owner")));
            }
            Question::Chain(key) => {
                known.put::<kind::Chain>(key.clone(), self.chain(&key.0, &key.1));
            }
            Question::Hold(id) => known.put::<kind::Hold>(id.clone(), self.hold(id)),
            Question::Door(id) => known.put::<kind::Door>(id.clone(), None),
            Question::Begun(place) => known.put::<kind::Begun>(
                place.clone(),
                self.begun.get(place).copied().unwrap_or_default(),
            ),
            Question::Revoked(key) => known.put::<kind::Revoked>(key.clone(), false),
            Question::Offered(key) => known.put::<kind::Offered>(key.clone(), false),
            Question::Holders(seat) => {
                known.put::<kind::Holders>(seat.clone(), self.covering(seat));
            }
            Question::Overlapping(place) => {
                known.put::<kind::Overlapping>(place.clone(), self.overlapping(place));
            }
            Question::Role(name) => {
                known.put::<kind::Role>(name.clone(), self.state.roles.get(name).cloned());
            }
            Question::Roles(()) => known.put::<kind::Roles>((), self.roles()),
            Question::Declarers(()) => known.put::<kind::Declarers>((), self.declarers()),
            Question::Signal(key) => known.put::<kind::Signal>(key.clone(), None),
            Question::Waking(place) => known.put::<kind::Waking>(place.clone(), Vec::new()),
            Question::Worked(key) => known.put::<kind::Worked>(key.clone(), None),
            Question::Sourced(id) => known.put::<kind::Sourced>(id.clone(), self.sourced(id)),
            Question::Revision(()) => known.put::<kind::Revision>((), self.head()),
            Question::Made(key) => known.put::<kind::Made>(key.clone(), self.made(key)),
            Question::Epochs(_)
            | Question::Authorization(_)
            | Question::Held(_)
            | Question::Members(_)
            | Question::Grant(_)
            | Question::Rules(_)
            | Question::Measure(_)
            | Question::Sum(_)
            | Question::Task(_)
            | Question::Message(_)
            | Question::Head(_)
            | Question::Copies(_)
            | Question::Set(_)
            | Question::Gated(_)
            | Question::Without(_)
            | Question::Waiting(_)
            | Question::Budget(_)
            | Question::Meter(_)
            | Question::Turn(_)
            | Question::OpenTurn(_)
            | Question::Shown(_)
            | Question::Wakes(_)
            | Question::Looked(_)
            | Question::Place(_)
            | Question::Reported(_)
            | Question::Due(_)
            | Question::Entries(_)
            | Question::Card(_)
            | Question::Hands(_)
            | Question::Keyed(_)
            | Question::Under(_)
            | Question::Capped(_)
            | Question::Owed(_)
            | Question::RunOut(_)
            | Question::Doors(())
            | Question::Live(_)
            | Question::Nearest(_)
            | Question::Condition(_)
            | Question::Digest(_)
            | Question::PlanDigest(_)
            | Question::Plan(_)
            | Question::Draw(_) => panic!("the walk answers no {question:?}"),
        }
    }
}

/// The name of the walk's role.
pub fn agent() -> Name {
    Name("agent".to_owned())
}
