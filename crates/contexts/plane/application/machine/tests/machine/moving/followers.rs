// SPDX-License-Identifier: Apache-2.0
//! The feed of a [`Moving`] store, passed through to a follower: its pages can be made short, too
//! old or to fail, and what it answers twisted, so that a follower meets what the port allows; it saves no
//! cursor.

use std::sync::atomic::Ordering;

use kernel::shape::ledger::{Bookmark, Name, Space};
use store::{Error, Feed, Followers};

use super::{Moving, taken};

impl<S: Followers + Sync> Followers for Moving<S> {
    fn feed(
        &self,
        space: &Space,
        after: Bookmark,
        limit: usize,
    ) -> impl Future<Output = Result<Feed, Error>> + Send {
        self.feeding.pages.fetch_add(1, Ordering::SeqCst);
        let too_old = taken(&self.feeding.too_old);
        let unfed = self.feeding.unfed.load(Ordering::SeqCst);
        taken(&self.feeding.unfed);
        let limit = match self.feeding.short.load(Ordering::SeqCst) {
            0 => limit,
            short => limit.min(short),
        };
        let fed = self.store.feed(space, after, limit);
        async move {
            if too_old {
                return Ok(Feed::TooOld);
            }
            if unfed == 1 {
                return Err(Error::Unavailable);
            }
            let mut page = fed.await?;
            self.twist.fed(&mut page);
            Ok(page)
        }
    }

    /// Saves nothing: the machine's follower keeps its place in memory alone.
    fn save(
        &self,
        _follower: &Name,
        _space: &Space,
        _at: Bookmark,
    ) -> impl Future<Output = Result<(), Error>> + Send {
        std::future::ready(Err(Error::NotBuilt))
    }

    /// Reads nothing: the machine's follower saves no cursor.
    fn cursor(
        &self,
        _follower: &Name,
        _space: &Space,
    ) -> impl Future<Output = Result<Option<Bookmark>, Error>> + Send {
        std::future::ready(Err(Error::NotBuilt))
    }
}
