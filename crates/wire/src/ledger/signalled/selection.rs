// SPDX-License-Identifier: Apache-2.0
//! A selection: the seats one send is to, in the order it gives them, and its digest; and what a
//! reader sees of the selection a message is to.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ledger::digest;
use crate::{Digest, Error, Natural, Text, expect};

/// The seats one send is to, in the order the send gives them: a selection (§4.7).
///
/// Its digest is SHA-256 of its hashed form, the list under the one key `selection`, so that the
/// same seats in another order are another selection, and no act's or content's digest is a
/// selection's. The kernel compares it and never makes it: the entry of the send records it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Selection, Text};
///
/// let seats = |words: &[&str]| words.iter().map(|word| Text::new(word)).collect::<Result<Vec<_>, _>>();
/// let selection = Selection::new(seats(&["agent/bo", "agent/ana"])?);
/// assert_eq!(selection.hashed()?, r#"{"selection":["agent/bo","agent/ana"]}"#);
/// assert_ne!(selection.digest()?, Selection::new(seats(&["agent/ana", "agent/bo"])?).digest()?);
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection(Vec<Text>);

/// A selection's hashed form, before it is written: the list under its one key.
#[derive(Serialize)]
struct Wrapped<'a> {
    /// The seats, in their order.
    selection: &'a [Text],
}

impl Selection {
    /// Returns the selection of `seats`, in their order.
    #[must_use]
    pub const fn new(seats: Vec<Text>) -> Self {
        Self(seats)
    }

    /// Returns its seats, in their order.
    #[must_use]
    pub fn seats(&self) -> &[Text] {
        &self.0
    }

    /// Returns its hashed form: `{"selection":` and the list of its seats, in their order and in
    /// the form of RFC 8785, then `}`.
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where the form cannot be written, which a list of texts never meets.
    pub fn hashed(&self) -> Result<String, Error> {
        digest::hashed(&Wrapped { selection: &self.0 })
    }

    /// Returns its digest, which a send's entry records and the kernel compares (§4.7).
    ///
    /// # Errors
    ///
    /// [`Error::NotHashable`] where its hashed form cannot be written, as [`Selection::hashed`].
    pub fn digest(&self) -> Result<Digest<Self>, Error> {
        self.hashed().map(|hashed| Digest::of(&hashed))
    }
}

/// What a reader sees of the selection a message is to: its digest, how many seats it holds, and,
/// on a read of the message itself, each seat in its order (§4.7; §13, the read `{message}`).
///
/// A turn that shows the message gives its digest and count alone, so that a message to a
/// thousand seats does not put the thousand in front of each.
///
/// # Examples
///
/// ```
/// use munus_wire::{Digest, Natural, SelectionSeen, Text};
///
/// let digest = Digest::new("sha256:0000000000000000000000000000000000000000000000000000000000000000")?;
/// let mut seen = SelectionSeen::new(digest, Natural::from(2));
/// assert_eq!(seen.to, None);
/// seen.to = Some(vec![Text::new("agent/bo")?, Text::new("agent/ana")?]);
/// let line = serde_json::to_string(&seen)?;
/// assert!(line.ends_with(r#""count":"2","to":["agent/bo","agent/ana"]}"#));
/// assert_eq!(serde_json::from_str::<SelectionSeen>(&line)?, seen);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct SelectionSeen {
    /// The selection's digest, which the entry of the send records (§4.7).
    pub digest: Digest<Selection>,
    /// How many seats it holds.
    pub count: Natural,
    /// Each seat it holds, in the send's order, where the reader reads the message itself; absent in a turn that shows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Vec<Text>")]
    pub to: Option<Vec<Text>>,
}

/// How a selection seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "SelectionSeen")]
struct SelectionSeenFields {
    /// The digest.
    digest: Digest<Selection>,
    /// How many seats it holds.
    count: Natural,
    /// Each seat, where a read gives them.
    #[serde(default, deserialize_with = "expect::present")]
    to: Option<Vec<Text>>,
}

expect::own_object!(SelectionSeen, fields SelectionSeenFields, "a selection seen, which is a JSON object");

impl SelectionSeen {
    /// Returns what is seen of the selection of digest `digest`, which holds `count` seats, and
    /// not its seats; a read of the message sets `to`.
    #[must_use]
    pub const fn new(digest: Digest<Selection>, count: Natural) -> Self {
        Self {
            digest,
            count,
            to: None,
        }
    }
}
