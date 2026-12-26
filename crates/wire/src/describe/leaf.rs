// SPDX-License-Identifier: Apache-2.0
//! The description of a leaf of the command tree.

use std::num::NonZeroU32;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::{Argument, Effect};
use crate::expect;
use crate::pairing::{Details, answered, check_code, coded};
use crate::{Answers, Code, Open, Path, Reason, Text};

/// What a leaf of the command tree declares: what `describe <path>` and `<path> --help` print short and `describe <path> --full` whole, what the census checks, and what the tools for the Model Context Protocol are generated from.
///
/// [`Leaf::new`] and [`Leaf::declare`] make a whole one, and [`Leaf::short`] a short one, whose
/// `parameters`, `result` and `timeout_seconds` are `None`.
///
/// # Examples
///
/// ```
/// use std::num::NonZeroU32;
///
/// use serde_json::json;
/// use munus_wire::{Effect, Leaf, LeafError, Path, Reason, Text};
///
/// let mut leaf = Leaf::new(
///     Path::new("describe")?,
///     Text::new("Describes a command, or a name that a reader meets.")?,
///     Text::new("munus describe <name>")?,
///     Effect::Read,
///     NonZeroU32::MIN,
/// );
/// leaf.declare(serde_json::from_value(json!({
///     "type": "object",
///     "properties": { "name": { "description": "The name to describe.", "type": "string" } },
/// }))?)?;
/// assert_eq!(leaf.arguments[0].description(), "The name to describe.");
/// leaf.errors.push(LeafError::from(Reason::UnknownName));
/// let line = serde_json::to_string(&leaf)?;
/// assert_eq!(serde_json::from_str::<Leaf>(&line)?, leaf);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct Leaf {
    /// The leaf's path in the tree: lower-case words of letters, digits and hyphens, one space apart.
    pub path: Path,
    /// What the leaf does, in the plane's voice.
    pub description: Text,
    /// The call, with each parameter written `<name>`.
    pub template: Text,
    /// Each argument of the leaf, as its `parameters` declare it.
    pub arguments: Vec<Argument>,
    /// The JSON Schema of the leaf's parameters. Absent from a short description.
    ///
    /// Give them by [`Leaf::declare`], which makes `arguments` of them; a plain write leaves
    /// `arguments` as they were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        with = "Map<String, Value>",
        description = "The JSON Schema of the leaf's parameters. Absent from a short description."
    )]
    pub parameters: Option<Map<String, Value>>,
    /// The JSON Schema of the leaf's result. Absent from a short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Map<String, Value>")]
    pub result: Option<Map<String, Value>>,
    /// Commands that run as they are written: in a short description, at most the first two.
    pub examples: Vec<Text>,
    /// What the leaf does to the plane.
    pub effect: Open<Effect>,
    /// The refusals the leaf can give: in a short description, each by its reason alone.
    pub errors: Vec<LeafError>,
    /// The longest the leaf runs, in whole seconds, before it prints its output; at it, the leaf refuses with the code `transient` and gives the literal retry as a next action. Absent from a short description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(schema_with = "timeout")]
    pub timeout_seconds: Option<NonZeroU32>,
}

/// How a leaf's fields are read, each by a reader that says what it expected in plain words.
#[derive(Deserialize)]
#[serde(remote = "Leaf")]
struct LeafFields {
    /// The leaf's path.
    path: Path,
    /// What the leaf does.
    description: Text,
    /// The call.
    template: Text,
    /// Its arguments, from a list.
    #[serde(deserialize_with = "expect::list")]
    arguments: Vec<Argument>,
    /// The schema of its parameters, from an object, where the line carries it.
    #[serde(default, deserialize_with = "schema")]
    parameters: Option<Map<String, Value>>,
    /// The schema of its result, from an object, where the line carries it.
    #[serde(default, deserialize_with = "schema")]
    result: Option<Map<String, Value>>,
    /// Its examples, from a list.
    #[serde(deserialize_with = "expect::list")]
    examples: Vec<Text>,
    /// Its effect.
    effect: Open<Effect>,
    /// Its refusals, from a list.
    #[serde(deserialize_with = "expect::list")]
    errors: Vec<LeafError>,
    /// Its timeout, a whole number from 1 to 4294967295, where the line carries it.
    #[serde(default, deserialize_with = "seconds")]
    timeout_seconds: Option<NonZeroU32>,
}

/// Reads a schema that a leaf's line carries, an object and never `null`.
fn schema<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Map<String, Value>>, D::Error> {
    expect::object(deserializer).map(Some)
}

/// Reads a timeout that a leaf's line carries, a whole number and never `null`.
fn seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<NonZeroU32>, D::Error> {
    expect::seconds(deserializer).map(Some)
}

expect::own_object!(Leaf, fields LeafFields, "a leaf, which is a JSON object");

impl Leaf {
    /// The most examples that a short description gives.
    pub const EXAMPLES: usize = 2;

    /// Returns the leaf at `path`, with an empty schema of its parameters and of its result, and no argument, no example and no error yet.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroU32;
    ///
    /// use munus_wire::{Effect, Leaf, Path, Text};
    ///
    /// let leaf = Leaf::new(Path::new("describe")?, Text::new("Describes a name.")?, Text::new("munus describe <name>")?, Effect::Read, NonZeroU32::MIN);
    /// assert!(leaf.arguments.is_empty() && leaf.errors.is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn new(
        path: Path,
        description: Text,
        template: Text,
        effect: Effect,
        timeout_seconds: NonZeroU32,
    ) -> Self {
        Self {
            path,
            description,
            template,
            arguments: Vec::new(),
            parameters: Some(Map::new()),
            result: Some(Map::new()),
            examples: Vec::new(),
            effect: Open::Known(effect),
            errors: Vec::new(),
            timeout_seconds: Some(timeout_seconds),
        }
    }

    /// Sets the leaf's `parameters`, and its `arguments` as they declare them, so that the two say
    /// one thing; where it refuses them, the leaf stays as it was.
    ///
    /// # Errors
    ///
    /// [`Error::NotDescribed`](crate::Error::NotDescribed) when a parameter has no text as its
    /// `description`, and [`Error::EmptyText`](crate::Error::EmptyText) when that, or its name,
    /// holds no character.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroU32;
    ///
    /// use serde_json::json;
    /// use munus_wire::{Effect, Leaf, Path, Text};
    ///
    /// let mut leaf = Leaf::new(Path::new("wait")?, Text::new("Waits.")?, Text::new("munus wait [--within <within>]")?, Effect::Read, NonZeroU32::MIN);
    /// leaf.declare(serde_json::from_value(json!({
    ///     "properties": { "within": { "description": "How long.", "type": "integer", "default": 30 } },
    /// }))?)?;
    /// assert_eq!(serde_json::to_string(&leaf.arguments)?, r#"[{"name":"within","description":"How long.","required":false,"type":"integer","default":30}]"#);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn declare(&mut self, parameters: Map<String, Value>) -> Result<(), crate::Error> {
        self.arguments = Argument::declared(&parameters)?;
        self.parameters = Some(parameters);
        Ok(())
    }

    /// Returns the leaf's short description: without its schemas and its timeout, with its first
    /// examples, at most [`Leaf::EXAMPLES`], and each of its errors by its reason alone.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::num::NonZeroU32;
    ///
    /// use munus_wire::{Effect, Leaf, LeafError, Path, Reason, Text};
    ///
    /// let mut leaf = Leaf::new(Path::new("describe")?, Text::new("Describes a name.")?, Text::new("munus describe <name>")?, Effect::Read, NonZeroU32::MIN);
    /// leaf.errors.push(LeafError::from(Reason::UnknownName));
    /// assert_eq!(
    ///     serde_json::to_string(&leaf.short())?,
    ///     r#"{"path":"describe","description":"Describes a name.","template":"munus describe <name>","arguments":[],"examples":[],"effect":"read","errors":[{"reason":"unknown_name"}]}"#,
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn short(&self) -> Self {
        Self {
            path: self.path.clone(),
            description: self.description.clone(),
            template: self.template.clone(),
            arguments: self.arguments.clone(),
            parameters: None,
            result: None,
            examples: (self.examples.iter().take(Self::EXAMPLES).cloned()).collect(),
            effect: self.effect.clone(),
            errors: self.errors.iter().map(LeafError::short).collect(),
            timeout_seconds: None,
        }
    }
}

/// The schema of a timeout: a whole number of seconds, from one to the largest that 32 bits hold.
fn timeout(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "integer", "minimum": 1, "maximum": u32::MAX })
}

/// A refusal that a leaf can give: its reason and, in a whole description, its code, who can clear it and its fix.
///
/// It is made from a member of the registry, so its code, its member and its
/// fix are the registry's own. One read from the wire holds what the line
/// carried: its code is always its reason's, but its member and its fix may be
/// a later version's; and one that a short description gives holds its reason
/// alone, whose own [`Reason::code`], [`Reason::answers`] and [`Reason::fix`]
/// say the rest of one this version knows. Its fields are read through methods.
///
/// # Examples
///
/// ```
/// use munus_wire::{Code, LeafError, Reason};
///
/// let error = LeafError::from(Reason::MissingOption);
/// assert_eq!(error.code(), Some(Code::Usage));
/// assert_eq!(error.fix(), Some(Reason::MissingOption.fix()));
/// assert_eq!(serde_json::to_value(&error)?["reason"], "missing_option");
/// assert_eq!(serde_json::to_value(&error)?["answers"], "caller");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(try_from = "LeafErrorLine")]
pub struct LeafError {
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<Code>,
    reason: Open<Reason>,
    #[serde(skip_serializing_if = "Option::is_none")]
    answers: Option<Open<Answers>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fix: Option<Text>,
}

/// A refusal that a leaf can give, as it travels: read here, then checked.
#[derive(Deserialize, JsonSchema)]
#[schemars(rename = "LeafError", transform = coded("reason", Details::Absent))]
struct LeafErrorLine {
    /// The class of the refusal, which sets the exit class. Absent from a short description.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Code")]
    code: Option<Code>,
    /// The refusal, as the plane names it.
    reason: Open<Reason>,
    /// Who can clear the refusal, as a refusal's `answers` says it; a known reason gives its own member. Absent from a short description.
    #[serde(default, deserialize_with = "crate::pairing::carried")]
    #[schemars(with = "Open<Answers>")]
    answers: Option<Open<Answers>>,
    /// What to do, as an instruction. Absent from a short description.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present"
    )]
    #[schemars(with = "Text")]
    fix: Option<Text>,
}

expect::own_object!(
    LeafError,
    checked LeafErrorLine,
    "a refusal that a leaf can give, which is a JSON object"
);

impl TryFrom<LeafErrorLine> for LeafError {
    type Error = String;

    fn try_from(line: LeafErrorLine) -> Result<Self, String> {
        let answers = match line.code {
            Some(code) => {
                check_code(code, &line.reason)?;
                answered(&line.reason, line.answers)
            }
            None => line.answers,
        };
        Ok(Self {
            code: line.code,
            reason: line.reason,
            answers,
            fix: line.fix,
        })
    }
}

impl From<Reason> for LeafError {
    fn from(reason: Reason) -> Self {
        Self {
            code: Some(reason.code()),
            reason: Open::Known(reason),
            answers: Some(Open::Known(reason.answers())),
            fix: Some(Text::registered(reason.fix())),
        }
    }
}

impl LeafError {
    /// Returns the refusal by its reason alone, as a short description gives it.
    fn short(&self) -> Self {
        Self {
            code: None,
            reason: self.reason.clone(),
            answers: None,
            fix: None,
        }
    }

    /// Returns the code of the refusal, where its line carried it.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, LeafError, Reason};
    ///
    /// assert_eq!(LeafError::from(Reason::UnknownName).code(), Some(Code::NotFound));
    /// let short: LeafError = serde_json::from_str(r#"{"reason":"unknown_name"}"#)?;
    /// assert_eq!((short.code(), short.answers(), short.fix()), (None, None, None));
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    #[must_use]
    pub const fn code(&self) -> Option<Code> {
        self.code
    }

    /// Returns the reason of the refusal, known to this version or not.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{LeafError, Open, Reason};
    ///
    /// assert_eq!(LeafError::from(Reason::InvalidValue).reason(), &Open::Known(Reason::InvalidValue));
    /// ```
    #[must_use]
    pub const fn reason(&self) -> &Open<Reason> {
        &self.reason
    }

    /// Returns who can clear the refusal: the member its line carried, a later one kept as its
    /// text; where a line that carried its code carried none, its reason's own, or none for a
    /// reason this version does not know.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Answers, LeafError, Open, Reason};
    ///
    /// assert_eq!(LeafError::from(Reason::Busy).answers(), Some(&Open::Known(Answers::Operator)));
    /// ```
    #[must_use]
    pub const fn answers(&self) -> Option<&Open<Answers>> {
        self.answers.as_ref()
    }

    /// Returns what to do when the leaf gives this refusal, where its line carried it.
    ///
    /// # Examples
    ///
    /// ```
    /// let error = munus_wire::LeafError::from(munus_wire::Reason::InvalidUsage);
    /// assert_eq!(error.fix(), Some(munus_wire::Reason::InvalidUsage.fix()));
    /// ```
    #[must_use]
    pub fn fix(&self) -> Option<&str> {
        self.fix.as_ref().map(Text::as_str)
    }
}
