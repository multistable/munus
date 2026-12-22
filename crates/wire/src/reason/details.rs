// SPDX-License-Identifier: Apache-2.0
//! What a refusal for each reason carries besides its message and its fix, fixed when the reason
//! is added: its code, which sets its exit class, and the keys of its details, each with its
//! meaning.

mod also;

use self::also::ALSO;
use super::Reason;
use crate::Code;

/// The keys that `door_unreachable` declares: the URL the door names, and why no bell is rung there.
const DOOR_UNREACHABLE: &[(&str, &str)] = &[
    ("url", "The URL the door names, as it came."),
    (
        "why",
        "Why no bell is ever rung there, in the server's words.",
    ),
];

/// The keys that `settings_refused` declares: the setting, where its value came from, and the
/// change it needs.
const SETTINGS_REFUSED: &[(&str, &str)] = &[
    (
        "setting",
        "The refused setting's path, as `listen.address`, or `config` for the file that `--config` names.",
    ),
    (
        "source",
        "Where its value came from: `default`, `mode`, `file`, `environment` or `flag`.",
    ),
    ("change", "The change that the setting needs."),
];

/// The key that `token_refused` declares: the check the token failed, never the token.
const TOKEN_REFUSED: &[(&str, &str)] = &[(
    "check",
    "The check the token failed: `form`, `algorithm`, `claims`, `issuer`, `key`, `signature`, `audience`, `expired`, `early`, `issued`, `org`, `run` or `principal`.",
)];

/// The key that `keys_unavailable` declares: the issuer whose keys could not be read.
const KEYS_UNAVAILABLE: &[(&str, &str)] = &[(
    "issuer",
    "The `iss` of the issuer whose keys could not be read, as the server's settings name it.",
)];

/// The keys that `store_ahead` declares: what is ahead, the version or the spelling it is at, and
/// the newest this release reads.
const STORE_AHEAD: &[(&str, &str)] = &[
    (
        "of",
        "What a later release wrote ahead of this one: `schema`, the store's tables; `anchor`, the data directory's anchor; or `spelling`, what the plane wrote in them.",
    ),
    (
        "holds",
        "The version or the spelling the store is at, as a whole number; `unknown` where the store's mark is in a form this release does not read, which only a later one writes.",
    ),
    (
        "reads",
        "The newest version or spelling this release reads, as a whole number.",
    ),
];

/// The key that `store_untrusted` declares: what the store found.
/// The key that a credential's refusals declare: where the credential came from.
const SOURCE: (&str, &str) = (
    "source",
    "Where the credential came from: the program of the profile's `credential` command, as the profile names it, or `MUNUS_TOKEN`; never the credential.",
);

/// The key of a credential that could not be got: as [`SOURCE`], or the profile's own key.
const UNGOT_SOURCE: (&str, &str) = (
    "source",
    "Where the credential came from: the program of the profile's `credential` command, as the profile names it; `MUNUS_TOKEN`; or `credential`, the profile's key, where that command's first word names no program; never the credential.",
);

const CREDENTIAL_UNUSABLE: &[(&str, &str)] = &[
    UNGOT_SOURCE,
    (
        "why",
        "Why it gave no credential, in words; never what it printed.",
    ),
];

const AGENT_UNFIT: &[(&str, &str)] = &[
    (
        "why",
        "What kept the agent from being fronted: `unreached`, `no_interface`, `scheme`, `address` or `credential`.",
    ),
    (
        "named",
        "What it names: the card's interfaces, its scheme, or the address refused; never a credential.",
    ),
];

const STORE_UNTRUSTED: &[(&str, &str)] = &[(
    "cause",
    "What the store found, in words: the address's TLS, the CA bundle, or the server's handshake.",
)];

/// The keys that `invalid_setting` declares: which setting, its value and what it takes.
const INVALID_SETTING: &[(&str, &str)] = &[
    (
        "setting",
        "The setting, as it is named, such as `MUNUS_OUTPUT`.",
    ),
    (
        "value",
        "What was set; in words where a credential may have been written there by mistake: a URL by its scheme, host and port, with `(hidden)` in place of whatever else it holds, or by its scheme alone where an `@` follows a `/`, a `\\`, a `?` or a `#` after the scheme, any of which may then be a password's, or where the rest is no URL; any other text by its length.",
    ),
    ("expected", "The values that the setting takes."),
];

/// The keys that `server_not_plain` declares: the key the session is kept at, and the server it
/// names, given only where it reads as a URL's scheme, host and port and nothing else.
const SERVER_NOT_PLAIN: &[(&str, &str)] = &[
    (
        "key",
        "The key the session is kept at: `MUNUS_KEY`, or the worktree's name where it is unset.",
    ),
    (
        "server",
        "The server the session names, or one an act it keeps was sent to, whose host is not plain; given only where it reads as a scheme, a host and a port and nothing else, and left out otherwise.",
    ),
];

/// The keys that `schema_unmigrated` declares: the version the schema holds and the one this
/// program reads.
const SCHEMA_UNMIGRATED: &[(&str, &str)] = &[
    (
        "holds",
        "The version of the store the schema holds, or `none` where it holds no store.",
    ),
    ("reads", "The version of the store this `munus` reads."),
];

/// The keys that `schema_locked` declares: the schema and how long the migration waited.
const SCHEMA_LOCKED: &[(&str, &str)] = &[
    ("schema", "The schema whose lock another migration holds."),
    (
        "waited",
        "How many seconds this migration waited for the lock, a fraction of one among them.",
    ),
];

/// The key that `database_refused` declares: what the store found.
const DATABASE_REFUSED: &[(&str, &str)] = &[(
    "cause",
    "What the store found, in words: the server, its settings, the schema, the user's rights or the password.",
)];

/// The keys that `anchor_unmatched` declares: the space and the data directory.
const ANCHOR_UNMATCHED: &[(&str, &str)] = &[
    (
        "space",
        "The space that the store has served and the anchor holds nothing of.",
    ),
    (
        "data",
        "The data directory that keeps the anchor, as `store.data` names it.",
    ),
];

/// The key that `chartered` declares: the role the settings declare.
const CHARTERED: &[(&str, &str)] = &[(
    "role",
    "The role the act names, which the server's `charter.roles` declares.",
)];

/// The keys that `charter_refused` declares: the role and what kept it from standing.
const CHARTER_REFUSED: &[(&str, &str)] = &[
    (
        "role",
        "The role of `charter.roles` that could not be made to stand as the charter says.",
    ),
    (
        "cause",
        "What kept it from standing, in words: the plane's refusal of the owner's `rule`, by its code, or a field that no `rule` takes back.",
    ),
];

/// The keys of `limit_chartered`.
const LIMIT_CHARTERED: &[(&str, &str)] = &[(
    "line",
    "The line of §6.7 the act sets, which the server's `charter.limits` sets.",
)];

/// The keys of `limit_refused`.
const LIMIT_REFUSED: &[(&str, &str)] = &[
    (
        "line",
        "The line of `charter.limits` that could not be made to stand as the charter says.",
    ),
    (
        "cause",
        "What kept it from standing, in words: the plane's refusal of the owner's `rule`, by its code and the nearest names, or the words of a line that nothing enforces yet.",
    ),
];

/// The keys of a reason's details, read from the reason.
impl Reason {
    /// Returns the code a refusal for this reason carries, which sets its exit class.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Reason};
    ///
    /// assert_eq!(Reason::UnknownCommand.code(), Code::Usage);
    /// ```
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each reason of the registry, so that the compiler asks for a new one's"
    )]
    #[must_use]
    pub const fn code(self) -> Code {
        match self {
            Self::UnknownCommand
            | Self::UnknownOption
            | Self::MissingOption
            | Self::InvalidValue
            | Self::InvalidUsage
            | Self::InvalidSetting
            | Self::ForeignHost
            | Self::WrongMethod
            | Self::NoServer
            | Self::NoCredential
            | Self::ServerNotPlain => Code::Usage,
            Self::UnknownName
            | Self::UnknownRoute
            | Self::UnknownSpace
            | Self::NoSession
            | Self::NothingToWaitOn
            | Self::NothingToSendAgain => Code::NotFound,
            Self::TimedOut
            | Self::Unavailable
            | Self::Busy
            | Self::Unsure
            | Self::KeysUnavailable
            | Self::SchemaLocked => Code::Transient,
            Self::InternalError
            | Self::NotBuilt
            | Self::PortTaken
            | Self::DataUnusable
            | Self::StoreUnopened
            | Self::StoreAhead
            | Self::VolumeFull
            | Self::NotRunning
            | Self::TokenUnreadable
            | Self::KeyUnusable
            | Self::SettingsRefused
            | Self::StoreUntrusted
            | Self::SchemaUnmigrated
            | Self::DatabaseRefused
            | Self::AnchorUnmatched
            | Self::CharterRefused
            | Self::LimitRefused
            | Self::CredentialUnusable
            | Self::AgentUnfit
            | Self::ServerUntrusted => Code::Generic,
            Self::Unauthenticated | Self::TokenRefused | Self::CredentialRefused => {
                Code::Unauthenticated
            }
            Self::TooLarge
            | Self::Malformed
            | Self::DoorUnreachable
            | Self::SelectionRepeats
            | Self::EmptySelection
            | Self::AboutOnASelection
            | Self::CopiesOnASelection
            | Self::LineBelowOne
            | Self::LineOverOneCopy
            | Self::LinePastCopies
            | Self::MoreCopiesThanPlaces
            | Self::ReasonClass
            | Self::ParentWithoutTurn
            | Self::BudgetWithoutTask
            | Self::NegativeCost => Code::InvalidInput,
            Self::IdConflict
            | Self::Pair
            | Self::TurnEnded
            | Self::Repeat
            | Self::NotHolder
            | Self::NotCustodian
            | Self::NotOwed
            | Self::NoSuchTurn
            | Self::NotHeld
            | Self::FetchUnnamed
            | Self::BuiltIn
            | Self::Closed
            | Self::NotEligible
            | Self::Undeclared
            | Self::NoPower
            | Self::Chartered
            | Self::LimitChartered
            | Self::Superseded
            | Self::Rate
            | Self::Burst
            | Self::Hops
            | Self::Cap
            | Self::Share
            | Self::SelectionCap
            | Self::Full
            | Self::Gated
            | Self::Taken
            | Self::Revoked
            | Self::OneCopyEach
            | Self::NotARegistration
            | Self::CapacityEnded
            | Self::NoSuchFact
            | Self::PlanDigest
            | Self::PlanEnded
            | Self::NoChange
            | Self::NoOffer
            | Self::CancelTheRoot
            | Self::NotSetAside
            | Self::AnswerACopy
            | Self::NotAnAsk
            | Self::NotAsked
            | Self::NotDistinct
            | Self::TurnUnnamed
            | Self::NotFetched
            | Self::ParentUnnamed
            | Self::OverBudget
            | Self::Overrun
            | Self::UndeclaredMeter => Code::Refused,
        }
    }

    /// Returns the keys that a refusal for the reason carries beyond those it declares, each with
    /// its meaning, which says what the value is and when it is carried; none for most reasons.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::Reason;
    ///
    /// assert_eq!(Reason::Full.also()[0].0, "holders");
    /// assert!(Reason::Hops.also().is_empty());
    /// ```
    #[must_use]
    pub fn also(self) -> &'static [(&'static str, &'static str)] {
        ALSO.iter()
            .find(|(reason, _)| *reason == self)
            .map_or(&[], |(_, keys)| keys)
    }

    /// Returns the keys that the details of a refusal for this reason carry, each with its meaning, in order.
    ///
    /// The nearest valid values are not among them: they ride the next actions.
    ///
    /// # Examples
    ///
    /// ```
    /// let keys: Vec<&str> = munus_wire::Reason::InvalidValue.details().iter().map(|(key, _)| *key).collect();
    /// assert_eq!(keys, ["option", "value", "expected"]);
    /// ```
    #[expect(
        clippy::too_many_lines,
        reason = "one arm for each reason of the registry, so that the compiler asks for a new one's"
    )]
    #[must_use]
    pub const fn details(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::UnknownCommand => &[("command", "The command, as it was called.")],
            Self::UnknownOption => &[("option", "The option, as it was given.")],
            Self::MissingOption => &[("option", "The option that the command requires.")],
            Self::InvalidValue => &[
                ("option", "The option whose value was refused."),
                ("value", "The value, as it was given."),
                ("expected", "The type of value that the option takes."),
            ],
            Self::InvalidUsage => &[(
                "usage",
                "The form that the command takes, as its template writes it.",
            )],
            Self::UnknownName => &[("name", "The name or the path, as it was asked about.")],
            Self::InvalidSetting => INVALID_SETTING,
            Self::ServerNotPlain => SERVER_NOT_PLAIN,
            Self::UnknownRoute => &[("path", "The path of the call, as it came.")],
            Self::WrongMethod => &[("method", "The method of the call, as it came.")],
            Self::TooLarge => &[(
                "bound",
                "The most bytes that the server takes in a call's body.",
            )],
            Self::Malformed => &[("said", "What the server's reader said of the call.")],
            Self::UnknownSpace => &[("space", "The space that the route named, as it came.")],
            Self::NotBuilt => &[("stop", "What the plane has not built, in its own words.")],
            Self::NoSession => &[(
                "key",
                "The key that the command looked for a session at: `MUNUS_KEY`, or the worktree's name where it is unset.",
            )],
            Self::NothingToWaitOn => &[("id", "The id that the wait named, as it came.")],
            Self::NothingToSendAgain => &[("id", "The id that `again` named, as it came.")],
            Self::NotRunning => &[(
                "server",
                "The address that the session names, at which no server answered.",
            )],
            Self::Unsure => &[("id", "The act's id, which `munus again` takes.")],
            Self::TokenUnreadable => &[(
                "path",
                "The path of the token that the command could not read; never the token.",
            )],
            Self::KeyUnusable => &[(
                "key",
                "The key that the worktree's name gives, at which no session can be kept.",
            )],
            Self::SettingsRefused => SETTINGS_REFUSED,
            Self::DoorUnreachable => DOOR_UNREACHABLE,
            Self::TokenRefused => TOKEN_REFUSED,
            Self::KeysUnavailable => KEYS_UNAVAILABLE,
            Self::CredentialUnusable => CREDENTIAL_UNUSABLE,
            Self::AgentUnfit => AGENT_UNFIT,
            Self::CredentialRefused => &[SOURCE],
            Self::StoreAhead => STORE_AHEAD,
            Self::StoreUntrusted => STORE_UNTRUSTED,
            Self::ServerUntrusted => &[(
                "cause",
                "Why the server is not trusted with the token: `in_clear`, `certificate` or `handshake`.",
            )],
            Self::SchemaUnmigrated => SCHEMA_UNMIGRATED,
            Self::SchemaLocked => SCHEMA_LOCKED,
            Self::DatabaseRefused => DATABASE_REFUSED,
            Self::AnchorUnmatched => ANCHOR_UNMATCHED,
            Self::Chartered => CHARTERED,
            Self::LimitChartered => LIMIT_CHARTERED,
            Self::CharterRefused => CHARTER_REFUSED,
            Self::LimitRefused => LIMIT_REFUSED,
            Self::PlanEnded => &[(
                "state",
                "How the plan stopped waiting: `passed`, `expired`, or the code its pass was refused with.",
            )],
            Self::OverBudget => &[(
                "left",
                "What is left of the nearest budget above the send, on the meter its sum would pass, as a whole number.",
            )],
            // jscpd:ignore-start: each `match` names every reason, so that the compiler asks for a new one's arm
            Self::TimedOut
            | Self::InternalError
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
            | Self::Unavailable
            | Self::Busy
            | Self::BuiltIn
            | Self::PortTaken
            | Self::DataUnusable
            | Self::StoreUnopened
            | Self::VolumeFull
            | Self::Closed
            | Self::NotEligible
            | Self::Undeclared
            | Self::NoPower
            | Self::Superseded
            | Self::Full
            | Self::Rate
            | Self::Burst
            | Self::Hops
            | Self::Cap
            | Self::Share
            | Self::SelectionCap
            | Self::SelectionRepeats
            | Self::EmptySelection
            | Self::AboutOnASelection
            | Self::CopiesOnASelection
            | Self::LineBelowOne
            | Self::LineOverOneCopy
            | Self::LinePastCopies
            | Self::MoreCopiesThanPlaces
            | Self::Gated
            | Self::Taken
            | Self::Revoked
            | Self::OneCopyEach
            | Self::NotARegistration
            | Self::CapacityEnded
            | Self::NoSuchFact
            | Self::PlanDigest
            | Self::NoChange
            | Self::NoOffer
            | Self::CancelTheRoot
            | Self::NotSetAside
            | Self::ReasonClass
            | Self::AnswerACopy
            | Self::NotAnAsk
            | Self::NotAsked
            | Self::NotDistinct
            | Self::TurnUnnamed
            | Self::ParentWithoutTurn
            | Self::NotFetched
            | Self::ParentUnnamed
            | Self::Overrun
            | Self::BudgetWithoutTask
            | Self::UndeclaredMeter
            | Self::NegativeCost
            | Self::NoServer
            | Self::NoCredential => &[],
            // jscpd:ignore-end
        }
    }
}
