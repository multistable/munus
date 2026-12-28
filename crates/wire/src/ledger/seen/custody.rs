// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a custody a task has had: the seat that held it, its milestones, and how and when it ended (§4.5).

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::{Natural, Open, Text, expect};

/// What a reader sees of one custody a task has had: the seat that held it, when it was handed, taken and shown under it, and how and when it ended (§4.5; §13, the read `{task}`).
///
/// Each optional field is absent where the custody has none of what it names:
/// `handed_at` where the task was taken by an act and not by a door's reply,
/// `shown_at` where no pull under it fetched the task, and `ended` and
/// `ended_at` while it lasts.
///
/// # Examples
///
/// ```
/// use munus_wire::{CustodyEnd, CustodySeen, Open};
///
/// let line = r#"{"seat":"coder/bo","handed_at":"97","taken_at":"100","ended":"taken_back","ended_at":"86500"}"#;
/// let seen: CustodySeen = serde_json::from_str(line)?;
/// assert_eq!(seen.ended, Some(Open::Known(CustodyEnd::TakenBack)));
/// assert!(seen.shown_at.is_none());
/// assert_eq!(serde_json::to_string(&seen)?, line);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct CustodySeen {
    /// The seat that held it.
    pub seat: Text,
    /// When the plane recorded the hand its take answered, in seconds of the ledger's time, where a door's reply took it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub handed_at: Option<Natural>,
    /// When it was taken, in seconds of the ledger's time.
    pub taken_at: Natural,
    /// When it was first shown, in seconds of the ledger's time: when the first pull under it that fetched the task was made, or, if later, when the latest entry that pull had seen was made. For a pull that an earlier release kept, which has no time of its own, the later of when its turn opened and when the latest entry it had seen was made. An earlier release did not keep a pull made again in a turn that had pulled the task before: where that was the first, this is by the first pull kept, or absent. It may be later than `ended_at`: assume no order between the two.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub shown_at: Option<Natural>,
    /// How it ended, where it has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Open<CustodyEnd>")]
    pub ended: Option<Open<CustodyEnd>>,
    /// When it ended, in seconds of the ledger's time, where it has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Natural")]
    pub ended_at: Option<Natural>,
}

/// How a custody seen's fields are read.
#[derive(Deserialize)]
#[serde(remote = "CustodySeen")]
struct CustodySeenFields {
    /// The seat that held it.
    seat: Text,
    /// When its hand was recorded, where a door's reply took it.
    #[serde(default, deserialize_with = "expect::present")]
    handed_at: Option<Natural>,
    /// When it was taken.
    taken_at: Natural,
    /// When it was first shown, where it was.
    #[serde(default, deserialize_with = "expect::present")]
    shown_at: Option<Natural>,
    /// How it ended, where it has ended.
    #[serde(default, deserialize_with = "expect::present")]
    ended: Option<Open<CustodyEnd>>,
    /// When it ended, where it has ended.
    #[serde(default, deserialize_with = "expect::present")]
    ended_at: Option<Natural>,
}

expect::own_object!(CustodySeen, fields CustodySeenFields, "a custody seen, which is a JSON object");

impl CustodySeen {
    /// Returns what is seen of a custody of `seat` taken at `taken_at` that lasts, and nothing more of it; a caller sets each optional field it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{CustodySeen, Natural, Text};
    ///
    /// let seen = CustodySeen::new(Text::new("coder/bo")?, Natural::from(100));
    /// assert_eq!(serde_json::to_string(&seen).unwrap(), r#"{"seat":"coder/bo","taken_at":"100"}"#);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(seat: Text, taken_at: Natural) -> Self {
        Self {
            seat,
            handed_at: None,
            taken_at,
            shown_at: None,
            ended: None,
            ended_at: None,
        }
    }
}

/// How a custody ended (§4.4, §4.5; §13, the read `{task}`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::CustodyEnd::TakenBack)?, r#""taken_back""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CustodyEnd {
    /// Its custodian's `release` gave the task back.
    Released,
    /// A successor took it by `transfer`.
    Transferred,
    /// The hold it was taken under ended, or a `revoke` returned it.
    Returned,
    /// The plane took it back.
    TakenBack,
    /// The task ended.
    Ended,
}

impl<'de> Deserialize<'de> for Open<CustodyEnd> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}
