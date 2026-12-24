// SPDX-License-Identifier: Apache-2.0
//! A skill the program carries, as `describe skill <name>` gives it, and as the tree lists it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Text;
use crate::expect;

/// A skill the program carries, as `describe skill <name>` gives it: its name, what it is for, and
/// its text, the file as the program keeps it.
///
/// # Examples
///
/// ```
/// use munus_wire::{SkillEntry, Text};
///
/// let entry = SkillEntry::new(
///     Text::new("operating-munus")?,
///     Text::new("Operate a munus server as the space's owner.")?,
///     Text::new("---\nname: operating-munus\n---\n")?,
/// );
/// assert_eq!(entry.name(), "operating-munus");
/// assert!(entry.text().starts_with("---\n"));
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct SkillEntry {
    /// The skill's name, as its front matter and its folder give it.
    name: Text,
    /// What the skill does and when to use it, as its front matter gives it.
    description: Text,
    /// The skill's text: its file as the program keeps it, its front matter included.
    text: Text,
}

/// How a skill's entry's fields are read.
#[derive(Deserialize)]
#[serde(remote = "SkillEntry")]
struct SkillEntryFields {
    /// The skill's name.
    name: Text,
    /// What it is for.
    description: Text,
    /// Its text.
    text: Text,
}

expect::own_object!(
    SkillEntry,
    fields SkillEntryFields,
    "a skill's entry, which is a JSON object"
);

impl SkillEntry {
    /// Returns the entry of the skill `name`, which `description` says the use of, whose file is
    /// `text`.
    #[must_use]
    pub const fn new(name: Text, description: Text, text: Text) -> Self {
        Self {
            name,
            description,
            text,
        }
    }

    /// Returns the skill's name.
    #[must_use]
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    /// Returns what the skill does and when to use it.
    #[must_use]
    pub fn description(&self) -> &str {
        self.description.as_str()
    }

    /// Returns the skill's text, its file as the program keeps it.
    #[must_use]
    pub fn text(&self) -> &str {
        self.text.as_str()
    }

    /// Returns the skill as the tree lists it: its name and its description.
    #[must_use]
    pub fn listed(&self) -> TreeSkill {
        TreeSkill {
            name: self.name.clone(),
            description: self.description.clone(),
        }
    }
}

/// A skill the tree lists, by its name and its description: `describe skill <name>` gives its
/// text.
///
/// # Examples
///
/// ```
/// use munus_wire::{SkillEntry, Text};
///
/// let entry = SkillEntry::new(Text::new("operating-munus")?, Text::new("Operate munus.")?, Text::new("text")?);
/// assert_eq!(entry.listed().name.as_str(), "operating-munus");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct TreeSkill {
    /// The skill's name.
    pub name: Text,
    /// What the skill does and when to use it.
    pub description: Text,
}

/// How a skill of the tree's fields are read.
#[derive(Deserialize)]
#[serde(remote = "TreeSkill")]
struct TreeSkillFields {
    /// The skill's name.
    name: Text,
    /// What it is for.
    description: Text,
}

expect::own_object!(
    TreeSkill,
    fields TreeSkillFields,
    "a skill of the tree, which is a JSON object"
);

#[cfg(test)]
mod tests {
    use super::{SkillEntry, TreeSkill};
    use crate::Text;

    /// Returns the text `text`.
    fn text(text: &str) -> Text {
        Text::new(text).unwrap()
    }

    /// A skill's entry is written in its fields' order and read back as it was, and the tree lists
    /// it by its name and its description alone.
    ///
    /// Scenario: the entry of a skill `a-skill`, whose text holds two lines.
    ///
    /// Expected behavior:
    /// - it is written whole, its text's line break escaped as JSON writes it;
    /// - it reads back as it was;
    /// - as the tree lists it, it is written with its name and its description, and no text.
    #[test]
    fn a_skill_s_entry_reads_back_and_is_listed_without_its_text() {
        let entry = SkillEntry::new(text("a-skill"), text("Does a thing."), text("one\ntwo\n"));

        let written = serde_json::to_string(&entry).unwrap();
        let listed = serde_json::to_string(&entry.listed()).unwrap();

        assert_eq!(
            written,
            r#"{"name":"a-skill","description":"Does a thing.","text":"one\ntwo\n"}"#
        );
        assert_eq!(serde_json::from_str::<SkillEntry>(&written).unwrap(), entry);
        assert_eq!(
            listed,
            r#"{"name":"a-skill","description":"Does a thing."}"#
        );
        assert_eq!(
            serde_json::from_str::<TreeSkill>(&listed).unwrap(),
            entry.listed()
        );
    }

    /// A skill's entry with no text is refused.
    ///
    /// Scenario: an entry that gives a name and a description and no `text`.
    ///
    /// Expected behavior:
    /// - it is refused.
    #[test]
    fn a_skill_s_entry_with_no_text_is_refused() {
        let untold = r#"{"name":"a-skill","description":"Does a thing."}"#;

        assert!(serde_json::from_str::<SkillEntry>(untold).is_err());
    }
}
