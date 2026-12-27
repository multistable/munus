// SPDX-License-Identifier: Apache-2.0
//! The answers about holds: each a read of the store's index by region or by party, filtered by
//! the kernel's own predicates (`seats::region::covers`, a hold's being live, its holder, a task's
//! custody). Where the composing of what an index found would be a rule of the machine's own, it
//! stops instead.

use kernel::saying::task;
use kernel::seats::read;
use kernel::seats::region::covers;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::{Capacity, Chain, Party, Principal};
use kernel::shape::seats::{Hold, Holder, Live, Region, Seat};
use kernel::shape::task::Task;
use store::{Anchor, Beside, By, Ledger};

use super::as_hold;
use super::doors::tasks_in;
use crate::converse::{Asking, Halt};
use crate::machine::{Failed, Machine};

/// The start of every hold's id: the plane makes a hold's id of its kind's word, `hold`, and its
/// number (`answer::made`).
///
/// It agrees with the kernel's `admit::take::HOLD`; every store ever written holds ids that begin
/// so.
const HELD: &str = "hold-";

/// The last time there is: what falls due by it is every fact that falls due at all.
const EVER: Time = Time(9_223_372_036_854_775_807);

/// The start of every task's id: the plane makes a task's id of its kind's word, `task`, and its
/// number (`answer::made`).
const TASKS: &str = "task-";

/// Returns whether `case`, a task's as the spelling names it, is one a holder has it in hand in.
fn in_hand(case: &str) -> bool {
    matches!(case, "Taken" | "Working")
}

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers the chain of holds a principal acts under as a seat, where it names no capacity:
    /// its live registration of the seat, and no binding (§2). A capacity named, or two
    /// registrations of the principal that cover the seat, stop as not built.
    pub(super) async fn chain(
        &self,
        asking: &mut Asking<'_>,
        key: &(Principal, Seat, Option<Capacity>),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let (principal, seat, capacity) = key;
        if capacity.is_some() {
            return Err(Halt::Failed(Failed::NotBuilt(
                "the machine reads no chain in a capacity named".to_owned(),
            )));
        }
        let holder = Holder::Principal(principal.clone());
        let mut registrations = self
            .holds(asking, held_over(Region::Seat(seat.clone())))
            .await?
            .into_iter()
            .filter_map(live)
            .filter(|live| live.holder == holder && covers(&live.region, seat));
        let registration = registrations.next();
        if registrations.next().is_some() {
            return Err(Halt::Failed(Failed::NotBuilt(
                "the machine reads no chain where two registrations of one principal cover the seat"
                    .to_owned(),
            )));
        }
        let chain = registration.map(|registration| Chain {
            registration,
            binding: None,
        });
        known.put::<kind::Chain>(key.clone(), chain);
        Ok(())
    }

    /// Answers every live hold that covers a seat (§8.1, step 4).
    pub(super) async fn holders(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holds = self
            .holds(asking, held_over(Region::Seat(seat.clone())))
            .await?;
        let holders = (holds.into_iter())
            .filter(|hold| live(hold.clone()).is_some_and(|live| covers(&live.region, seat)))
            .collect();
        known.put::<kind::Holders>(seat.clone(), holders);
        Ok(())
    }

    /// Answers the holds whose region overlaps a region, as the store's index keeps them: each
    /// live one, and each that lapsed, whose place a `delay` may still hold (`ledger::keys`).
    pub(super) async fn overlapping(
        &self,
        asking: &mut Asking<'_>,
        region: &Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holds = self.holds(asking, held_over(region.clone())).await?;
        known.put::<kind::Overlapping>(region.clone(), holds);
        Ok(())
    }

    /// Answers every live hold a seat holds: its bindings (§2). Of the facts that name the seat, it
    /// reads the holds alone, by the start of their ids, and none of the seat's tasks and messages,
    /// which a busy seat holds by the thousand.
    pub(super) async fn held(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let holder = Holder::Seat(seat.clone());
        let holds = self
            .holds(
                asking,
                By::PartyBegins {
                    party: Party::Seat(seat.clone()),
                    start: HELD.to_owned(),
                },
            )
            .await?;
        let held = (holds.into_iter())
            .filter(|hold| live(hold.clone()).is_some_and(|live| live.holder == holder))
            .collect();
        known.put::<kind::Held>(seat.clone(), held);
        Ok(())
    }

    /// Answers the tasks a holder has in hand under a hold, whose custody's source it is, in the
    /// order of their ids: those its end returns to their seat (§3.3, rule 5; §4.4). A task is
    /// taken under a hold that covers the seat it is owed to, a party its envelope names, so for a
    /// hold of one seat they are among the tasks that name that seat, each kept where its custody
    /// names the hold ([`Machine::tasks_naming`]), so that none of the seat's messages, holds or ended
    /// tasks is read. A hold of more seats than one names none of them, and no index finds a task
    /// in hand by its holder; but each has a deadline (§5), so they are among the facts that fall
    /// due at some time, of which a task in another position is not read back: what such a hold's
    /// end costs is what is open in the space, and never what was closed there. An id that names no
    /// hold has nothing in hand under it.
    pub(super) async fn sourced(
        &self,
        asking: &mut Asking<'_>,
        id: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let Some(hold) = self.fact(asking, id).await?.and_then(as_hold) else {
            known.put::<kind::Sourced>(id.clone(), Vec::new());
            return Ok(());
        };
        let mut found = match read::held(&hold).1 {
            Region::Seat(seat) => self.tasks_naming(asking, seat, in_hand).await?,
            Region::Prefix { .. } | Region::Interval { .. } | Region::All { .. } => {
                let open = self.rows(asking, By::Due(EVER)).await?;
                let facts = tasks_in(&open, in_hand)?;
                facts.iter().filter_map(task::of).cloned().collect()
            }
        };
        found.retain(|found| task::custody(found).is_some_and(|custody| custody.source == *id));
        found.sort_by(|one, other| task::id(one).cmp(task::id(other)));
        known.put::<kind::Sourced>(id.clone(), found);
        Ok(())
    }

    /// The tasks that name `seat`, owed to it or sent by it, in a case that `kept` keeps. The store
    /// gives back every task that names the seat, by the start of a task's id, the ended ones too,
    /// and only those kept are read (`tasks_in`).
    pub(crate) async fn tasks_naming(
        &self,
        asking: &mut Asking<'_>,
        seat: &Seat,
        kept: fn(&str) -> bool,
    ) -> Result<Vec<Task>, Halt> {
        let tasks = By::PartyBegins {
            party: Party::Seat(seat.clone()),
            start: TASKS.to_owned(),
        };
        let rows = self.rows(asking, tasks).await?;
        let facts = tasks_in(&rows, kept)?;
        Ok(facts.iter().filter_map(task::of).cloned().collect())
    }

    /// The holds among the facts a read of the space by `by` finds, in the order it finds them.
    async fn holds(&self, asking: &mut Asking<'_>, by: By) -> Result<Vec<Hold>, Halt> {
        let rows = self.rows(asking, by).await?;
        let written: Vec<&[u8]> = rows.iter().map(|row| row.written.as_slice()).collect();
        crate::spell::holds(&written)
            .map_err(|crate::spell::Unread(what)| Halt::fault(format!("a hold reads as {what}")))
    }
}

/// The read of the holds whose regions overlap `region`, by the start of their ids: none of the
/// tasks that wait or are gated at its seats, which the same index finds, is read, so that who
/// reads or acts as a seat costs by the holds over it and never by what waits there.
fn held_over(region: Region) -> By {
    By::RegionBegins {
        region,
        start: HELD.to_owned(),
    }
}

/// A hold, where it is live.
fn live(hold: Hold) -> Option<Live> {
    match hold {
        Hold::Live(live) => Some(live),
        Hold::Ended(_) => None,
    }
}
