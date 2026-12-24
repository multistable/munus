// SPDX-License-Identifier: Apache-2.0
//! What a copy needs of the anchor, space by space, read from what the store's read of a backup
//! gives ([`Needs`]), and the raises of the anchor it makes: by its rule, each value named only
//! where the anchor holds less, read again just before it is raised.

use cli::Error;
use cli::serve::{Head, Lost, Raise, Raised};
use kernel::shape::ledger::{Generation, Name, Revision, Space};
use store::{Advance, Anchor, Anchored, Count, Operator};
use store_embedded::Embedded;

use super::super::clock::Hands;
use super::{head, read, wrote};

/// How many times the anchor is read and raised again where another writer raised a value first,
/// as a start judges its anchor again: writers of one store settle in a few, so the bound is only
/// ever reached by an anchor that refuses every raise.
const AGAIN: usize = 64;

/// Which values of the anchor a raise names.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Values {
    /// The counts and the revisions issued: what rises before the port's restore.
    Before,
    /// Every value, the generations among them.
    All,
}

/// What a copy needs of the anchor, space by space, and its heads.
pub(super) struct Needs {
    /// The head of each space the copy holds.
    pub(super) heads: Vec<Head>,
    /// The count of each kind of id each space of the copy made.
    pub(super) counts: Vec<Count>,
}

impl Needs {
    /// Returns what the copy that `backed` read needs.
    pub(super) fn of(backed: store::Backed) -> Self {
        Self {
            heads: backed.heads.into_iter().map(head).collect(),
            counts: backed.made,
        }
    }

    /// Returns, for each space of the store standing at `heads`, how many entries it holds past
    /// the copy's head in it, or all of them where the copy lacks the space.
    ///
    /// # Errors
    ///
    /// [`Unrestored::Unreadable`](cli::Unrestored::Unreadable) where the store does not answer.
    pub(super) async fn lost(
        &self,
        store: &Embedded<Hands>,
        heads: &[Head],
    ) -> Result<Vec<Lost>, Error> {
        let mut lost = Vec::new();
        for standing in heads {
            let after = (self.heads.iter())
                .find(|head| head.space == standing.space)
                .map_or(0, |head| head.revision);
            let space = Space(Name(standing.space.clone()));
            let entries =
                (store.past(&space, Revision(after)).await).map_err(|error| read(&error))?;
            lost.push(Lost {
                space: standing.space.clone(),
                entries,
            });
        }
        Ok(lost)
    }

    /// Returns the advance that raises each of `values` that `held` holds less of than the copy
    /// needs, and each such value as the command says it, by space: its generation, its revision
    /// issued, then its counts.
    pub(super) fn raising(&self, held: &Anchored, values: Values) -> (Advance, Vec<Raise>) {
        let mut advance = Advance::default();
        let mut raises = Vec::new();
        for head in &self.heads {
            let space = Space(Name(head.space.clone()));
            let raise = |value, from: u64, to: u64| {
                (from < to).then(|| Raise {
                    space: head.space.clone(),
                    value,
                    from,
                    to,
                })
            };
            if values == Values::All {
                let from = held.generations.get(&space).map_or(0, |held| held.0);
                if let Some(raise) = raise(Raised::Generation, from, head.generation) {
                    advance
                        .generations
                        .push((space.clone(), Generation(head.generation)));
                    raises.push(raise);
                }
            }
            let from = held.issued.get(&space).map_or(0, |held| held.0);
            if let Some(raise) = raise(Raised::Issued, from, head.revision) {
                advance
                    .issued
                    .push((space.clone(), Revision(head.revision)));
                raises.push(raise);
            }
            for count in self.counts.iter().filter(|count| count.space == space) {
                let key = (space.clone(), count.kind.clone());
                let from = held.counts.get(&key).copied().unwrap_or(0);
                if let Some(raise) = raise(Raised::Count(count.kind.0.clone()), from, count.next) {
                    advance.counts.push(count.clone());
                    raises.push(raise);
                }
            }
        }
        (advance, raises)
    }

    /// Raises each of `values` that `anchor` holds less of than the copy needs, read again just
    /// before; where another writer raised one first, reads again and raises what is still
    /// below, since a value past the copy's is the rule met, at most [`AGAIN`] times. Returns
    /// each value it raised.
    ///
    /// # Errors
    ///
    /// [`Unrestored::Full`](cli::Unrestored::Full) where the volume has no room;
    /// [`Unrestored::Unreadable`](cli::Unrestored::Unreadable) or
    /// [`Unrestored::Unwritten`](cli::Unrestored::Unwritten) where the anchor cannot be read or
    /// written, the latter also where it refused each of [`AGAIN`] raises as behind it.
    pub(super) async fn raised<A: Anchor>(
        &self,
        anchor: &A,
        values: Values,
    ) -> Result<Vec<Raise>, Error> {
        for _ in 0..AGAIN {
            let held = anchor.read().await.map_err(|error| read(&error))?;
            let (advance, raises) = self.raising(&held, values);
            if raises.is_empty() {
                return Ok(raises);
            }
            match anchor.advance(advance).await {
                Ok(_) => return Ok(raises),
                Err(store::Error::AdvanceBehind) => {}
                Err(error) => return Err(wrote(&error)),
            }
        }
        Err(wrote(&store::Error::AdvanceBehind))
    }
}
