// SPDX-License-Identifier: Apache-2.0
//! What a start does before it serves: it ends what a restore ended (§9, clause 4), then has every
//! address of its space at which a wake is owed looked at (§8.4, rule 7), as the kernel's `Start` says.
//! A door or a card is kept before the addresses it has looked at, each a write of its own, so a machine
//! that ended between them left those put off, up to a day; the next start has each looked at once, and
//! a look with no reason to call calls nobody.

use kernel::react::start::Start;
use store::{Anchor, Beside, Ledger};

use crate::converse::{AGAIN, Conversed, Halt, UNASSERTED, overtaken};
use crate::machine::{Failed, Machine};
use crate::react::restored::Found;

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Compares its store with its anchor and records a restore owed its reaction, as
    /// [`Machine::restored`] does; then, where the two stand, has every address of the space at which a
    /// wake is owed looked at at once.
    ///
    /// # Errors
    ///
    /// As [`Machine::restored`]; and for the look, the store's error where it cannot be read or refuses
    /// a keep, and its `unavailable` where the head moves under 64 tries in a row. What was kept before
    /// stands, and the next start keeps it again.
    pub async fn started(&self) -> Result<Found, Failed> {
        let found = self.restored().await?;
        match found {
            Found::Standing | Found::Reacted { .. } => self.look_again().await?,
            Found::AnchorBehind { .. } | Found::EraBehind { .. } => {}
        }
        Ok(found)
    }

    /// Has every address of the space at which a wake is owed looked at at once. It holds the space's
    /// place to write throughout, and records nothing; where another writer moves the head or an address
    /// first, it reads them again.
    async fn look_again(&self) -> Result<(), Failed> {
        let writing = self.writing().await;
        for _ in 0..AGAIN {
            match self.look_once().await {
                Ok(()) => return Ok(()),
                Err(Halt::Moved) => self.forget(&writing),
                Err(Halt::Failed(failed)) => return Err(failed),
            }
        }
        Err(overtaken())
    }

    /// Reads what is owed once, and has each address of it looked at at once.
    async fn look_once(&self) -> Result<(), Halt> {
        let now = self.store.time().await?;
        let asking = (self.asking(&self.setting.owner, &UNASSERTED, now)).await?;
        match (self.converse_over::<Start>(&self.setting.space, asking)).await? {
            Conversed::Gave {
                output, mut asking, ..
            } => self.keep_looked(&mut asking, &output.0).await,
            Conversed::Stopped(stopped) => Err(Halt::Failed(stopped)),
        }
    }
}
