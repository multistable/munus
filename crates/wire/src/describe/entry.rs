// SPDX-License-Identifier: Apache-2.0
//! The entries of the registry, as `describe` gives them: a reason with its texts and the keys of its details, and a code with its exit class.

use std::borrow::Cow;
use std::fmt;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, MapAccess, Visitor};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::json;

use crate::expect::{self, Kind, Plain};
use crate::pairing::{Details, answered, check_code, check_keys, coded, paired};
use crate::{Answers, Code, Name, Open, Reason, Text};

/// A member of the registry of reasons, as its page and `describe <reason>` give it.
///
/// It is made from a member of the registry, so its texts are the plane's
/// own. One read from the wire holds what the line carried: its code is
/// always its reason's and it lists every key its reason declares, which are
/// fixed when the reason is added, but its texts may be a later version's
/// wording. Its fields are read through methods.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, Reason, ReasonEntry};
///
/// let entry = ReasonEntry::from(Reason::UnknownOption);
/// assert_eq!(entry.code(), Code::Usage);
/// assert_eq!(entry.details()[0].0.as_str(), "option");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "ReasonEntryLine")]
pub struct ReasonEntry {
    name: Open<Reason>,
    code: Code,
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<Open<Answers>>,
    message: Text,
    causes: Text,
    fix: Text,
    details: Keys,
    #[serde(skip_serializing_if = "Keys::is_empty")]
    also: Keys,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<Text>,
}

/// A member of the registry of reasons, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "ReasonEntry", transform = coded("name", Details::Keys))]
struct ReasonEntryLine {
    /// The reason's name.
    name: Open<Reason>,
    /// The code a refusal for the reason carries.
    code: Code,
    /// Who can clear a refusal for the reason, as its `answers` says; a known reason gives its own member.
    #[serde(default, deserialize_with = "crate::pairing::carried")]
    #[schemars(with = "Open<Answers>")]
    answers: Option<Open<Answers>>,
    /// What happened, which is also what the reason means.
    message: Text,
    /// The usual causes of the reason.
    causes: Text,
    /// What to do, as an instruction.
    fix: Text,
    /// The keys that the details of a refusal for the reason carry, each with its meaning, in the registry's order.
    details: Keys,
    /// The keys that a refusal for the reason also carries beyond those it declares, each with its meaning, which says what the value is and when it is carried; absent where there are none.
    #[serde(default)]
    also: Keys,
    /// The permanent address of the reason, which a problem's `type` gives; `describe` names it, and the registry's file does not.
    #[serde(default)]
    page: Option<Text>,
}

expect::own_object!(
    ReasonEntry,
    checked ReasonEntryLine,
    "a reason's entry, which is a JSON object"
);

impl TryFrom<ReasonEntryLine> for ReasonEntry {
    type Error = String;

    fn try_from(line: ReasonEntryLine) -> Result<Self, String> {
        check_code(line.code, &line.name)?;
        let answers = answered(&line.name, line.answers);
        let keys: Vec<&str> = line.details.0.iter().map(|(key, _)| key.as_str()).collect();
        check_keys(&line.name, &keys)?;
        Ok(Self {
            name: line.name,
            code: line.code,
            answers,
            message: line.message,
            causes: line.causes,
            fix: line.fix,
            details: line.details,
            also: line.also,
            page: line.page,
        })
    }
}

impl From<Reason> for ReasonEntry {
    fn from(reason: Reason) -> Self {
        Self {
            name: Open::Known(reason),
            code: reason.code(),
            answers: Some(Open::Known(reason.answers())),
            message: Text::registered(reason.message()),
            causes: Text::registered(reason.causes()),
            fix: Text::registered(reason.fix()),
            details: Keys(
                reason
                    .details()
                    .iter()
                    .map(|(key, meaning)| (Name::registered(key), Text::registered(meaning)))
                    .collect(),
            ),
            also: Keys(
                reason
                    .also()
                    .iter()
                    .map(|(key, meaning)| (Name::registered(key), Text::registered(meaning)))
                    .collect(),
            ),
            page: None,
        }
    }
}

impl ReasonEntry {
    /// Returns the reason's name, known to this version or not.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Open, Reason, ReasonEntry};
    ///
    /// assert_eq!(ReasonEntry::from(Reason::UnknownName).name(), &Open::Known(Reason::UnknownName));
    /// ```
    #[must_use]
    pub const fn name(&self) -> &Open<Reason> {
        &self.name
    }

    /// Returns the code a refusal for the reason carries.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::ReasonEntry::from(munus_wire::Reason::UnknownName).code(), munus_wire::Code::NotFound);
    /// ```
    #[must_use]
    pub const fn code(&self) -> Code {
        self.code
    }

    /// Returns who can clear a refusal for the reason: the member its line carried, a later one kept
    /// as its text; where the line carried none, the reason's own, or none for a reason this
    /// version does not know.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Answers, Open, Reason, ReasonEntry};
    ///
    /// assert_eq!(ReasonEntry::from(Reason::Busy).answers(), Some(&Open::Known(Answers::Operator)));
    /// ```
    #[must_use]
    pub const fn answers(&self) -> Option<&Open<Answers>> {
        self.answers.as_ref()
    }

    /// Returns what happened, which is also what the reason means.
    ///
    /// # Examples
    ///
    /// ```
    /// let entry = munus_wire::ReasonEntry::from(munus_wire::Reason::UnknownCommand);
    /// assert_eq!(entry.message(), munus_wire::Reason::UnknownCommand.message());
    /// ```
    #[must_use]
    pub fn message(&self) -> &str {
        self.message.as_str()
    }

    /// Returns the usual causes of the reason.
    ///
    /// # Examples
    ///
    /// ```
    /// assert!(munus_wire::ReasonEntry::from(munus_wire::Reason::InvalidUsage).causes().ends_with('.'));
    /// ```
    #[must_use]
    pub fn causes(&self) -> &str {
        self.causes.as_str()
    }

    /// Returns what to do, as an instruction.
    ///
    /// # Examples
    ///
    /// ```
    /// let entry = munus_wire::ReasonEntry::from(munus_wire::Reason::MissingOption);
    /// assert_eq!(entry.fix(), munus_wire::Reason::MissingOption.fix());
    /// ```
    #[must_use]
    pub fn fix(&self) -> &str {
        self.fix.as_str()
    }

    /// Returns the keys that the details of a refusal for the reason carry, each with its meaning, in the registry's order.
    ///
    /// # Examples
    ///
    /// ```
    /// let entry = munus_wire::ReasonEntry::from(munus_wire::Reason::InvalidValue);
    /// let keys: Vec<&str> = entry.details().iter().map(|(key, _)| key.as_str()).collect();
    /// assert_eq!(keys, ["option", "value", "expected"]);
    /// ```
    #[must_use]
    pub fn details(&self) -> &[(Name, Text)] {
        &self.details.0
    }

    /// Returns the keys that a refusal for the reason also carries beyond those it declares, each
    /// with its meaning; none for most reasons.
    ///
    /// # Examples
    ///
    /// ```
    /// let entry = munus_wire::ReasonEntry::from(munus_wire::Reason::Full);
    /// assert_eq!(entry.also()[0].0.as_str(), "holders");
    /// assert!(munus_wire::ReasonEntry::from(munus_wire::Reason::Hops).also().is_empty());
    /// ```
    #[must_use]
    pub fn also(&self) -> &[(Name, Text)] {
        &self.also.0
    }

    /// Returns the entry with the permanent address of its reason, which a problem's `type` gives:
    /// [`Problem::PAGES`](crate::Problem::PAGES), then its name.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Problem, Reason, ReasonEntry};
    ///
    /// let entry = ReasonEntry::from(Reason::Pair).paged();
    /// assert_eq!(entry.page(), Some(format!("{}pair", Problem::PAGES).as_str()));
    /// assert_eq!(ReasonEntry::from(Reason::Pair).page(), None);
    /// ```
    #[must_use]
    pub fn paged(mut self) -> Self {
        let name = match &self.name {
            Open::Known(reason) => reason.name(),
            Open::Unknown(text) => text.as_str(),
        };
        self.page = Text::new(&format!("{}{name}", crate::Problem::PAGES)).ok();
        self
    }

    /// Returns the permanent address of the reason, where the entry names it.
    #[must_use]
    pub fn page(&self) -> Option<&str> {
        self.page.as_ref().map(Text::as_str)
    }
}

/// Keys, each with its meaning, as a reason's details and an event's fields give them: an object,
/// in which a key is given once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Keys(pub(super) Vec<(Name, Text)>);

impl Keys {
    /// Whether it holds no key, so that an entry leaves out `also` where there is none.
    const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Serialize for Keys {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (key, meaning) in &self.0 {
            map.serialize_entry(key, meaning)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Keys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Plain::new(KeysVisitor, &[Kind::Object]))
    }
}

/// Reads keys, each with its meaning, as a reason's details and an event's fields give them,
/// refusing a key given twice.
struct KeysVisitor;

impl<'de> Visitor<'de> for KeysVisitor {
    type Value = Keys;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("keys, as a reason's details or an event's fields give them, an object of each key and its meaning")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Keys, A::Error> {
        let mut keys: Vec<(Name, Text)> = Vec::new();
        while let Some(key) = access.next_key::<Name>()? {
            if keys.iter().any(|(given, _)| *given == key) {
                return Err(A::Error::custom(format!("the key `{key}` is given twice")));
            }
            let meaning = access.next_value::<Text>()?;
            keys.push((key, meaning));
        }
        Ok(Keys(keys))
    }
}

impl JsonSchema for Keys {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Keys")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "propertyNames": generator.subschema_for::<Name>(),
            "additionalProperties": generator.subschema_for::<Text>()
        })
    }
}

/// A code, with the number of the exit class it sets and what it means.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, CodeEntry};
///
/// let entry = CodeEntry::from(Code::Transient);
/// assert_eq!(entry.exit_class(), 7);
/// assert_eq!(entry.meaning(), Code::Transient.meaning());
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "CodeEntryLine")]
pub struct CodeEntry {
    name: Code,
    exit_class: u8,
    meaning: Text,
}

expect::own_object!(
    CodeEntry,
    checked CodeEntryLine,
    "a code's entry, which is a JSON object"
);

/// A code, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "CodeEntry", transform = exit_classes())]
struct CodeEntryLine {
    /// The code.
    name: Code,
    /// The number of the exit class that the code sets.
    #[serde(deserialize_with = "expect::exit_class")]
    #[schemars(schema_with = "exit_class")]
    exit_class: u8,
    /// What the code means, in a sentence.
    meaning: Text,
}

/// The schema of the number of an exit class that a code sets: from one to seven.
fn exit_class(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "integer", "minimum": 1, "maximum": 7 })
}

/// Returns the schema's clause that pairs each code with the number of its exit class.
fn exit_classes() -> impl FnMut(&mut Schema) {
    let pairs = Code::ALL.iter().map(|code| {
        let then = json!({ "exit_class": { "const": code.exit_class().number() } });
        (json!(code.name()), then)
    });
    paired("name", pairs.collect())
}

impl TryFrom<CodeEntryLine> for CodeEntry {
    type Error = String;

    fn try_from(line: CodeEntryLine) -> Result<Self, String> {
        let number = line.name.exit_class().number();
        if line.exit_class == number {
            Ok(Self {
                name: line.name,
                exit_class: line.exit_class,
                meaning: line.meaning,
            })
        } else {
            Err(format!(
                "the code `{}` sets the exit class {number} alone, not {}",
                line.name.name(),
                line.exit_class
            ))
        }
    }
}

impl From<Code> for CodeEntry {
    fn from(code: Code) -> Self {
        Self {
            name: code,
            exit_class: code.exit_class().number(),
            meaning: Text::registered(code.meaning()),
        }
    }
}

impl CodeEntry {
    /// Returns the code.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::CodeEntry::from(munus_wire::Code::Usage).name(), munus_wire::Code::Usage);
    /// ```
    #[must_use]
    pub const fn name(&self) -> Code {
        self.name
    }

    /// Returns the number of the exit class that the code sets.
    ///
    /// # Examples
    ///
    /// ```
    /// assert_eq!(munus_wire::CodeEntry::from(munus_wire::Code::Usage).exit_class(), 2);
    /// ```
    #[must_use]
    pub const fn exit_class(&self) -> u8 {
        self.exit_class
    }

    /// Returns what the code means, in a sentence.
    ///
    /// # Examples
    ///
    /// ```
    /// let entry = munus_wire::CodeEntry::from(munus_wire::Code::Usage);
    /// assert_eq!(entry.meaning(), "The command was called in a form it does not take.");
    /// ```
    #[must_use]
    pub fn meaning(&self) -> &str {
        self.meaning.as_str()
    }
}
