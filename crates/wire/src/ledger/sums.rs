// SPDX-License-Identifier: Apache-2.0
//! The sums that an act, an entry and a receipt name, each closed in code and open on the wire.
//!
//! Each member is spelt as a [`Name`](crate::Name) is: a word of the
//! specification that holds a space travels with `_` in its place, such as
//! `take_back`. A later version may add a member, so a crate other than this
//! one matches each sum with a wildcard arm, and finds every member in `ALL`.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::Open;

/// The word of an act, or of a reaction of the plane, as an entry names it (§1.1, `act`).
///
/// The acts are the closed set of §7; the reactions, the closed sum of §8.2.
///
/// # Examples
///
/// ```
/// use munus_wire::{ActName, Open};
///
/// assert_eq!(serde_json::to_string(&ActName::TakeBack)?, r#""take_back""#);
/// let read: Open<ActName> = serde_json::from_str(r#""send""#)?;
/// assert_eq!(read, Open::Known(ActName::Send));
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ActName {
    /// Begins a hold, or takes a task (§7).
    Take,
    /// Offers what its holder holds to a successor (§7).
    Transfer,
    /// Says a message, opening a task at each address it is to (§7).
    Send,
    /// Puts a question to an expected set (§7, §4.7).
    Ask,
    /// Opens a task its author owes (§7, §4.2).
    Promise,
    /// Offers a seat or a task under a power (§7).
    Assign,
    /// Changes what a task declares (§7).
    Amend,
    /// Ends a hold, or gives a task back, by its holder (§7).
    Release,
    /// Ends a task as refused, by the seat addressed (§7).
    Refuse,
    /// A joined message that also discharges (§7, §4.3).
    Answer,
    /// Files a report about its author's own work (§7).
    Report,
    /// A runtime's end of a turn (§7).
    Attend,
    /// Ends a task, by the party it is owed to (§7).
    Cancel,
    /// Ends a hold, a grant or a principal's standing, by an authority (§7).
    Revoke,
    /// Says one message, read by revision (§7).
    Post,
    /// Records an outcome, under the power to witness it (§7).
    Witness,
    /// Confirms a plan of its author's own (§7, §5).
    Apply,
    /// Leaves a subscription (§7).
    Watch,
    /// Changes the rules (§7).
    Rule,
    /// Passes a power or a read grade on (§7).
    Grant,
    /// Opens an enactment of a protocol (§7).
    Open,
    /// Removes content, and leaves the entry (§7).
    Redact,
    /// The plane hands a task at a door (§8.2).
    Hand,
    /// The plane wakes what runs at a door (§8.2).
    Wake,
    /// The plane lets a gated act pass (§8.2).
    Pass,
    /// The plane ends a fact at its deadline, its lease, its term or the end of its source (§8.2).
    End,
    /// The plane closes a set whose line is met (§8.2).
    Close,
    /// The plane takes a task back (§8.2).
    TakeBack,
    /// The plane sets a task aside (§8.2).
    SetAside,
    /// The plane applies a default declared in advance (§8.2).
    ApplyDefault,
    /// The plane records a breach (§8.2).
    RecordBreach,
    /// The plane changes a status (§8.2).
    ChangeStatus,
    /// The plane reveals (§8.2).
    Reveal,
    /// The plane records an overrun (§8.2, §1.5).
    Overrun,
    /// The plane gates a task at a cap (§8.2, §6.7).
    Gate,
    /// The plane tells a custodian its question went unanswered (§8.2, §5).
    Unanswered,
    /// The plane records a restore (§8.2, §9).
    Restore,
}

impl ActName {
    /// Every word: the acts of §7, then the reactions of §8.2, in the order each lists them.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ActName::ALL.len(), 37);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Take,
        Self::Transfer,
        Self::Send,
        Self::Ask,
        Self::Promise,
        Self::Assign,
        Self::Amend,
        Self::Release,
        Self::Refuse,
        Self::Answer,
        Self::Report,
        Self::Attend,
        Self::Cancel,
        Self::Revoke,
        Self::Post,
        Self::Witness,
        Self::Apply,
        Self::Watch,
        Self::Rule,
        Self::Grant,
        Self::Open,
        Self::Redact,
        Self::Hand,
        Self::Wake,
        Self::Pass,
        Self::End,
        Self::Close,
        Self::TakeBack,
        Self::SetAside,
        Self::ApplyDefault,
        Self::RecordBreach,
        Self::ChangeStatus,
        Self::Reveal,
        Self::Overrun,
        Self::Gate,
        Self::Unanswered,
        Self::Restore,
    ];
}

/// How an entry was recorded (§1.1, `outcome`): an act admitted or gated, or a reaction of the plane applied.
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::ActOutcome::Gated)?, r#""gated""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ActOutcome {
    /// An act admitted, in effect from its entry.
    Admitted,
    /// An act gated: recorded, and not in effect (§5).
    Gated,
    /// A reaction of the plane, applied, with the time at which it was due.
    Applied,
}

impl ActOutcome {
    /// Every outcome, in the order of §1.1.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ActOutcome::ALL.len(), 3);
    /// ```
    pub const ALL: &'static [Self] = &[Self::Admitted, Self::Gated, Self::Applied];
}

/// The kind of a fact that an entry names (§1.1, `effects`).
///
/// The kinds of the four families of §1.2, then the three that §1.1's table
/// of entry forms names beside them: a set, a gated act and a hold.
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::FactKind::GatedAct)?, r#""gated_act""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum FactKind {
    /// Standing: a scope (§1.2).
    Scope,
    /// Standing: a seat (§1.2).
    Seat,
    /// Standing: a registration (§1.2).
    Registration,
    /// Standing: a binding (§1.2).
    Binding,
    /// Standing: a grant (§1.2).
    Grant,
    /// Standing: a selection (§1.2).
    Selection,
    /// Standing: a subscription (§1.2).
    Subscription,
    /// Commitment: a task (§1.2).
    Task,
    /// Evidence: a message (§1.2).
    Message,
    /// Evidence: a report (§1.2).
    Report,
    /// Evidence: a record (§1.2).
    Record,
    /// Rule: a clause (§1.2).
    Clause,
    /// Rule: a declared name (§1.2).
    DeclaredName,
    /// Rule: a protocol (§1.2).
    Protocol,
    /// A set of copies, or an ask's (§1.1, §4.7).
    Set,
    /// A gated act (§1.1, §5).
    GatedAct,
    /// A hold: a party has taken a seat, and has it until the hold ends, by an act or by the clock
    /// (§1.1, §3).
    Hold,
}

impl FactKind {
    /// Every kind: those of §1.2 in its order, then a set, a gated act and a hold.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::FactKind::ALL.len(), 17);
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::Scope,
        Self::Seat,
        Self::Registration,
        Self::Binding,
        Self::Grant,
        Self::Selection,
        Self::Subscription,
        Self::Task,
        Self::Message,
        Self::Report,
        Self::Record,
        Self::Clause,
        Self::DeclaredName,
        Self::Protocol,
        Self::Set,
        Self::GatedAct,
        Self::Hold,
    ];
}

/// The decision on a wake that a receipt carries (§13, `{receipt}` `wake`; §6.7).
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::WakeDecision::AtThePass)?, r#""at_the_pass""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum WakeDecision {
    /// The wake is granted.
    Granted,
    /// A fold runs at the address, or a call there is outstanding or already due: the wake is owed,
    /// and its call is made later (§6.7).
    Folded,
    /// The wake is deferred.
    Deferred,
    /// A gated send asked for one, and it is decided at its pass.
    AtThePass,
}

impl WakeDecision {
    /// Every decision, in the order of §13.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::WakeDecision::ALL.len(), 4);
    /// ```
    pub const ALL: &'static [Self] =
        &[Self::Granted, Self::Folded, Self::Deferred, Self::AtThePass];
}

impl<'de> Deserialize<'de> for Open<ActName> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

impl<'de> Deserialize<'de> for Open<ActOutcome> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

impl<'de> Deserialize<'de> for Open<FactKind> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

impl<'de> Deserialize<'de> for Open<WakeDecision> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}
