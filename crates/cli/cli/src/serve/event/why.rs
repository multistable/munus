// SPDX-License-Identifier: Apache-2.0
//! Why a server stopped, as `server.stopped` and `front.stopped` say it.

/// Why a server stopped.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Why::Interrupted.name(), "interrupted");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It was interrupted, as by `SIGINT`.
    Interrupted,
    /// It was asked to end, as by `SIGTERM`.
    Terminated,
    /// It found its store or its anchor put back under it, which it serves no more, and ended
    /// itself as `SIGTERM` ends it: started again, it checks the store against the anchor.
    StoreMoved,
}

impl Why {
    /// Returns the reason's name, as `server.stopped` says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Interrupted => "interrupted",
            Self::Terminated => "terminated",
            Self::StoreMoved => "store_moved",
        }
    }
}
