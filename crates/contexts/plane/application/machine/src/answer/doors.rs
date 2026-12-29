// SPDX-License-Identifier: Apache-2.0
//! The kernel's questions about doors (§8.4), answered from what the machine keeps of them: a
//! registration's door and card from their signals' values beside the ledger; the hands at its
//! door and the last hand ended at a key from their rows in the facts' table, at the head the
//! conversation pins; what waits under a region, what is gated at the caps of its seats, and what
//! is owed a wake at them, each from one read by overlap of regions, which reads back the tasks of
//! those positions alone (`spell::case`);
//! and the doors whose hands ran out by a time from the rows a read by due time finds
//! (`spell::door`).

use kernel::saying::task;
use kernel::shape::ask::{Answers, kind};
use kernel::shape::hand::Hands;
use kernel::shape::ledger::{Id, Signal};
use kernel::shape::seats::{Region, Seat};
use store::{Anchor, Beside, By, Ledger};

use super::as_wakes;
use crate::converse::{Asking, Halt};
use crate::machine::{Failed, Machine};
use crate::spell::{self, door::Row};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Answers a registration's door, or its card, from its signal's last value, its bytes kept as
    /// read (`Stood`): a step that rests on them is not written over a door or a card kept since.
    pub(super) async fn door_value(
        &self,
        asking: &mut Asking<'_>,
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
                let card = (kept.as_ref()).map(|kept| spell::door::read_card(&kept.value));
                known.put::<kind::Card>(registration.clone(), card.transpose().map_err(unread)?);
                let read = kept.map(|kept| kept.value);
                (asking.stood.values).insert((Signal::Card, registration.clone()), read);
            }
            Signal::Door
            | Signal::Looked
            | Signal::Heartbeat
            | Signal::Progress
            | Signal::Cursor
            | Signal::Pull
            | Signal::Wait => {
                let door = (kept.as_ref()).map(|kept| spell::door::read_door(&kept.value));
                known.put::<kind::Door>(registration.clone(), door.transpose().map_err(unread)?);
                let read = kept.map(|kept| kept.value);
                (asking.stood.values).insert((Signal::Door, registration.clone()), read);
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
            Some(Row::Hands(_, hands)) => self.reopened(asking, registration, hands, known).await?,
            Some(Row::Fact(_) | Row::Ended(_)) | None => Hands::default(),
        };
        known.put::<kind::Hands>(registration.clone(), hands);
        Ok(())
    }

    /// Returns `hands`, as the row of `registration`'s door holds them, as they stand at the door
    /// open now, whose value is read where a hand is outstanding and it is not known: a door opened
    /// again moves no row, so a row says how many hands the door had at once when it was written.
    pub(super) async fn reopened(
        &self,
        asking: &mut Asking<'_>,
        registration: &Id,
        hands: Hands,
        known: &mut Answers,
    ) -> Result<Hands, Halt> {
        if hands.outstanding.is_empty() {
            return Ok(hands);
        }
        if known.get::<kind::Door>(registration).is_none() {
            self.door_value(asking, Signal::Door, registration, known)
                .await?;
        }
        Ok(match known.get::<kind::Door>(registration) {
            Some(Some(door)) => kernel::seats::door::reopened(hands, door),
            Some(None) | None => hands,
        })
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

    /// Answers every door of the space with its hands, from one read of the rows its hands are
    /// written under (`spell::door::hands_key`), and one of the door open now for each that queues a
    /// task: the hands of any other fall due the same, however many the door has at once.
    pub(super) async fn doors(
        &self,
        asking: &mut Asking<'_>,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let mut doors = Vec::new();
        for row in self
            .rows(asking, By::Begins(spell::door::HANDS.to_owned()))
            .await?
        {
            if let Row::Hands(registration, mut hands) = row_of(&row.written)? {
                if !hands.queue.is_empty() {
                    hands = (self.reopened(asking, &registration, hands, known)).await?;
                }
                doors.push((registration, hands));
            }
        }
        known.put::<kind::Doors>((), doors);
        Ok(())
    }

    /// Answers the tasks a read by overlap of `region` finds within the seats it covers, as the
    /// question `asked` keeps them, from one read: each waiting under it, not set aside (§8.4);
    /// each gated at a cap of one of those seats (§6.7; §8.2, step 7); or each, whatever its
    /// position, to which a wake is owed (§8.4, rule 7).
    pub(super) async fn within(
        &self,
        asking: &mut Asking<'_>,
        asked: Within,
        region: &Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let rows = self.rows(asking, By::Region(region.clone())).await?;
        match asked {
            Within::Under => {
                let facts = tasks_in(&rows, |case| case == "Waiting")?;
                let waiting = kernel::seats::door::under(facts.iter(), region);
                known.put::<kind::Under>(region.clone(), waiting);
            }
            Within::Capped => {
                let facts = tasks_in(&rows, |case| case == "Gated")?;
                let capped = kernel::rules::room::capped(facts.iter(), region);
                known.put::<kind::Capped>(region.clone(), capped);
            }
            Within::Owed => {
                let facts = tasks_in(&rows, |_| true)?;
                let owed = kernel::seats::door::owed(facts.iter(), region);
                known.put::<kind::Owed>(region.clone(), owed);
            }
        }
        Ok(())
    }

    /// Answers what is owed of wakes at each seat `region` covers, from one read by overlap of regions
    /// that reads back those rows alone (§8.4, rule 7).
    pub(super) async fn waking(
        &self,
        asking: &mut Asking<'_>,
        region: &Region,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let mut waking = Vec::new();
        for row in self.rows(asking, By::Region(region.clone())).await? {
            if spell::kind(&row.written).is_none_or(|kind| kind == "wakes")
                && let Row::Fact(fact) = row_of(&row.written)?
            {
                waking.extend(as_wakes(*fact));
            }
        }
        known.put::<kind::Waking>(region.clone(), waking);
        Ok(())
    }

    /// Answers what happened at an address where a wake is owed, from its signal's last value, kept as
    /// read (`Stood`): a step or a put-off that rests on it is not written over another.
    pub(super) async fn looked_at(
        &self,
        asking: &mut Asking<'_>,
        address: &Id,
        known: &mut Answers,
    ) -> Result<(), Halt> {
        let kept = (self.store)
            .signal(&self.setting.space, Signal::Looked, address)
            .await?
            .map(|kept| kept.value);
        let looked = kept.as_deref().map(spell::door::read_looked).transpose();
        let looked = looked.map_err(|spell::Unread(what)| {
            Halt::fault(format!("what happened at an address reads as {what}"))
        })?;
        known.put::<kind::Looked>(address.clone(), looked);
        (asking.stood.values).insert((Signal::Looked, address.clone()), kept);
        Ok(())
    }

    /// Returns the tasks waiting under `seat`'s region to be handed, not set aside, as the kernel
    /// answers a door's question of them (§8.4), from one read by overlap of regions: what a
    /// runtime at the seat can take. A task is found within its seat's region only while it waits
    /// there or is gated there, so the read costs by what is open at the seat and the holds that
    /// cover it, never by what the seat was ever served.
    ///
    /// # Errors
    ///
    /// The store's, and a fault where a row it holds does not read back.
    pub(crate) async fn waiting_under(&self, seat: &Seat) -> Result<Vec<Id>, Failed> {
        let region = Region::Seat(seat.clone());
        let facts = self.waiting_read(By::Region(region.clone())).await?;
        let under = kernel::seats::door::under(facts.iter(), &region);
        Ok(under.iter().map(|found| task::id(found).clone()).collect())
    }

    /// Returns each of `seats` within whose region one of the facts `named` is a task waiting to be
    /// handed, not set aside, as [`Machine::waiting_under`] finds them: from one read of those facts
    /// by id, so that it costs by what one entry names, never by a seat's history. It is how the
    /// follower tells which waits on a seat an entry wakes.
    ///
    /// # Errors
    ///
    /// The store's, and a fault where a row it holds does not read back.
    pub(crate) async fn seats_waited_at(
        &self,
        named: Vec<Id>,
        seats: &[Seat],
    ) -> Result<Vec<Seat>, Failed> {
        if named.is_empty() || seats.is_empty() {
            return Ok(Vec::new());
        }
        let facts = self.waiting_read(By::Facts(named)).await?;
        Ok((seats.iter())
            .filter(|seat| {
                !kernel::seats::door::under(facts.iter(), &Region::Seat((*seat).clone())).is_empty()
            })
            .cloned()
            .collect())
    }

    /// Returns the tasks `by` finds that wait, each read back, from one read at no head.
    async fn waiting_read(&self, by: By) -> Result<Vec<kernel::shape::ledger::Fact>, Failed> {
        let read = (self.store.read(&self.setting.space, by))
            .await
            .map_err(Failed::Store)?;
        tasks_in(&read.rows, |case| case == "Waiting").map_err(|halt| match halt {
            Halt::Failed(failed) => failed,
            Halt::Moved => Failed::Fault("a read of what waits pinned no head".to_owned()),
        })
    }

    /// The row under `id`, where one is.
    async fn row(&self, asking: &mut Asking<'_>, id: Id) -> Result<Option<Row>, Halt> {
        let kept = self.kept_rows(asking, &[id]).await?;
        kept.into_iter()
            .flatten()
            .next()
            .map(|bytes| row_of(&bytes))
            .transpose()
    }
}

/// Which tasks found within a region's seats a question keeps.
#[derive(Clone, Copy, Debug)]
pub(super) enum Within {
    /// Those waiting under it: `Under`.
    Under,
    /// Those gated at a cap: `Capped`.
    Capped,
    /// Those owed a wake: `Owed`.
    Owed,
}

/// Returns the facts of `rows` that may be tasks in a case `kept` keeps, each read back: a row the
/// spelling names as of another kind, or as a task in a case it does not keep, is left unread
/// (`spell::case`), so that a read by overlap of regions, or of all that falls due, reads back none
/// of the holds and tasks it finds beside them.
pub(super) fn tasks_in(
    rows: &[store::Row],
    kept: fn(&str) -> bool,
) -> Result<Vec<kernel::shape::ledger::Fact>, Halt> {
    let mut facts = Vec::new();
    for row in rows {
        let bytes = row.written.as_slice();
        if spell::kind(bytes).is_some_and(|kind| kind != "task")
            || spell::case(bytes).is_some_and(|was| !kept(was))
        {
            continue;
        }
        if let Row::Fact(fact) = row_of(bytes)? {
            facts.push(*fact);
        }
    }
    Ok(facts)
}

/// A row read back from the bytes the store holds of it.
fn row_of(bytes: &[u8]) -> Result<Row, Halt> {
    spell::door::read_row(bytes)
        .map_err(|spell::Unread(what)| Halt::fault(format!("a row reads as {what}")))
}
