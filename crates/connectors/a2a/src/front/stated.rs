// SPDX-License-Identifier: Apache-2.0
//! The agent's card, stated at munus: at start, before `front.ready`, what the agent's card says of
//! it becomes the card of the front's registration, so that whoever reads the address's card, an
//! A2A client among them, reads the agent's name, description, version, skills and media types,
//! not what the address's name alone gives. The agent's card is read once, at start: a change to
//! it is stated at the next start.
//!
//! A start whose card is not stated never serves: an address that showed munus's own card would
//! tell every caller something false of who answers there, and whoever runs the front must hear
//! that munus refused it. The start ends with munus's refusal as the command's one line, its code,
//! reason and fix with it, and no `front.ready`: the log writes nothing before `front.ready`, so a
//! `front.failed` told then would never be written.

use wire::{Purpose, Refusal};

use super::Fronted;
use super::munus::{Carded, Missed};

/// States `purpose` at munus as the card of the front's registration, trying again while munus
/// is out of reach, as the front's other calls do.
///
/// # Errors
///
/// The refusal that ends the start before it serves: munus's own, where munus refused the card;
/// `unauthenticated`, where munus did not take the session's credential; `internal_error`, where
/// the front could not make the call.
pub(super) async fn stated(front: &Fronted, purpose: Purpose) -> Result<(), Box<Refusal>> {
    let mut tries = 0_u32;
    loop {
        match front.munus.card(&front.start.hold, purpose.clone()).await {
            Ok(Carded::Kept) => {
                front.back();
                return Ok(());
            }
            Err(Missed::Later(pause)) => {
                tries = tries.saturating_add(1);
                front
                    .away(pause, tries)
                    .await
                    .map_err(|_| Box::new(Refusal::internal_error()))?;
            }
            Ok(Carded::Refused(refusal)) | Err(Missed::Ended(refusal)) => return Err(refusal),
            // `card` answers munus's refusal whole, as `Carded::Refused`.
            Err(Missed::Refused(..) | Missed::Unmade(_)) => {
                return Err(Box::new(Refusal::internal_error()));
            }
        }
    }
}
