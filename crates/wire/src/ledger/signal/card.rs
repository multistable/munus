// SPDX-License-Identifier: Apache-2.0
//! What a card says its address is for, in its runtime's own words: what it is called, what it
//! does and what it can be asked for (§12). The plane reads none of it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Text, expect};

/// What a card says its address is for, each a field of the card: its name, a summary, its
/// runtime's version, its skills, and the media types it accepts and gives (§12).
///
/// Each is its runtime's own words, which the plane keeps and never reads, and each may be left
/// out on its own. A card that says none of them says only how its runtime is reached.
///
/// # Examples
///
/// ```
/// use munus_wire::Card;
///
/// let line = r#"{"registration":"r1","name":"Sums","summary":"Answers sums."}"#;
/// let card: Card = serde_json::from_str(line)?;
/// assert_eq!(card.purpose.name.as_ref().map(|name| name.as_str()), Some("Sums"));
/// assert!(card.purpose.skills.is_empty() && !card.purpose.is_unsaid());
/// assert_eq!(serde_json::to_string(&card)?, line);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[non_exhaustive]
pub struct Purpose {
    /// What it is called, for a person.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    pub name: Option<Text>,
    /// What it does, in a sentence or two.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    pub summary: Option<Text>,
    /// The version its runtime gives itself.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    pub version: Option<Text>,
    /// What it can be asked for.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "expect::list"
    )]
    pub skills: Vec<Skill>,
    /// The media types it reads in a message, such as `text/plain`.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "expect::list"
    )]
    pub accepts: Vec<Text>,
    /// The media types its answers are in.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "expect::list"
    )]
    pub gives: Vec<Text>,
}

impl Purpose {
    /// Returns a purpose that says nothing.
    pub(crate) const fn unsaid() -> Self {
        Self {
            name: None,
            summary: None,
            version: None,
            skills: Vec::new(),
            accepts: Vec::new(),
            gives: Vec::new(),
        }
    }

    /// Says whether nothing is said of what the address is for.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Purpose::default().is_unsaid());
    /// ```
    #[must_use]
    pub fn is_unsaid(&self) -> bool {
        *self == Self::unsaid()
    }
}

/// One thing an address can be asked for: its id, what it is, and where they help a name for a
/// person, words it is found by, and examples of what to ask (§12).
///
/// # Examples
///
/// ```
/// use munus_wire::{Skill, Text};
///
/// let skill: Skill = serde_json::from_str(r#"{"id":"sums","summary":"Adds whole numbers."}"#)?;
/// assert_eq!(skill, Skill::new(Text::new("sums")?, Text::new("Adds whole numbers.")?));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Skill {
    /// Its id, its runtime's own.
    pub id: Text,
    /// What it is, in a sentence or two.
    pub summary: Text,
    /// What it is called, for a person, where that is not its id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Text")]
    pub name: Option<Text>,
    /// Words it is found by.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Text>,
    /// Examples of what to ask.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<Text>,
}

/// How a skill's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Skill")]
struct SkillFields {
    /// Its id.
    id: Text,
    /// What it is.
    summary: Text,
    /// What it is called.
    #[serde(default, deserialize_with = "expect::present")]
    name: Option<Text>,
    /// Words it is found by, from a list.
    #[serde(default, deserialize_with = "expect::list")]
    tags: Vec<Text>,
    /// Examples of what to ask, from a list.
    #[serde(default, deserialize_with = "expect::list")]
    examples: Vec<Text>,
}

expect::own_object!(Skill, fields SkillFields, "a skill, which is a JSON object");

impl Skill {
    /// Returns the skill `id`, which `summary` says, with no other name, no words to find it by and
    /// no example; a caller sets each it has.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Skill, Text};
    ///
    /// let mut skill = Skill::new(Text::new("sums")?, Text::new("Adds whole numbers.")?);
    /// skill.tags = vec![Text::new("arithmetic")?];
    /// assert_eq!(serde_json::to_string(&skill)?, r#"{"id":"sums","summary":"Adds whole numbers.","tags":["arithmetic"]}"#);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub const fn new(id: Text, summary: Text) -> Self {
        Self {
            id,
            summary,
            name: None,
            tags: Vec::new(),
            examples: Vec::new(),
        }
    }
}
