// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about doors (§8.4), answered from what the machine keeps of them: a
//! registration's door and card from their signals' values beside the ledger; the hands at its
//! door and the last hand ended at a key from their rows in the facts' table, at the head the
//! conversation pins; what waits under a region from one read by overlap of regions; and the doors
//! whose hands ran out by a time from the rows a read by due time finds (`spell::door`).

use kernel::shape::ask::{Answers, kind};
use kernel::shape::hand::Hands;
use kernel::shape::ledger::{Id, Signal, Time};
use kernel::shape::seats::{Region, Seat};
use store::{Anchor, Beside, By, Ledger};

use crate::converse::{Asking, Halt};
use crate::machine::Machine;
use crate::spell::{self, door::Row};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers a registration's door, or its card, from its signal's last value.
    pub(super) async fn door_value(
        &self,
        signal: Signal,
        registration: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let kept = (self.store)
            .signal(&self.setting.space, signal, registration)
            .await?;
        let unread = |spell::Unread(what)| Halt::fault(format!("a door's value reads as {what}"));
        match signal {
            Signal::Card => {
                let card = kept.map(|kept| spell::door::read_card(&kept.value));
                known.put::<kind::Card>(registration.clone(), card.transpose().map_err(unread)?);
            }
            Signal::Door
            | Signal::Heartbeat
            | Signal::Progress
            | Signal::Cursor
            | Signal::Pull
            | Signal::Wait => {
                let door = kept.map(|kept| spell::door::read_door(&kept.value));
                known.put::<kind::Door>(registration.clone(), door.transpose().map_err(unread)?);
            }
        }
        Ok(())
    }

    /// Answers the hands at a registration's door: none outstanding and reached, where no row
    /// holds them.
    pub(super) async fn hands(
        &self,
        asking: &mut Asking<'_>,
        registration: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let hands = match self
            .row(asking, spell::door::hands_key(registration))
            .await?
        {
            Some(Row::Hands(_, hands)) => hands,
            Some(Row::Fact(_) | Row::Ended(_)) | None => Hands::default(),
        };
        known.put::<kind::Hands>(registration.clone(), hands);
        Ok(())
    }

    /// Answers the last hand ended at a registration's door at a key, where one did.
    pub(super) async fn keyed(
        &self,
        asking: &mut Asking<'_>,
        key: &(Id, Seat),
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let ended = match self
            .row(asking, spell::door::ended_key(&key.0, &key.1))
            .await?
        {
            Some(Row::Ended(ended)) => Some(ended),
            Some(Row::Fact(_) | Row::Hands(..)) | None => None,
        };
        known.put::<kind::Keyed>(key.clone(), ended);
        Ok(())
    }

    /// Answers each door at which a hand's wait has run out by `at`, with its hands, where the
    /// read of what is due by then has not answered it already.
    pub(super) async fn run_out(
        &self,
        asking: &mut Asking<'_>,
        at: Time,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        if known.get::<kind::RunOut>(&at).is_some() {
            return Ok(());
        }
        let mut doors = Vec::new();
        for row in self.rows(asking, By::Due(at)).await? {
            if let Row::Hands(registration, hands) = row_of(&row.written)? {
                doors.push((registration, hands));
            }
        }
        known.put::<kind::RunOut>(at, doors);
        Ok(())
    }

    /// Answers each task waiting under `region`, not set aside, at a seat the region covers, from
    /// one read by overlap of regions, which finds it within its seat (§8.4).
    pub(super) async fn under(
        &self,
        asking: &mut Asking<'_>,
        region: &Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let facts = self.facts(asking, By::Region(region.clone())).await?;
        let waiting = kernel::seats::door::under(facts.iter(), region);
        known.put::<kind::Under>(region.clone(), waiting);
        Ok(())
    }

    /// The row under `id`, where one is.
    async fn row(&self, asking: &mut Asking<'_>, id: Id) -> Result<Option<Row>, Halt> {
        let rows = self.rows(asking, By::Fact(id)).await?;
        rows.first().map(|row| row_of(&row.written)).transpose()
    }
}

/// A row read back from the bytes the store holds of it.
fn row_of(bytes: &[u8]) -> Result<Row, Halt> {
    spell::door::read_row(bytes)
        .map_err(|spell::Unread(what)| Halt::fault(format!("a row reads as {what}")))
}
