// SPDX-License-Identifier: Apache-2.0
//! What a machine tells its host where it finds its store or anchor put back under it.

use std::fmt;
use std::sync::Arc;

/// What a machine tells its host where a conversation finds the store or the anchor put back under
/// it ([`super::Failed::PutBack`]), where its host gave it one
/// ([`super::Machine::telling_put_back`]).
#[derive(Clone, Default)]
pub(crate) struct PutBackTold(pub(crate) Option<Arc<dyn Fn() + Send + Sync>>);

impl PutBackTold {
    /// Tells it, where there is one to tell.
    pub(crate) fn tell(&self) {
        if let Some(tell) = &self.0 {
            tell();
        }
    }
}

impl fmt::Debug for PutBackTold {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_tuple("PutBackTold")
            .field(&self.0.as_ref().map(|_| "a seam"))
            .finish()
    }
}
