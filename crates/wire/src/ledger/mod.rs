// SPDX-License-Identifier: Apache-2.0
//! The kernel's words as they travel: an act, an entry of the ledger, a receipt and a declared field, a signal, a read, what is seen and what a wait answers, a held clock's move and its answer, the sums they name, the digests the kernel compares, and the problem that answers an act the plane refused.
//!
//! An act is what a client sends (§7), made as a seat or as the scope's
//! owner; an entry is what the ledger records of it (§1.1); a receipt is what
//! a write returns (§13), and a problem what an HTTP answer carries in its
//! place where the plane refused. A signal is what a runtime tells the plane
//! beside its acts (§1.3), and what munus kept of it answers it; a read names what a client reads, or waits on, and
//! what is seen answers it (§8.3, §13). Each sum that these name is closed in
//! code and open on the wire, through [`Open`], but what an act or a read is made as,
//! which is closed on the wire too. Every number of 64 bits travels as a
//! [`Natural`]. An act and its content each have a [`Digest`], taken of their
//! hashed form, and the type parameter keeps the one from standing where the
//! other is expected.
//!
//! [`Open`]: crate::Open
//! [`Natural`]: crate::Natural

mod act;
mod content;
pub(crate) mod digest;
mod entry;
mod field;
mod party;
mod problem;
mod read;
mod receipt;
mod seen;
mod signal;
mod signalled;
mod sums;
mod views;
mod waited;

pub use act::{
    Act, LARGEST, LINE_DEFAULTS, LINES, LineForm, LineValue, UNENFORCED, UNENFORCED_LINES, Under,
    line_form,
};
pub use content::Content;
pub use digest::Digest;
pub use entry::{Entry, Fact};
pub use field::{Field, FieldType, Strength};
pub use party::{Author, Capacity, MadeAs};
pub use problem::Problem;
pub use read::{First, Read, Thing};
pub use receipt::{Ended, Receipt, Wake};
pub use seen::{
    CardSeen, CustodyEnd, CustodySeen, DoorSeen, DoorState, GatedSeen, GatedState, HeadSeen,
    HoldSeen, NewsItem, NewsSeen, NothingSeen, Plan, PlanSeen, SeatSeen, Seen, SentSeen, Served,
    TaskSeen,
};
pub use signal::{
    AgentSeat, Answer, Bell, Call, Called, Card, Cursor, Door, News, Pull, Purpose, Reply, Rung,
    Signal, Skill, Waking,
};
pub use signalled::{
    CardKept, CursorKept, DoorKept, MessageSeen, NewsKept, PullKept, Selection, SelectionSeen,
    Shown, Signalled,
};
pub use sums::{ActName, ActOutcome, FactKind, WakeDecision};
pub use views::{Detail, Ending, Item, Position};
pub use waited::clock::{Advance, Advanced};
pub use waited::{Until, Waited};
