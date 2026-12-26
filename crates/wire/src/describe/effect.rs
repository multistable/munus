// SPDX-License-Identifier: Apache-2.0
//! What a leaf of the command tree does to the plane.

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::Open;

/// What a leaf does to the plane: exactly one of four, in order of consequence.
///
/// A later version may add an effect, so a crate other than this one matches
/// it with a wildcard arm, and asks what it needs of an effect through the
/// methods below, which this crate holds whole.
///
/// # Examples
///
/// ```
/// assert_eq!(serde_json::to_string(&munus_wire::Effect::Destructive)?, r#""destructive""#);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Effect {
    /// The leaf reads, and changes nothing.
    Read,
    /// The leaf sends a signal, such as a heartbeat.
    Signal,
    /// The leaf performs one act.
    Act,
    /// The leaf performs an act that cannot be undone. It is planned first, and applied only by the
    /// digest of that plan.
    Destructive,
}

impl Effect {
    /// Every effect, in order of consequence.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::Effect::ALL.first(), Some(&munus_wire::Effect::Read));
    /// ```
    pub const ALL: &'static [Self] = &[Self::Read, Self::Signal, Self::Act, Self::Destructive];

    /// Returns whether a leaf of this effect changes nothing: a read.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Effect::Read.read_only());
    /// assert!(!munus_wire::Effect::Signal.read_only());
    /// ```
    #[must_use]
    pub const fn read_only(self) -> bool {
        match self {
            Self::Read => true,
            Self::Signal | Self::Act | Self::Destructive => false,
        }
    }

    /// Returns whether a leaf of this effect cannot be undone, and so is planned and applied by its
    /// digest.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Effect::Destructive.destructive());
    /// assert!(!munus_wire::Effect::Act.destructive());
    /// ```
    #[must_use]
    pub const fn destructive(self) -> bool {
        match self {
            Self::Destructive => true,
            Self::Read | Self::Signal | Self::Act => false,
        }
    }
}

impl<'de> Deserialize<'de> for Open<Effect> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        crate::open::read(deserializer)
    }
}

#[cfg(test)]
mod tests {
    use super::Effect;

    /// `Effect::ALL` holds every effect, in order of consequence.
    ///
    /// Scenario: `Effect::ALL`, written as JSON, beside the schema that `Effect`
    /// derives.
    ///
    /// Expected behavior:
    /// - the list is written `["read","signal","act","destructive"]`;
    /// - the schema's sum has as many members as the list.
    #[test]
    fn the_list_holds_every_effect_in_order_of_consequence() {
        let spelt = serde_json::to_string(Effect::ALL).unwrap();
        assert_eq!(spelt, r#"["read","signal","act","destructive"]"#);
        let schema = serde_json::to_value(schemars::schema_for!(Effect)).unwrap();
        assert_eq!(schema["oneOf"].as_array().unwrap().len(), Effect::ALL.len());
    }

    /// Only a read is read only, and only a destructive leaf is destructive.
    ///
    /// Scenario: each effect of `Effect::ALL`, with whether it is read only and
    /// whether it is destructive.
    ///
    /// Expected behavior:
    /// - `read` is read only and not destructive;
    /// - `signal` and `act` are neither;
    /// - `destructive` is destructive and not read only.
    #[test]
    fn a_read_alone_is_read_only_and_a_destructive_leaf_alone_is_destructive() {
        let hints: Vec<(bool, bool)> = Effect::ALL
            .iter()
            .map(|effect| (effect.read_only(), effect.destructive()))
            .collect();
        assert_eq!(
            hints,
            [(true, false), (false, false), (false, false), (false, true)]
        );
    }
}
