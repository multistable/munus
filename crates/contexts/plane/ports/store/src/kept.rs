// SPDX-License-Identifier: Apache-2.0
//! What every store keeps alike, and that names no database: the form each of the kernel's keys
//! is kept in, the rows a region writes and the searches a read by overlap makes, the form of a
//! step a commit checks before it writes it, the records of an export, and the form an anchor is
//! kept in.
//!
//! A store's adapter takes these, so that two stores keep one key in one form, find what
//! overlaps a region by the same searches, refuse a step's form in the same order, and write one
//! export that the other reads; each writes its own statements over them. The window a count over
//! live facts is held to is the kernel's, `kernel::ledger::measure::within`, which the replayer
//! reads by too.
//!
//! | Module | What it holds |
//! |---|---|
//! | [`keys`] | the form each key is kept in, and the numbers of the kernel as a store's integer holds them |
//! | [`cover`] | the row each region of a fact writes, the tree an interval is kept in, and the searches a read by overlap makes |
//! | [`form`] | the bound on a step's numbers and a sum's window, a space's head as a store keeps it, and the checks of a step's form in the port's order |
//! | [`export`] | the format of an export, one for every store: its kinds of record, in their order, and their bytes |
//! | [`anchor`] | the form an anchor is kept in, as a file or as an object: its records under their name, and the hash at its end |
//! | [`made`] | the highest count of each kind of id the plane makes, among the ids a backup's facts hold |

pub mod anchor;
pub mod cover;
pub mod export;
pub mod form;
pub mod keys;
pub mod made;
