// SPDX-License-Identifier: Apache-2.0
//! What a `rule` changes (§6.1, §7), one case for each change the kernel takes.

use alloc::vec::Vec;

use crate::seats::declare::Declaration;
use crate::shape::ledger::Name;
use crate::shape::rules::Line;

/// The word a `rule` that names the attribute the guards count by states first, which its entry
/// records (§10's table of entry forms).
pub const COUNT_BY: &str = "count_by";

/// What a `rule` changes; closed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rule {
    /// It declares a role (§3.2).
    Role {
        /// The role's declared name.
        name: Name,
        /// What it states of the role.
        declaration: Declaration,
    },
    /// It sets lines of §6.7 to other values (§6.7: "the owner ... sets another value"), in the
    /// order it names them.
    Limit {
        /// Each line it names, in the order named.
        lines: Vec<Limited>,
    },
    /// It names the attribute of identity the guards count by, or names none and clears it
    /// (§6.7, §10).
    CountBy {
        /// The attribute's declared name; none to clear it.
        attribute: Option<Name>,
    },
}

/// One line a limit names, by its name in §6.7: the line it sets, or a name the edge read no line
/// for, since §6.7 names no line so; the kernel refuses that name `undeclared` (§8.1). Names, not
/// the kernel's guards, so that a name the text does not hold can reach the refusal it is owed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Limited {
    /// A line named and set to `line`.
    Line {
        /// The line's name in §6.7.
        name: Name,
        /// The line, at its bound.
        line: Line,
    },
    /// A name the edge read no line for.
    Unread(Name),
}

impl Limited {
    /// Returns the name it names.
    #[must_use]
    pub const fn name(&self) -> &Name {
        match self {
            Self::Line { name, line: _ } | Self::Unread(name) => name,
        }
    }
}
