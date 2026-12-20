// SPDX-License-Identifier: Apache-2.0
//! The registry of reasons: every refusal that a command can give, in one closed list.
//!
//! A reason is added by a change to this file, one to its texts in `reason/texts.rs`, one to
//! its keys in `reason/details.rs` and one to `refusal.rs` or `refusal/`: a member of
//! [`Reason`], its place in [`Reason::ALL`] and an arm in each `match` below, which the
//! compiler then asks for, here; its message, its causes and its fix, an arm each, and the keys
//! of its details, an arm, there; and its constructor on [`Refusal`](crate::Refusal), beside
//! the others. The tests of this module hold that the list is whole, that no two members share
//! a name, that each member's description in the schema is its message, and that each
//! constructor gives the details its reason declares.
//! Its reference pages, `docs/reasons/`, are written from it by the example `reasons`.

mod details;
mod texts;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::Open;

/// A refusal that the plane can give, spelt on the wire as its name.
///
/// Each member has exactly one [`Code`](crate::Code), which sets the exit class, and carries
/// what its reference page and `describe <reason>` print: its message, its usual
/// causes, its fix and the keys of its details. The texts are the plane's own,
/// and a fix never repeats its message. On the wire a reason travels as an
/// [`Open<Reason>`](crate::Open), so that a client keeps one it does not know,
/// and a later version adds members.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, Reason};
///
/// let reason = Reason::UnknownName;
/// assert_eq!(reason.name(), "unknown_name");
/// assert_eq!(reason.code(), Code::NotFound);
/// assert!(Reason::ALL.contains(&reason));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Reason {
    /// No command of the tree has this path.
    UnknownCommand,
    /// The command takes no option of this name.
    UnknownOption,
    /// An option that the command requires is not given.
    MissingOption,
    /// An option's value is not of the type that the option takes.
    InvalidValue,
    /// The command was called in a form that it does not take.
    InvalidUsage,
    /// No path of the tree and no registered name is the one that was asked about.
    UnknownName,
    /// The command did not finish within the time that its leaf allows.
    TimedOut,
    /// A setting's value is not one that the setting takes.
    InvalidSetting,
    /// The program met a fault of its own, and what was asked may or may not have been done.
    InternalError,
    /// Another act of the author is recorded under the act's id.
    IdConflict,
    /// A message would pass the limit on exchanges between two parties.
    Pair,
    /// The act or the pull named a turn that has ended.
    TurnEnded,
    /// A message would repeat one from the same seat to the same address that is still unattended.
    Repeat,
    /// The principal does not hold the seat, the hold or the task that the act needs, or may not act as `owner`.
    NotHolder,
    /// The principal does not have the task in custody as the seat the act is made as.
    NotCustodian,
    /// The principal did not send the task that the act would cancel.
    NotOwed,
    /// The act names a turn that the principal has not pulled, as the seat the act is made as, since it last took that seat, or that it has already attended.
    NoSuchTurn,
    /// The pull names a task that the puller does not have in custody at the seat it pulls at, so it fetched nothing.
    NotHeld,
    /// The pull names no task.
    FetchUnnamed,
    /// The server did not let the call in.
    Unauthenticated,
    /// The call named a host other than `127.0.0.1` or `localhost`.
    ForeignHost,
    /// No route of the API has this path.
    UnknownRoute,
    /// The route takes no call of this method.
    WrongMethod,
    /// The call's body is longer than the server takes.
    TooLarge,
    /// The call is not in the form that its route takes.
    Malformed,
    /// The server serves no space of this name.
    UnknownSpace,
    /// The plane has not built what the call asks for.
    NotBuilt,
    /// The plane's store did not answer, and what was asked may or may not have been done.
    Unavailable,
    /// The server holds as many waits as it takes, or is stopping and holds none, so it did not hold this one.
    Busy,
    /// The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats.
    BuiltIn,
    /// The server could not listen at the port that its start names, on `127.0.0.1` or the address that `listen.address` names.
    PortTaken,
    /// The start cannot serve the data directory that `--data` names, as the directory stands.
    DataUnusable,
    /// The start could not open the store or the anchor that its data directory keeps, or make its space there.
    StoreUnopened,
    /// The volume that holds the data directory, or this user's quota on it, has no room left for what the start keeps there.
    VolumeFull,
    /// No session is kept at the command's key, so it knows no server or seat to call.
    NoSession,
    /// No server answers at the address that the session names.
    NotRunning,
    /// The wait's id names no task that the session sees, and no message it sees that opened one.
    NothingToWaitOn,
    /// The act's answer was lost, so the act may or may not have landed.
    Unsure,
    /// The token at the path that the session names is missing, or this user cannot read it.
    TokenUnreadable,
    /// No session can be kept at the key that the worktree's name gives: spelt as a file's name, it is longer than a file's name may be.
    KeyUnusable,
    /// What the act is on has ended.
    Closed,
    /// The role does not admit the principal that would take its seat.
    NotEligible,
    /// The act names a role, or a seat of one, that the space does not declare.
    Undeclared,
    /// The principal has no power to make the act.
    NoPower,
    /// The role is declared by the server's settings, `charter.roles`, which alone change it.
    Chartered,
    /// The guard's line (§6.7) is set by the server's settings, `charter.limits`, which alone change it.
    LimitChartered,
    /// The start's settings hold a value that its mode does not serve, or that no setting takes.
    SettingsRefused,
    /// The door names a URL at which the plane never rings a bell.
    DoorUnreachable,
    /// The server did not take the call's token as one that an issuer it trusts made for it.
    TokenRefused,
    /// The keys of the token's issuer could not be read, so the server could not check the call's token.
    KeysUnavailable,
    /// A newer start of the same registration has replaced the runtime that made the act.
    Superseded,
    /// The start cannot trust the store's server as the store's address asks.
    StoreUntrusted,
    /// The store's schema holds no store yet, or one older than this `munus` reads.
    SchemaUnmigrated,
    /// Another migration holds the schema's lock, so this one changed nothing.
    SchemaLocked,
    /// The store's database refuses what the start or the migration needs of it, or holds what the store does not take.
    DatabaseRefused,
    /// The anchor in the start's data directory holds nothing of the space that the store on Postgres has served, so the start cannot tell which revisions the store has issued.
    AnchorUnmatched,
    /// A role that the start's `charter.roles` declares could not be made to stand as the charter says, so the server did not start.
    CharterRefused,
    /// A guard's line (§6.7) that the start's `charter.limits` sets could not be made to stand as the charter says, so the server did not start.
    LimitRefused,
    /// A message would pass the rate, the limit on what one principal says within an hour.
    Rate,
    /// A message would pass the burst, the limit on what one principal says within a minute.
    Burst,
    /// The send would open a task deeper in a chain of sends than the guard on hops allows.
    Hops,
    /// The send would pass the cap of gated tasks at an address it names.
    Cap,
    /// The send would pass its principal's share of the cap of gated tasks at an address it names.
    Share,
    /// The selection names more seats than the line on selections allows.
    SelectionCap,
    /// The selection names a seat more than once.
    SelectionRepeats,
    /// The send's line asks for fewer than one copy to close its set.
    LineBelowOne,
    /// The send states a line over a single task.
    LineOverOneCopy,
    /// The send's line asks for more tasks than the send opens.
    LinePastCopies,
    /// The send asks for more copies at one seat than the seat has places.
    MoreCopiesThanPlaces,
    /// The take would take a place at a seat whose places are all held.
    Full,
    /// The act is on a task that waits at a cap.
    Gated,
    /// The take is of a task that is not its author's to take: another holds it, or the author holds no seat the take lands at.
    Taken,
    /// The take's principal is revoked in the space.
    Revoked,
    /// The take would give one principal a second copy of what was said at one seat.
    OneCopyEach,
    /// The door or the card names a hold that is no registration.
    NotARegistration,
    /// The act names a capacity, a hold or a grant, that has ended or is not its author's.
    CapacityEnded,
    /// The act names an id that names no fact its author may see.
    NoSuchFact,
    /// The act would change nothing.
    NoChange,
    /// The take names no amendment offered of the task that its author may take.
    NoOffer,
    /// The act would cancel or amend one copy of a set under a line.
    CancelTheRoot,
    /// The act would offer again a task that is not set aside.
    NotSetAside,
    /// The refusal of the task states a reason of no class.
    ReasonClass,
    /// The answer names a set of copies, which no answer completes.
    AnswerACopy,
    /// The addition names a set of copies, which has no expected set to add to.
    NotAnAsk,
    /// The answer is made as a seat outside the ask's expected set.
    NotAsked,
    /// The witness is the grantor that the gate asks another witness than.
    NotDistinct,
    /// The send states no turn while its registration has a turn open at the seat.
    TurnUnnamed,
    /// The send names a parent and no turn.
    ParentWithoutTurn,
    /// The send names a parent that its turn did not fetch.
    NotFetched,
    /// The send names a turn that fetched several tasks, and none of them as its parent.
    ParentUnnamed,
    /// The send would give more than is left of the budget it draws on.
    OverBudget,
    /// The send would draw on a budget that has been passed.
    Overrun,
    /// The act states a budget, and opens no task to carry it.
    BudgetWithoutTask,
    /// The act names a meter that is neither built in nor declared.
    UndeclaredMeter,
    /// The cost is below zero.
    NegativeCost,
    /// No server is named for the command to reach.
    NoServer,
    /// The command has no credential for the server it reaches.
    NoCredential,
    /// The command got no credential that it can send.
    CredentialUnusable,
    /// The server did not take the credential that the command sent.
    CredentialRefused,
    /// The agent at the card's URL cannot be fronted: its card, its interface, its credential or its address is one this runtime cannot use.
    AgentUnfit,
    /// A later release of munus has written this store, in a form this one does not read.
    StoreAhead,
    /// The send names a selection of no seats.
    EmptySelection,
    /// The send to a selection states a fact it is about.
    AboutOnASelection,
    /// The send to a selection states copies other than one.
    CopiesOnASelection,
}

impl Reason {
    /// Every member of the registry, in the order of the sum.
    ///
    /// # Examples
    ///
    /// ```
    /// let names: Vec<&str> = munus_wire::Reason::ALL.iter().map(|reason| reason.name()).collect();
    /// assert!(names.contains(&"unknown_command"));
    /// ```
    pub const ALL: &'static [Self] = &[
        Self::UnknownCommand,
        Self::UnknownOption,
        Self::MissingOption,
        Self::InvalidValue,
        Self::InvalidUsage,
        Self::UnknownName,
        Self::TimedOut,
        Self::InvalidSetting,
        Self::InternalError,
        Self::IdConflict,
        Self::Pair,
        Self::TurnEnded,
        Self::Repeat,
        Self::NotHolder,
        Self::NotCustodian,
        Self::NotOwed,
        Self::NoSuchTurn,
        Self::NotHeld,
        Self::FetchUnnamed,
        Self::Unauthenticated,
        Self::ForeignHost,
        Self::UnknownRoute,
        Self::WrongMethod,
        Self::TooLarge,
        Self::Malformed,
        Self::UnknownSpace,
        Self::NotBuilt,
        Self::Unavailable,
        Self::Busy,
        Self::BuiltIn,
        Self::PortTaken,
        Self::DataUnusable,
        Self::StoreUnopened,
        Self::VolumeFull,
        Self::NoSession,
        Self::NotRunning,
        Self::NothingToWaitOn,
        Self::Unsure,
        Self::TokenUnreadable,
        Self::KeyUnusable,
        Self::Closed,
        Self::NotEligible,
        Self::Undeclared,
        Self::NoPower,
        Self::Chartered,
        Self::LimitChartered,
        Self::SettingsRefused,
        Self::DoorUnreachable,
        Self::TokenRefused,
        Self::KeysUnavailable,
        Self::Superseded,
        Self::StoreUntrusted,
        Self::SchemaUnmigrated,
        Self::SchemaLocked,
        Self::DatabaseRefused,
        Self::AnchorUnmatched,
        Self::CharterRefused,
        Self::LimitRefused,
        Self::Rate,
        Self::Burst,
        Self::Hops,
        Self::Cap,
        Self::Share,
        Self::SelectionCap,
        Self::SelectionRepeats,
        Self::LineBelowOne,
        Self::LineOverOneCopy,
        Self::LinePastCopies,
        Self::MoreCopiesThanPlaces,
        Self::Full,
        Self::Gated,
        Self::Taken,
        Self::Revoked,
        Self::OneCopyEach,
        Self::NotARegistration,
        Self::CapacityEnded,
        Self::NoSuchFact,
        Self::NoChange,
        Self::NoOffer,
        Self::CancelTheRoot,
        Self::NotSetAside,
        Self::ReasonClass,
        Self::AnswerACopy,
        Self::NotAnAsk,
        Self::NotAsked,
        Self::NotDistinct,
        Self::TurnUnnamed,
        Self::ParentWithoutTurn,
        Self::NotFetched,
        Self::ParentUnnamed,
        Self::OverBudget,
        Self::Overrun,
        Self::BudgetWithoutTask,
        Self::UndeclaredMeter,
        Self::NegativeCost,
        Self::NoServer,
        Self::NoCredential,
        Self::CredentialUnusable,
        Self::CredentialRefused,
        Self::AgentUnfit,
        Self::StoreAhead,
        Self::EmptySelection,
        Self::AboutOnASelection,
        Self::CopiesOnASelection,
    ];

    /// Returns the reason's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Reason::MissingOption.name(), "missing_option");
    /// ```
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each reason of the registry, so that the compiler asks for a new one's"
    )]
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::UnknownCommand => "unknown_command",
            Self::UnknownOption => "unknown_option",
            Self::MissingOption => "missing_option",
            Self::InvalidValue => "invalid_value",
            Self::InvalidUsage => "invalid_usage",
            Self::UnknownName => "unknown_name",
            Self::TimedOut => "timed_out",
            Self::InvalidSetting => "invalid_setting",
            Self::InternalError => "internal_error",
            Self::IdConflict => "id_conflict",
            Self::Pair => "pair",
            Self::TurnEnded => "turn_ended",
            Self::Repeat => "repeat",
            Self::NotHolder => "not_holder",
            Self::NotCustodian => "not_custodian",
            Self::NotOwed => "not_owed",
            Self::NoSuchTurn => "no_such_turn",
            Self::NotHeld => "not_held",
            Self::FetchUnnamed => "fetch_unnamed",
            Self::Unauthenticated => "unauthenticated",
            Self::ForeignHost => "foreign_host",
            Self::UnknownRoute => "unknown_route",
            Self::WrongMethod => "wrong_method",
            Self::TooLarge => "too_large",
            Self::Malformed => "malformed",
            Self::UnknownSpace => "unknown_space",
            Self::NotBuilt => "not_built",
            Self::Unavailable => "unavailable",
            Self::Busy => "busy",
            Self::BuiltIn => "built_in",
            Self::PortTaken => "port_taken",
            Self::DataUnusable => "data_unusable",
            Self::StoreUnopened => "store_unopened",
            Self::VolumeFull => "volume_full",
            Self::NoSession => "no_session",
            Self::NotRunning => "not_running",
            Self::NothingToWaitOn => "nothing_to_wait_on",
            Self::Unsure => "unsure",
            Self::TokenUnreadable => "token_unreadable",
            Self::KeyUnusable => "key_unusable",
            Self::Closed => "closed",
            Self::NotEligible => "not_eligible",
            Self::Undeclared => "undeclared",
            Self::NoPower => "no_power",
            Self::Chartered => "chartered",
            Self::LimitChartered => "limit_chartered",
            Self::SettingsRefused => "settings_refused",
            Self::DoorUnreachable => "door_unreachable",
            Self::TokenRefused => "token_refused",
            Self::KeysUnavailable => "keys_unavailable",
            Self::Superseded => "superseded",
            Self::StoreUntrusted => "store_untrusted",
            Self::SchemaUnmigrated => "schema_unmigrated",
            Self::SchemaLocked => "schema_locked",
            Self::DatabaseRefused => "database_refused",
            Self::AnchorUnmatched => "anchor_unmatched",
            Self::CharterRefused => "charter_refused",
            Self::LimitRefused => "limit_refused",
            Self::Rate => "rate",
            Self::Burst => "burst",
            Self::Hops => "hops",
            Self::Cap => "cap",
            Self::Share => "share",
            Self::SelectionCap => "selection_cap",
            Self::SelectionRepeats => "selection_repeats",
            Self::LineBelowOne => "line_below_one",
            Self::LineOverOneCopy => "line_over_one_copy",
            Self::LinePastCopies => "line_past_copies",
            Self::MoreCopiesThanPlaces => "more_copies_than_places",
            Self::Full => "full",
            Self::Gated => "gated",
            Self::Taken => "taken",
            Self::Revoked => "revoked",
            Self::OneCopyEach => "one_copy_each",
            Self::NotARegistration => "not_a_registration",
            Self::CapacityEnded => "capacity_ended",
            Self::NoSuchFact => "no_such_fact",
            Self::NoChange => "no_change",
            Self::NoOffer => "no_offer",
            Self::CancelTheRoot => "cancel_the_root",
            Self::NotSetAside => "not_set_aside",
            Self::ReasonClass => "reason_class",
            Self::AnswerACopy => "answer_a_copy",
            Self::NotAnAsk => "not_an_ask",
            Self::NotAsked => "not_asked",
            Self::NotDistinct => "not_distinct",
            Self::TurnUnnamed => "turn_unnamed",
            Self::ParentWithoutTurn => "parent_without_turn",
            Self::NotFetched => "not_fetched",
            Self::ParentUnnamed => "parent_unnamed",
            Self::OverBudget => "over_budget",
            Self::Overrun => "overrun",
            Self::BudgetWithoutTask => "budget_without_task",
            Self::UndeclaredMeter => "undeclared_meter",
            Self::NegativeCost => "negative_cost",
            Self::NoServer => "no_server",
            Self::NoCredential => "no_credential",
            Self::CredentialUnusable => "credential_unusable",
            Self::AgentUnfit => "agent_unfit",
            Self::CredentialRefused => "credential_refused",
            Self::StoreAhead => "store_ahead",
            Self::EmptySelection => "empty_selection",
            Self::AboutOnASelection => "about_on_a_selection",
            Self::CopiesOnASelection => "copies_on_a_selection",
        }
    }
}

impl<'de> Deserialize<'de> for Open<Reason> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

#[cfg(test)]
mod tests;
