// SPDX-License-Identifier: Apache-2.0
//! The anchor as an object: the store port's anchor in one object of an object store.
//!
//! It is written whole by a conditional write. [`ObjectAnchor`] keeps what the port's [`store::Anchor`] holds in one object, `<prefix>/anchor`,
//! of a bucket of a server that speaks S3's protocol, in the port's form of an anchor,
//! `store::kept::anchor`, the bytes a file anchor writes. The bucket must lie outside whatever
//! copies the store: the anchor cannot see where a backup goes, so that is the host's to hold. The
//! object is made once, by [`ObjectAnchor::new`], and opened after by [`ObjectAnchor::at`], each
//! first asking the server to show that it honours a conditional write. Every change applies the
//! port's rule, `Anchored::advanced` or `Anchored::recorded`, to the object as it stands, and
//! writes it whole by a write the server refuses where another wrote since the read, so that two
//! writers never overwrite each other. The whole object is read and written at every call.
//!
//! The crate reaches the server through `object_store`, its one supplier, which enters here alone.
//!
//! | Module | What it holds |
//! |---|---|
//! | `anchor` | the anchor, its making and its opening |
//! | `settings` | what an anchor is opened with, and the checks of it |
//! | `unopened` | why an anchor's object was not made or opened |
//! | `change` | the one write, the making, the opening and the probe |
//! | `bucket` | the requests the anchor makes of its bucket, and the real ones |

mod anchor;
mod bucket;
mod change;
mod settings;
mod unopened;

pub use anchor::ObjectAnchor;
pub use settings::{Keys, Settings, Style};
pub use unopened::Unopened;
