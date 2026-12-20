// SPDX-License-Identifier: Apache-2.0
//! Who acts (§2): principals, parties, the seat an act is made as and the capacity it names.

use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

use crate::shape::ledger::{Digest, Generation, Id, Name};
use crate::shape::rules::Scope;
use crate::shape::seats::{Live, Seat};

/// Whoever the identity seam authenticates, known by an opaque name (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Principal(pub Name);

/// The attributes the identity seam asserts for a principal (§2, §6.7).
pub type Attributes = BTreeMap<Name, String>;

/// **credential**: what the adopter's identity system issues to a principal (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Credential(pub String);

/// **plane**: the machine the specification states, and a party (§2). Its reactions are its
/// acts (§8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Plane;

/// Whatever can be addressed and can hold (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Party {
    /// A seat.
    Seat(Seat),
    /// A set of seats frozen by digest.
    Selection(Selection),
    /// Everyone whose role in the scope carries membership (§3.3).
    Scope(Scope),
    /// The plane.
    Plane(Plane),
}

impl Party {
    /// Returns the seats the party names, in its order: a seat names itself, and a selection each
    /// of its seats, so that a message is seen by each seat it is to (§4.7, §8.3); a scope and the
    /// plane name none here, a scope's members being another read.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_kernel::shape::ledger::{Digest, Name, Space};
    /// use munus_kernel::shape::parties::{Party, Plane, Selection};
    /// use munus_kernel::shape::seats::Seat;
    ///
    /// let seat = |point: &str| Seat {
    ///     space: Space(Name("work".to_owned())),
    ///     role: Name("agent".to_owned()),
    ///     point: Name(point.to_owned()),
    /// };
    /// let listed = Party::Selection(Selection {
    ///     seats: vec![seat("cy"), seat("bo")],
    ///     digest: Digest("sha256:…".to_owned()),
    /// });
    /// assert_eq!(listed.seats(), [seat("cy"), seat("bo")]);
    /// assert_eq!(Party::Seat(seat("bo")).seats(), [seat("bo")]);
    /// assert!(Party::Plane(Plane).seats().is_empty());
    /// ```
    #[must_use]
    pub fn seats(&self) -> &[Seat] {
        match self {
            Self::Seat(seat) => core::slice::from_ref(seat),
            Self::Selection(selection) => &selection.seats,
            Self::Scope(_) | Self::Plane(_) => &[],
        }
    }
}

/// A set of seats frozen by digest, by the act that names it (§2, §4.7).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Selection {
    /// Each seat, once, in its order.
    pub seats: Vec<Seat>,
    /// The digest the entry records.
    pub digest: Digest,
}

/// What an act is made in beside the seat it is made as: another seat that seat holds, a hold of
/// it by its id, or a grant made to it (§2; §3.2 and §8.1, step 5, name the hold).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capacity {
    /// A seat that the seat acted as holds.
    Seat(Seat),
    /// A hold that the seat acted as holds, by its id.
    Hold(Id),
    /// A grant made to the seat acted as.
    Grant(Id),
}

/// The author of an entry (§1.1): the principal, the seat it acted as and the capacity it
/// named, with the generation of each hold in that chain; or the plane, as itself.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Author {
    /// A principal, acting as a seat it attends.
    Principal {
        /// Who acted.
        principal: Principal,
        /// The seat it acted as, always an agent's.
        seat: Seat,
        /// The capacity it named.
        capacity: Option<Capacity>,
        /// The generation of each hold in the chain: a registration, a binding, a custody.
        chain: Vec<Generation>,
    },
    /// The scope's owner, a principal named when the space is made, acting with no seat (§1.1).
    Owner(Principal),
    /// The plane.
    Plane(Plane),
}

/// The chain of holds an act is made under: a registration and a binding, each live when the act
/// is admitted and again when it passes (§2). The custody of a task the act is on is the task's
/// own, read with the task (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Chain {
    /// The registration of the seat acted as.
    pub registration: Live,
    /// The binding of the seat named as the capacity, where one is.
    pub binding: Option<Live>,
}

/// **attends**: of a principal and a seat, while it holds a live registration of that seat or
/// of a region of its role that covers it (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Attends {
    /// The principal.
    pub principal: Principal,
    /// The seat.
    pub seat: Seat,
}

/// **seam**: where the plane calls the adopter's own systems (§12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Seam {
    /// Authenticates a principal and asserts its attributes.
    Identity,
    /// Says whether a principal may enter a space, and up to which grade it may read.
    Authorization,
    /// Receives entries and refusals with their content left out.
    Audit,
    /// Holds the root signing key, signs checkpoints and certifies short-lived signing keys.
    Signer,
}

/// **runtime**: whatever runs at an agent's seat (§12), known by its principal and the
/// incarnation it holds there (§3.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Runtime {
    /// The principal that attends the seat.
    pub principal: Principal,
    /// The agent's seat.
    pub seat: Seat,
    /// The generation of its registration.
    pub incarnation: Generation,
}
