// SPDX-License-Identifier: Apache-2.0
//! The one renderer: an output, or an event of a server's log, made readable
//! for a person, from its value and from nothing else.
//!
//! Each field of the output is a line, `key: value`, in the output's own
//! order, and a field that holds an object or a list holds its own lines,
//! indented by two spaces; an item of a list starts with `- `. An empty
//! object or list reads `none`. The rendering always ends with the next
//! commands, written out, each with its description indented below it.
//! Colour only adds to what the words already say: the top-level keys are
//! bold, `ok` is green when `true` and red when `false`, and each next command
//! is cyan with its description dimmed.
//!
//! A string of the value, a key among them, may hold a caller's own text, so
//! it is never written to a terminal as it came: each control character (C0,
//! DEL and C1), each separator of lines and paragraphs (U+2028, U+2029) and
//! each control of the text's direction (U+061C, U+200E, U+200F, U+202A to
//! U+202E, U+2066 to U+2069) is written as its escape: every character that
//! the wire's `Output::line()` escapes, and the rest of C0,
//! `\u{1b}`. So the only codes a rendering holds are its own paints, and no
//! line of it is a caller's.
//!
//! One result is written as it is kept, not as fields: a skill's, from `describe skill <name>`,
//! whose text, the program's own file, follows the output's head line for line, so that a person
//! reads it as its file reads, each control of it still escaped.

mod skill;

use serde_json::Value;
use wire::Output;

use crate::{Colour, Error};

/// How a span of text is painted, when colour is on.
#[derive(Clone, Copy)]
enum Paint {
    /// Bold.
    Bold,
    /// Green.
    Green,
    /// Red.
    Red,
    /// Cyan.
    Cyan,
    /// Dimmed.
    Dim,
}

impl Paint {
    /// Returns the terminal's code that starts the paint.
    const fn code(self) -> &'static str {
        match self {
            Self::Bold => "\u{1b}[1m",
            Self::Green => "\u{1b}[32m",
            Self::Red => "\u{1b}[31m",
            Self::Cyan => "\u{1b}[36m",
            Self::Dim => "\u{1b}[2m",
        }
    }
}

/// The terminal's code that ends a paint.
const RESET: &str = "\u{1b}[0m";

/// The field that the rendering gives last, written out.
const NEXT_ACTIONS: &str = "next_actions";

/// The field that holds an event's name, which its rendering gives first.
const EVENT: &str = "event";

/// Returns `text` painted with `paint`, when `colour` is on.
fn painted(text: &str, paint: Paint, colour: Colour) -> String {
    match colour {
        Colour::On => format!("{}{text}{RESET}", paint.code()),
        Colour::Off => text.to_owned(),
    }
}

/// Returns the rendering of `output` for a person, painted when `colour` is on.
///
/// # Errors
///
/// [`Error::Json`] when the output does not become a JSON value, a fault of the program.
pub(crate) fn render(output: &Output, colour: Colour) -> Result<String, Error> {
    let Value::Object(fields) = serde_json::to_value(output)? else {
        return Err(Error::Json);
    };
    Ok(top(&fields, colour))
}

/// Returns the rendering of `event`, an event of a server's log as its line
/// carries it, painted when `colour` is on: its name, bold, then each other
/// field on a line of its own, indented, as an output's fields are; and, where
/// it offers next actions, as `server.ready` does, those last, written out as
/// an output's are.
///
/// # Errors
///
/// [`Error::Json`] when the value carries no name under `event`, a fault of the program.
pub(crate) fn event(
    event: &serde_json::Map<String, Value>,
    colour: Colour,
) -> Result<String, Error> {
    let name = event
        .get(EVENT)
        .and_then(Value::as_str)
        .ok_or(Error::Json)?;
    let mut text = String::new();
    push(
        &mut text,
        0,
        &[&painted(&escaped(name), Paint::Bold, colour)],
    );
    for (key, value) in (event.iter()).filter(|(key, _)| *key != EVENT && *key != NEXT_ACTIONS) {
        field(&mut text, 1, &escaped(key), value);
    }
    if let Some(actions) = event.get(NEXT_ACTIONS) {
        next(&mut text, 1, Some(actions), colour);
    }
    Ok(text)
}

/// Returns the rendering of `fields`, an output's own fields, each key escaped and painted.
fn top(fields: &serde_json::Map<String, Value>, colour: Colour) -> String {
    let mut text = String::new();
    for (key, value) in fields.iter().filter(|(key, _)| *key != NEXT_ACTIONS) {
        let shown = painted(&escaped(key), Paint::Bold, colour);
        match (key.as_str(), value.as_bool()) {
            ("ok", Some(ok)) => {
                let paint = if ok { Paint::Green } else { Paint::Red };
                let ok = painted(&ok.to_string(), paint, colour);
                push(&mut text, 0, &[&shown, ": ", &ok]);
            }
            _ => match skill::text(fields, key, value) {
                Some(kept) => {
                    for line in kept.lines() {
                        push(&mut text, 0, &[&escaped(line)]);
                    }
                }
                None => field(&mut text, 0, &shown, value),
            },
        }
    }
    next(&mut text, 0, fields.get(NEXT_ACTIONS), colour);
    text
}

/// Writes one line at `depth`, made of `parts`.
fn push(text: &mut String, depth: usize, parts: &[&str]) {
    text.push_str(&"  ".repeat(depth));
    for part in parts {
        text.push_str(part);
    }
    text.push('\n');
}

/// Writes the next commands at `depth`, each with its description indented below it.
fn next(text: &mut String, depth: usize, next_actions: Option<&Value>, colour: Colour) {
    let shown = painted("next", Paint::Bold, colour);
    let actions = next_actions
        .and_then(Value::as_array)
        .filter(|actions| !actions.is_empty());
    let Some(actions) = actions else {
        push(text, depth, &[&shown, ": none"]);
        return;
    };
    push(text, depth, &[&shown, ":"]);
    for action in actions {
        let part = |name| action.get(name).and_then(Value::as_str).unwrap_or_default();
        push(
            text,
            depth + 1,
            &[&painted(&escaped(part("command")), Paint::Cyan, colour)],
        );
        push(
            text,
            depth + 2,
            &[&painted(&escaped(part("description")), Paint::Dim, colour)],
        );
    }
}

/// Writes `key` and `value` at `depth`.
fn field(text: &mut String, depth: usize, key: &str, value: &Value) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            push(text, depth, &[key, ":"]);
            for (key, value) in fields {
                field(text, depth + 1, &escaped(key), value);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            push(text, depth, &[key, ":"]);
            list(text, depth + 1, items);
        }
        Value::Null
        | Value::Bool(_)
        | Value::Number(_)
        | Value::String(_)
        | Value::Object(_)
        | Value::Array(_) => push(text, depth, &[key, ": ", &scalar(value)]),
    }
}

/// Writes each item of `items` at `depth`, each starting with `- `, or with `-` alone over the lines it holds.
fn list(text: &mut String, depth: usize, items: &[Value]) {
    for item in items {
        match item {
            Value::Object(fields) if !fields.is_empty() => {
                push(text, depth, &["-"]);
                for (key, value) in fields {
                    field(text, depth + 1, &escaped(key), value);
                }
            }
            Value::Array(inner) if !inner.is_empty() => {
                push(text, depth, &["-"]);
                list(text, depth + 1, inner);
            }
            Value::Null
            | Value::Bool(_)
            | Value::Number(_)
            | Value::String(_)
            | Value::Object(_)
            | Value::Array(_) => push(text, depth, &["- ", &scalar(item)]),
        }
    }
}

/// Returns whether `letter` ends a line for some reader of lines, or changes
/// the direction in which a terminal writes text.
const fn separates_or_directs(letter: char) -> bool {
    matches!(
        letter,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Returns `text` with each control character, each separator and each control of direction written as its escape.
fn escaped(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_control() || separates_or_directs(letter) {
            shown.extend(letter.escape_unicode());
        } else {
            shown.push(letter);
        }
    }
    shown
}

/// Returns a value that takes no lines of its own as text: a string with its
/// controls escaped; an empty object or list as `none`; anything else as JSON
/// writes it.
fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => escaped(text),
        Value::Object(_) | Value::Array(_) => "none".to_owned(),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, json};
    use wire::{NextAction, Outcome, Output, Refusal, Text};

    use super::render;
    use crate::Colour;

    /// Returns `text` without the terminal's codes of colour.
    fn plain(text: &str) -> String {
        let mut plain = String::new();
        let mut rest = text;
        while let Some((before, after)) = rest.split_once('\u{1b}') {
            plain.push_str(before);
            rest = after.split_once('m').map_or("", |(_, after)| after);
        }
        plain.push_str(rest);
        plain
    }

    /// Returns a success with a nested result and one next action.
    fn success() -> Output {
        let mut args = Map::new();
        args.insert("name".to_owned(), json!("grant"));
        let result = json!({ "word": { "word": "grant", "meaning": "a power", "list": ["a", { "b": 1 }], "none": {} } });
        let next = NextAction::new(
            Text::new("munus describe").unwrap(),
            Text::new("Describe the tree").unwrap(),
        );
        Output::new(
            Text::new("describe").unwrap(),
            Outcome::Result { args, result },
            vec![next],
        )
        .unwrap()
    }

    /// A success's rendering is its fields in order, and ends with the next commands.
    ///
    /// Scenario: a success of `describe` with the name `grant`, whose result nests a word with its
    /// meaning, a list of a text and an object, and an empty object, and whose one next action is
    /// `munus describe`, described as describing the tree; rendered without colour.
    ///
    /// Expected behavior:
    /// - the rendering is asserted whole: `ok: true`, the command, then `args` and the result, each
    ///   field on its own line as `key: value` and each nested field indented by two more spaces,
    ///   the list's text as `- a` and its object as `-` alone above its own lines, the empty
    ///   object as `none`, and last `next:` with `munus describe` and its description indented
    ///   below it.
    #[test]
    fn a_success_is_its_fields_in_order_and_ends_with_the_next_commands() {
        assert_eq!(
            render(&success(), Colour::Off).unwrap(),
            "ok: true\ncommand: describe\nargs:\n  name: grant\nresult:\n  word:\n    word: grant\n    meaning: a power\n    list:\n      - a\n      -\n        b: 1\n    none: none\nnext:\n  munus describe\n    Describe the tree\n"
        );
    }

    /// A refusal with no `args` and no next action says `none` where they would be.
    ///
    /// Scenario: an output of `describe` refused `timed_out`, with no `args` and no next action,
    /// rendered without colour.
    ///
    /// Expected behavior:
    /// - the rendering is asserted whole: `ok: false`, `command: describe`, then `error:` with
    ///   the code `transient`, the reason `timed_out`, who can clear it, `caller`, the message
    ///   `The command did not finish within the time that its leaf allows.` and
    ///   `details: none`, each indented; then the fix,
    ///   `Run the same command again: the next actions give it, as it was called.`; and last
    ///   `next: none`, with no line for `args`.
    #[test]
    fn a_refusal_with_no_args_and_no_next_action_says_none() {
        let refused = Outcome::Refusal {
            args: None,
            refusal: Refusal::timed_out(),
        };
        let output = Output::new(Text::new("describe").unwrap(), refused, Vec::new()).unwrap();
        assert_eq!(
            render(&output, Colour::Off).unwrap(),
            "ok: false\ncommand: describe\nerror:\n  code: transient\n  reason: timed_out\n  answers: caller\n  message: The command did not finish within the time that its leaf allows.\n  details: none\nfix: Run the same command again: the next actions give it, as it was called.\nnext: none\n"
        );
    }

    /// Colour adds the terminal's codes and takes away no word.
    ///
    /// Scenario: the same success of `describe`, rendered with colour and without.
    ///
    /// Expected behavior:
    /// - with colour, `true` is painted green;
    /// - the rendering with colour differs from the one without;
    /// - the rendering with colour, its codes taken out, is the rendering without colour.
    #[test]
    fn colour_adds_codes_and_takes_away_no_word() {
        let output = success();
        let painted = render(&output, Colour::On).unwrap();
        assert!(painted.contains("\u{1b}[32mtrue\u{1b}[0m"), "{painted}");
        assert_ne!(painted, render(&output, Colour::Off).unwrap());
        assert_eq!(plain(&painted), render(&output, Colour::Off).unwrap());
    }

    /// Without colour, no code of the terminal appears.
    ///
    /// Scenario: a success of `describe`, rendered without colour.
    ///
    /// Expected behavior:
    /// - the rendering holds no escape character, `\u{1b}`.
    #[test]
    fn without_colour_no_code_of_the_terminal_appears() {
        assert!(!render(&success(), Colour::Off).unwrap().contains('\u{1b}'));
    }

    /// Returns a refusal whose `args` and `details` carry `name`.
    fn refused_for(name: &str) -> Output {
        let mut args = Map::new();
        args.insert("name".to_owned(), json!(name));
        let refused = Outcome::Refusal {
            args: Some(args),
            refusal: Refusal::unknown_name(&Text::new(name).unwrap()),
        };
        Output::new(Text::new("describe").unwrap(), refused, Vec::new()).unwrap()
    }

    /// Every control in a caller's text is written as its escape.
    ///
    /// Scenario: a table of five texts of a caller's, each the name of a refusal `unknown_name`
    /// of `describe` that carries it in its `args` and in its details, rendered without colour:
    /// a sequence that sets the terminal's title and clears its screen; a newline, a carriage
    /// return and a tab; DEL; two controls of C1; and four controls of the text's direction. What
    /// varies is the text.
    ///
    /// Expected behavior:
    /// - each text's escaped form appears twice, once for the `args` and once for the details;
    /// - the rendering holds no control character but its own newlines, and no character from
    ///   `U+202A` to `U+202E`.
    #[test]
    fn every_control_of_a_caller_s_text_is_written_as_its_escape() {
        let classes = [
            (
                "\u{1b}]0;title\u{7}\u{1b}[2J",
                r"\u{1b}]0;title\u{7}\u{1b}[2J",
            ),
            ("a\nb\rc\td", r"a\u{a}b\u{d}c\u{9}d"),
            ("del\u{7f}", r"del\u{7f}"),
            ("c1\u{9b}2J\u{85}", r"c1\u{9b}2J\u{85}"),
            (
                "abc\u{202e}def\u{2066}\u{200f}\u{61c}",
                r"abc\u{202e}def\u{2066}\u{200f}\u{61c}",
            ),
        ];
        for (name, shown) in classes {
            let rendered = render(&refused_for(name), Colour::Off).unwrap();
            assert_eq!(rendered.matches(shown).count(), 2, "{rendered}");
            assert!(
                !rendered
                    .chars()
                    .any(|letter| (letter.is_control() && letter != '\n')
                        || ('\u{202a}'..='\u{202e}').contains(&letter)),
                "{rendered}"
            );
        }
    }

    /// A key of the result that holds a control is escaped too.
    ///
    /// Scenario: a success of `describe` whose result's one key holds the code that clears a
    /// terminal's screen, and holds an object whose one key holds BEL; rendered without colour.
    ///
    /// Expected behavior:
    /// - the rendering holds the outer key escaped, as `x\u{1b}[2J:`;
    /// - it holds the inner key escaped, with its value, as `y\u{7}: z`.
    #[test]
    fn a_key_holding_a_control_is_escaped_too() {
        let result = json!({ "x\u{1b}[2J": { "y\u{7}": "z" } });
        let output = Output::new(
            Text::new("describe").unwrap(),
            Outcome::Result {
                args: Map::new(),
                result,
            },
            Vec::new(),
        )
        .unwrap();
        let rendered = render(&output, Colour::Off).unwrap();
        assert!(
            rendered.contains(r"x\u{1b}[2J:") && rendered.contains(r"y\u{7}: z"),
            "{rendered}"
        );
    }

    /// A text with no control is written as it came.
    ///
    /// Scenario: a refusal `unknown_name` of `describe` for `§12 legal hold, «é»`, which carries
    /// it in its `args` and its details, rendered without colour.
    ///
    /// Expected behavior:
    /// - the text appears twice, as it came.
    #[test]
    fn a_text_with_no_control_is_written_as_it_came() {
        let rendered = render(&refused_for("§12 legal hold, «é»"), Colour::Off).unwrap();
        assert_eq!(rendered.matches("§12 legal hold, «é»").count(), 2);
    }

    /// A next action that carries a caller's words is written with its controls escaped.
    ///
    /// Scenario: an output of `describe` refused `timed_out`, whose one next action is a literal
    /// retry whose command quotes a word that sets the terminal's title, clears its screen and
    /// turns the text's direction, and whose description ends with a control of C1; rendered
    /// without colour and with it.
    ///
    /// Expected behavior:
    /// - in each rendering the command appears with its controls escaped;
    /// - in each rendering the description appears with its control escaped;
    /// - no rendering holds BEL, `U+202E` or `U+009B` as they came;
    /// - the rendering without colour holds no escape character, `\u{1b}`.
    #[test]
    fn a_next_action_that_carries_a_caller_s_words_is_written_with_its_controls_escaped() {
        let refused = Outcome::Refusal {
            args: Some(Map::new()),
            refusal: Refusal::timed_out(),
        };
        let retry = NextAction::new(
            Text::new("munus describe '\u{1b}]0;title\u{7}\u{1b}[2J\u{202e}'").unwrap(),
            Text::new("Run the same command again\u{9b}").unwrap(),
        );
        let output = Output::new(Text::new("describe").unwrap(), refused, vec![retry]).unwrap();
        for colour in [Colour::Off, Colour::On] {
            let rendered = render(&output, colour).unwrap();
            assert!(
                rendered.contains(r"munus describe '\u{1b}]0;title\u{7}\u{1b}[2J\u{202e}'"),
                "{rendered}"
            );
            assert!(
                rendered.contains(r"Run the same command again\u{9b}"),
                "{rendered}"
            );
            assert!(
                !rendered.contains('\u{7}')
                    && !rendered.contains('\u{202e}')
                    && !rendered.contains('\u{9b}'),
                "{rendered}"
            );
        }
        assert!(!render(&output, Colour::Off).unwrap().contains('\u{1b}'));
    }

    /// Every character that the wire's line escapes, the rendering escapes too.
    ///
    /// Scenario: a table of characters, every one from `U+0000` to `U+2FFF`, with `U+FEFF` and
    /// `U+1F600`; for each, a success of `describe` that carries it in a key and a value of its
    /// `args` and in a key and a list's item of its result. What varies is the character.
    ///
    /// Expected behavior:
    /// - no character that `Output::line()` writes as an escape, `"` and `\` aside, appears as it
    ///   came in the rendering without colour, its own newlines aside: the list of characters
    ///   missed is empty.
    #[test]
    fn every_character_that_the_wire_s_line_escapes_the_rendering_escapes_too() {
        let mut missed = Vec::new();
        for letter in ('\u{0}'..='\u{2fff}').chain(['\u{feff}', '\u{1f600}']) {
            let mut args = Map::new();
            args.insert(format!("k{letter}"), json!(format!("a{letter}b")));
            let result = json!({ format!("r{letter}"): [format!("x{letter}y")] });
            let output = Output::new(
                Text::new("describe").unwrap(),
                Outcome::Result { args, result },
                Vec::new(),
            )
            .unwrap();
            let escaped_by_the_wire =
                !output.line().unwrap().contains(letter) && letter != '"' && letter != '\\';
            let raw_in_the_rendering =
                letter != '\n' && render(&output, Colour::Off).unwrap().contains(letter);
            if escaped_by_the_wire && raw_in_the_rendering {
                missed.push(format!("{:x}", u32::from(letter)));
            }
        }
        assert_eq!(missed, Vec::<String>::new());
    }

    /// A key that holds a control is escaped at the top of the output and nested in it.
    ///
    /// Scenario: an output's fields of its own, whose keys hold controls at each depth: `ok`
    /// followed by the code that clears a screen; a key followed by `U+2028` over an object
    /// whose key holds BEL over one whose key holds `U+009B`; and a key followed by `U+0085` over
    /// a list of an object whose key holds `U+202E`. Rendered without colour and with it.
    ///
    /// Expected behavior:
    /// - in each rendering every one of the six keys appears with its control escaped;
    /// - no rendering holds BEL, `U+2028`, `U+009B`, `U+0085` or `U+202E` as they came.
    #[test]
    fn a_key_holding_a_control_is_escaped_at_the_top_and_nested() {
        let fields: Map<String, serde_json::Value> = serde_json::from_value(json!({
            "ok\u{1b}[2J": true,
            "top\u{2028}": { "nested\u{7}": { "deeper\u{9b}": "v" } },
            "list\u{85}": [{ "item\u{202e}": 1 }]
        }))
        .unwrap();
        for colour in [Colour::Off, Colour::On] {
            let rendered = super::top(&fields, colour);
            for shown in [
                r"ok\u{1b}[2J",
                r"top\u{2028}",
                r"nested\u{7}",
                r"deeper\u{9b}",
                r"list\u{85}",
                r"item\u{202e}",
            ] {
                assert!(rendered.contains(shown), "{shown} in {rendered}");
            }
            assert!(
                !rendered.contains(['\u{7}', '\u{2028}', '\u{9b}', '\u{85}', '\u{202e}']),
                "{rendered}"
            );
        }
    }
}
