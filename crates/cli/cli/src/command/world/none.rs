// SPDX-License-Identifier: Apache-2.0
//! The plane of a world made with no server: every call is unreached.

use client::Retry;
use wire::{Act, Health, Read, Receipt, Seen, Signal, Signalled, Until, Waited};

use super::{Call, Plane, Unanswered};

/// A plane that no server answers at.
#[derive(Clone, Copy, Debug)]
pub(super) struct NoServer;

impl Plane for NoServer {
    fn act(&self, _: &Call<'_>, _: &Act) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn again(&self, _: &Call<'_>, _: &Retry) -> Result<Receipt, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn signal(&self, _: &Call<'_>, _: &Signal) -> Result<Signalled, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn read(&self, _: &Call<'_>, _: &Read) -> Result<Seen, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn wait(&self, _: &Call<'_>, _: &Read, _: (u16, Until)) -> Result<Waited, Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn ready(&self, _: &Call<'_>) -> Result<(), Unanswered> {
        Err(Unanswered::Unreached)
    }

    fn health(&self, _: &Call<'_>) -> Result<Health, Unanswered> {
        Err(Unanswered::Unreached)
    }
}
