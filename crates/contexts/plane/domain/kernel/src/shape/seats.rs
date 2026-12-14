// SPDX-License-Identifier: Apache-2.0
//! Seats and holds (§3): roles, seats, the two holds a hold of a seat can be, and what a
//! holder shows outside the ledger.

use alloc::vec::Vec;

use crate::shape::ledger::{Estimate, Generation, Id, Name, Revision, Space, Time};
use crate::shape::parties::{Party, Principal};

/// A role at one point of its scope: an address, `<space>/<role>/<point>` (§3.1). It exists
/// from the moment its role is declared.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Seat {
    /// The space.
    pub space: Space,
    /// The declared role.
    pub role: Name,
    /// The point: a key, a scope with a rulebook, or a point of a footprint.
    pub point: Name,
}

/// A role's declaration, in the fields that have a plain value (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Role {
    /// Its declared name.
    pub name: Name,
    /// The principal that declared it, the scope's owner or a party.
    pub declarer: Principal,
    /// Whether its seats are its keys: an agent (§3.1).
    pub keys: bool,
    /// Who may take it (§3.2).
    pub eligible: Eligible,
    /// The norms a holder has while it holds, by name (§3.2).
    pub carries: Vec<Name>,
    /// How many units the holds that cover one seat may take.
    pub places: Places,
    /// How the regions of its seats match: `match` (§3.1).
    pub matching: Match,
    /// Whether a heartbeat that names a hold breaks its lease, where presence does not:
    /// `keepalive` (§3.2).
    pub keepalive: bool,
    /// What a take meets when no place is free.
    pub on_full: OnFull,
    /// When a take lands.
    pub lands: Lands,
    /// The silence after which a hold lapses, and what breaks it; none for `none`.
    pub lease: Option<Lease>,
    /// The time after which a hold ends, counted from its take.
    pub term: Option<Time>,
    /// How long a place that lapsed stays unavailable.
    pub delay: Option<Time>,
    /// How long a former holder must leave the place open.
    pub cooloff: Option<Time>,
}

/// `eligible`: who may take a role's seats (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Eligible {
    /// Any principal.
    Any,
    /// An agent's default: the principal that declared it, and whom it or the owner offers by
    /// `assign`.
    Declarer,
    /// These principals.
    Principals(Vec<Principal>),
}

/// `places`: the range of units, from the lower end the role needs to the upper end the count
/// never exceeds (§3.1). `any` is the range from 0 with no upper end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Places {
    /// How many units the role needs; below it the seat reads as vacant.
    pub lower: u32,
    /// What the count never exceeds; none for `any`.
    pub upper: Option<u32>,
}

/// `match`: how the regions of a role's seats match (§3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Match {
    /// A region is one seat: `exact`, the default.
    Exact,
    /// By whole segments of a path: `prefix`.
    Prefix,
    /// By an interval of numbered points within an exact type: `interval`.
    Interval,
}

/// `on_full`: what a take meets when no place is free (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OnFull {
    /// The take is refused.
    Refuse,
    /// The take waits at a gate.
    Gate,
}

/// `lands`: when a take lands (§3.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lands {
    /// At once.
    Take,
    /// Only on an offer from the named party.
    Appoint(Party),
    /// At once, with the seat's powers gated until the named ask closes for it.
    Confirm(Id),
    /// Only for the party that a recorded draw names.
    Lot,
}

/// A lease: a silence, and what breaks it (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lease {
    /// The silence after which the hold lapses.
    pub silence: Time,
    /// What breaks the silence.
    pub breaks: Breaks,
}

/// What breaks a lease's silence (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Breaks {
    /// The holder's presence: a registration's heartbeat, or a principal attending the seat.
    Presence,
    /// Work under the hold: an admitted act that names it as its capacity or its custody.
    Work,
}

/// The seats a registration or a binding covers, of one role (§3.1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Region {
    /// One seat.
    Seat(Seat),
    /// Every seat whose point begins with these whole segments.
    Prefix {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
        /// The segments.
        prefix: Name,
    },
    /// Every seat whose point is a number from the first up to and not including the last,
    /// `within` an exact type, as a slot is within a room (§3.1). A seat's point lies in it where
    /// it is the type, a `/`, and the number in decimal with no leading zero.
    Interval {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
        /// The exact type the points are within.
        within: Name,
        /// The first point, included.
        from: u64,
        /// The point it runs up to, not included.
        to: u64,
    },
    /// Every seat of the role.
    All {
        /// The space.
        space: Space,
        /// The role.
        role: Name,
    },
}

impl From<Seat> for Region {
    /// Returns the region of one seat.
    fn from(seat: Seat) -> Self {
        Self::Seat(seat)
    }
}

/// Who holds: a principal holds a registration of an agent's seats, and an agent's seat holds
/// a binding of any other seat (§3.1). Custody of a task is the task's own (§4.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Holder {
    /// A principal: the hold is a registration.
    Principal(Principal),
    /// An agent's seat: the hold is a binding.
    Seat(Seat),
}

/// A hold of a seat: a registration or a binding, in its position (§3.1, §3.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hold {
    /// It is live.
    Live(Live),
    /// It has ended, by its holder's act or by a lapse.
    Ended(Ended),
}

/// A hold that is live (§3.3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Live {
    /// The hold's id.
    pub id: Id,
    /// Its holder.
    pub holder: Holder,
    /// The seats it covers.
    pub region: Region,
    /// The units it takes.
    pub units: u32,
    /// The upper end of its role's `places` in force when it began, none for `any`: whether it
    /// was of one place then, which its token and P1 read (§3.3, rule 3; §11).
    pub limit: Option<u32>,
    /// Its generation; a registration's is its incarnation.
    pub generation: Generation,
    /// What its holder shows, which its take fixed (§3.3, rule 3).
    pub token: Token,
    /// When its take began it.
    pub began: Time,
    /// The revision of the take that began it, by which its end is ordered among the ends that
    /// fall due in one step (§8.2).
    pub taken: Revision,
    /// When its lease's silence was last broken.
    pub renewed: Time,
    /// What it was made for, where it names one: an enactment, a grant or a task.
    pub source: Option<Id>,
}

/// A hold that has ended (§3.3, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ended {
    /// The hold's id.
    pub id: Id,
    /// Its holder when it ended.
    pub holder: Holder,
    /// The seats it covered.
    pub region: Region,
    /// The units it took, which a lapse keeps unavailable for the role's `delay`.
    pub units: u32,
    /// Its last generation.
    pub generation: Generation,
    /// When it ended.
    pub ended: Time,
    /// How it ended.
    pub ending: Ending,
}

/// How a hold ended (§3.2, §3.3, rule 4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ending {
    /// By its holder's `release`.
    Release,
    /// By its holder's `hand`, once the successor took.
    Hand(Holder),
    /// Otherwise than by its holder's own act.
    Lapse(Lapse),
}

/// What made a hold lapse (§3.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lapse {
    /// Its lease's silence ran out.
    Lease,
    /// Its term ran out.
    Term,
    /// A `revoke`, from a party with the power.
    Revoke,
    /// The end of its source.
    Source,
    /// A restore, which advanced the space's generation.
    Restore,
}

/// Work under a hold, as the plane keeps it beside the ledger (§3.2): the hold an admitted act
/// named as its capacity or its custody, when that act came, and when the hold next falls due
/// with it. It is a time, and changes no fact: no entry names the hold for it. The step that
/// keeps it states the hold's whole next due time, its lease's silence counted from the act and
/// capped by its term, and counts as the hold's last move, so that a heartbeat decided before it
/// moves no due time (§3.2, §5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Worked {
    /// The hold.
    pub hold: Id,
    /// When the act came.
    pub at: Time,
    /// When the hold next falls due with it, or none.
    pub due: Option<Time>,
}

/// What a holder shows at a resource (§3.3, rule 3): the space's generation, and the revision
/// of the latest take of one place in its chain; none where the token orders nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Token {
    /// The space's generation.
    pub generation: Generation,
    /// The revision that orders it, or none where its hold was of more places.
    pub revision: Option<Revision>,
}

/// **footprint**: a region of one type of resource, such as the files under a path (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Footprint {
    /// The type of resource, a declared name.
    pub resource: Name,
    /// The region of it.
    pub region: Name,
}

/// **card**: an agent's signed description of itself (§12), in what the plane reads of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Card {
    /// Whether a repeated hand is safe (§8.4, rule 9).
    pub repeat_safe: bool,
    /// Whether its runtimes share state; a pool needs them not to (§3.4).
    pub shared_state: bool,
    /// The wait its door states for a reply (§8.4, rule 2), where it states one.
    pub wait: Option<Time>,
    /// Whether what runs at its door may be woken, and by what (§8.4, §12).
    pub waking: Waking,
    /// The price it states for a wake, the estimate the spend on wakes reads (§6.7): none on
    /// either meter where it states none.
    pub price: Estimate,
}

/// Whether what runs at a registration's door may be woken, as its card says (§8.4, §12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Waking {
    /// It is never woken.
    Not,
    /// It may be woken where a send asks for a wake.
    WhenAsked,
    /// It is woken by each arrival at its seat.
    OnArrival,
}

/// **door**: how the plane reaches a runtime; only a registration has one (§3.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Door {
    /// The registration whose door it is.
    pub registration: Id,
    /// Where it is reached.
    pub address: Name,
    /// What its hands carry: a bell, or the task's content (§8.4, rules 1 and 2).
    pub carries: crate::shape::hand::Carries,
    /// How long a hand waits for a reply, as the door opened with it: its own, else its card's,
    /// else thirty seconds, under the published ceiling (§8.4, rule 2).
    pub wait: Time,
    /// How many hands it has outstanding at once, at most (§8.4, rule 4).
    pub at_once: u32,
}

/// **offer**: what one party makes to another, which moves nothing until it is taken (§3.3,
/// rule 1): whom it is to and what it is of, which is its key. An offer of a seat by `assign` is
/// a fact of its own, which no entry's effects name (§1.1's table), and which a take of that
/// seat by that principal reads where the role's `eligible` names whom its declarer or the owner
/// offers (§3.2); the take moves nothing of it, and nothing in this version ends it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Offer {
    /// Whom it is to.
    pub to: Offeree,
    /// What it is of.
    pub of: Offering,
}

/// Whom an offer is to (§12): closed, a member for each kind of party an offer is made to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Offeree {
    /// A principal, named by an `assign` of a seat (§7).
    Principal(Principal),
}

/// What an offer is of (§12): closed, a member for each kind of thing offered.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Offering {
    /// A seat, which an `assign` offers (§3.2, §7).
    Seat(Seat),
}

/// **taken**: of a task, that its custody was taken (§3.3, rule 1), as the reply, the
/// position, the milestone and the cursor of that name say. It names the task.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Taken(pub Id);

/// **collision**: a take that meets a live hold whose region overlaps its own, on a role with
/// counted places (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Collision {
    /// The region the take would cover.
    pub region: Region,
    /// The live hold it meets.
    pub hold: Id,
}
