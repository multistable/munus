// SPDX-License-Identifier: Apache-2.0
//! An address's card: what the runtime that serves the address says of itself, read for whoever the
//! host lets in (§12).
//!
//! A card is no fact: it is what a signal keeps of a registration (§1.3), and the kernel's
//! projection, which says who sees a fact (§8.3), says nothing of it. So this is munus's own read,
//! made as no seat, and it names neither the registration nor the principal that holds it, which
//! their holder alone is shown. Which registration serves an address is the kernel's
//! (`kernel::parties::acting::serving`), as for a wake; where several principals' do, a pool
//! (§3.4), no one card is the address's, and it has none, as a wake there is decided by none.

use kernel::parties::acting;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::Signal;
use kernel::shape::seats::{Card, Seat, Waking};
use store::{Anchor, Beside, Ledger};
use wire::{CardSeen, Natural, Text};

use super::forms;
use crate::converse::{AGAIN, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::spell::{self, Unread};

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns the card of the address `seat`, written `<role>/<key>`: what the registration that
    /// serves it said of itself; none where nobody serves it, where several principals do, and
    /// where that registration gave no card. It writes nothing.
    ///
    /// # Errors
    ///
    /// A [`Failed`]: a refusal worded `malformed`, for a seat not written `<role>/<key>`; a fault, where the
    /// card kept does not read back; and the store's error, where a call fails, its `unavailable` where the
    /// head moves under 64 reads in a row.
    pub async fn carded(&self, seat: &Text) -> Result<Option<CardSeen>, Failed> {
        let seat = forms::seat(&self.setting.space, "`of`", seat)?;
        for _ in 0..AGAIN {
            match self.card_at(&seat).await {
                Ok(card) => return Ok(card),
                Err(Halt::Moved) => {}
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Returns the card of the address `seat`, who serves it read at one head.
    async fn card_at(&self, seat: &Seat) -> Result<Option<CardSeen>, Halt> {
        let now = self.store.time().await?;
        // Who holds a seat is asked as no one: the question names no principal that reads.
        let mut asking = self.asking(&self.setting.owner, &UNASSERTED, now).await?;
        let mut known = Answers::default();
        self.answer(&mut asking, &Question::Holders(seat.clone()), &mut known)
            .await?;
        let holders = known
            .get::<kind::Holders>(seat)
            .map_or(&[][..], Vec::as_slice);
        let serving = acting::serving(seat, holders);
        let [registration] = serving.as_slice() else {
            return Ok(None);
        };
        let kept = (self.store)
            .signal(&self.setting.space, Signal::Card, &registration.id)
            .await?;
        let Some(kept) = kept else {
            return Ok(None);
        };
        let (card, says) = spell::door::read_carded(&kept.value)
            .map_err(|Unread(what)| Halt::fault(format!("a card's value reads as {what}")))?;
        seen(card, says.as_deref()).map(Some).map_err(Halt::Failed)
    }
}

/// Returns what is seen of `card`, which says `says` of what its address is for.
///
/// # Errors
///
/// A fault, where the words are none the wire reads.
pub(super) fn seen(card: Card, says: Option<&str>) -> Result<CardSeen, Failed> {
    let mut seen = CardSeen::default();
    if let Some(says) = says {
        seen.purpose = serde_json::from_str(says)
            .map_err(|error| Failed::Fault(format!("what a card says reads as {error}")))?;
    }
    seen.wait = card.wait.map(|wait| Natural::from(wait.0));
    seen.repeat_safe = card.repeat_safe;
    seen.shared_state = card.shared_state;
    (seen.waking.wakeable, seen.waking.arrivals_wake) = match card.waking {
        Waking::Not => (false, false),
        Waking::WhenAsked => (true, false),
        Waking::OnArrival => (true, true),
    };
    Ok(seen)
}
