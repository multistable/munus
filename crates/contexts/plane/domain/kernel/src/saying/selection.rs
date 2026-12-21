// SPDX-License-Identifier: Apache-2.0
//! A send to a selection (§2, §4.7): an explicit list of seats, each once, applied as exactly that
//! list and frozen by the digest its entry records. It opens a task at each of its seats, each owed
//! by its own address, and its one message is to the selection, its seats in the order stated.

use alloc::collections::BTreeSet;

use crate::shape::envelope::Label;
use crate::shape::parties::{Party, Selection};
use crate::shape::saying::Message;
use crate::shape::seats::Seat;

/// Returns the first seat a selection names twice, which a set of seats cannot (§4.7): of the seats
/// it names more than once, the one whose second mention comes first in the order stated; none
/// where it names each once.
#[must_use]
pub fn repeated(seats: &[Seat]) -> Option<&Seat> {
    let mut seen = BTreeSet::new();
    seats.iter().find(|seat| !seen.insert(*seat))
}

/// Returns `message`, as a send to the selection's first seat leaves it, said to the whole
/// selection: its `to`, and the party its envelope names as owing, are the selection, each seat in
/// the order stated with the digest its entry records (§2, §4.7, §13).
#[must_use]
pub fn addressed(mut message: Message, selection: Selection) -> Message {
    let to = Party::Selection(selection);
    for (label, party) in &mut message.envelope.parties {
        if *label == Label::Debtor {
            *party = to.clone();
        }
    }
    message.to = to;
    message
}
