// SPDX-License-Identifier: Apache-2.0
//! What the log says of a start's charter: a role or a line of §6.7 that a `rule` of the start
//! made stand, `charter.applied`, and what that `rule` did.

/// A role of the start's charter that its `rule` made stand, as `charter.applied` says it: the
/// role, whether it was declared or amended, and the id of its `rule`, which carries the charter's
/// digest and the revision the start read.
///
/// # Examples
///
/// ```
/// use munus_cli::serve::{Applied, Change, Event};
///
/// let id = format!("charter:{}:agent:4", "0".repeat(64));
/// let applied = Applied { role: "agent".to_owned(), change: Change::Amended, id };
/// assert_eq!(Event::CharterApplied(applied).value()["change"], "amended");
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied {
    /// The role.
    pub role: String,
    /// Whether the store lacked it or held it otherwise.
    pub change: Change,
    /// The id of its `rule`.
    pub id: String,
}

/// What a start's `rule` did to a role of its charter.
///
/// # Examples
///
/// ```
/// assert_eq!(munus_cli::serve::Change::Declared.name(), "declared");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// The store held no role of its name, and the `rule` declared it.
    Declared,
    /// The store held it otherwise than the charter says, and the `rule` amended it.
    Amended,
}

impl Change {
    /// Returns the change's name, as `charter.applied` says it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Declared => "declared",
            Self::Amended => "amended",
        }
    }
}
