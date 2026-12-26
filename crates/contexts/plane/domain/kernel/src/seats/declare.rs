// SPDX-License-Identifier: Apache-2.0
//! One declaration (§3.2): a role as its `rule` states it, and the defaults where it states
//! none, and the role a register declares. Every role is declared or amended here, by a `rule` or
//! by a register that declares a role of its principal's own, and none under the name of the scope's
//! built-in role, `owner` (§6.1).

use alloc::vec::Vec;

use crate::shape::ledger::{Name, Time};
use crate::shape::parties::Principal;
use crate::shape::seats::{Eligible, Lands, Lease, Match, OnFull, Places, Role};

/// What a `rule` that declares a role states of it (§3.2): each field it names, and none for
/// a field it leaves to its default.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Declaration {
    /// Whether its seats are its keys, as `scope: key` says: an agent (§3.1); none where it
    /// names no scope, which keeps a declared role's as it was.
    pub keys: Option<bool>,
    /// Who may take it.
    pub eligible: Option<Eligible>,
    /// How many units the holds that cover one seat may take.
    pub places: Option<Places>,
    /// The norms a holder has while it holds.
    pub carries: Vec<Name>,
    /// The silence after which a hold lapses, and what breaks it.
    pub lease: Option<Lease>,
    /// The time after which a hold ends, counted from its take.
    pub term: Option<Time>,
    /// How long a place that lapsed stays unavailable.
    pub delay: Option<Time>,
    /// How the regions of its seats match.
    pub matching: Option<Match>,
    /// Whether a heartbeat that names a hold breaks its lease.
    pub keepalive: Option<bool>,
}

/// `places` where a role states none: a single place, the range from 1 to 1 (§3.1, §3.2).
pub const ONE_PLACE: Places = Places {
    lower: 1,
    upper: Some(1),
};

/// The name of a scope's one built-in role, `owner` (§6.1), whose seat is filled by appointment and
/// never taken (§3.2): no role is declared, amended, offered or taken under it, so that no
/// principal takes the owner's seat and reads what is served to it.
pub const OWNER: &str = "owner";

/// Why a role is not declared, by the code of §8.1's table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Refused {
    /// `built_in`: a role named as the scope's built-in role, [`OWNER`].
    BuiltIn,
}

impl Refused {
    /// Returns the code a refusal carries (§8.1).
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Self::BuiltIn => "built_in",
        }
    }
}

/// Holds that a role named `name` may be declared, amended, offered or taken: it is not the scope's
/// built-in role, [`OWNER`] (§6.1). A role of that name that a ledger already holds is neither
/// amended, offered nor taken, and a hold of it stays until it ends.
///
/// # Errors
///
/// [`Refused::BuiltIn`] for `owner`.
pub fn declarable(name: &Name) -> Result<(), Refused> {
    if name.0 == OWNER {
        Err(Refused::BuiltIn)
    } else {
        Ok(())
    }
}

/// Returns the role `name` that `declaration` declares, by `declarer`, with the defaults of
/// §3.2 for each field it leaves out: one place; for an agent, eligible to its declarer and to
/// whom it or the owner offers, and else to any principal; a take that lands at once; and a
/// take refused when no place is free.
///
/// # Errors
///
/// As [`declarable`], for `name`.
pub fn role(name: Name, declaration: &Declaration, declarer: Principal) -> Result<Role, Refused> {
    declarable(&name)?;
    let keys = declaration.keys.unwrap_or(false);
    let eligible = declaration.eligible.clone().unwrap_or(if keys {
        Eligible::Declarer
    } else {
        Eligible::Any
    });
    Ok(Role {
        name,
        declarer,
        keys,
        eligible,
        carries: declaration.carries.clone(),
        places: declaration.places.unwrap_or(ONE_PLACE),
        matching: declaration.matching.unwrap_or(Match::Exact),
        keepalive: declaration.keepalive.unwrap_or(true),
        on_full: OnFull::Refuse,
        lands: Lands::Take,
        lease: declaration.lease,
        term: declaration.term,
        delay: declaration.delay,
        cooloff: None,
    })
}

/// Returns the role `name` that a principal's `register` declares, by `declarer`, its principal, as
/// its own: an agent, with the defaults of §3.2 (§3.2, the last paragraph).
///
/// # Errors
///
/// As [`declarable`], for `name`.
pub fn by_register(name: Name, declarer: Principal) -> Result<Role, Refused> {
    let agent = Declaration {
        keys: Some(true),
        ..Declaration::default()
    };
    role(name, &agent, declarer)
}

/// Returns `role` changed by what `declaration` states of it, each field it leaves out kept
/// (§3.3, a change to a role revokes nobody).
///
/// # Errors
///
/// As [`declarable`], for the role's name.
pub fn amended(role: &Role, declaration: &Declaration) -> Result<Role, Refused> {
    declarable(&role.name)?;
    let mut changed = role.clone();
    if let Some(keys) = declaration.keys {
        changed.keys = keys;
    }
    if let Some(eligible) = &declaration.eligible {
        changed.eligible = eligible.clone();
    }
    if let Some(places) = declaration.places {
        changed.places = places;
    }
    if let Some(matching) = declaration.matching {
        changed.matching = matching;
    }
    if let Some(keepalive) = declaration.keepalive {
        changed.keepalive = keepalive;
    }
    if declaration.lease.is_some() {
        changed.lease = declaration.lease;
    }
    if declaration.term.is_some() {
        changed.term = declaration.term;
    }
    if declaration.delay.is_some() {
        changed.delay = declaration.delay;
    }
    if !declaration.carries.is_empty() {
        changed.carries.clone_from(&declaration.carries);
    }
    Ok(changed)
}
