// SPDX-License-Identifier: Apache-2.0
//! The mark of an item of a seat's news (§4.6), as the machine writes it and reads it back: an `n`,
//! a sum of the seat and its space, and, after a dot, the generation of the space and the item's
//! place on the seat's head, the first 1, in two numbers joined by `-`. So it holds what the
//! specification says a mark holds, and a mark carried to another seat, or to another space, reads
//! as none of its.
//!
//! It is opaque to whoever is given it, and seals nothing: a mark made up says no more than that
//! the seat was shown through a place, which its own registration may say. It is one of the seat's
//! where it is written, to the byte, as what is read from it is; whether an item of its news stands
//! at that place, in this generation, is the kernel's to say (`kernel::admit::cursor::News`). The
//! store's own mark, how new the store is, is another thing (`crate::spell::mark`).

use kernel::shape::ledger::Generation;
use kernel::shape::seats::Seat;
use kernel::shape::turn::{Cursor, Head};

use super::page::sum;
use crate::speak::message::spelled;

/// Returns the mark of the item of the news of `seat` that `at` is the place of.
pub(in crate::speak) fn written(seat: &Seat, at: Cursor) -> String {
    let of = sum(&format!("{} {}", seat.space.0.0, spelled(seat)));
    format!("n{of:016x}.{}-{}", at.generation.0, at.position.0)
}

/// Returns what `mark` holds, the place of an item of the news of `seat`; none where it is no mark
/// of that seat's.
pub(in crate::speak) fn read(seat: &Seat, mark: &str) -> Option<Cursor> {
    let (_, at) = mark.split_once('.')?;
    let (generation, position) = at.split_once('-')?;
    let at = Cursor {
        generation: Generation(generation.parse().ok()?),
        position: Head(position.parse().ok()?),
    };
    (written(seat, at) == mark).then_some(at)
}
