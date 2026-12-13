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
    /// The principal does not attend the seat the act is made as, or may not make the act as `owner`; or the hold the act names has ended, or is not that seat's; or the task the act would take is neither at that seat nor at one that seat holds.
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
    /// The server holds as many waits as it takes, so it did not hold this one.
    Busy,
    /// The act would declare or amend a role named `owner`, the scope's built-in role, or take or offer one of its seats.
    BuiltIn,
    /// The server could not listen at the port that its start names on `127.0.0.1`.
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
    /// The act's answer was lost, so the act may or may not have landed.
    Unsure,
    /// The token at the path that the session names is missing, or this user cannot read it.
    TokenUnreadable,
    /// No session can be kept at the key that the worktree's name gives: the file system holds no file of that name.
    KeyUnusable,
    /// What the act is on has ended.
    Closed,
    /// The role does not admit the principal that would take its seat.
    NotEligible,
    /// The act names a role, or a seat of one, that the space does not declare.
    Undeclared,
    /// The principal has no power to make the act.
    NoPower,
    /// The start's settings hold a value that its mode does not serve, or that no setting takes.
    SettingsRefused,
    /// The door names a URL at which the plane never rings a bell.
    DoorUnreachable,
    /// The start cannot trust the store's server as the store's address asks: the address names TLS the store does not speak, its CA bundle cannot be read, the server speaks no TLS, or its certificate does not verify against that bundle for the host the address names.
    StoreUntrusted,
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
        Self::Unsure,
        Self::TokenUnreadable,
        Self::KeyUnusable,
        Self::Closed,
        Self::NotEligible,
        Self::Undeclared,
        Self::NoPower,
        Self::SettingsRefused,
        Self::DoorUnreachable,
        Self::StoreUntrusted,
    ];

    /// Returns the reason's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Reason::MissingOption.name(), "missing_option");
    /// ```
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
            Self::Unsure => "unsure",
            Self::TokenUnreadable => "token_unreadable",
            Self::KeyUnusable => "key_unusable",
            Self::Closed => "closed",
            Self::NotEligible => "not_eligible",
            Self::Undeclared => "undeclared",
            Self::NoPower => "no_power",
            Self::SettingsRefused => "settings_refused",
            Self::DoorUnreachable => "door_unreachable",
            Self::StoreUntrusted => "store_untrusted",
        }
    }
}

impl<'de> Deserialize<'de> for Open<Reason> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::Reason;
    use crate::{Code, Name, Refusal, Text};

    /// Returns `text` as a [`Text`].
    fn text(text: &str) -> Text {
        Text::new(text).unwrap()
    }

    /// Every text of the registry is a `Text`, and every declared key a `Name`.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its message, its causes, its fix
    /// and the keys of its details with their meanings; and every code of
    /// `Code::ALL`, with its meaning.
    ///
    /// Expected behavior:
    /// - each reason's message, causes and fix is a `Text`;
    /// - each declared key is a `Name`, and its meaning a `Text`;
    /// - each code's meaning is a `Text`.
    #[test]
    fn every_text_of_the_registry_is_a_text_and_every_declared_key_a_name() {
        for reason in Reason::ALL {
            for registered in [reason.message(), reason.causes(), reason.fix()] {
                assert!(Text::new(registered).is_ok(), "{reason:?}");
            }
            for (key, meaning) in reason.details() {
                assert!(
                    Name::new(key).is_ok() && Text::new(meaning).is_ok(),
                    "{reason:?}"
                );
            }
        }
        for code in Code::ALL {
            assert!(Text::new(code.meaning()).is_ok(), "{code:?}");
        }
    }

    /// The members of the sum as its derived schema lists them, each with its
    /// description: every member that the compiler knows, whether or not
    /// [`Reason::ALL`] holds it.
    fn members_in_the_schema() -> Vec<(String, String)> {
        let schema = serde_json::to_value(schemars::schema_for!(Reason)).unwrap();
        schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .map(|member| {
                let name = member["const"].as_str().unwrap().to_owned();
                let description = member["description"].as_str().unwrap().to_owned();
                (name, description)
            })
            .collect()
    }

    /// A refusal made by each reason's constructor, by a match that the
    /// compiler holds whole.
    fn made(reason: Reason) -> Refusal {
        match reason {
            Reason::UnknownCommand => Refusal::unknown_command(&text("c")),
            Reason::UnknownOption => Refusal::unknown_option(&text("o")),
            Reason::MissingOption => Refusal::missing_option(&text("o")),
            Reason::InvalidValue => Refusal::invalid_value(&text("o"), &text("v"), &text("e")),
            Reason::InvalidUsage => Refusal::invalid_usage(&text("u")),
            Reason::UnknownName => Refusal::unknown_name(&text("n")),
            Reason::TimedOut => Refusal::timed_out(),
            Reason::InvalidSetting => Refusal::invalid_setting(&text("s"), &text("v"), &text("e")),
            Reason::InternalError => Refusal::internal_error(),
            Reason::IdConflict => Refusal::id_conflict(Some(&text("t"))),
            Reason::Pair => Refusal::pair(),
            Reason::TurnEnded => Refusal::turn_ended(),
            Reason::Repeat => Refusal::repeat(),
            Reason::NotHolder => Refusal::not_holder(),
            Reason::NotCustodian => Refusal::not_custodian(),
            Reason::NotOwed => Refusal::not_owed(),
            Reason::NoSuchTurn => Refusal::no_such_turn(),
            Reason::NotHeld => Refusal::not_held(),
            Reason::FetchUnnamed => Refusal::fetch_unnamed(),
            Reason::Unauthenticated => Refusal::unauthenticated(),
            Reason::ForeignHost => Refusal::foreign_host(),
            Reason::UnknownRoute => Refusal::unknown_route(&text("/v")),
            Reason::WrongMethod => Refusal::wrong_method(&text("GET")),
            Reason::TooLarge => Refusal::too_large(&text("1")),
            Reason::Malformed => Refusal::malformed(&text("s")),
            Reason::UnknownSpace => Refusal::unknown_space(&text("s")),
            Reason::NotBuilt => Refusal::not_built(&text("s")),
            Reason::Unavailable => Refusal::unavailable(),
            Reason::Busy => Refusal::busy(),
            Reason::BuiltIn => Refusal::built_in(),
            Reason::PortTaken => Refusal::port_taken(),
            Reason::DataUnusable => Refusal::data_unusable(),
            Reason::StoreUnopened => Refusal::store_unopened(),
            Reason::VolumeFull => Refusal::volume_full(),
            Reason::NoSession => Refusal::no_session(&text("k")),
            Reason::NotRunning => Refusal::not_running(&text("s")),
            Reason::Unsure => Refusal::unsure(&text("i")),
            Reason::TokenUnreadable => Refusal::token_unreadable(&text("p")),
            Reason::KeyUnusable => Refusal::key_unusable(&text("k")),
            Reason::Closed => Refusal::closed(),
            Reason::NotEligible => Refusal::not_eligible(),
            Reason::Undeclared => Refusal::undeclared(&[text("agent")]),
            Reason::NoPower => Refusal::no_power(),
            Reason::SettingsRefused => {
                Refusal::settings_refused(&text("listen.address"), &text("file"), &text("c"))
            }
            Reason::DoorUnreachable => {
                Refusal::door_unreachable(&text("https://door.example/bell"), &text("w"))
            }
            Reason::StoreUntrusted => Refusal::store_untrusted(&text("c")),
        }
    }

    /// `Reason::ALL` holds every member of the sum once, in the sum's order.
    ///
    /// Scenario: the names of `Reason::ALL`, beside the members of the sum as the
    /// schema derived from `Reason` lists them, which are every member the compiler
    /// knows.
    ///
    /// Expected behavior:
    /// - the two lists are equal, name for name and in order.
    #[test]
    fn the_list_holds_every_member_of_the_sum_once_and_in_its_order() {
        let listed: Vec<&str> = Reason::ALL.iter().map(|reason| reason.name()).collect();
        let in_the_schema: Vec<String> = members_in_the_schema()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(listed, in_the_schema);
    }

    /// No two reasons share a name.
    ///
    /// Scenario: the members of `Reason` as the schema derived from it lists them.
    ///
    /// Expected behavior:
    /// - no name is given twice.
    #[test]
    fn no_two_reasons_share_a_name() {
        let names: Vec<String> = members_in_the_schema()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        let distinct: BTreeSet<&String> = names.iter().collect();
        assert_eq!(
            distinct.len(),
            names.len(),
            "a name is given twice: {names:?}"
        );
    }

    /// Each reason's description in the schema is its message.
    ///
    /// Scenario: each reason of `Reason::ALL`, beside the member at its place in the
    /// schema derived from `Reason`.
    ///
    /// Expected behavior:
    /// - each member's description is its reason's message.
    #[test]
    fn each_member_s_description_in_the_schema_is_its_message() {
        for (reason, (_, description)) in Reason::ALL.iter().zip(members_in_the_schema()) {
            assert_eq!(description, reason.message(), "{reason:?}");
        }
    }

    /// A reason is spelt on the wire as its name.
    ///
    /// Scenario: every reason of `Reason::ALL`, written as JSON and read back.
    ///
    /// Expected behavior:
    /// - each is written as the text of its name;
    /// - each is read back as the same reason.
    #[test]
    fn a_reason_is_spelt_on_the_wire_as_its_name() {
        for reason in Reason::ALL {
            let spelt = serde_json::to_value(reason).unwrap();
            assert_eq!(spelt, reason.name(), "{reason:?}");
            let read: Reason = serde_json::from_value(spelt).unwrap();
            assert_eq!(read, *reason);
        }
    }

    /// Each reason has its one code.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its code.
    ///
    /// Expected behavior:
    /// - the forty-three reasons have, in order: `unknown_command`, `unknown_option`,
    ///   `missing_option`, `invalid_value` and `invalid_usage` the code `usage`;
    ///   `unknown_name` the code `not_found`; `timed_out` the code `transient`;
    ///   `invalid_setting` the code `usage`; `internal_error` the code
    ///   `generic`; the plane's `id_conflict`, `pair`, `turn_ended`,
    ///   `repeat`, `not_holder`, `not_custodian`, `not_owed`, `no_such_turn`,
    ///   `not_held` and `fetch_unnamed` the code `refused`; the HTTP API's
    ///   `unauthenticated` the code `unauthenticated`, `foreign_host` and
    ///   `wrong_method` the code `usage`, `unknown_route` the code `not_found`,
    ///   `too_large` and `malformed` the code `invalid_input`, `unknown_space`
    ///   the code `not_found`, `not_built` the code `generic`, and `unavailable`
    ///   and `busy` the code `transient`; the plane's `built_in` the code
    ///   `refused`; a server's start's `port_taken`, `data_unusable`,
    ///   `store_unopened` and `volume_full` the code `generic`; and a leaf's
    ///   `no_session` the code `not_found`, `not_running` the code `generic`,
    ///   `unsure` the code `transient`, and `token_unreadable` and `key_unusable` the code
    ///   `generic`; and the plane's `closed`, `not_eligible`, `undeclared` and `no_power` the
    ///   code `refused`.
    #[test]
    fn each_reason_has_its_one_code() {
        let pairs: Vec<(&str, Code)> = Reason::ALL
            .iter()
            .map(|reason| (reason.name(), reason.code()))
            .collect();
        assert_eq!(
            pairs,
            [
                ("unknown_command", Code::Usage),
                ("unknown_option", Code::Usage),
                ("missing_option", Code::Usage),
                ("invalid_value", Code::Usage),
                ("invalid_usage", Code::Usage),
                ("unknown_name", Code::NotFound),
                ("timed_out", Code::Transient),
                ("invalid_setting", Code::Usage),
                ("internal_error", Code::Generic),
                ("id_conflict", Code::Refused),
                ("pair", Code::Refused),
                ("turn_ended", Code::Refused),
                ("repeat", Code::Refused),
                ("not_holder", Code::Refused),
                ("not_custodian", Code::Refused),
                ("not_owed", Code::Refused),
                ("no_such_turn", Code::Refused),
                ("not_held", Code::Refused),
                ("fetch_unnamed", Code::Refused),
                ("unauthenticated", Code::Unauthenticated),
                ("foreign_host", Code::Usage),
                ("unknown_route", Code::NotFound),
                ("wrong_method", Code::Usage),
                ("too_large", Code::InvalidInput),
                ("malformed", Code::InvalidInput),
                ("unknown_space", Code::NotFound),
                ("not_built", Code::Generic),
                ("unavailable", Code::Transient),
                ("busy", Code::Transient),
                ("built_in", Code::Refused),
                ("port_taken", Code::Generic),
                ("data_unusable", Code::Generic),
                ("store_unopened", Code::Generic),
                ("volume_full", Code::Generic),
                ("no_session", Code::NotFound),
                ("not_running", Code::Generic),
                ("unsure", Code::Transient),
                ("token_unreadable", Code::Generic),
                ("key_unusable", Code::Generic),
                ("closed", Code::Refused),
                ("not_eligible", Code::Refused),
                ("undeclared", Code::Refused),
                ("no_power", Code::Refused),
                ("settings_refused", Code::Generic),
                ("door_unreachable", Code::InvalidInput),
                ("store_untrusted", Code::Generic),
            ]
        );
    }

    /// Each reason's constructor gives the details its reason declares, and the
    /// registry's texts.
    ///
    /// Scenario: a refusal made by the constructor of each reason of `Reason::ALL`,
    /// each given texts of one letter, through a match that the compiler holds whole.
    ///
    /// Expected behavior:
    /// - the refusal's details hold its reason's declared keys, in their order, then
    ///   those its constructor names beyond them, `recorded` for `id_conflict`
    ///   and `nearest` for `undeclared` alone, and no other;
    /// - the refusal's code is its reason's;
    /// - the refusal's message and fix are its reason's.
    #[test]
    fn each_constructor_gives_the_details_its_reason_declares_and_the_registry_s_texts() {
        for reason in Reason::ALL {
            let refusal = made(*reason);
            let keys: Vec<&String> = refusal.details().keys().collect();
            let mut carried: Vec<&str> = reason.details().iter().map(|(key, _)| *key).collect();
            if *reason == Reason::IdConflict {
                carried.push("recorded");
            }
            if *reason == Reason::Undeclared {
                carried.push("nearest");
            }
            assert_eq!(keys, carried, "{reason:?}");
            assert_eq!(refusal.code(), reason.code());
            assert_eq!(
                (refusal.message(), refusal.fix()),
                (reason.message(), reason.fix())
            );
        }
    }

    /// A reason's fix never repeats its message.
    ///
    /// Scenario: every reason of `Reason::ALL`, with its message and its fix.
    ///
    /// Expected behavior:
    /// - neither text holds the other.
    #[test]
    fn a_fix_never_repeats_its_message() {
        for reason in Reason::ALL {
            let (message, fix) = (reason.message(), reason.fix());
            assert!(
                !message.contains(fix) && !fix.contains(message),
                "{reason:?} repeats its message in its fix",
            );
        }
    }
}
