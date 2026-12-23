// SPDX-License-Identifier: Apache-2.0
//! The exit classes: the number a command exits with, one of eight; and the codes, each of which sets one.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::expect;

/// One of the eight classes a command exits with, each with its number and its meaning.
///
/// The sum is closed for good: a ninth class would change what every script
/// that reads a command's exit status sees. A success has class `0`; a
/// refusal has the class its [`Code`] sets.
///
/// # Examples
///
/// ```
/// use munus_wire::ExitClass;
///
/// assert_eq!(ExitClass::Refused.number(), 4);
/// assert_eq!(ExitClass::Refused.meaning(), "refused by state or rule");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ExitClass {
    /// `0`: the command did what was asked.
    Success,
    /// `1`: a refusal that no other class describes.
    Generic,
    /// `2`: the command was called in a form it does not take.
    Usage,
    /// `3`: what the command was asked about does not exist.
    NotFound,
    /// `4`: the plane's state or one of its rules refused the act.
    Refused,
    /// `5`: the caller is not authenticated.
    Unauthenticated,
    /// `6`: the input does not have the shape the command takes.
    InvalidInput,
    /// `7`: the command could not finish, and the same call may succeed later.
    Transient,
}

impl ExitClass {
    /// Returns the number the command exits with.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ExitClass::Success.number(), 0);
    /// assert_eq!(munus_wire::ExitClass::Transient.number(), 7);
    /// ```
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Generic => 1,
            Self::Usage => 2,
            Self::NotFound => 3,
            Self::Refused => 4,
            Self::Unauthenticated => 5,
            Self::InvalidInput => 6,
            Self::Transient => 7,
        }
    }

    /// Returns what the class means, in the words of the contract for the command line.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ExitClass::NotFound.meaning(), "not found");
    /// ```
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Generic => "generic",
            Self::Usage => "usage",
            Self::NotFound => "not found",
            Self::Refused => "refused by state or rule",
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidInput => "invalid input",
            Self::Transient => "transient",
        }
    }
}

/// The class of a refusal, which sets the command's exit class.
///
/// The sum is closed for good, on the wire too: each code is one exit class
/// but success, and a new code would be a ninth class. No field beside it says
/// whether a retry can help: [`Code::Transient`] is the one code under which it
/// can, and the literal retry is then a next action.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, ExitClass};
///
/// assert_eq!(Code::NotFound.exit_class(), ExitClass::NotFound);
/// assert_eq!(serde_json::to_string(&Code::InvalidInput)?, r#""invalid_input""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// A refusal that no other code describes.
    Generic,
    /// The command was called in a form it does not take.
    Usage,
    /// What the command was asked about does not exist.
    NotFound,
    /// The plane's state or one of its rules refused the act.
    Refused,
    /// The caller is not authenticated.
    Unauthenticated,
    /// The input does not have the shape the command takes.
    InvalidInput,
    /// The command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing.
    Transient,
}

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = expect::string(deserializer, "a code")?;
        Self::ALL
            .into_iter()
            .find(|code| code.name() == name)
            .ok_or_else(|| {
                let names: Vec<String> = Self::ALL
                    .iter()
                    .map(|code| format!("`{}`", code.name()))
                    .collect();
                expect::refuse(
                    &format_args!("a code, one of {}", names.join(", ")),
                    &expect::quoted(&name),
                )
            })
    }
}

impl Code {
    /// Every code, in the order of the exit classes they set.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::ALL.len(), 7);
    /// ```
    pub const ALL: [Self; 7] = [
        Self::Generic,
        Self::Usage,
        Self::NotFound,
        Self::Refused,
        Self::Unauthenticated,
        Self::InvalidInput,
        Self::Transient,
    ];

    /// Returns the code's name, which is how it is spelt on the wire.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::NotFound.name(), "not_found");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Generic => "generic",
            Self::Usage => "usage",
            Self::NotFound => "not_found",
            Self::Refused => "refused",
            Self::Unauthenticated => "unauthenticated",
            Self::InvalidInput => "invalid_input",
            Self::Transient => "transient",
        }
    }

    /// Returns what the code means, in a sentence: what its page and `describe <code>` say.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::NotFound.meaning(), "What the command was asked about does not exist.");
    /// ```
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        match self {
            Self::Generic => "A refusal that no other code describes.",
            Self::Usage => "The command was called in a form it does not take.",
            Self::NotFound => "What the command was asked about does not exist.",
            Self::Refused => "The plane's state or one of its rules refused the act.",
            Self::Unauthenticated => "The caller is not authenticated.",
            Self::InvalidInput => "The input does not have the shape the command takes.",
            Self::Transient => {
                "The command could not finish, and the same call may succeed later. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing."
            }
        }
    }

    /// Returns the exit class that the code sets.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Code::Usage.exit_class().number(), 2);
    /// ```
    #[must_use]
    pub const fn exit_class(self) -> ExitClass {
        match self {
            Self::Generic => ExitClass::Generic,
            Self::Usage => ExitClass::Usage,
            Self::NotFound => ExitClass::NotFound,
            Self::Refused => ExitClass::Refused,
            Self::Unauthenticated => ExitClass::Unauthenticated,
            Self::InvalidInput => ExitClass::InvalidInput,
            Self::Transient => ExitClass::Transient,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ExitClass;

    const EVERY: [ExitClass; 8] = [
        ExitClass::Success,
        ExitClass::Generic,
        ExitClass::Usage,
        ExitClass::NotFound,
        ExitClass::Refused,
        ExitClass::Unauthenticated,
        ExitClass::InvalidInput,
        ExitClass::Transient,
    ];

    /// The eight exit classes are numbered from zero to seven, each with the meaning
    /// the contract gives it.
    ///
    /// Scenario: every member of `ExitClass`, in the order of its number, each with
    /// its number and its meaning.
    ///
    /// Expected behavior:
    /// - the classes read, in order, 0 `success`, 1 `generic`, 2 `usage`,
    ///   3 `not found`, 4 `refused by state or rule`, 5 `unauthenticated`,
    ///   6 `invalid input` and 7 `transient`.
    #[test]
    fn the_eight_classes_are_numbered_zero_to_seven_with_the_contract_s_meanings() {
        let table: Vec<(u8, &str)> = EVERY
            .iter()
            .map(|class| (class.number(), class.meaning()))
            .collect();
        assert_eq!(
            table,
            [
                (0, "success"),
                (1, "generic"),
                (2, "usage"),
                (3, "not found"),
                (4, "refused by state or rule"),
                (5, "unauthenticated"),
                (6, "invalid input"),
                (7, "transient"),
            ]
        );
    }
}
