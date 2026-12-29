// SPDX-License-Identifier: Apache-2.0
//! The world's answer to each kind of question the kernel asks, read from its own state as a
//! store and the seams would answer it: one arm for each kind, and a panic for a kind the world
//! does not answer.

use std::collections::BTreeMap;

use munus_kernel::ledger::state::window_holds;
use munus_kernel::saying::{task, turn};
use munus_kernel::seats::offer;
use munus_kernel::shape::ask::{Answers, Question, kind};
use munus_kernel::shape::hand::Hands;
use munus_kernel::shape::ledger::{Generation, Id, Time};
use munus_kernel::shape::parties::{Attributes, Capacity, Chain, Principal};
use munus_kernel::shape::seats::{Hold, Holder, Region};

use super::facts::{as_gated, as_hold, as_message, as_set, as_task, copies, waiting};
use super::{World, digest, plan_digest};
use crate::talk::{line, name, principal, scope};

impl World {
    /// Answers one question from the state into `known`.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each kind of question, closed"
    )]
    pub fn answer(
        &self,
        question: &Question,
        handed: &mut BTreeMap<String, u32>,
        known: &mut Answers,
    ) {
        let state = &self.state;
        match question {
            Question::Principal(credential) => known.put::<kind::Principal>(
                credential.clone(),
                (Principal(name(&credential.0)), Attributes::new()),
            ),
            Question::Entry(key) => {
                let found = state
                    .entries
                    .iter()
                    .find(|entry| munus_kernel::acts::is_recorded_under(entry, key));
                known.put::<kind::Entry>(key.clone(), found.cloned());
            }
            Question::Owner(_) => known.put::<kind::Owner>(scope(), Some(principal("owner"))),
            Question::Chain(key) => {
                let (who, at, capacity) = key;
                let mut held = self
                    .live()
                    .filter(|live| live.holder == Holder::Seat(at.clone()));
                let binding = capacity.as_ref().and_then(|capacity| match capacity {
                    Capacity::Hold(id) => held.find(|live| live.id == *id),
                    Capacity::Seat(named) => held
                        .filter(|live| munus_kernel::seats::region::covers(&live.region, named))
                        .min_by_key(|live| {
                            (live.region != Region::Seat(named.clone()), live.taken)
                        }),
                    Capacity::Grant(_) => None,
                });
                let chain = self.registration(who, at).map(|registration| Chain {
                    registration: registration.clone(),
                    binding: binding.cloned(),
                });
                known.put::<kind::Chain>(key.clone(), chain);
            }
            Question::Hold(id) => {
                let found = state.facts.get(id).and_then(as_hold).cloned();
                known.put::<kind::Hold>(id.clone(), found);
            }
            Question::Begun(at) => {
                let begun = state
                    .facts
                    .values()
                    .filter_map(as_hold)
                    .filter(|hold| match hold {
                        Hold::Live(live) => live.region == *at,
                        Hold::Ended(ended) => ended.region == *at,
                    })
                    .count();
                known.put::<kind::Begun>(at.clone(), u64::try_from(begun).unwrap_or(u64::MAX));
            }
            Question::Revoked(key) => known.put::<kind::Revoked>(key.clone(), false),
            Question::Offered((seat, who)) => {
                let offered = self.state.offers.contains(&offer::of(seat, who));
                known.put::<kind::Offered>((seat.clone(), who.clone()), offered);
            }
            Question::Holders(at) => {
                let holders = self
                    .live()
                    .filter(|live| munus_kernel::seats::region::covers(&live.region, at))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Holders>(at.clone(), holders);
            }
            Question::Held(at) => {
                let held = self
                    .live()
                    .filter(|live| live.holder == Holder::Seat(at.clone()))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Held>(at.clone(), held);
            }
            Question::Overlapping(at) => {
                let met = self
                    .live()
                    .filter(|live| munus_kernel::seats::region::overlaps(&live.region, at))
                    .map(|live| Hold::Live(live.clone()))
                    .collect();
                known.put::<kind::Overlapping>(at.clone(), met);
            }
            Question::Role(named) => {
                known.put::<kind::Role>(named.clone(), state.roles.get(named).cloned());
            }
            Question::Roles(()) => {
                known.put::<kind::Roles>((), state.roles.keys().cloned().collect());
            }
            Question::Declarers(()) => {
                let declarers = state.roles.values().map(|role| role.declarer.clone());
                known.put::<kind::Declarers>((), declarers.collect());
            }
            Question::Rules(key) => {
                let mut lines = vec![line("repeats")];
                lines.extend(self.lines.iter().cloned());
                lines.extend(munus_kernel::ledger::state::clauses(state, &key.0).cloned());
                lines.extend(self.charter.iter().cloned());
                known.put::<kind::Rules>(key.clone(), lines);
            }
            Question::Measure(key) => {
                let counted = self.counted(&key.0, &key.1, key.2, None);
                known.put::<kind::Measure>(key.clone(), counted);
            }
            Question::Without(key) => {
                let counted = self.counted(&key.0, &key.1, key.2, Some(&key.3));
                known.put::<kind::Without>(key.clone(), counted);
            }
            Question::Sum(key) => known.put::<kind::Sum>(key.clone(), window_holds(state, key)),
            Question::Budget(key) => {
                known.put::<kind::Budget>(key.clone(), state.budgets.get(key).cloned());
            }
            Question::Meter(named) => {
                known.put::<kind::Meter>(named.clone(), self.meters.get(named).cloned());
            }
            Question::Task(id) => known.put::<kind::Task>(id.clone(), self.task(id).cloned()),
            Question::Copies(id) => known.put::<kind::Copies>(id.clone(), copies(state, id)),
            Question::Sourced(id) => {
                let held = state
                    .facts
                    .values()
                    .filter_map(as_task)
                    .filter(|found| task::custody(found).is_some_and(|held| held.source == *id))
                    .cloned()
                    .collect();
                known.put::<kind::Sourced>(id.clone(), held);
            }
            Question::Message(id) => {
                let found = state.facts.get(id).and_then(as_message).cloned();
                known.put::<kind::Message>(id.clone(), found);
            }
            Question::Gated(id) => {
                let found = state.facts.get(id).and_then(as_gated).cloned();
                known.put::<kind::Gated>(id.clone(), found);
            }
            Question::Set(id) => {
                let found = state.facts.get(id).and_then(as_set).cloned();
                known.put::<kind::Set>(id.clone(), found);
            }
            Question::Waiting(id) => known.put::<kind::Waiting>(id.clone(), waiting(state, id)),
            Question::Head(at) => known
                .put::<kind::Head>(at.clone(), state.heads.get(at).cloned().unwrap_or_default()),
            Question::Turn(key) => {
                known.put::<kind::Turn>(key.clone(), state.turns.get(key).cloned());
            }
            Question::Shown(id) => {
                let shown = state
                    .turns
                    .values()
                    .filter(|found| {
                        turn::fetched(found)
                            .iter()
                            .any(|fetched| fetched.task == *id)
                    })
                    .cloned()
                    .collect();
                known.put::<kind::Shown>(id.clone(), shown);
            }
            Question::OpenTurn(key) => {
                let open = state
                    .turns
                    .iter()
                    .find_map(|((registration, _, named), found)| {
                        (*registration == key.0 && turn::open(found, self.now))
                            .then(|| named.clone())
                    });
                known.put::<kind::OpenTurn>(key.clone(), open);
            }
            Question::Cursor(key) => {
                let reported = self
                    .shown
                    .get(key)
                    .copied()
                    .or_else(|| self.state.cursors.get(key).map(|head| head.0));
                let shown = reported
                    .as_ref()
                    .map(|through| munus_kernel::shape::turn::Cursor {
                        generation: Generation(1),
                        position: munus_kernel::shape::turn::Head(*through),
                    });
                known.put::<kind::Cursor>(key.clone(), (None, shown));
            }
            Question::Door(id) => known.put::<kind::Door>(id.clone(), self.door(id)),
            Question::Card(id) => known.put::<kind::Card>(id.clone(), state.cards.get(id).copied()),
            Question::Keyed(key) => {
                known.put::<kind::Keyed>(key.clone(), state.keyed.get(key).cloned());
            }
            Question::Hands(id) => known.put::<kind::Hands>(
                id.clone(),
                state.hands.get(id).cloned().unwrap_or_else(Hands::default),
            ),
            Question::Under(region) => {
                let waiting = munus_kernel::seats::door::under(state.facts.values(), region);
                known.put::<kind::Under>(region.clone(), waiting);
            }
            Question::Capped(region) => {
                let capped = munus_kernel::rules::room::capped(state.facts.values(), region);
                known.put::<kind::Capped>(region.clone(), capped);
            }
            Question::Owed(region) => {
                let owed = munus_kernel::seats::door::owed(state.facts.values(), region);
                known.put::<kind::Owed>(region.clone(), owed);
            }
            Question::Wakes(at) => {
                let kept = state.facts.get(&munus_kernel::rules::wakes::key(at));
                let kept = kept.and_then(munus_kernel::rules::wakes::of).cloned();
                known.put::<kind::Wakes>(at.clone(), kept);
            }
            Question::Waking(region) => {
                let waking = (state.facts.values())
                    .filter_map(munus_kernel::rules::wakes::of)
                    .filter(|wakes| munus_kernel::seats::region::covers(region, &wakes.to));
                known.put::<kind::Waking>(region.clone(), waking.cloned().collect());
            }
            Question::Looked(address) => {
                let looked = state.looked.get(address).copied();
                known.put::<kind::Looked>(address.clone(), looked);
            }
            Question::RunOut(at) => {
                known.put::<kind::RunOut>(*at, munus_kernel::ledger::state::run_out(state, *at));
            }
            Question::Doors(()) => {
                let doors = (state.hands.iter()).map(|(id, hands)| (id.clone(), hands.clone()));
                known.put::<kind::Doors>((), doors.collect());
            }
            Question::Revision(()) => known.put::<kind::Revision>((), self.head()),
            Question::Worked(key) => {
                known.put::<kind::Worked>(key.clone(), state.worked.get(key).copied());
            }
            Question::Signal(key) => {
                known.put::<kind::Signal>(key.clone(), state.signals.get(key).map(|kept| kept.at));
            }
            Question::Made(key) => {
                let count = self.made.get(&key.0.0).copied().unwrap_or_default();
                let most = handed.entry(key.0.0.clone()).or_default();
                *most = (*most).max(key.1);
                known.put::<kind::Made>(key.clone(), Id::made(&key.0, u64::from(count + key.1)));
            }
            Question::Digest(seats) => known.put::<kind::Digest>(seats.clone(), digest(seats)),
            Question::PlanDigest(form) => {
                known.put::<kind::PlanDigest>(form.clone(), plan_digest(form));
            }
            Question::Plan(key) => {
                let found = (state.plans.get(key))
                    .and_then(|id| state.facts.get(id))
                    .and_then(as_gated)
                    .cloned();
                known.put::<kind::Plan>(key.clone(), found);
            }
            Question::Due(at) => {
                known.put::<kind::Due>(*at, munus_kernel::ledger::state::due(state, *at));
            }
            Question::Entries(id) => known.put::<kind::Entries>(id.clone(), self.under(id)),
            Question::Epochs(_)
            | Question::Authorization(_)
            | Question::Members(_)
            | Question::Grant(_)
            | Question::Live(_)
            | Question::Nearest(_)
            | Question::Condition(_)
            | Question::Draw(_) => panic!("the world answers no {question:?}"),
        }
    }

    /// The door of the registration `id`: the one its registrant opened last, else a door of one
    /// hand at once where it is one of the world's doors.
    fn door(&self, id: &Id) -> Option<munus_kernel::shape::seats::Door> {
        let stands = self
            .doors
            .contains(id)
            .then(|| munus_kernel::shape::seats::Door {
                registration: id.clone(),
                address: name("a door"),
                carries: munus_kernel::shape::hand::Carries::Bell,
                wait: Time(30),
                at_once: 1,
            });
        self.state.doors.get(id).cloned().or(stands)
    }
}
