// SPDX-License-Identifier: Apache-2.0
//! Who can clear a refusal: one member of [`Answers`] for each reason, so that the compiler asks
//! for a new reason's, and the same reason always gives the same member.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Reason;

/// Who can clear a refusal: whoever made the call, whoever holds the power over the rule that
/// refused, or whoever runs the installation. Where the code is `transient`, the call is made
/// again first, as its fix says, and the member says whom to tell if it keeps failing. A
/// refusal's member is its reason's.
///
/// On the wire it travels as an [`Open<Answers>`](crate::Open), so that a client keeps a member
/// a later version adds; in code it is open too, so that a match keeps an arm for that member.
///
/// # Examples
///
/// ```
/// use munus_wire::{Answers, Reason};
///
/// assert_eq!(Reason::NotEligible.answers(), Answers::Owner);
/// assert_eq!(Answers::Operator.name(), "operator");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Answers {
    /// Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal.
    Caller,
    /// Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which.
    Owner,
    /// The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer.
    Operator,
}

crate::open::read_open!(Answers);

impl Answers {
    /// Every member, in the order the field's sentence gives them.
    pub const ALL: &'static [Self] = &[Self::Caller, Self::Owner, Self::Operator];

    /// Returns the member's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Answers::Caller.name(), "caller");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Caller => "caller",
            Self::Owner => "owner",
            Self::Operator => "operator",
        }
    }

    /// Returns who the member is and how they clear a refusal: its clause of the field's sentence.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Answers::Owner.meaning().starts_with("Whoever holds the power"));
    /// ```
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Caller => {
                "Whoever made the call, by changing it or by not making it again; it is also the member where nobody can clear the refusal."
            }
            Self::Owner => {
                "Whoever holds the power over the rule that refused, which is the scope's owner and, for a role, also the role's declarer; the `fix` says which."
            }
            Self::Operator => {
                "The holder of the installation's `owner` seat, by a change to the installation: a setting, a restart, the store or the issuer."
            }
        }
    }
}

impl Reason {
    /// Returns who can clear a refusal for this reason: one member, whoever gives it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Answers, Reason};
    ///
    /// assert_eq!(Reason::Rate.answers(), Answers::Caller);
    /// assert_eq!(Reason::Busy.answers(), Answers::Operator);
    /// ```
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each reason of the registry, so that the compiler asks for a new one's"
    )]
    #[must_use]
    pub const fn answers(self) -> Answers {
        // jscpd:ignore-start: one arm for each reason, so its runs of members are those of the registry's other matches
        match self {
            Self::UnknownCommand
            | Self::UnknownOption
            | Self::MissingOption
            | Self::InvalidValue
            | Self::InvalidUsage
            | Self::UnknownName
            | Self::TimedOut
            | Self::InvalidSetting
            | Self::IdConflict
            | Self::Pair
            | Self::TurnEnded
            | Self::Repeat
            | Self::NotHolder
            | Self::NotCustodian
            | Self::NotOwed
            | Self::NoSuchTurn
            | Self::NotHeld
            | Self::FetchUnnamed
            | Self::Unauthenticated
            | Self::ForeignHost
            | Self::UnknownRoute
            | Self::WrongMethod
            | Self::TooLarge
            | Self::Malformed
            | Self::UnknownSpace
            | Self::NotBuilt
            | Self::BuiltIn
            | Self::NoSession
            | Self::NothingToWaitOn
            | Self::NothingToSendAgain
            | Self::Unsure
            | Self::KeyUnusable
            | Self::Closed
            | Self::DoorUnreachable
            | Self::TokenRefused
            | Self::Superseded
            | Self::Rate
            | Self::Burst
            | Self::Cap
            | Self::Share
            | Self::SelectionCap
            | Self::SelectionRepeats
            | Self::LineBelowOne
            | Self::LineOverOneCopy
            | Self::LinePastCopies
            | Self::MoreCopiesThanPlaces
            | Self::Gated
            | Self::Taken
            | Self::OneCopyEach
            | Self::NotARegistration
            | Self::NoSuchFact
            | Self::NoChange
            | Self::NoOffer
            | Self::CancelTheRoot
            | Self::NotSetAside
            | Self::ReasonClass
            | Self::AnswerACopy
            | Self::NotAnAsk
            | Self::NotAsked
            | Self::TurnUnnamed
            | Self::ParentWithoutTurn
            | Self::NotFetched
            | Self::ParentUnnamed
            | Self::OverBudget
            | Self::BudgetWithoutTask
            | Self::NegativeCost
            | Self::NoServer
            | Self::NoCredential
            | Self::CredentialUnusable
            | Self::AgentUnfit
            | Self::CredentialRefused
            | Self::EmptySelection
            | Self::AboutOnASelection
            | Self::CopiesOnASelection
            | Self::PlanDigest
            | Self::PlanEnded
            | Self::ServerUntrusted
            | Self::ServerNotPlain => Answers::Caller,
            Self::NotEligible
            | Self::Undeclared
            | Self::NoPower
            | Self::Hops
            | Self::Full
            | Self::Revoked
            | Self::CapacityEnded
            | Self::NotDistinct
            | Self::Overrun
            | Self::UndeclaredMeter => Answers::Owner,
            Self::InternalError
            | Self::Unavailable
            | Self::Busy
            | Self::PortTaken
            | Self::DataUnusable
            | Self::StoreUnopened
            | Self::VolumeFull
            | Self::NotRunning
            | Self::TokenUnreadable
            | Self::Chartered
            | Self::LimitChartered
            | Self::SettingsRefused
            | Self::KeysUnavailable
            | Self::StoreUntrusted
            | Self::SchemaUnmigrated
            | Self::SchemaLocked
            | Self::DatabaseRefused
            | Self::AnchorUnmatched
            | Self::CharterRefused
            | Self::LimitRefused
            | Self::StoreAhead
            | Self::CopyUnwritten
            | Self::StoreUncopied
            | Self::AnchorBehind
            | Self::EraBehind
            | Self::RestoreMoved
            | Self::CopyUnfit
            | Self::StoreUnrestored => Answers::Operator,
        }
        // jscpd:ignore-end
    }
}

#[cfg(test)]
mod tests {
    use super::{Answers, Reason};

    /// Returns the names of the reasons whose member is `member`, in the registry's order.
    fn answered_by(member: Answers) -> Vec<&'static str> {
        (Reason::ALL.iter())
            .filter(|reason| reason.answers() == member)
            .map(|reason| reason.name())
            .collect()
    }

    /// The reasons an owner clears are these 10, named.
    ///
    /// Scenario: every reason of the registry, by its member.
    ///
    /// Expected behavior:
    /// - the reasons whose member is `owner` are these, in the registry's order.
    #[test]
    fn the_reasons_an_owner_clears_are_named() {
        assert_eq!(
            answered_by(Answers::Owner),
            [
                "not_eligible",
                "undeclared",
                "no_power",
                "hops",
                "full",
                "revoked",
                "capacity_ended",
                "not_distinct",
                "overrun",
                "undeclared_meter",
            ]
        );
    }

    /// The reasons the operator clears are these 28, named.
    ///
    /// Scenario: every reason of the registry, by its member.
    ///
    /// Expected behavior:
    /// - the reasons whose member is `operator` are these, in the registry's order.
    #[test]
    fn the_reasons_the_operator_clears_are_named() {
        assert_eq!(
            answered_by(Answers::Operator),
            [
                "internal_error",
                "unavailable",
                "busy",
                "port_taken",
                "data_unusable",
                "store_unopened",
                "volume_full",
                "not_running",
                "token_unreadable",
                "chartered",
                "limit_chartered",
                "settings_refused",
                "keys_unavailable",
                "store_untrusted",
                "schema_unmigrated",
                "schema_locked",
                "database_refused",
                "anchor_unmatched",
                "charter_refused",
                "limit_refused",
                "store_ahead",
                "copy_unwritten",
                "store_uncopied",
                "anchor_behind",
                "era_behind",
                "restore_moved",
                "copy_unfit",
                "store_unrestored",
            ]
        );
    }

    /// Every other reason is the caller's: 78 of them.
    ///
    /// Scenario: every reason of the registry, by its member.
    ///
    /// Expected behavior:
    /// - 78 reasons have the member `caller`, and each reason has one of the three.
    #[test]
    fn every_other_reason_is_the_caller_s() {
        assert_eq!(answered_by(Answers::Caller).len(), 78);
        let counted: usize = Answers::ALL
            .iter()
            .map(|member| answered_by(*member).len())
            .sum();
        assert_eq!(counted, Reason::ALL.len());
    }
}
