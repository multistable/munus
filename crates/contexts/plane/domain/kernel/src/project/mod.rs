// SPDX-License-Identifier: Apache-2.0
//! Projection (§8.3): what a reader sees of a thing, as of one revision.
//!
//! [`Project`] is the decider of a read, in two halves: it names the reader's principal, then
//! the chain at the seat the reader reads as, in the capacity it names, and the thing at once;
//! its checks say what the reader sees. A reader reads as the seat it attends and as the seat it
//! holds in the capacity it names (§2). "A fact's stakeholders, the parties that its envelope names, always see its
//! envelope" (§8.3): so a stakeholder reads a task and its budget, a message, a hold, a seat and its head at
//! the grade of the envelope, which holds every field that is read of them, and a seat's party
//! reads the wakes owed at it (`wakes`); a seat that holds a task's seat reads the task (`held`);
//! a gated act's author reads the act and the draw it holds (§5), and a reader that may not let it
//! pass reads nothing of either, as of no such act (`gated`); a set's sender, the party it is owed
//! to, reads the set and its tally as the seat it sent as (§4.7). A message's stakeholders read it
//! at the grade of its audience as well, which a send stamps as theirs alone at the grade of
//! content ([`grade`]; §8.1, step 3), so a reader may be given what it says, which the kernel never
//! holds. Every other grade awaits the specification's model, and any other reader stops as not
//! built. The scope's owner, which holds no seat it attends, reads through a decider of its own
//! ([`owner::OwnerProject`]): every task of its scope at the grade of the envelope, and the `owner`
//! seat's head.

mod door;
mod gated;
pub mod health;
mod held;
pub mod owner;
mod turns;
mod wakes;

use alloc::vec::Vec;

use crate::parties::acting;
use crate::parties::capacity::{self, InCapacity};
use crate::saying::task::{self, Position};
use crate::saying::turn;
use crate::seats::{read, region};
use crate::shape::ask::{Decider, Fault, NotBuilt, Round, Stop, Written, kind};
use crate::shape::envelope::Envelope;
use crate::shape::ledger::{Carried, Generation, Grouped, Id, Measure, Meter, Name, Time};
use crate::shape::machine::Grade;
use crate::shape::parties::{Capacity, Credential, Party, Principal};
use crate::shape::saying::Message;
use crate::shape::seats::{Hold, Holder, Seat, Token};
use crate::shape::task::Task;
use crate::shape::turn::{Served, Turn};

/// A read: who reads, and what (§8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The reader.
    pub reader: Reader,
    /// What it reads.
    pub of: Thing,
}

/// A reader: a principal, by its credential, reading as a seat it attends and in any capacity it
/// names (§8.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reader {
    /// The credential it reads with.
    pub credential: Credential,
    /// The seat it reads as.
    pub seat: Seat,
    /// The capacity it names, where it names one (§2).
    pub capacity: Option<Capacity>,
}

/// What is read: a fact by its id, or a seat and its head.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Thing {
    /// A hold.
    Hold(Id),
    /// A seat: its counts of open tasks, and whether it is vacant.
    Seat(Seat),
    /// What a seat's head has been served.
    Head(Seat),
    /// A task.
    Task(Id),
    /// A message.
    Message(Id),
    /// A task's budget on one meter (§1.5).
    Budget(Id, Meter),
    /// A turn, by the registration that pulled it, its incarnation and its name (§4.6).
    Turn(Id, Generation, Name),
    /// A gated act, by the id the plane made for it (§5).
    Gated(Id),
    /// A set, with its tally: what was served to it, which is its head (§4.6, §4.7).
    Set(Id),
    /// A registration's door, with its hands, by the registration (§8.4).
    Door(Id),
    /// The wakes owed at a seat (§8.4, rule 7).
    Wakes(Seat),
}

/// What a reader sees of a thing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// Nothing: the thing does not exist, or the reader may not tell that it does.
    Nothing,
    /// A hold, with the token each principal acting under it shows (§3.3, rule 3).
    Hold {
        /// The hold.
        hold: Hold,
        /// Each principal acting under it, with its token, while it is live.
        tokens: Vec<(Principal, Token)>,
    },
    /// A seat (§3.1, §6.7).
    Seat {
        /// Its tasks that are unattended.
        unattended: i64,
        /// Its tasks that wait at a cap.
        gated: i64,
        /// Whether it reads as vacant.
        vacant: bool,
    },
    /// What a seat's head has been served, in order (§4.6).
    Head(Vec<Served>),
    /// A task, with what it reads as (§4.5, §6.7).
    Task {
        /// The task.
        task: Task,
        /// Its position.
        position: Position,
        /// Whether it is unattended.
        unattended: bool,
        /// Its showings in a row, which the line that sets it aside counts (§4.5).
        showings: u32,
    },
    /// A message (§4.1).
    Message(Message),
    /// A budget as its task carries it (§1.5).
    Budget(Carried),
    /// A turn, and whether it is open (§4.6).
    Turn {
        /// The turn.
        turn: Turn,
        /// Whether it is open: not ended by `attend`, within its hour, and its registration live
        /// at its incarnation.
        open: bool,
    },
    /// A gated act, in its position (§5).
    Gated(crate::shape::act::Gated),
    /// A set, in its position, with its tally (§4.7).
    Set(crate::shape::saying::Set),
    /// A door, with its hands (§8.4).
    Door {
        /// The door.
        door: crate::shape::seats::Door,
        /// Its hands.
        hands: crate::shape::hand::Hands,
    },
    /// The wakes owed at a seat, each by what arrived and owed it, a task or a message that joined
    /// one, in the order owed (§8.4).
    Wakes(Vec<Id>),
}

/// A read writes nothing: what it sees is as it is.
impl Written for Seen {
    fn noted(self) -> Result<Self, Fault> {
        Ok(self)
    }
}

/// The decider of a read (§8.3).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Project;

/// The stop of a reader that does not attend the seat it reads as.
const UNATTENDED: &str = "a reader that does not attend the seat it reads as";

/// The stop of a reader that no party of what it reads names.
const NO_STAKEHOLDER: &str = "a reader that is no stakeholder of what it reads";

/// The stop of a reader of a seat, or of its head, that does not read as that seat.
const ANOTHER_SEAT: &str = "a reader that reads a seat other than its own";

/// The stop of a reader of a hold that it does not hold.
const NOT_HOLDER: &str = "a reader that does not hold the hold it reads";

/// The stop of a reader of a turn that its registration did not pull.
const ANOTHER_TURN: &str = "a reader of a turn its registration did not pull";

/// Returns whether `stop`, the words a read stopped by, say that its reader may not see what it
/// reads, of a fact by its parties, a seat, a head or a hold it does not hold, a door of another
/// registration or a turn its registration did not pull: a caller answers such a read as that of
/// an id that names nothing, so that a stop tells nobody that the thing exists (§8.3).
#[must_use]
pub fn unseen(stop: &str) -> bool {
    [
        UNATTENDED,
        NO_STAKEHOLDER,
        ANOTHER_SEAT,
        NOT_HOLDER,
        door::ANOTHER_REGISTRATION,
        ANOTHER_TURN,
        owner::NOT_THE_OWNER,
        owner::UNSEEN,
    ]
    .contains(&stop)
}

/// The measures a seat's read counts: its unattended tasks and its gated ones (§6.7).
const COUNTED: [&str; 2] = ["unattended", "gated"];

impl Decider for Project {
    type Happened = Read;
    type Output = Seen;

    fn reads(read: &Read, now: Time, round: &mut Round<'_>) {
        let Some((principal, _)) = round.read::<kind::Principal>(read.reader.credential.clone())
        else {
            return;
        };
        round.read::<kind::Chain>((
            principal.clone(),
            read.reader.seat.clone(),
            read.reader.capacity.clone(),
        ));
        match &read.of {
            Thing::Hold(id) => {
                if let Some(Some(Hold::Live(live))) = round.read::<kind::Hold>(id.clone())
                    && let Holder::Seat(holder) = &live.holder
                {
                    round.read::<kind::Holders>(holder.clone());
                }
            }
            Thing::Task(id) => {
                turn::read_task(id, round);
                held::reads(id, &read.reader.seat, round);
            }
            Thing::Turn(registration, incarnation, name) => {
                round.read::<kind::Turn>((registration.clone(), *incarnation, name.clone()));
                round.read::<kind::Hold>(registration.clone());
            }
            Thing::Message(id) => {
                round.read::<kind::Message>(id.clone());
            }
            Thing::Budget(id, meter) => {
                round.read::<kind::Task>(id.clone());
                round.read::<kind::Budget>((id.clone(), meter.clone()));
                gated::owner(&read.reader.seat, round);
            }
            Thing::Head(seat) => {
                round.read::<kind::Head>(seat.clone());
            }
            Thing::Gated(id) => {
                round.read::<kind::Gated>(id.clone());
                gated::owner(&read.reader.seat, round);
            }
            Thing::Set(id) => {
                round.read::<kind::Set>(id.clone());
            }
            Thing::Door(registration) => door::reads(registration, round),
            Thing::Wakes(seat) => wakes::reads(seat, round),
            Thing::Seat(seat) => {
                round.read::<kind::Holders>(seat.clone());
                round.read::<kind::Role>(seat.role.clone());
                for counted in COUNTED {
                    round.read::<kind::Measure>(open(counted, seat, now));
                }
            }
        }
    }

    fn checks(read: &Read, now: Time, round: &mut Round<'_>) -> Result<Seen, Stop> {
        let (principal, _) = round.need::<kind::Principal>(read.reader.credential.clone())?;
        let seat = &read.reader.seat;
        let capacity = read.reader.capacity.as_ref();
        let found =
            round.need::<kind::Chain>((principal.clone(), seat.clone(), capacity.cloned()))?;
        let Some(attending) = acting::attending(principal, seat, found.as_ref())? else {
            return own_registration(read, principal, seat, round);
        };
        let Some(lent) = capacity::held(&attending, capacity)? else {
            return Err(Stop::NotBuilt(NotBuilt(
                "a reader in a capacity it does not hold",
            )));
        };
        let party = As {
            seat,
            lent: lent_seat(&lent),
        };
        match &read.of {
            Thing::Hold(id) => match round.need::<kind::Hold>(id.clone())? {
                None => Ok(Seen::Nothing),
                Some(hold) => hold_seen(hold, principal, seat, round),
            },
            Thing::Task(id) => match round.need::<kind::Task>(id.clone())? {
                None => Ok(Seen::Nothing),
                Some(found) => {
                    held::sees(found, &party, round)?;
                    task_seen(found, now, round)
                }
            },
            Thing::Turn(registration, incarnation, name) => {
                if attending.registration().id != *registration {
                    return Err(Stop::NotBuilt(NotBuilt(ANOTHER_TURN)));
                }
                turns::seen((registration, *incarnation, name), now, round)
            }
            Thing::Message(id) => match round.need::<kind::Message>(id.clone())? {
                None => Ok(Seen::Nothing),
                Some(message) => {
                    stakeholder(&message.envelope, &party)?;
                    Ok(Seen::Message(message.clone()))
                }
            },
            Thing::Budget(id, meter) => budget_seen(round, id, meter, &party, principal),
            Thing::Gated(id) => gated::seen(id, (principal, seat), round),
            Thing::Set(id) => match round.need::<kind::Set>(id.clone())? {
                None => Ok(Seen::Nothing),
                Some(found) => {
                    own(crate::saying::set::sender(found).0, &party)?;
                    Ok(Seen::Set(found.clone()))
                }
            },
            Thing::Door(registration) => door::seen(registration, &attending, round),
            Thing::Wakes(at) => {
                own(at, &party)?;
                wakes::seen(at, round)
            }
            Thing::Head(head) => {
                own(head, &party)?;
                Ok(Seen::Head(round.need::<kind::Head>(head.clone())?.clone()))
            }
            Thing::Seat(read_seat) => {
                own(read_seat, &party)?;
                let holders = round.need::<kind::Holders>(read_seat.clone())?;
                let Some(role) = round.need::<kind::Role>(read_seat.role.clone())? else {
                    return Ok(Seen::Nothing);
                };
                Ok(Seen::Seat {
                    unattended: *round.need::<kind::Measure>(open("unattended", read_seat, now))?,
                    gated: *round.need::<kind::Measure>(open("gated", read_seat, now))?,
                    vacant: read::vacant(role, holders),
                })
            }
        }
    }
}

/// What a reader that sees `found` at the grade of the envelope sees of it at `now`: the task whole,
/// its position, whether it is unattended, and its showings in a row (§4.5, §6.7, §8.3).
///
/// # Errors
///
/// [`Stop::Ask`] where the turns that showed it, or their registrations, are not known.
pub(crate) fn task_seen(found: &Task, now: Time, round: &mut Round<'_>) -> Result<Seen, Stop> {
    Ok(Seen::Task {
        task: found.clone(),
        position: task::position(found),
        unattended: task::unattended(found),
        showings: turn::read_showings(found, now, round)?,
    })
}

/// Returns the grade at which a reader that the projection shows `message` reads it (§8.3): the
/// projection shows a message to its stakeholders alone, and they read it at the grade of its
/// audience, which a send stamps as its stakeholders alone at the grade of content (§8.1, step 3).
#[must_use]
pub const fn grade(message: &Message) -> Grade {
    message.envelope.audience.grade
}

/// The seats a reader reads as: the seat it attends, and the seat it holds in the capacity it
/// names, where it names one (§2, §8.3).
struct As<'a> {
    /// The seat it attends.
    seat: &'a Seat,
    /// The seat its capacity covers.
    lent: Option<&'a Seat>,
}

impl As<'_> {
    /// Returns whether the reader reads as `seat`.
    fn is(&self, seat: &Seat) -> bool {
        self.seat == seat || self.lent == Some(seat)
    }
}

/// Returns the seat a capacity covers, where the act is in one.
const fn lent_seat<'a>(lent: &InCapacity<'a>) -> Option<&'a Seat> {
    match lent {
        InCapacity::Alone => None,
        InCapacity::Held {
            named: _,
            binding: _,
            seat,
        } => Some(*seat),
    }
}

/// What a reader sees of a hold: its holder sees it whole, with the token each principal
/// acting under it shows while it is live, for a binding by the holds of the seat holding it.
fn hold_seen(
    hold: &Hold,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    let (holder, covered) = read::held(hold);
    let holds = match holder {
        Holder::Principal(who) => who == principal && region::covers(covered, seat),
        Holder::Seat(who) => who == seat,
    };
    if !holds {
        return Err(Stop::NotBuilt(NotBuilt(NOT_HOLDER)));
    }
    let tokens = match hold {
        Hold::Live(live) => match &live.holder {
            Holder::Principal(_) => read::tokens(live, &[]),
            Holder::Seat(holder) => {
                read::tokens(live, round.need::<kind::Holders>(holder.clone())?)
            }
        },
        Hold::Ended(_) => Vec::new(),
    };
    Ok(Seen::Hold {
        hold: hold.clone(),
        tokens,
    })
}

/// What a principal that does not attend the seat it reads as sees: its own registration of that
/// seat, whole, once it has ended, as a fenced runtime of the same principal always could read it
/// (§3.3, the same principal supersedes itself); any other read stops as not built.
///
/// # Errors
///
/// [`Stop::Ask`] where an answer it rests on is not known; [`Stop::NotBuilt`] for every other
/// read by a principal that does not attend the seat it reads as.
fn own_registration(
    read: &Read,
    principal: &Principal,
    seat: &Seat,
    round: &mut Round<'_>,
) -> Result<Seen, Stop> {
    if let Thing::Hold(id) = &read.of
        && let Some(hold) = round.need::<kind::Hold>(id.clone())?
        && let Hold::Ended(ended) = hold
        && ended.holder == Holder::Principal(principal.clone())
        && region::covers(&ended.region, seat)
    {
        return Ok(Seen::Hold {
            hold: hold.clone(),
            tokens: Vec::new(),
        });
    }
    Err(Stop::NotBuilt(NotBuilt(UNATTENDED)))
}

/// What a reader sees of a task's budget on a meter: a stakeholder of the task sees it, and
/// nothing where the task carries no budget on that meter; where no task has that id, what it
/// sees of the draw a gated act of that id holds.
fn budget_seen(
    round: &mut Round<'_>,
    id: &Id,
    meter: &Meter,
    party: &As<'_>,
    principal: &Principal,
) -> Result<Seen, Stop> {
    let Some(found) = round.need::<kind::Task>(id.clone())? else {
        return gated::budget(id, meter, (principal, party.seat), round);
    };
    stakeholder(task::envelope(found), party)?;
    Ok(round
        .need::<kind::Budget>((id.clone(), meter.clone()))?
        .clone()
        .map_or(Seen::Nothing, Seen::Budget))
}

/// Holds that the party reading is a stakeholder that the envelope names: one of the seats a party
/// of it names ([`Party::seats`]), each seat of a selection among them.
fn stakeholder(envelope: &Envelope, party: &As<'_>) -> Result<(), Stop> {
    let named = |named: &Party| named.seats().iter().any(|seat| party.is(seat));
    if envelope.parties.iter().any(|(_, party)| named(party)) {
        Ok(())
    } else {
        Err(Stop::NotBuilt(NotBuilt(NO_STAKEHOLDER)))
    }
}

/// Holds that a seat, or its head, is read as that seat, or in the capacity of it.
fn own(read: &Seat, seat: &As<'_>) -> Result<(), Stop> {
    if seat.is(read) {
        Ok(())
    } else {
        Err(Stop::NotBuilt(NotBuilt(ANOTHER_SEAT)))
    }
}

/// The key of a seat's count of open tasks of the measure `name`, at `now`.
fn open(name: &str, seat: &Seat, now: Time) -> (Measure, Vec<Grouped>, Time) {
    (
        Measure {
            name: Name(name.into()),
        },
        alloc::vec![Grouped::Party(Party::Seat(seat.clone()))],
        now,
    )
}
