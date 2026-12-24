// SPDX-License-Identifier: Apache-2.0
//! The sums that what a reader sees names, each closed in code and open on the wire: a task's position, its ending and the detail of how it ended (§4.5), and the word under which a thing is served to a seat's head (§4.6).
//!
//! Each member is spelt as a [`Name`](crate::Name) is: a word of the
//! specification that holds a space or a hyphen travels with `_` in its
//! place, such as `set_aside` and `judged_gate`. A later version may add a
//! member, so a crate other than this one matches each sum with a wildcard
//! arm, and finds every member in `ALL`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A task's position, a view of where it stands (§4.5; §13, the read `{task}` `position`).
///
/// # Examples
///
/// ```
/// use munus_wire::{Open, Position};
///
/// assert_eq!(serde_json::to_string(&Position::SetAside)?, r#""set_aside""#);
/// let read: Open<Position> = serde_json::from_str(r#""input_required""#)?;
/// assert_eq!(read, Open::Known(Position::InputRequired));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Position {
    /// It waits at a cap of its address (§6.7).
    Gated,
    /// The plane has it.
    Waiting,
    /// A holder has it in hand, and nothing is owed yet.
    Taken,
    /// A holder has it, and the seat has taken it on.
    Working,
    /// A question on it is open (§4.3).
    InputRequired,
    /// The plane took it back at one of its two lines.
    SetAside,
    /// It has ended.
    Closed,
}

impl Position {
    /// Every position, in the order of §13's read `{task}`.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Position::ALL.len(), 7);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Gated,
        Self::Waiting,
        Self::Taken,
        Self::Working,
        Self::InputRequired,
        Self::SetAside,
        Self::Closed,
    ];
}

/// How a task or a set ended, one way of four (§4.5; §13, the read `{task}` `ending`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::Ending::Expired)?, r#""expired""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Ending {
    /// By its custodian.
    Completed,
    /// By the seat addressed.
    Refused,
    /// By the party it is owed to, a party with the power, or its set's close.
    Canceled,
    /// By the clock: its deadline passed.
    Expired,
}

impl Ending {
    /// Every ending, in the order of §4.5's table.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Ending::ALL.len(), 4);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Completed,
        Self::Refused,
        Self::Canceled,
        Self::Expired,
    ];
}

/// The detail of how a task or a set ended: one word of §4.5's closed set (§13, the read `{task}` `detail`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::Detail::AtTheClose)?, r#""at_the_close""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Detail {
    /// A task that an `answer` completed (§4.5).
    Answer,
    /// A task that a `report` of kind `completion` completed (§4.5).
    Report,
    /// A task that `attend` completed: a turn that showed it ran to its end (§4.5).
    Attention,
    /// A task refused with the reason `declined`, or with no reason given (§4.5).
    Declined,
    /// A task refused with the reason `failed` (§4.5).
    Failed,
    /// A task refused with the reason `gone` (§4.5).
    Gone,
    /// A copy that its set's close canceled (§4.5).
    AtTheClose,
    /// A set whose line was met (§4.5).
    LineMet,
    /// The default `stop` of a set that ended `refused` or `expired` (§4.5).
    Stop,
    /// The default `proceed` of a set that ended `refused` or `expired` (§4.5).
    Proceed,
    /// The default `escalate` of a set that ended `refused` or `expired` (§4.5).
    Escalate,
}

impl Detail {
    /// Every detail, in the order of §4.5.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Detail::ALL.len(), 11);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Answer,
        Self::Report,
        Self::Attention,
        Self::Declined,
        Self::Failed,
        Self::Gone,
        Self::AtTheClose,
        Self::LineMet,
        Self::Stop,
        Self::Proceed,
        Self::Escalate,
    ];
}

/// The word under which a thing is served to a seat's head (§4.6; §13, the read `{head}`).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::Item::RecordBelowFloor)?, r#""record_below_floor""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Item {
    /// A task's opening, or its start.
    Task,
    /// A joined message, or an answer.
    Joined,
    /// An ending.
    Ending,
    /// A take that crosses another hold.
    Crossing,
    /// A task set aside.
    Aside,
    /// The start of `unreached`.
    Unreached,
    /// An ask, or an escalation.
    Ask,
    /// A send that a judged clause gates, or an escalation on silence.
    JudgedGate,
    /// A question's time to reply running out.
    Unanswered,
    /// A judged record below its floor.
    RecordBelowFloor,
    /// A notice that a subscription serves.
    Notice,
}

impl Item {
    /// Every word, in the order of §4.6.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Item::ALL.len(), 11);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Task,
        Self::Joined,
        Self::Ending,
        Self::Crossing,
        Self::Aside,
        Self::Unreached,
        Self::Ask,
        Self::JudgedGate,
        Self::Unanswered,
        Self::RecordBelowFloor,
        Self::Notice,
    ];
}

crate::open::read_open!(Position, Ending, Detail, Item);
