// SPDX-License-Identifier: Apache-2.0
//! The output as it travels: the two forms of the one line, from which both its serialisation and its schema are derived, and the writing of the line.
//!
//! Each form is one struct whose fields borrow when an output is written and
//! own when one is read, so that what is written, what is read and what the
//! schema says have one source.

use std::borrow::Cow;
use std::io;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::{Error as _, Unexpected};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::ser::Formatter;
use serde_json::{Map, Value};

use crate::expect;
use crate::pairing::{Details, coded};
use crate::{Answers, Code, Open, Reason, Text};

/// The characters beyond what JSON requires that a string of the line holds
/// as `\uXXXX`, as ranges: delete and the C1 controls, which a terminal acts
/// on; the Arabic letter mark; the left-to-right and right-to-left marks; the
/// line and paragraph separators, which readers of lines take as a line's
/// end, and the bidirectional embeddings and overrides; and the bidirectional
/// isolates. The next line (U+0085) is among the C1 controls.
const ESCAPED: [(char, char); 5] = [
    ('\u{7f}', '\u{9f}'),
    ('\u{61c}', '\u{61c}'),
    ('\u{200e}', '\u{200f}'),
    ('\u{2028}', '\u{202e}'),
    ('\u{2066}', '\u{2069}'),
];

/// Whether a string of the line holds `character` as `\uXXXX`, beyond what JSON requires.
fn escaped(character: char) -> bool {
    ESCAPED
        .iter()
        .any(|(first, last)| (*first..=*last).contains(&character))
}

/// The written form: JSON with no space between tokens, as the formatter's defaults write it, and in a string each character of [`ESCAPED`] as `\uXXXX`.
pub(crate) struct Written;

impl Formatter for Written {
    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        let mut from = 0;
        for (at, character) in fragment.char_indices() {
            if escaped(character) {
                writer.write_all(fragment.get(from..at).unwrap_or_default().as_bytes())?;
                write!(writer, "\\u{:04x}", u32::from(character))?;
                from = at + character.len_utf8();
            }
        }
        writer.write_all(fragment.get(from..).unwrap_or_default().as_bytes())
    }
}

/// A command that may follow, written so that it runs as it is.
///
/// A template, whose parameters are written `<name>`, is a leaf's
/// `template`, never a next action. The command tree's census holds that
/// each next action is a command of the tree, which only the tree can parse.
///
/// A parameter's type is the one the named command's `parameters` give it.
///
/// # Examples
///
/// ```
/// use munus_wire::{NextAction, Text};
///
/// let next = NextAction::new(Text::new("munus describe describe")?, Text::new("Describe one command")?);
/// assert_eq!(
///     serde_json::to_string(&next)?,
///     r#"{"command":"munus describe describe","description":"Describe one command"}"#,
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[non_exhaustive]
pub struct NextAction {
    /// The command, written so that it runs as it is.
    pub command: Text,
    /// What the command does, in a few words.
    pub description: Text,
}

/// How a next action's fields are read.
#[derive(Deserialize)]
#[serde(remote = "NextAction")]
struct NextActionFields {
    /// The command.
    command: Text,
    /// What it does.
    description: Text,
}

crate::expect::own_object!(
    NextAction,
    fields NextActionFields,
    "a next action, which is a JSON object"
);

impl NextAction {
    /// Returns the next action that runs `command`, which does what `description` says.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{NextAction, Text};
    ///
    /// let next = NextAction::new(Text::new("munus describe")?, Text::new("Describe the tree")?);
    /// assert_eq!(next.command.as_str(), "munus describe");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub const fn new(command: Text, description: Text) -> Self {
        Self {
            command,
            description,
        }
    }
}

/// The output of a command that did what was asked.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(extend("not" = { "anyOf": [{ "required": ["error"] }, { "required": ["fix"] }] }))]
pub(crate) struct Success<'a> {
    /// `true`: the command did what was asked.
    pub(crate) ok: Is<true>,
    /// The path of the command, as it was called.
    pub(crate) command: Cow<'a, Text>,
    /// The arguments the command ran with, by name; `{}` when it was given none.
    #[serde(deserialize_with = "expect::object_cow")]
    pub(crate) args: Cow<'a, Map<String, Value>>,
    /// What the command returns, of the shape its leaf declares.
    pub(crate) result: Cow<'a, Value>,
    /// The commands that may follow, each of which a reader runs as it is written.
    pub(crate) next_actions: Cow<'a, [NextAction]>,
}

/// The output of a command that did not do what was asked.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(extend("not" = { "required": ["result"] }))]
pub(crate) struct Refused<'a> {
    /// `false`: the command did not do what was asked.
    pub(crate) ok: Is<false>,
    /// The path of the command, as it was called.
    pub(crate) command: Cow<'a, Text>,
    /// The arguments the command was given, by name. Absent when the line was refused before its arguments were resolved.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "expect::present_object"
    )]
    #[schemars(with = "Map<String, Value>")]
    pub(crate) args: Option<Cow<'a, Map<String, Value>>>,
    /// What was refused, and why.
    pub(crate) error: OutputError<'a>,
    /// What to do, as an instruction.
    pub(crate) fix: Cow<'a, Text>,
    /// The commands that may follow, among them the nearest valid values where a lookup missed.
    pub(crate) next_actions: Cow<'a, [NextAction]>,
}

/// What was refused, and why.
#[derive(Serialize, Deserialize, JsonSchema)]
#[schemars(transform = coded("reason", Details::Values))]
pub(crate) struct OutputError<'a> {
    /// The class of the refusal, which sets the exit class; a program branches on it.
    pub(crate) code: Code,
    /// The refusal, as the plane names it; a program branches on it.
    pub(crate) reason: Cow<'a, Open<Reason>>,
    /// Who can clear the refusal. Where `code` is `transient`, the call is made again first, as its `fix` says, and `answers` says whom to tell if it keeps failing. A refusal's member is its reason's: the same reason always gives the same member. A program may branch on it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::pairing::carried_cow"
    )]
    #[schemars(with = "Open<Answers>")]
    pub(crate) answers: Option<Cow<'a, Open<Answers>>>,
    /// What happened, for a reader; a program never branches on it.
    pub(crate) message: Cow<'a, Text>,
    /// The facts of the refusal, by name: every value that varies, and for a known reason each key it declares.
    #[serde(deserialize_with = "expect::object_cow")]
    pub(crate) details: Cow<'a, Map<String, Value>>,
}

/// The boolean `B` and no other: the `ok` of one form of the line.
pub(crate) struct Is<const B: bool>;

impl<const B: bool> Serialize for Is<B> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_bool(B)
    }
}

impl<'de, const B: bool> Deserialize<'de> for Is<B> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let found = bool::deserialize(deserializer)?;
        if found == B {
            Ok(Self)
        } else {
            Err(D::Error::invalid_value(
                Unexpected::Bool(found),
                &if B { "`true`" } else { "`false`" },
            ))
        }
    }
}

impl<const B: bool> JsonSchema for Is<B> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed(if B { "True" } else { "False" })
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "const": B })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};

    use super::{ESCAPED, escaped};
    use crate::{Outcome, Output, Text};

    /// Where Python's `str.splitlines` ends a line, the widest of the common readers of lines; Rust's `str::lines` and JavaScript's line terminators are among them.
    const LINE_ENDS: [char; 10] = [
        '\n', '\r', '\u{b}', '\u{c}', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2028}',
        '\u{2029}',
    ];

    /// Every character that a string of the line escapes: what JSON requires, and the list.
    fn every_escaped() -> Vec<char> {
        let required = ('\0'..'\u{20}').chain(['"', '\\']);
        let listed = ESCAPED.iter().flat_map(|(first, last)| *first..=*last);
        required.chain(listed).collect()
    }

    /// An output that holds `text` in its command, in a key and a value of its arguments, and in its result.
    fn holding(text: &str) -> Output {
        let mut args = Map::new();
        args.insert(text.to_owned(), json!(text));
        let outcome = Outcome::Result {
            args,
            result: json!({ text: [text] }),
        };
        Output::new(Text::new(text).unwrap(), outcome, Vec::new()).unwrap()
    }

    /// `character` at the start, the middle and the end of a string, and beside a character that needs two code units.
    fn placed(character: char) -> [String; 4] {
        [
            format!("{character}ab"),
            format!("a{character}b"),
            format!("ab{character}"),
            format!("\u{1f600}{character}\u{1f600}"),
        ]
    }

    /// Each character that a string of the line escapes is written as its escape, and
    /// read back as it was.
    ///
    /// Scenario: every character that JSON requires escaped, the controls below
    /// U+0020, `"` and `\`, and every character of the line's own list; each at the
    /// start, in the middle and at the end of a text, and beside a character of two
    /// code units; the text held in five places of an output: its command, a key and a
    /// value of its arguments, and a key and an item of its result.
    ///
    /// Expected behavior:
    /// - the line holds no control character and no character of the list as it is;
    /// - a character of the list is written as `\u` and four lower-case hexadecimal
    ///   digits, once in each of the five places;
    /// - the line is read back as the same output;
    /// - the output as the JSON library writes it, the list's characters as they
    ///   are, is read back as the same output too.
    #[test]
    fn each_character_of_the_list_is_written_as_its_escape_and_read_back_as_it_was() {
        for character in every_escaped() {
            for text in placed(character) {
                let output = holding(&text);
                let line = output.line().unwrap();
                assert!(
                    !line.chars().any(|held| held < ' ' || escaped(held)),
                    "{character:?} is written raw: {line}"
                );
                if escaped(character) {
                    let escape = format!("\\u{:04x}", u32::from(character));
                    assert_eq!(line.matches(&escape).count(), 5, "{line}");
                }
                assert_eq!(serde_json::from_str::<Output>(&line).unwrap(), output);
                let raw = serde_json::to_string(&output).unwrap();
                assert_eq!(serde_json::from_str::<Output>(&raw).unwrap(), output);
            }
        }
    }

    /// A line is one line to a reader that ends lines wherever Python's
    /// `str.splitlines` does.
    ///
    /// Scenario: for every character that a string of the line escapes, an output that
    /// holds it at each of its places in a text at once; and a reader that ends a line
    /// at each of the ten characters where `str.splitlines` does, the widest of the
    /// common readers of lines, Rust's `str::lines` and JavaScript's line terminators
    /// among them.
    ///
    /// Expected behavior:
    /// - the reader finds each output's line to be one line.
    #[test]
    fn a_line_is_one_line_to_a_reader_that_ends_lines_where_python_does() {
        for character in every_escaped() {
            let line = holding(&placed(character).concat()).line().unwrap();
            assert_eq!(line.split(LINE_ENDS).count(), 1, "{character:?}: {line}");
        }
    }

    /// Every character that is not on the list is written as it is.
    ///
    /// Scenario: an output that holds, in five places, a text of German, Japanese,
    /// Hebrew and Arabic letters, an emoji, `½` and a no-break space.
    ///
    /// Expected behavior:
    /// - the text is in the line as it is, five times;
    /// - the line holds no `\u` escape;
    /// - the line is what the JSON library itself writes for the output.
    #[test]
    fn every_other_character_is_written_as_it_is() {
        let text = "Grüße, 日本語, עברית, العربية, 😀, ½ and a \u{a0}space";
        let line = holding(text).line().unwrap();
        assert_eq!(line.matches(text).count(), 5, "{line}");
        assert!(!line.contains("\\u"), "{line}");
        assert_eq!(line, serde_json::to_string(&holding(text)).unwrap());
    }
}
