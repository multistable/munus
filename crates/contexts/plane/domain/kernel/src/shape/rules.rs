// SPDX-License-Identifier: Apache-2.0
//! Rules (§6): scopes and their rulebooks, norms, layers and epochs, clauses, and the parties
//! that witness and judge.

use alloc::vec::Vec;

use crate::shape::ledger::{Generation, Id, Measure, Name, Space, Time};
use crate::shape::machine::Grade;
use crate::shape::parties::{Party, Principal};
use crate::shape::seats::Holder;

/// A scope with a rulebook (§6.1). Scopes nest.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// The installation.
    Installation(Installation),
    /// A space.
    Space(Space),
    /// A compartment of a space.
    Compartment(Compartment),
    /// An enactment of a protocol.
    Enactment(Enactment),
}

/// **installation**: one deployment of the plane (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Installation(pub Name);

/// **compartment**: a named scope inside a space (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Compartment {
    /// The space it is inside.
    pub space: Space,
    /// Its name.
    pub name: Name,
}

/// **enactment**: one run of a protocol under one key (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Enactment {
    /// The space it runs in.
    pub space: Space,
    /// The protocol.
    pub protocol: Name,
    /// The key.
    pub key: Name,
}

/// **protocol**: a named bundle of norms with roles as its parameters, declared as data
/// (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Protocol {
    /// Its declared name.
    pub name: Name,
    /// The roles that are its parameters.
    pub roles: Vec<Name>,
}

/// **rulebook**: everything declared for one scope, at every layer (§12), at its epoch.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Rulebook {
    /// The scope.
    pub scope: Scope,
    /// The epoch in force.
    pub epoch: Epoch,
}

/// **owner**: the holder of a scope's `owner` seat (§12); the installation's is its
/// operator.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Owner {
    /// The scope.
    pub scope: Scope,
    /// Who holds its `owner` seat.
    pub holder: Holder,
}

/// A layer of rules, defined by who writes it (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    /// This specification, which ships with the plane.
    Grammar,
    /// What the owner of a scope writes for it.
    Charter,
    /// What a group adopts for its own members.
    Conventions,
    /// What a party makes for itself.
    Commitments,
}

/// A norm's modal (§6.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Modal {
    /// `must`.
    Must,
    /// `must_not`.
    MustNot,
    /// `may`.
    May,
    /// `can`: a power.
    Can,
}

/// One epoch of a scope's rulebook, which every change to a rule starts (§6.1, law 3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Epoch {
    /// The scope.
    pub scope: Scope,
    /// Its number in the scope.
    pub number: Generation,
}

/// A clause: a rule declared at a layer, with its rollout state, what it reads of an act it may
/// match and what it does to one it does match (§5, §6.1, §6.2, §6.5).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clause {
    /// Its declared name.
    pub name: Name,
    /// The scope it is declared for.
    pub scope: Scope,
    /// Its layer.
    pub layer: Layer,
    /// Its modal.
    pub modal: Modal,
    /// Its rollout state in the scope.
    pub rollout: RolloutState,
    /// What it reads of an act it may match.
    pub reads: Reads,
    /// What it does to an act it matches, at admission (§6.2).
    pub effect: Effect,
}

/// What a clause reads of an act it may match (§6.2). Closed: the conditions on fields, a claim
/// of no turn and a count kept for each task join with the pieces that read them.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reads {
    /// Nothing: it matches every act it is asked for, as a rule that gates every send of a scope
    /// does.
    Nothing,
    /// A line on the measure its name names.
    Line(Line),
}

/// The attribute of identity that a scope's charter names, as a declared name, for its guards
/// to count by: where it names one, the rate, the burst and the shares count a principal together
/// with the value the identity seam asserts for an act (§6.7). It is named once, and a `rule` of
/// `count_by` that names none clears it; it is for the guards alone, never eligibility,
/// `distinct_from` or `revoke` (§10).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Attribute {
    /// The scope whose charter names it.
    pub scope: Scope,
    /// The attribute's declared name; none once a `count_by` that names none cleared it.
    pub name: Option<Name>,
}

/// **line**: a threshold on a measure (§6.2), by its bound.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Line {
    /// Where an act is past it.
    pub bound: Bound,
}

/// A line's bound, by the shape of its value (§6.7). Closed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bound {
    /// A count: how deep, how many, how often.
    Count(u32),
    /// A count over a rolling window of a length.
    PerWindow {
        /// The count.
        count: u32,
        /// The window's length.
        window: Time,
    },
    /// A length of time: the window a count reads back over, or a length that ends something
    /// when the clock reads it.
    Length(Time),
    /// A share of a cap.
    Share(Share),
}

/// A share of a whole, held exactly as a reduced fraction: `parts` of `of`, `of` never 0 and
/// `parts` never more than `of` (§6.7). Two shares are equal when their reduced forms are, so 1 of 2
/// equals 50 of 100.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Share {
    /// Its parts of the whole, in the reduced form.
    parts: u64,
    /// The whole, in the reduced form.
    of: u64,
}

/// The most digits a share's decimal spelling may have after its point: ten to that many is
/// below `u64::MAX`, so the whole it is read as fits.
pub const SHARE_DIGITS: u32 = 19;

impl Share {
    /// Returns `parts` of `of`, reduced; none where `of` is 0 or `parts` is more than `of`.
    #[must_use]
    pub const fn new(parts: u64, of: u64) -> Option<Self> {
        if of == 0 || parts > of {
            return None;
        }
        let common = gcd(parts, of);
        Some(Self {
            parts: parts / common,
            of: of / common,
        })
    }

    /// Returns the share a decimal spelling states: digits, then a point and at most
    /// [`SHARE_DIGITS`] digits, or a plain integer; none for any other text and for a value past
    /// 1. It is read exactly: its digits are the parts, of ten to the number after the point.
    #[must_use]
    pub fn decimal(text: &str) -> Option<Self> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if whole.is_empty() || !digits(whole) || !digits(fraction) {
            return None;
        }
        if text.contains('.') && fraction.is_empty() {
            return None;
        }
        let places = u32::try_from(fraction.len()).ok()?;
        if places > SHARE_DIGITS {
            return None;
        }
        let of = 10_u64.checked_pow(places)?;
        let whole: u64 = whole.parse().ok()?;
        let fraction: u64 = if fraction.is_empty() {
            0
        } else {
            fraction.parse().ok()?
        };
        let parts = u128::from(whole)
            .checked_mul(u128::from(of))?
            .checked_add(u128::from(fraction))?;
        Self::new(u64::try_from(parts).ok()?, of)
    }

    /// Returns its parts, in the reduced form.
    #[must_use]
    pub const fn parts(self) -> u64 {
        self.parts
    }

    /// Returns the whole, in the reduced form.
    #[must_use]
    pub const fn of(self) -> u64 {
        self.of
    }

    /// Returns whether `count` is more than this share of `cap`: whether `count` × `of` is more
    /// than `cap` × `parts`, each product made exactly in `u128`, where two `u64`s always fit.
    #[must_use]
    pub const fn passed_by(self, count: u64, cap: u64) -> bool {
        (count as u128) * (self.of as u128) > (cap as u128) * (self.parts as u128)
    }
}

/// Returns the greatest common divisor of `a` and `b`, `b` where `a` is 0.
const fn gcd(mut a: u64, mut b: u64) -> u64 {
    while a != 0 {
        let rest = b % a;
        b = a;
        a = rest;
    }
    b
}

/// What a clause does to an act it matches, at admission (§6.2). Closed: `log` joins with the first
/// clause whose effect it is, and a line by the clock has a reaction instead (§8.2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Effect {
    /// The act is refused.
    Refuse,
    /// The act, or the task it opens, waits.
    Gate(Gate),
}

/// What a clause makes an act it matches wait for (§4.5, §5, §6.1). Closed.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gate {
    /// An approval by any one of the witnesses the clause names, in the order of their names; none
    /// where it names none, and the scope's owner stands in.
    Approval(Vec<Principal>),
    /// Room under a cap and its principal's share there: the task waits at its address (§4.5).
    Cap,
}

/// A clause's rollout state: whether it is off, or in `log`, `warn`, `freeze` or `enforce`,
/// for each scope (§6.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RolloutState {
    /// Declared, and does nothing.
    Off,
    /// A breach is recorded for the rule's author, and nothing is stopped.
    Log,
    /// `log`, with the actor also told.
    Warn,
    /// The breaches that exist when it begins are a baseline, and only a new one is refused.
    Freeze,
    /// Enforced.
    Enforce,
}

/// **power**: a norm whose modal is `can` (§12), by its clause.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Power {
    /// The clause.
    pub norm: Name,
}

/// **grant**: a power or a read grade that one party passes on to a named party (§12). It
/// only narrows, and it ends with its source (§2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grant {
    /// A power passed on.
    Power {
        /// Who grants it.
        by: Party,
        /// The party named.
        to: Party,
        /// The power.
        power: Power,
        /// Its source.
        source: Id,
    },
    /// A read grade passed on.
    Grade {
        /// Who grants it.
        by: Party,
        /// The party named.
        to: Party,
        /// The grade.
        grade: Grade,
        /// Its source.
        source: Id,
    },
}

/// **objective**: a rule about an outcome over a window, with a measure and a consequence
/// declared in advance (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Objective {
    /// Its declared name.
    pub name: Name,
    /// The measure.
    pub measure: Measure,
    /// The window.
    pub window: Time,
    /// What follows a miss.
    pub consequence: Consequence,
}

/// **consequence**: what a rule declared in advance to follow a missed duty or objective
/// (§6.2). It falls on a scope.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Consequence {
    /// The scope it falls on.
    pub scope: Scope,
    /// The clause that narrows what is admitted there.
    pub clause: Name,
}

/// **witness**: a party whose record of an outcome is authoritative, under a power to
/// witness that kind (§12).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Witness {
    /// The party.
    pub party: Party,
    /// The kind of record it has the power to witness.
    pub kind: Name,
}

/// **judge**: a witness whose record states a belief (§6.4). The plane is never one.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Judge(pub Witness);
