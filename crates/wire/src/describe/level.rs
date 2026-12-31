// SPDX-License-Identifier: Apache-2.0
//! The level of a line of a server's log: whether a person must act before what it tells works.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The level of a line of a server's log: `error` where a person must act before what it tells
/// works, `info` for everything the server goes on from by itself.
///
/// On the wire, where a description carries it, it travels as an [`Open<Level>`](crate::Open),
/// so that a reader keeps a level a later version adds; in code it is open too, so that a match
/// keeps an arm for that level.
///
/// # Examples
///
/// ```
/// use munus_wire::Level;
///
/// assert_eq!(Level::Error.name(), "error");
/// assert_eq!(serde_json::to_string(&Level::Info)?, r#""info""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Level {
    /// The server goes on from it by itself, or it says what went well.
    Info,
    /// A person must act before it works.
    Error,
}

crate::open::read_open!(Level);

impl Level {
    /// Every level, in the order of the sum.
    pub const ALL: &'static [Self] = &[Self::Info, Self::Error];

    /// Returns the level's name, as a line says it under `level`.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Level::Info.name(), "info");
    /// ```
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Error => "error",
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Open;

    use super::Level;

    /// A level is written by its name, and read back as a level of this version or kept as an
    /// unknown one.
    ///
    /// Scenario: each level written as JSON, then read back as an open level; and the text
    /// `"warn"`, a level a later version might add, read as an open level.
    ///
    /// Expected behavior:
    /// - each level is written as its name, `"info"` and `"error"`, and reads back as itself;
    /// - `"warn"` reads as an unknown level that keeps the text `warn`.
    #[test]
    fn a_level_is_written_by_its_name_and_a_later_one_is_kept() {
        for &level in Level::ALL {
            let written = serde_json::to_string(&level).unwrap();
            assert_eq!(written, format!("\"{}\"", level.name()));
            let read: Open<Level> = serde_json::from_str(&written).unwrap();
            assert_eq!(read, Open::Known(level));
        }
        let later: Open<Level> = serde_json::from_str("\"warn\"").unwrap();
        let Open::Unknown(text) = later else {
            panic!("`warn` is no level of this version");
        };
        assert_eq!(text.as_str(), "warn");
    }
}
