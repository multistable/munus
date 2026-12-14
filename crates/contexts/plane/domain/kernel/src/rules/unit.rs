// SPDX-License-Identifier: Apache-2.0
//! The unit an act is counted as by the guards that count what one principal sends, the rate and
//! the burst, and by the shares of the caps on open tasks (§6.7): its principal; or, where the
//! charter names an attribute of identity (§10), the principal together with the value the
//! identity seam asserts for the act. Each value asserted for one principal is counted on its own,
//! two principals for which the seam asserts the same value are still counted apart, and a
//! principal for which it asserts no value, an empty one included, counts as itself.
//!
//! A task counts, until it ends, as the act that opened it was counted (§6.7): its stamp keeps the
//! value it was counted with (`Stamp::asserted`), so that a charter that names another attribute
//! later, or none, moves no count; and so does a gated act's, which its pass counts it with.

use alloc::string::String;

use crate::acts::Made;
use crate::shape::ask::{Round, Stop, kind};
use crate::shape::ledger::{Grouped, Name};
use crate::shape::parties::{Attributes, Author, Principal};
use crate::shape::rules::Scope;
use crate::shape::task::Stamp;

/// The unit an act, or what it opened, is counted as (§6.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Unit<'a> {
    /// The principal that made it.
    pub principal: &'a Principal,
    /// The value the identity seam asserted for the act, of the attribute the charter named; none
    /// where it counts as its principal alone. Never empty.
    pub asserted: Option<&'a str>,
}

impl<'a> Unit<'a> {
    /// Returns the unit an act by `principal` is counted as, the seam asserting `attributes` for
    /// it, where the charter names `attribute`, or none: the principal together with the value of
    /// that attribute, where one that is not empty is asserted; else the principal alone.
    #[must_use]
    pub fn of(
        principal: &'a Principal,
        attributes: &'a Attributes,
        attribute: Option<&Name>,
    ) -> Self {
        let asserted = attribute
            .and_then(|named| attributes.get(named))
            .map(String::as_str)
            .filter(|value| !value.is_empty());
        Self {
            principal,
            asserted,
        }
    }

    /// Returns the unit what `author` opened, stamped `stamp`, counts as: the principal it was
    /// made by, with the value its stamp keeps; none where its author is no principal.
    #[must_use]
    pub fn stamped(author: &'a Author, stamp: &'a Stamp) -> Option<Self> {
        crate::parties::principal(author).map(|principal| Self {
            principal,
            asserted: stamp.asserted.as_deref(),
        })
    }

    /// Returns the group the unit counts in, beside whatever else a guard groups by: its
    /// principal, or its principal together with the value asserted (§6.7).
    #[must_use]
    pub fn group(&self) -> Grouped {
        match self.asserted {
            Some(value) => Grouped::Asserted {
                principal: self.principal.clone(),
                value: value.into(),
            },
            None => Grouped::Principal(self.principal.clone()),
        }
    }

    /// Returns `stamp` keeping the value the unit was counted with, which what it opens counts
    /// with until it ends.
    #[must_use]
    pub fn stamp(&self, stamp: Stamp) -> Stamp {
        Stamp {
            asserted: self.asserted.map(String::from),
            ..stamp
        }
    }
}

/// Names the reads the unit of `made`, by `principal`, needs, and returns it where they are known:
/// the attribute its space's charter names, and the attributes the seam asserted for it, answered
/// with its principal.
pub fn read<'p, 'a: 'p>(
    made: &Made,
    principal: &'p Principal,
    round: &mut Round<'a>,
) -> Option<Unit<'p>> {
    let attribute = round.read::<kind::Attribute>(Scope::Space(made.space.clone()));
    let (_, attributes) = round.read::<kind::Principal>(made.credential.clone())?;
    Some(Unit::of(principal, attributes, attribute?.as_ref()))
}

/// Returns the unit `made`, by `principal`, is counted as (§6.7), as [`read`] names it.
///
/// # Errors
///
/// [`Stop::Ask`] where the attributes asserted, or the attribute the charter names, are not known.
pub fn need<'p, 'a: 'p>(
    made: &Made,
    principal: &'p Principal,
    round: &mut Round<'a>,
) -> Result<Unit<'p>, Stop> {
    read(made, principal, round).ok_or(Stop::Ask)
}
