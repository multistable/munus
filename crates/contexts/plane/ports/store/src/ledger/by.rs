// SPDX-License-Identifier: Apache-2.0
//! The indexes a read of the ledger is by, each with its key.

use kernel::shape::ledger::{Id, Time};
use kernel::shape::parties::Party;
use kernel::shape::seats::Region;

/// Names one of the indexes, with its key: a read is by its key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum By {
    /// By id: the facts under any of these ids (§1.2), each once, in the order of their ids, by
    /// the bytes of each, however often an id is named; an id that names no fact finds none.
    Facts(Vec<Id>),
    /// By id: the entries recorded under any of these ids, of whichever author (§9, clause 3),
    /// each once, in the order of their revisions, however often an id is named.
    Entries(Vec<Id>),
    /// By party: the facts whose envelope names the party, under any label (§1.2): members,
    /// and what a holder holds.
    Party(Party),
    /// By overlap of regions: the facts whose regions overlap this one (§3.1), the holders of
    /// a seat, and those found within a region that overlaps it, the tasks waiting under a door
    /// (§8.4).
    Region(Region),
    /// By overlap of regions and the start of an id: the facts [`By::Region`] finds whose id begins
    /// with the text, in the order of their ids, by the bytes of each: the holds that cover a
    /// seat, whose ids share a start, with none of the tasks waiting there. The index gives the
    /// ids of what overlaps, so a store narrows them by their start before it reads any fact, and
    /// keeps no index and no table more for it: no store's schema moves.
    RegionBegins {
        /// The region.
        region: Region,
        /// The start of the ids.
        start: String,
    },
    /// By due time: the facts of the space whose due time has come by this time (§8.2).
    Due(Time),
    /// By the start of an id: the facts of the space whose id begins with this text, in the order
    /// of their ids, by the bytes of each: the roles a charter declares, whose facts' ids share
    /// a start (§3.2).
    Begins(String),
    /// By party and the start of an id: the facts whose envelope names the party, as
    /// [`By::Party`] finds them, whose id begins with the text, in the order of their ids, by the
    /// bytes of each: the holds a seat holds, whose ids share a start, with none of its tasks.
    PartyBegins {
        /// The party.
        party: Party,
        /// The start of the ids.
        start: String,
    },
}
