// SPDX-License-Identifier: Apache-2.0
//! The party the driver reads each thing as: one of its stakeholders, as the driver's module says.
//! A task, its budget and its message are read as their sender; a set as its sender; a hold as its
//! holder; a seat, its head and its wakes as a principal that attends the seat, or, for a seat that parties
//! hold, as a principal that attends the agent's seat that binds it, in the capacity of the seat it
//! reads; a turn as the holder of the registration that pulled it; a gated act as its author.

use kernel::project::{Reader, Thing};
use kernel::saying::task;
use kernel::shape::ledger::Fact;
use kernel::shape::parties::{Author, Capacity, Credential, Party};
use kernel::shape::seats::{Holder, Region, Seat};

use crate::kernel::{Kernel, answer};

/// The party that reads `thing`: one of its stakeholders, as the module says.
#[must_use]
pub fn reader(space: &Kernel, thing: &Thing) -> Option<Reader> {
    let as_seat = |seat: &Seat| match answer::attending(space, seat) {
        Some(principal) => Some(Reader {
            credential: Credential(principal.0.0.clone()),
            seat: seat.clone(),
            capacity: None,
        }),
        None => answer::bound(space, seat).map(|(agent, principal)| Reader {
            credential: Credential(principal.0.0.clone()),
            seat: agent.clone(),
            capacity: Some(Capacity::Seat(seat.clone())),
        }),
    };
    let sender = |envelope| match task::sender(envelope) {
        Some(Party::Seat(seat)) => as_seat(seat),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => None,
    };
    match thing {
        Thing::Seat(seat) | Thing::Head(seat) | Thing::Wakes(seat) => as_seat(seat),
        // A turn is read by the holder of the registration that pulled it, as that hold is.
        Thing::Turn(registration, _, _) | Thing::Door(registration) => {
            reader(space, &Thing::Hold(registration.clone()))
        }
        Thing::Hold(id)
        | Thing::Task(id)
        | Thing::Message(id)
        | Thing::Budget(id, _)
        | Thing::Gated(id)
        | Thing::Set(id) => {
            match space.state.facts.get(id)? {
                Fact::Task(found) => sender(task::envelope(found)),
                Fact::Message(message) => sender(&message.envelope),
                Fact::Hold(hold) => {
                    let (holder, region) = kernel::seats::read::held(hold);
                    match (holder, region) {
                        (Holder::Principal(principal), Region::Seat(seat)) => Some(Reader {
                            credential: Credential(principal.0.0.clone()),
                            seat: seat.clone(),
                            capacity: None,
                        }),
                        (
                            Holder::Principal(principal),
                            Region::Prefix {
                                space,
                                role,
                                prefix,
                            },
                        ) => Some(Reader {
                            credential: Credential(principal.0.0.clone()),
                            seat: Seat {
                                space: space.clone(),
                                role: role.clone(),
                                point: prefix.clone(),
                            },
                            capacity: None,
                        }),
                        (Holder::Seat(seat), _) => as_seat(seat),
                        (Holder::Principal(_), Region::Interval { .. } | Region::All { .. }) => {
                            None
                        }
                    }
                }
                // Only its author and those whose record would let it pass see a gated act (§5):
                // its author reads it, and the draw it holds, as the seat it acted as.
                Fact::Gated(gated) => match kernel::time::gated::author(gated) {
                    Author::Principal {
                        principal,
                        seat,
                        capacity: _,
                        chain: _,
                    } => Some(Reader {
                        credential: Credential(principal.0.0.clone()),
                        seat: seat.clone(),
                        capacity: None,
                    }),
                    Author::Owner(_) | Author::Plane(_) => None,
                },
                Fact::Set(found) => as_seat(kernel::saying::set::sender(found).0),
                Fact::Role(_) | Fact::Offer(_) | Fact::Clause(_) | Fact::PlanIndex(_) => None,
            }
        }
    }
}
