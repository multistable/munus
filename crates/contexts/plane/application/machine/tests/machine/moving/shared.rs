// SPDX-License-Identifier: Apache-2.0
//! An anchor in memory that two machines share, which lets another writer in before an advance
//! where one is armed, or refuses the next advance, or the next read, with an error armed; and
//! counts the advances asked of it.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use store::{Advance, Anchor, Anchored, Checkpoint, Error, MemoryAnchor};

/// What is armed to run once before the next advance of the anchor.
type BeforeAdvance = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

/// An anchor in memory that two machines share, which lets another writer in before the next
/// advance where one is armed.
#[derive(Clone, Default)]
pub struct Shared {
    anchor: Arc<MemoryAnchor>,
    before: BeforeAdvance,
    refusing: Arc<Mutex<Option<Error>>>,
    unread: Arc<Mutex<Option<Error>>>,
    advances: Arc<AtomicUsize>,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_tuple("Shared").field(&self.anchor).finish()
    }
}

impl Shared {
    /// Arms `writer` to run once, before the next advance.
    pub fn arm(&self, writer: impl FnOnce() + Send + 'static) {
        *self.before.lock().unwrap_or_else(PoisonError::into_inner) = Some(Box::new(writer));
    }

    /// Arms the next read to be refused with `error`.
    pub fn refuse_read(&self, error: Error) {
        *self.unread.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
    }

    /// Returns how many advances were asked of it, refused ones included.
    pub fn advances(&self) -> usize {
        self.advances.load(Ordering::SeqCst)
    }

    /// Arms the next advance to be refused with `error`, moving nothing.
    pub fn refuse(&self, error: Error) {
        *self.refusing.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
    }
}

impl Anchor for Shared {
    fn read(&self) -> impl Future<Output = Result<Anchored, Error>> + Send {
        let refused = (self.unread.lock())
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let anchor = Arc::clone(&self.anchor);
        async move {
            match refused {
                Some(error) => Err(error),
                None => anchor.read().await,
            }
        }
    }

    fn advance(&self, to: Advance) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.advances.fetch_add(1, Ordering::SeqCst);
        let armed = self
            .before
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(writer) = armed {
            writer();
        }
        let refused = self
            .refusing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let anchor = Arc::clone(&self.anchor);
        async move {
            match refused {
                Some(error) => Err(error),
                None => anchor.advance(to).await,
            }
        }
    }

    fn record(
        &self,
        checkpoint: Checkpoint,
    ) -> impl Future<Output = Result<Anchored, Error>> + Send {
        self.anchor.record(checkpoint)
    }
}
