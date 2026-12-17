// SPDX-License-Identifier: Apache-2.0
//! An act that a driving adapter made, not read from a line, that holds what the wire's reader
//! refuses: a whole number of 64 bits past ±9007199254740991 in what it states or in its content,
//! which the hashed form cannot write exactly, so that the act has no digest. The reader refuses
//! such an act as it reads it, `malformed`, saying what it found; the machine refuses one made
//! without it so too, before anything else of it is read, so that a client of any door is told
//! which number to mend, and never that the plane has not built what it asked.

use wire::{Act, Error, Refusal, Text};

use super::Acted;

/// Returns what the machine answers `act`, where the wire's reader refuses it for a number its
/// digest cannot take: refused `malformed`, by no guard, saying what the reader says of the act as
/// the wire writes it, with no place in a line, since it came in none; none where it has a digest.
pub(super) fn refused(act: &Act) -> Option<Acted> {
    if act.digest().is_ok() {
        return None;
    }
    let read = serde_json::to_value(act).and_then(serde_json::from_value::<Act>);
    let said = read.map_or_else(|said| said.to_string(), |_| Error::NotHashable.to_string());
    let said = Text::new(&said).ok()?;
    Some(Acted::Refused {
        refusal: Refusal::malformed(&said),
        rule: None,
    })
}
