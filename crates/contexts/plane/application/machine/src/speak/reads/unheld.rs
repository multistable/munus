// SPDX-License-Identifier: Apache-2.0
//! The addresses of a send that nobody holds: each that no live hold covers when the send is
//! answered, and at which a task the send opened is still open. Its receipt names them, so that its
//! sender can tell an address where its task waits for a holder that is there from one where nobody
//! is registered.
//!
//! Nothing is kept for it. A first answer, a retry and an apply are answered alike: the tasks the
//! send's entry names are read as they stand, and who holds each one's address, in pieces of at
//! most ten tasks, each at one head, so that a send to a long list is answered in a space
//! that is written to all the while.

use kernel::saying::task;
use kernel::shape::act::Act;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::parties::Principal;
use kernel::shape::seats::Seat;
use store::{Anchor, Beside, Ledger};
use wire::Text;

use super::super::Acted;
use super::super::message::{spelled, text};
use crate::converse::{AGAIN, Halt, UNASSERTED};
use crate::machine::{Admission, Failed, Machine};

/// The most addresses read at one head: a send to more is read in pieces of this many, so that a
/// head moved by a write anywhere in the space makes one piece again and not the whole.
///
/// It is not `project::PIECE`, a hundred, which was measured for messages read in a few bulk reads.
/// Who holds an address is one read each, a round trip on Postgres, so a piece is as many reads in
/// a row as it has addresses, and a few more: with a hundred, over a store that took a millisecond
/// for a read, a space written to sixty times a second moved the head at every try of the 64, and
/// the send, landed, was answered `unavailable`.
const ADDRESSES: usize = 10;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns the addresses that the send which came to `admission`, made by `acting`, names in its
    /// receipt as unheld, in the order it names them; none for any other act, and for a send that
    /// opened no task: one that joined a task, a plan, and one that is gated.
    ///
    /// # Errors
    ///
    /// Unsure, where the store or the anchor fails, or the head moves under one piece 64 times in
    /// a row: the send has landed. A fault, where a row the store holds does not read back.
    pub(in crate::speak) async fn unheld(
        &self,
        acting: &Principal,
        admission: &Admission,
    ) -> Result<Vec<Text>, Failed> {
        let (Admission::Landed { verdict, .. } | Admission::Retried { verdict }) = admission else {
            return Ok(Vec::new());
        };
        let effects = match &verdict.act {
            Ok(entry) if entry.act == Act::Send => &entry.effects,
            Ok(_) | Err(_) => return Ok(Vec::new()),
        };
        // A send's entry names its message, then each task it opened, in the order of its addresses;
        // one that joined a task names that task alone, and one that waits its gated act.
        let [_, tasks @ ..] = effects.as_slice() else {
            return Ok(Vec::new());
        };
        if tasks.is_empty() {
            return Ok(Vec::new());
        }
        let tasks: Vec<Id> = tasks.iter().map(|effect| effect.fact.clone()).collect();
        let mut unheld = Vec::new();
        for piece in tasks.chunks(ADDRESSES) {
            for seat in self.unheld_in_a_piece(acting, piece).await? {
                unheld.push(text(&spelled(&seat))?);
            }
        }
        Ok(unheld)
    }

    /// Returns the seats that [`Machine::unheld`] names for `tasks`, one piece of those a send
    /// opened, made again from the time where the head moves under it.
    async fn unheld_in_a_piece(
        &self,
        acting: &Principal,
        tasks: &[Id],
    ) -> Result<Vec<Seat>, Failed> {
        for _ in 0..AGAIN {
            match self.unheld_at(acting, tasks).await {
                Ok(unheld) => return Ok(unheld),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(Failed::Store(error))) => return Err(Failed::Unsure(error)),
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(Failed::Unsure(store::Error::Unavailable))
    }

    /// Returns the seats that [`Machine::unheld`] names for `tasks`, read at one head.
    async fn unheld_at(&self, acting: &Principal, tasks: &[Id]) -> Result<Vec<Seat>, Halt> {
        let now = self.store.time().await?;
        let mut asking = self.asking(acting, &UNASSERTED, now).await?;
        // The tasks are read in one read, and each is then found as it was read.
        self.kept_rows(&mut asking, tasks).await?;
        let mut unheld = Vec::new();
        for id in tasks {
            let Some(Fact::Task(found)) = self.fact(&mut asking, id).await? else {
                continue;
            };
            if !task::open(&found) {
                continue;
            }
            let seat = task::to(&found);
            let mut known = Answers::default();
            self.answer(&mut asking, &Question::Holders(seat.clone()), &mut known)
                .await?;
            if known.get::<kind::Holders>(seat).is_none_or(Vec::is_empty) {
                unheld.push(seat.clone());
            }
        }
        Ok(unheld)
    }
}

impl Acted {
    /// Returns the answer with `unheld`, the addresses of its send that nobody holds, in its
    /// receipt, where it is one.
    pub(in crate::speak) fn naming(mut self, unheld: Vec<Text>) -> Self {
        if let Self::Receipt(receipt) = &mut self {
            receipt.unheld = unheld;
        }
        self
    }
}
