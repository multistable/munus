// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): a role, the regions of seats, a take, an offer of a seat, a hold's end.
//!
//! [`declare`] makes a role from what its `rule` states, with the defaults of §3.2 where it states
//! none, amends one, and makes the role a first register declares, each under any name but the
//! scope's built-in role's, `owner`. [`region`] says which seats a region covers, whether two
//! regions overlap, which the store's index by overlap of regions follows, and the region a take of
//! a seat names. [`take`] holds what a take of a seat needs: whether a principal may take it,
//! whether a place is free, and the hold it begins, renews or starts again. [`offer`] says what an
//! `assign` of a seat states and the offer it keeps, which stands after its take. [`end`] says what
//! a release and a revoke state and what has fallen due on a live hold by an act's time. [`beat`]
//! says whose heartbeat breaks a hold's lease and what the plane keeps of it, [`door`] what a door
//! and a card keep and when a door's key is tried again, and [`token`] what a
//! resource that keeps the largest token it has seen accepts. [`read`] says what a seat and a hold
//! read as: whether the seat is vacant, when a hold next falls due, the token each principal acting
//! under a hold shows, and which seat is a scope's `owner`.

pub mod beat;
pub mod declare;
pub mod door;
pub mod end;
pub mod offer;
pub mod read;
pub mod region;
pub mod take;
pub mod token;
pub mod work;
