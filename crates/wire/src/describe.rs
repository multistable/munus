// SPDX-License-Identifier: Apache-2.0
//! What `describe` returns: a leaf, the tree, a word, a reason, a code, an event of the log, a
//! server's setting, a name an output holds, a skill the program carries or the program's version.

mod argument;
mod effect;
mod entry;
mod event;
mod leaf;
mod level;
mod output;
mod setting;
mod skill;

pub use argument::Argument;
pub use effect::Effect;
pub use entry::{CodeEntry, ReasonEntry};
pub use event::EventEntry;
pub use leaf::{Leaf, LeafError};
pub use level::Level;
pub use output::{OutputEntry, OutputPlace, Placed};
pub use setting::SettingEntry;
pub use skill::{SkillEntry, TreeSkill};

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::expect::{self, Kind, Plain};
use crate::{Path, Section, Text, Unknown};

/// What `describe` returns, and what `<path> --help` prints as `describe <path>` does: one object whose one key names what it describes.
///
/// A later version may describe an eleventh kind of thing: a reader keeps it as
/// [`Description::Unknown`], with its key and its value as they came. Only a
/// description's read makes that key, an [`Unknown<Description>`], and it
/// names none of the ten.
///
/// A description written alone is not held to the depth that a reader reads,
/// as an output is by [`Output::new`](crate::Output::new): a leaf's schemas
/// and an unknown value may nest as deep as their maker wrote them. The crate
/// prints a description only as an output's result, which that holds.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, CodeEntry, Description};
///
/// let described = Description::Code(CodeEntry::from(Code::NotFound));
/// let line = serde_json::to_string(&described)?;
/// assert_eq!(
///     line,
///     r#"{"code":{"name":"not_found","exit_class":3,"meaning":"What the command was asked about does not exist."}}"#,
/// );
/// assert_eq!(serde_json::from_str::<Description>(&line)?, described);
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Description {
    /// A leaf of the command tree.
    Leaf(Box<Leaf>),
    /// Every leaf at or under the path that was asked about.
    Tree(Tree),
    /// A word of the specification.
    Word(Word),
    /// A member of the registry of reasons.
    Reason(ReasonEntry),
    /// A code, with the exit class it sets.
    Code(CodeEntry),
    /// An event of a server's log, with its level and the fields its line carries.
    Event(EventEntry),
    /// A server's setting, with what it takes, its defaults, its variable and its option.
    Setting(SettingEntry),
    /// A name an output holds, with each place it stands and what it means there.
    Output(OutputEntry),
    /// A skill the program carries, with its text.
    Skill(SkillEntry),
    /// The program's own version, as its build states it.
    Version(Text),
    /// What a later version describes and this one does not know: its key, and its value as it came.
    Unknown(Unknown<Self>, Value),
}

/// The keys that name what a description describes, so that a reader names one and never spells it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, CodeEntry, Description};
///
/// let described = Description::Code(CodeEntry::from(Code::Usage));
/// assert_eq!(described.key(), Description::CODE);
/// assert!(Description::KEYS.contains(&Description::LEAF));
/// ```
impl Description {
    /// The key of a leaf's description.
    pub const LEAF: &'static str = "leaf";
    /// The key of the tree.
    pub const TREE: &'static str = "tree";
    /// The key of a word.
    pub const WORD: &'static str = "word";
    /// The key of a reason's entry.
    pub const REASON: &'static str = "reason";
    /// The key of a code's entry.
    pub const CODE: &'static str = "code";
    /// The key of an event's entry.
    pub const EVENT: &'static str = "event";
    /// The key of a setting's entry.
    pub const SETTING: &'static str = "setting";
    /// The key of an output's entry.
    pub const OUTPUT: &'static str = "output";
    /// The key of a skill's entry.
    pub const SKILL: &'static str = "skill";
    /// The key of the program's own version.
    pub const VERSION: &'static str = "version";
    /// Every key that this version describes, in the order of the sum.
    pub const KEYS: &'static [&'static str] = &[
        Self::LEAF,
        Self::TREE,
        Self::WORD,
        Self::REASON,
        Self::CODE,
        Self::EVENT,
        Self::SETTING,
        Self::OUTPUT,
        Self::SKILL,
        Self::VERSION,
    ];

    /// Returns the key that names what the description describes: one of [`Description::KEYS`], or the key of a thing this version does not know, as it came.
    #[must_use]
    pub fn key(&self) -> &str {
        match self {
            Self::Leaf(_) => Self::LEAF,
            Self::Tree(_) => Self::TREE,
            Self::Word(_) => Self::WORD,
            Self::Reason(_) => Self::REASON,
            Self::Code(_) => Self::CODE,
            Self::Event(_) => Self::EVENT,
            Self::Setting(_) => Self::SETTING,
            Self::Output(_) => Self::OUTPUT,
            Self::Skill(_) => Self::SKILL,
            Self::Version(_) => Self::VERSION,
            Self::Unknown(key, _) => key.as_str(),
        }
    }
}

/// Every leaf at or under a path of the tree, the root included, and, for the whole tree, each
/// skill the program carries.
///
/// # Examples
///
/// ```
/// use munus_wire::{Path, Text, Tree, TreeEntry};
///
/// let tree = Tree::new(vec![TreeEntry::new(Path::new("describe")?, Text::new("Describes a name.")?)]);
/// assert_eq!(tree.leaves[0].path.as_str(), "describe");
/// assert!(tree.skills.is_empty());
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Tree {
    /// Each leaf, with its path and its description.
    pub leaves: Vec<TreeEntry>,
    /// Each skill the program carries, with its name and its description, which `describe skill <name>` gives whole: on the whole tree, never on the leaves under a path. Absent where there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<TreeSkill>,
}

/// How a tree's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Tree")]
struct TreeFields {
    /// Each leaf, from a list.
    #[serde(deserialize_with = "expect::list")]
    leaves: Vec<TreeEntry>,
    /// Each skill, from a list, where the tree lists any.
    #[serde(default, deserialize_with = "expect::list")]
    skills: Vec<TreeSkill>,
}

expect::own_object!(Tree, fields TreeFields, "a tree, which is a JSON object");

impl Tree {
    /// Returns the tree of `leaves`.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::Tree::new(Vec::new()).leaves.is_empty());
    /// ```
    #[must_use]
    pub const fn new(leaves: Vec<TreeEntry>) -> Self {
        Self {
            leaves,
            skills: Vec::new(),
        }
    }

    /// Returns the tree that lists `skills` beside its leaves.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{SkillEntry, Text, Tree};
    ///
    /// let skill = SkillEntry::new(Text::new("operating-munus")?, Text::new("Operate munus.")?, Text::new("text")?);
    /// let tree = Tree::new(Vec::new()).listing(vec![skill.listed()]);
    /// assert_eq!(tree.skills[0].name.as_str(), "operating-munus");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn listing(self, skills: Vec<TreeSkill>) -> Self {
        Self { skills, ..self }
    }
}

/// A leaf of the tree, by its path and its description.
///
/// # Examples
///
/// ```
/// use munus_wire::{Path, Text, TreeEntry};
///
/// let entry = TreeEntry::new(Path::new("task cancel")?, Text::new("Cancels a task.")?);
/// assert_eq!(entry.description.as_str(), "Cancels a task.");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct TreeEntry {
    /// The leaf's path in the tree.
    pub path: Path,
    /// What the leaf does, in the plane's voice.
    pub description: Text,
}

/// How a leaf of the tree's fields are read.
#[derive(Deserialize)]
#[serde(remote = "TreeEntry")]
struct TreeEntryFields {
    /// The leaf's path.
    path: Path,
    /// What the leaf does.
    description: Text,
}

expect::own_object!(
    TreeEntry,
    fields TreeEntryFields,
    "a leaf of the tree, which is a JSON object"
);

impl TreeEntry {
    /// Returns the entry of the leaf at `path`, which does what `description` says.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Path, Text, TreeEntry};
    ///
    /// assert_eq!(TreeEntry::new(Path::new("describe")?, Text::new("Describes a name.")?).path.as_str(), "describe");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(path: Path, description: Text) -> Self {
        Self { path, description }
    }
}

/// A word of the specification, with what it means and the section that defines it.
///
/// # Examples
///
/// ```
/// use munus_wire::{Section, Text, Word};
///
/// let word = Word::new(Text::new("seat")?, Text::new("A place that parties hold.")?, Section::new("§3.5")?);
/// assert_eq!(word.section.as_str(), "§3.5");
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Word {
    /// The word, as the specification writes it.
    pub word: Text,
    /// What the word means.
    pub meaning: Text,
    /// The section of the specification that defines the word, as it writes one, such as `§4.6` or `Appendix B`.
    pub section: Section,
}

/// How a word's fields are read.
#[derive(Deserialize)]
#[serde(remote = "Word")]
struct WordFields {
    /// The word.
    word: Text,
    /// What it means.
    meaning: Text,
    /// The section that defines it.
    section: Section,
}

expect::own_object!(Word, fields WordFields, "a word, which is a JSON object");

impl Word {
    /// Returns the word `word`, which means `meaning` and which `section` defines.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Section, Text, Word};
    ///
    /// let word = Word::new(Text::new("seat")?, Text::new("A place that parties hold.")?, Section::new("§3.5")?);
    /// assert_eq!(word.word.as_str(), "seat");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(word: Text, meaning: Text, section: Section) -> Self {
        Self {
            word,
            meaning,
            section,
        }
    }
}

impl Serialize for Description {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(1))?;
        match self {
            Self::Leaf(leaf) => map.serialize_entry(Self::LEAF, leaf)?,
            Self::Tree(tree) => map.serialize_entry(Self::TREE, tree)?,
            Self::Word(word) => map.serialize_entry(Self::WORD, word)?,
            Self::Reason(reason) => map.serialize_entry(Self::REASON, reason)?,
            Self::Code(code) => map.serialize_entry(Self::CODE, code)?,
            Self::Event(event) => map.serialize_entry(Self::EVENT, event)?,
            Self::Setting(setting) => map.serialize_entry(Self::SETTING, setting)?,
            Self::Output(output) => map.serialize_entry(Self::OUTPUT, output)?,
            Self::Skill(skill) => map.serialize_entry(Self::SKILL, skill)?,
            Self::Version(version) => map.serialize_entry(Self::VERSION, version)?,
            Self::Unknown(name, value) => map.serialize_entry(name, value)?,
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Description {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(Described, &[Kind::Object]))
    }
}

/// Reads a description: one key, which names what it describes, and its value.
struct Described;

impl<'de> Visitor<'de> for Described {
    type Value = Description;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a description, which is a JSON object of one key")
    }

    fn visit_map<A: MapAccess<'de>>(self, access: A) -> Result<Description, A::Error> {
        let one = "a description holds one key, which names what it describes";
        crate::open::one_key(access, one, |key, access| {
            Ok(match key.as_str() {
                Description::LEAF => Description::Leaf(access.next_value()?),
                Description::TREE => Description::Tree(access.next_value()?),
                Description::WORD => Description::Word(access.next_value()?),
                Description::REASON => Description::Reason(access.next_value()?),
                Description::CODE => Description::Code(access.next_value()?),
                Description::EVENT => Description::Event(access.next_value()?),
                Description::SETTING => Description::Setting(access.next_value()?),
                Description::OUTPUT => Description::Output(access.next_value()?),
                Description::SKILL => Description::Skill(access.next_value()?),
                Description::VERSION => Description::Version(access.next_value()?),
                _ => {
                    let name = Unknown::read(key).map_err(A::Error::custom)?;
                    Description::Unknown(name, access.next_value()?)
                }
            })
        })
    }
}

impl JsonSchema for Description {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Description")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let members = [
            generator.subschema_for::<Leaf>(),
            generator.subschema_for::<Tree>(),
            generator.subschema_for::<Word>(),
            generator.subschema_for::<ReasonEntry>(),
            generator.subschema_for::<CodeEntry>(),
            generator.subschema_for::<EventEntry>(),
            generator.subschema_for::<SettingEntry>(),
            generator.subschema_for::<OutputEntry>(),
            generator.subschema_for::<SkillEntry>(),
            crate::open::described(
                generator.subschema_for::<Text>(),
                Some("The program's own version, as its build states it."),
            ),
        ];
        crate::open::keyed_schema(
            "What `describe` returns: one object whose one key names what it describes.",
            Self::KEYS.iter().copied().zip(members).collect(),
            Self::KEYS,
        )
    }
}
