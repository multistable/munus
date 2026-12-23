// SPDX-License-Identifier: Apache-2.0
//! A store and its anchor that a start finds out of step: an anchor older than its store, refused
//! `anchor_behind`, or a store older than its anchor's era, refused `era_behind`; either way the
//! start writes nothing and does not serve.

use std::fmt;

use wire::{Refusal, Text};

/// A store and its anchor that a start finds out of step, with what each holds.
///
/// # Examples
///
/// ```
/// use munus_cli::Behind;
///
/// let behind = Behind::Era { store: 1, anchor: 2 };
/// assert!(behind.to_string().contains("the era 1"));
/// let refusal = behind.refusal()?;
/// assert_eq!(refusal.reason(), &wire::Open::Known(wire::Reason::EraBehind));
/// # Ok::<(), wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Behind {
    /// The store's head is past what its anchor holds.
    Anchor {
        /// The space.
        space: String,
        /// The space's head in the store: its generation and its revision.
        head: (u64, u64),
        /// What the anchor holds of the space: its generation and its highest revision issued.
        anchor: (u64, u64),
    },
    /// The store is at an era before its anchor's.
    Era {
        /// The store's era.
        store: u64,
        /// The anchor's era.
        anchor: u64,
    },
}

impl fmt::Display for Behind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Anchor {
                space,
                head,
                anchor,
            } => write!(
                formatter,
                "the space `{space}` stands at revision {} of generation {} in the store, past what its anchor holds, revision {} issued of generation {}: the anchor is older than the store; put back the anchor that stood beside this store when it last served, and start again",
                head.1, head.0, anchor.1, anchor.0
            ),
            Self::Era { store, anchor } => write!(
                formatter,
                "the store is at the era {store}, before its anchor's, {anchor}: a copy taken before the last restore was put back by hand, or the anchor is not this store's own; put back the store that stood beside this anchor when it last served, or this store's own anchor, and start again"
            ),
        }
    }
}

impl Behind {
    /// Returns its refusal: `anchor_behind`, naming the space, the store's head and what the
    /// anchor holds; or `era_behind`, naming both eras.
    ///
    /// # Errors
    ///
    /// Never in practice: each text it gives is a space's name or a number, which the wire takes.
    pub fn refusal(&self) -> Result<Refusal, wire::Error> {
        let number = |number: u64| Text::new(&number.to_string());
        Ok(match self {
            Self::Anchor {
                space,
                head,
                anchor,
            } => Refusal::anchor_behind(
                &Text::new(space)?,
                (&number(head.0)?, &number(head.1)?),
                (&number(anchor.0)?, &number(anchor.1)?),
            ),
            Self::Era { store, anchor } => Refusal::era_behind(&number(*store)?, &number(*anchor)?),
        })
    }
}
