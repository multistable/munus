// SPDX-License-Identifier: Apache-2.0
//! The agent's card, stated at munus: at start, before `front.ready`, what the agent's card says of
//! it becomes the card of the front's registration, so that whoever reads the address's card, an
//! A2A client among them, reads the agent's name, description, version, skills and media types,
//! not what the address's name alone gives. The agent's card is read once, at start: a change to
//! it is stated at the next start.

use cli::serve::Failure;
use wire::{Purpose, Refusal};

use super::munus::Missed;
use super::{Fronted, word};

/// States `purpose` at munus as the card of the front's registration, trying again while munus
/// is out of reach, as the front's other calls do. A card munus refuses is said in the log, and the
/// front serves on: the address's card is then munus's own.
///
/// # Errors
///
/// The refusal that ends the start: munus did not take the session's credential.
pub(super) async fn stated(front: &Fronted, purpose: Purpose) -> Result<(), Box<Refusal>> {
    let mut tries = 0_u32;
    loop {
        match front.munus.card(&front.start.hold, purpose.clone()).await {
            Ok(()) => {
                front.back();
                return Ok(());
            }
            Err(Missed::Later(pause)) => {
                tries = tries.saturating_add(1);
                if front.away(pause, tries).await.is_err() {
                    return Ok(());
                }
            }
            Err(Missed::Ended(refusal)) => return Err(refusal),
            Err(Missed::Refused(reason, _)) => {
                front.fail(
                    Failure::Refused,
                    &format!("the agent's card, stated at munus: {}", word(reason)),
                );
                return Ok(());
            }
            Err(Missed::Unmade(why)) => {
                front.fail(
                    Failure::Fault,
                    &format!("the agent's card, stated at munus: {why}"),
                );
                return Ok(());
            }
        }
    }
}
