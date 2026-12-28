// SPDX-License-Identifier: Apache-2.0
//! The store's port: what the plane asks of a store, call by call in its groups, and the anchor kept outside what a backup restores.
//!
//! A store keeps the ledgers of the spaces (§1.1). What the plane asks of it is five groups,
//! each a trait of its own, so that a crate is handed one group and no other:
//!
//! | Group | Trait | Its calls |
//! |---|---|---|
//! | a step | [`Ledger`] | a read by one of the four indexes, which also says the space's head; one group of a measure over a window; what was served to a seat's head; how many holds began at a region; the last work under a hold; one group of a measure over live facts; the turns by one of their three keys; the content of each of some entries; the store's time; the one conditional commit |
//! | what takes no revision | [`Beside`] | a signal's last value, kept and read; a pull's turn, and a signal's last value, each kept over the one it read; a refusal counted; the last time the plane could admit anything for a space, kept and read |
//! | the courier | [`Courier`] | what is due by a time |
//! | followers | [`Followers`] | the feed from a cursor, or the one answer that the cursor is too old; a follower's cursor, saved and read |
//! | the operator | [`Operator`] | a backup, a restore, an export and an import; what a backup holds, read without putting it back, and how many entries a space holds past a revision |
//!
//! One call writes the ledger: [`Ledger::commit`], which lands a [`Step`] only if the space's
//! head has not moved and each signal the step rests on is unchanged, and says which moved.
//! No call holds a transaction open past its return: no call gives back a handle, so every
//! backend meets the port in the same way. [`Store`] says which [`Capability`] a store
//! lacks.
//!
//! The port carries the bytes that the plane writes and reads, beside keys and heads in the
//! kernel's types. It names no type of the wire, and serialises nothing of the kernel. Every
//! call is asynchronous, and is used generically: nothing is boxed.
//!
//! Beside the store stands the [`Anchor`]: one small record outside what a backup restores,
//! so that a restore cannot bring an old generation back (§9, clause 4). It holds the era,
//! each space's generation, the last signed checkpoint, the counts from which the plane makes
//! its ids and each space's highest revision issued, and nothing in it goes back.
//! [`MemoryAnchor`] keeps one in memory.
//!
//! What the port does not hold yet: the group for search (an entry's vector written, the
//! index asked); the retirement of what lies behind a stated horizon (§9, clause 10); the
//! removal of content for a redaction, for which content is kept apart from what the plane
//! writes of an entry; the start of an era at the promotion of a replica.
//! Migrations are no call: each adapter carries its own, with its schema's version. The
//! format of an export is one for every adapter, [`kept::export`]; [`records`] is the form of
//! its bytes, which the form of an anchor kept as a file or an object, [`kept::anchor`], shares.
//!
//! What every store keeps alike, and that names no database, is [`kept`]: the form each key is
//! kept in, the rows and searches of the index by overlap, the checks of a step's form in the
//! port's order, the records of an export, and the form an anchor is kept in, which each adapter
//! takes in place of writing them again.

mod anchor;
mod beside;
mod capability;
mod courier;
mod error;
mod followers;
pub mod kept;
mod kind;
mod ledger;
mod operator;
pub mod records;

pub use anchor::{Advance, Anchor, Anchored, Checkpoint, Count, Era, MemoryAnchor};
pub use beside::{Beside, Keep, Kept};
pub use capability::{Capability, Store};
pub use courier::{Courier, Due};
pub use error::{Cause, Code, Error};
pub use followers::{Fed, Feed, Followers};
pub use ledger::{
    Appended, Begun, By, Commit, Contents, Counted, Counts, Fact, Fetched, Guard, Keys, Ledger,
    Moved, Read, Recorded, Row, SeatHead, Step, Summed, Turn, TurnBy, TurnOver, Turns, ValueOver,
    Work,
};
pub use operator::{Backed, Operator, Sink, Supply};
