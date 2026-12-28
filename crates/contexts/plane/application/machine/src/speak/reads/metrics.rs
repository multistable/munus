// SPDX-License-Identifier: Apache-2.0
//! What a collector of the operator's metrics is given of the space a machine serves: its health,
//! read through the same `HealthProject` as the operator's read of it, with each list cut to none
//! and its count of what was cut whole, so that the two cannot disagree; and the refusals the
//! store counted beside the ledger, by reason. The space's owner alone is given it, and its health
//! is read first, so that a principal that is not the owner is given nothing, and nothing more is
//! read for it.
//!
//! A count is given by the name of the wire's reason its code names, read through the one table
//! where a code finds its reason (`speak::word`); a code the registry does not word, as one a
//! release before this one counted, is left off, never given as the text it was kept as. Where
//! the store has not built its read of the counts, none are given, and the health is.

use store::{Anchor, Beside, Error, Followers, Ledger};
use wire::Text;

use super::Health;
use crate::machine::{Failed, Machine};
use crate::speak::word;

/// What a collector of the operator's metrics is given of a space: its health, each list cut to
/// none, and the refusals the store counted, by reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Metrics {
    /// The space's health, as the operator reads it, each list cut to none and its count whole.
    pub health: Health,
    /// The name of each reason the store counted refusals of, as the wire's registry spells it,
    /// with its count, in the order the store reads them, its codes'; none where the store has not
    /// built its read of the counts.
    pub refusals: Option<Vec<(&'static str, u64)>>,
}

impl<S: Ledger + Beside + Followers, A: Anchor> Machine<S, A> {
    /// Reads what a collector of the operator's metrics is given of the space it serves, made by
    /// the principal named `principal`: its health, as [`Machine::health`] reads it with each list
    /// cut to none, then the refusals its store counted; none where the principal is not the
    /// space's owner, for whom nothing more is read. It writes nothing.
    ///
    /// # Errors
    ///
    /// As [`Machine::health`]; and the store's error, where its read of the counts fails but as not
    /// built.
    pub async fn metrics(&self, principal: &Text) -> Result<Option<Metrics>, Failed> {
        let Some(health) = self.health_shown(principal, 0).await? else {
            return Ok(None);
        };
        let refusals = match self.store.refusals(&self.setting.space).await {
            Ok(counted) => Some(
                counted
                    .into_iter()
                    .filter_map(|(code, count)| word(&code.0).map(|reason| (reason, count)))
                    .collect(),
            ),
            Err(Error::NotBuilt) => None,
            Err(error) => return Err(Failed::Store(error)),
        };
        Ok(Some(Metrics { health, refusals }))
    }
}
