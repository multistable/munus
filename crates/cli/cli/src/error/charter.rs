// SPDX-License-Identifier: Apache-2.0
//! Why a start's charter did not stand, a role ([`Uncharted`]) or a line ([`Unlimited`]), and
//! its refusal, `charter_refused` or `limit_refused`.

use std::fmt;

use wire::{Refusal, Text};

/// A role that the start's `charter.roles` declares, which could not be made to stand as the
/// charter says, and what kept it from standing, in words that name no content.
///
/// # Examples
///
/// ```
/// use munus_cli::{Error, Uncharted};
///
/// let uncharted = Uncharted { role: "agent".to_owned(), cause: "the plane refused its `rule`: `built_in`".to_owned() };
/// let refusal = Error::Charter(uncharted).refusal().ok_or("a refusal")?;
/// assert_eq!(refusal.reason(), &wire::Open::Known(wire::Reason::CharterRefused));
/// assert_eq!(refusal.details()["role"], "agent");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uncharted {
    /// The role.
    pub role: String,
    /// What kept it from standing.
    pub cause: String,
}

impl fmt::Display for Uncharted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the role `{}` of `charter.roles` could not be made to stand as the charter says, so nothing was served: {}; change the role in the settings to one the store's role can become, or start on a store that never declared it",
            self.role, self.cause
        )
    }
}

impl Uncharted {
    /// Returns its refusal, `charter_refused`, naming the role and what kept it from standing.
    pub(super) fn refusal(&self) -> Option<Refusal> {
        Some(Refusal::charter_refused(
            &Text::new(&self.role).ok()?,
            &Text::new(&self.cause).ok()?,
        ))
    }
}

/// A line of §6.7 that the start's `charter.limits` sets, which could not be made to stand as the
/// charter says, and what kept it from standing, in words.
///
/// # Examples
///
/// ```
/// use munus_cli::{Error, Unlimited};
///
/// let unlimited = Unlimited { line: "rate".to_owned(), cause: "undeclared".to_owned() };
/// let refusal = Error::Limit(unlimited).refusal().ok_or("a refusal")?;
/// assert_eq!(refusal.reason(), &wire::Open::Known(wire::Reason::LimitRefused));
/// assert_eq!(refusal.details()["line"], "rate");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlimited {
    /// The line.
    pub line: String,
    /// What kept it from standing.
    pub cause: String,
}

impl fmt::Display for Unlimited {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the line `{}` of `charter.limits` could not be made to stand as the charter says, so nothing was served: {}; change the line in the settings to one `munus config check` takes, or remove it",
            self.line, self.cause
        )
    }
}

impl Unlimited {
    /// Returns its refusal, `limit_refused`, naming the line and what kept it from standing.
    pub(super) fn refusal(&self) -> Option<Refusal> {
        Some(Refusal::limit_refused(
            &Text::new(&self.line).ok()?,
            &Text::new(&self.cause).ok()?,
        ))
    }
}
