// SPDX-License-Identifier: Apache-2.0
//! What a restore's plan reads ([`Read`]): the store where it stands, with its era, its heads and
//! what each space would lose; the anchor where its file stands; and what the copy holds, read by
//! the store's own read of a backup, or by a store in memory where no ledger stands.

use std::path::Path;

use cli::serve::{Lost, Planned, Standing};
use cli::{Error, Unrestored};
use kernel::shape::ledger::Time;
use store::{Anchor, Anchored};
use store_embedded::Embedded;

use super::super::clock::{self, Hands};
use super::super::kept::{self, ANCHOR, Disk};
use super::failed::{Restorable, opened, read, unfit, unrestored};
use super::needs::{Needs, Values};
use super::{Bytes, begins, era, heads, standing};

/// What a plan reads: the store where it stands, with its era and heads; the anchor where it
/// stands, with what it holds; and the copy, with what it holds, and what each space of the store
/// would lose.
pub(super) struct Read<S, A> {
    /// The store where it stands, and its era and heads.
    pub(super) store: Option<(S, Standing)>,
    /// The anchor where its file stands, and what it holds.
    pub(super) anchor: Option<(A, Anchored)>,
    /// What the copy needs of the anchor, and its heads.
    pub(super) needs: Needs,
    /// What each space of the store would lose.
    pub(super) lost: Vec<Lost>,
}

impl<A: Anchor> Read<Embedded<Hands>, A> {
    /// Reads the store and the anchor in `directory`, through `disk`, and `copy`, each held to
    /// what the restore takes.
    ///
    /// # Errors
    ///
    /// As [`restored`](super::restored) fails.
    pub(super) async fn of<D: Disk<Anchor = A>>(
        disk: &D,
        directory: &Path,
        copy: &[u8],
    ) -> Result<Self, Error> {
        let store = standing(disk, directory)?;
        let anchor = anchor_of(disk, directory).await?;
        let backed = if let Some(store) = &store {
            backed(store, copy).await?
        } else {
            let name = format!("restore of {}", directory.display());
            let (place, _) = kept::memory(&name, Hands::System)?;
            let memory = place.open().map_err(|error| read(&error))?;
            backed(&memory, copy).await?
        };
        Self::read(store, anchor, backed).await
    }
}

/// Returns the anchor in `directory`, through `disk`, and what it holds, where its file stands.
///
/// # Errors
///
/// [`Unrestored::Unreadable`] where its file cannot be looked at, and as its opening and its read
/// fail.
pub(super) async fn anchor_of<D: Disk>(
    disk: &D,
    directory: &Path,
) -> Result<Option<(D::Anchor, Anchored)>, Error> {
    let anchor_at = directory.join(ANCHOR);
    match disk.holds(&anchor_at) {
        Ok(true) => {
            let anchor = disk.anchor_at(&anchor_at).map_err(opened)?;
            let held = anchor.read().await.map_err(|error| read(&error))?;
            Ok(Some((anchor, held)))
        }
        Ok(false) => Ok(None),
        Err(_) => Err(unrestored(Unrestored::Unreadable)),
    }
}

/// Returns what `store`'s read of the backup `copy` gives, refused where it is no copy the store
/// can put back.
///
/// # Errors
///
/// As [`unfit`] says.
pub(super) async fn backed<S: Restorable>(store: &S, copy: &[u8]) -> Result<store::Backed, Error> {
    store.backed(&mut Bytes::of(copy)).await.map_err(unfit::<S>)
}

impl<S: Restorable, A: Anchor> Read<S, A> {
    /// Returns what a plan reads of `store` where it stands, of `anchor` where it stands, and of a
    /// copy whose read of a backup gave `backed`.
    ///
    /// # Errors
    ///
    /// [`Unrestored::TimeAhead`] where the copy's last step is past the clock, and as the store
    /// says ([`Restorable`]) where it does not answer.
    pub(super) async fn read(
        store: Option<S>,
        anchor: Option<(A, Anchored)>,
        backed: store::Backed,
    ) -> Result<Self, Error> {
        if clock::ahead(backed.latest, clock::seconds()) {
            let Time(copy) = backed.latest;
            let now = clock::seconds();
            return Err(unrestored(Unrestored::TimeAhead { copy, now }));
        }
        let needs = Needs::of(backed);
        let (store, lost) = match store {
            Some(store) => {
                let standing = Standing {
                    era: era(&store).await?.0,
                    heads: heads(&store).await?,
                };
                let lost = needs.lost(&store, &standing.heads).await?;
                (Some((store, standing)), lost)
            }
            None => (None, Vec::new()),
        };
        Ok(Self {
            store,
            anchor,
            needs,
            lost,
        })
    }
}

impl<S, A> Read<S, A> {
    /// Returns the plan as the command reads it.
    pub(super) fn planned(&self) -> Planned {
        let held = self.anchor.as_ref().map(|(_, held)| held.clone());
        let held = held.unwrap_or_default();
        let raises = self.needs.raising(&held, Values::All).1;
        let store_era = self.store.as_ref().map_or(0, |(_, standing)| standing.era);
        Planned {
            store: self.store.as_ref().map(|(_, standing)| standing.clone()),
            copy: self.needs.heads.clone(),
            lost: self.lost.clone(),
            anchored: self.anchor.is_some(),
            raises,
            begins: begins(store_era, held.era.0),
        }
    }
}
