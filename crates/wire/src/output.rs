// SPDX-License-Identifier: Apache-2.0
//! The one output: what every command prints, one JSON value on one line.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use crate::line::{Is, NextAction, OutputError, Refused, Success, Written};
use crate::{Error, ExitClass, Refusal, Text};

/// How deep a line nests at most, in arrays and objects, the line itself counted: as deep as a reader reads.
const DEPTH: usize = 127;

/// What every command prints: one JSON value, written as one line.
///
/// On the wire its fields are `ok`, `command`, `args`, then `result` when
/// `ok` is `true`, or `error` and `fix` when it is `false`, then
/// `next_actions`. `ok` is written from the [`Outcome`], so a success with an
/// error, or a refusal with a result, cannot be made; a line whose `ok`
/// disagrees with what it carries is refused when it is read. A key given
/// twice in the line, in its `error` or in a next action is refused; inside
/// `args`, `details` or `result` the last one wins. A field that a later
/// version adds is ignored when read, and not written back. An output is made
/// by [`Output::new`] or read from a line, and its parts are read through
/// methods, so that none is ever one that a reader refuses.
///
/// # Examples
///
/// ```
/// use serde_json::{json, Map};
/// use munus_wire::{NextAction, Outcome, Output, Text};
///
/// let output = Output::new(
///     Text::new("describe")?,
///     Outcome::Result { args: Map::new(), result: json!({ "paths": 0 }) },
///     vec![NextAction::new(Text::new("munus describe describe")?, Text::new("Describe one command")?)],
/// )?;
/// let line = output.line()?;
/// assert_eq!(
///     line,
///     r#"{"ok":true,"command":"describe","args":{},"result":{"paths":0},"next_actions":[{"command":"munus describe describe","description":"Describe one command"}]}"#,
/// );
/// assert_eq!(serde_json::from_str::<Output>(&line)?, output);
/// assert_eq!(output.exit_class().number(), 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Output {
    command: Text,
    outcome: Outcome,
    next_actions: Vec<NextAction>,
}

/// Whether a command did what was asked: what it returns, or how it refused, with the arguments it was given.
///
/// # Examples
///
/// ```
/// use munus_wire::{Outcome, Refusal, Text};
///
/// let outcome = Outcome::Refusal { args: None, refusal: Refusal::unknown_command(&Text::new("clam")?) };
/// assert!(matches!(outcome, Outcome::Refusal { args: None, .. }));
/// # Ok::<(), munus_wire::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The command did what was asked.
    Result {
        /// The arguments the command ran with, by name, and an empty map when it was given none.
        args: Map<String, Value>,
        /// What the command returns, of the shape its leaf declares.
        result: Value,
    },
    /// The command did not do what was asked.
    Refusal {
        /// The arguments the command was given, by name; [`None`] only when
        /// the line was refused before its arguments were resolved.
        args: Option<Map<String, Value>>,
        /// What the command says of the refusal.
        refusal: Refusal,
    },
}

impl Output {
    /// Returns the output of the command at `command`, with its outcome and the commands that may follow.
    ///
    /// # Errors
    ///
    /// [`Error::TooDeep`] when the line would nest deeper than 127 arrays and
    /// objects, the line itself counted, which is as deep as a reader reads.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Outcome, Output, Refusal, Text};
    ///
    /// let refused = Outcome::Refusal { args: None, refusal: Refusal::unknown_command(&Text::new("clam")?) };
    /// let output = Output::new(Text::new("clam")?, refused, Vec::new())?;
    /// assert_eq!(output.exit_class().number(), 2);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    pub fn new(
        command: Text,
        outcome: Outcome,
        next_actions: Vec<NextAction>,
    ) -> Result<Self, Error> {
        let output = Self {
            command,
            outcome,
            next_actions,
        };
        if output.depth() > DEPTH {
            Err(Error::TooDeep)
        } else {
            Ok(output)
        }
    }

    /// Returns the output as a line carried it, which a reader has read no deeper than it reads.
    pub(crate) const fn read(
        command: Text,
        outcome: Outcome,
        next_actions: Vec<NextAction>,
    ) -> Self {
        Self {
            command,
            outcome,
            next_actions,
        }
    }

    /// Returns the path of the command, as it was called.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Outcome, Output, Text};
    ///
    /// let outcome = Outcome::Result { args: serde_json::Map::new(), result: serde_json::Value::Null };
    /// assert_eq!(Output::new(Text::new("describe")?, outcome, Vec::new())?.command().as_str(), "describe");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn command(&self) -> &Text {
        &self.command
    }

    /// Returns whether the command did what was asked, with the arguments it was given.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Outcome, Output, Text};
    ///
    /// let outcome = Outcome::Result { args: serde_json::Map::new(), result: serde_json::Value::Null };
    /// let output = Output::new(Text::new("describe")?, outcome, Vec::new())?;
    /// assert!(matches!(output.outcome(), Outcome::Result { .. }));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn outcome(&self) -> &Outcome {
        &self.outcome
    }

    /// Returns the commands that may follow.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Outcome, Output, Text};
    ///
    /// let outcome = Outcome::Result { args: serde_json::Map::new(), result: serde_json::Value::Null };
    /// assert!(Output::new(Text::new("describe")?, outcome, Vec::new())?.next_actions().is_empty());
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn next_actions(&self) -> &[NextAction] {
        &self.next_actions
    }

    /// Returns the class the command exits with: success, or the class its refusal's code sets.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Outcome, Output, Refusal, Text};
    ///
    /// let refused = Outcome::Refusal { args: Some(serde_json::Map::new()), refusal: Refusal::unknown_name(&Text::new("x")?) };
    /// assert_eq!(Output::new(Text::new("describe")?, refused, Vec::new())?.exit_class().number(), 3);
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn exit_class(&self) -> ExitClass {
        match &self.outcome {
            Outcome::Result { .. } => ExitClass::Success,
            Outcome::Refusal { refusal, .. } => refusal.code().exit_class(),
        }
    }

    /// Returns how deep the line nests, in arrays and objects, the line itself counted.
    fn depth(&self) -> usize {
        let free = match &self.outcome {
            Outcome::Result { args, result } => {
                nesting(&Value::Object(args.clone())).max(nesting(result))
            }
            Outcome::Refusal { args, refusal } => args
                .as_ref()
                .map_or(0, |args| nesting(&Value::Object(args.clone())))
                .max(1 + nesting(&Value::Object(refusal.details().clone()))),
        };
        let next = if self.next_actions.is_empty() { 1 } else { 2 };
        1 + free.max(next)
    }
}

/// Returns how deep `value` nests, in arrays and objects: none for a scalar.
/// It walks with a list of its own, so that no depth stops it.
fn nesting(value: &Value) -> usize {
    let mut deepest = 0;
    let mut waiting = vec![(value, 1)];
    while let Some((value, at)) = waiting.pop() {
        match value {
            Value::Array(items) => {
                deepest = deepest.max(at);
                waiting.extend(items.iter().map(|item| (item, at + 1)));
            }
            Value::Object(fields) => {
                deepest = deepest.max(at);
                waiting.extend(fields.values().map(|field| (field, at + 1)));
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    deepest
}

impl Output {
    /// Returns the output as its line, in the written form, without the end of the line: the one way a program writes it.
    ///
    /// A program prints this and then one `\n`, and writes an output in no
    /// other way. In a string, besides what JSON requires, the line writes as
    /// `\u` and four lower-case hexadecimal digits delete (U+007F), the C1
    /// controls (U+0080 to U+009F, the next line among them), the line and
    /// paragraph separators (U+2028, U+2029), and the bidirectional controls
    /// (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), so that
    /// every reader of lines sees one line, and a terminal that shows it is
    /// sent no control. Every other character is written as it is. A reader
    /// accepts a line written either way, and reads the same output.
    ///
    /// # Errors
    ///
    /// The error of the JSON library, which an output that [`Output::new`]
    /// made or a reader read does not give.
    ///
    /// # Examples
    ///
    /// ```
    /// use serde_json::Map;
    /// use munus_wire::{Outcome, Output, Text};
    ///
    /// let output = Output::new(
    ///     Text::new("describe")?,
    ///     Outcome::Result { args: Map::new(), result: serde_json::json!("a\u{2028}b") },
    ///     Vec::new(),
    /// )?;
    /// let line = output.line()?;
    /// assert_eq!(line, r#"{"ok":true,"command":"describe","args":{},"result":"a\u2028b","next_actions":[]}"#);
    /// assert_eq!(serde_json::from_str::<Output>(&line)?, output);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn line(&self) -> Result<String, serde_json::Error> {
        let mut written = Vec::new();
        self.serialize(&mut serde_json::Serializer::with_formatter(
            &mut written,
            Written,
        ))?;
        String::from_utf8(written).map_err(serde::ser::Error::custom)
    }
}

impl Serialize for Output {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let command = Cow::Borrowed(&self.command);
        let next_actions = Cow::Borrowed(self.next_actions.as_slice());
        match &self.outcome {
            Outcome::Result { args, result } => Success {
                ok: Is,
                command,
                args: Cow::Borrowed(args),
                result: Cow::Borrowed(result),
                next_actions,
            }
            .serialize(serializer),
            Outcome::Refusal { args, refusal } => {
                let (message, fix) = refusal.texts();
                Refused {
                    ok: Is,
                    command,
                    args: args.as_ref().map(Cow::Borrowed),
                    error: OutputError {
                        code: refusal.code(),
                        reason: Cow::Borrowed(refusal.reason()),
                        answers: refusal.answers().map(Cow::Borrowed),
                        message: Cow::Borrowed(message),
                        details: Cow::Borrowed(refusal.details()),
                    },
                    fix: Cow::Borrowed(fix),
                    next_actions,
                }
                .serialize(serializer)
            }
        }
    }
}

impl JsonSchema for Output {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Output")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "What every command prints: one JSON value, written as one line.",
            "oneOf": [generator.subschema_for::<Success>(), generator.subschema_for::<Refused>()]
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::{DEPTH, Outcome, Output};
    use crate::{Error, Text};

    /// Returns a success whose result nests `depth` arrays deep.
    fn nested(depth: usize) -> Result<Output, Error> {
        let mut result = Value::Null;
        for _ in 0..depth {
            result = json!([result]);
        }
        let outcome = Outcome::Result {
            args: Map::new(),
            result,
        };
        Output::new(Text::new("describe").unwrap(), outcome, Vec::new())
    }

    /// A writer makes a line as deep as a reader reads, and no deeper.
    ///
    /// Scenario: a success whose result nests arrays so that its line is 127 arrays
    /// and objects deep, the line itself counted, which is as deep as a reader reads;
    /// and one whose result nests one array more.
    ///
    /// Expected behavior:
    /// - the line 127 deep is written and read back as the same output;
    /// - `Output::new` refuses the deeper one with `Error::TooDeep`.
    #[test]
    fn a_writer_makes_a_line_as_deep_as_a_reader_reads_and_no_deeper() {
        let deepest = nested(DEPTH - 1).unwrap();
        let line = serde_json::to_string(&deepest).unwrap();
        assert_eq!(serde_json::from_str::<Output>(&line).unwrap(), deepest);
        assert_eq!(nested(DEPTH), Err(Error::TooDeep));
    }

    /// A reader refuses a line one deeper than a writer makes.
    ///
    /// Scenario: a success written by hand whose result nests 127 arrays, so that its
    /// line is 128 deep, the line itself counted: one deeper than any writer makes.
    ///
    /// Expected behavior:
    /// - the reader refuses it, saying first `recursion limit exceeded`.
    #[test]
    fn a_reader_refuses_a_line_one_deeper_than_a_writer_makes() {
        let mut result = String::from("null");
        for _ in 0..DEPTH {
            result = format!("[{result}]");
        }
        let line = format!(
            r#"{{"ok":true,"command":"describe","args":{{}},"result":{result},"next_actions":[]}}"#
        );
        let refused = serde_json::from_str::<Output>(&line)
            .unwrap_err()
            .to_string();
        assert!(refused.starts_with("recursion limit exceeded"), "{refused}");
    }
}
