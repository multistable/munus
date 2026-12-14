// SPDX-License-Identifier: Apache-2.0
//! Why a start's charter did not stand ([`Uncharted`]), and its refusal, `charter_refused`.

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
