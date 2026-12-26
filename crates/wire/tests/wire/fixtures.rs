// SPDX-License-Identifier: Apache-2.0
//! The examples in `fixtures/`, which every language reads: each valid one is written back byte for byte, each newer one is written back without what it added, and each invalid one is refused.
//!
//! For each shape, `valid.ndjson` holds one example a line, as a command
//! prints it. `newer.json` lists lines that carry a field a later version
//! added, each `{"example", "written_back"}`. `invalid.json` lists each
//! example with `because`, a sentence that no language's library wrote, and
//! `rust`, what this crate's parser says, without the place in the line,
//! which only this test holds. `left_out.json`, of an act and a signal,
//! which this crate alone reads, lists lines that state what a writer leaves
//! out, a `false` or an empty list, as `newer.json` lists its own. `numbers.json` lists lines whose free values
//! hold numbers with a fraction or an exponent, each with the numbers that a
//! reader must hold, compared as numbers and not as bytes, since a number's
//! spelling when it is written again is its library's.

use munus_wire::{Act, Description, Outcome, Output, Signal};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

const OUTPUT_NUMBERS: &str = include_str!("../../fixtures/output/numbers.json");
/// How many lines `numbers.json` holds.
const NUMBERS: usize = 4;
const OUTPUT_VALID: &str = include_str!("../../fixtures/output/valid.ndjson");
const OUTPUT_NEWER: &str = include_str!("../../fixtures/output/newer.json");
const OUTPUT_INVALID: &str = include_str!("../../fixtures/output/invalid.json");
const DESCRIPTION_VALID: &str = include_str!("../../fixtures/description/valid.ndjson");
const DESCRIPTION_NEWER: &str = include_str!("../../fixtures/description/newer.json");
const DESCRIPTION_INVALID: &str = include_str!("../../fixtures/description/invalid.json");

const ACT_LEFT_OUT: &str = include_str!("../../fixtures/act/left_out.json");
const SIGNAL_LEFT_OUT: &str = include_str!("../../fixtures/signal/left_out.json");

/// An example that a parser must refuse, and why.
#[derive(Deserialize)]
struct Invalid {
    example: String,
    because: String,
    rust: String,
}

/// A line that a later version wrote, and the line that this one writes back.
#[derive(Deserialize)]
struct Newer {
    example: String,
    written_back: String,
}

/// A line whose free values hold numbers, with the numbers a reader must hold.
#[derive(Deserialize)]
struct Numbers {
    example: String,
    numbers: Vec<Held>,
}

/// A number that a reader must hold, at its place in the line.
#[derive(Deserialize)]
struct Held {
    pointer: String,
    value: f64,
}

/// Returns how many lines `numbers` holds, when each is read as an output
/// that holds each stated number at its place, as a number, and holds them
/// still when written back and read again; otherwise the first that is not.
fn numbers_held(numbers: &str) -> Result<usize, String> {
    let lines: Vec<Numbers> = serde_json::from_str(numbers).map_err(|error| error.to_string())?;
    for Numbers { example, numbers } in &lines {
        let read: Output =
            serde_json::from_str(example).map_err(|error| format!("{error}: {example}"))?;
        let again: Output = serde_json::from_str(&read.line().map_err(|error| error.to_string())?)
            .map_err(|error| format!("{error}: {example}"))?;
        for output in [&read, &again] {
            let value = serde_json::to_value(output).map_err(|error| error.to_string())?;
            for Held {
                pointer,
                value: held,
            } in numbers
            {
                let found = value.pointer(pointer).and_then(Value::as_f64);
                if found.map(f64::to_bits) != Some(held.to_bits()) {
                    return Err(format!("{pointer} holds {found:?}, not {held}: {example}"));
                }
            }
        }
    }
    Ok(lines.len())
}

/// A shape whose examples are written back: an output as its line, the one
/// way a program writes one, and a description as the JSON library writes it.
pub trait Written: DeserializeOwned {
    /// Returns the value written, or why it is not.
    fn written(&self) -> Result<String, String>;
}

impl Written for Output {
    fn written(&self) -> Result<String, String> {
        self.line().map_err(|error| error.to_string())
    }
}

impl Written for Description {
    fn written(&self) -> Result<String, String> {
        serde_json::to_string(self).map_err(|error| error.to_string())
    }
}

/// Writes a value of the kernel's words as the JSON library writes it, as a description is.
macro_rules! written_by_the_library {
    ($($shape:ty),*) => {
        $(impl $crate::fixtures::Written for $shape {
            fn written(&self) -> Result<String, String> {
                serde_json::to_string(self).map_err(|error| error.to_string())
            }
        })*
    };
}

pub(crate) use written_by_the_library;

/// Returns each line of `valid` read as a `T`, or the first line that is not
/// read, or not written back byte for byte, and why.
pub fn written_back<T: Written>(valid: &str) -> Result<Vec<T>, String> {
    if valid.lines().next().is_none() {
        return Err("the shape has no valid example".to_owned());
    }
    valid.lines().map(|line| round_trip(line, line)).collect()
}

/// Returns `line` read as a `T` when it is written back as `back`, or why not.
fn round_trip<T: Written>(line: &str, back: &str) -> Result<T, String> {
    let read: T = serde_json::from_str(line).map_err(|error| format!("{error}: {line}"))?;
    let text = read.written().map_err(|error| format!("{error}: {line}"))?;
    if text == back {
        Ok(read)
    } else {
        Err(format!("written back as {text}: {line}"))
    }
}

/// Returns how many lines `newer` holds, when each is read as a `T` and
/// written back as its `written_back`, which is itself written back byte for
/// byte; otherwise the first that is not, and why.
pub fn newer_written_back<T: Written>(newer: &str) -> Result<usize, String> {
    let newer: Vec<Newer> = serde_json::from_str(newer).map_err(|error| error.to_string())?;
    for Newer {
        example,
        written_back,
    } in &newer
    {
        if example == written_back {
            return Err(format!(
                "an example is its own line written back: {example}"
            ));
        }
        round_trip::<T>(example, written_back)?;
        round_trip::<T>(written_back, written_back)?;
    }
    Ok(newer.len())
}

/// Returns how many examples `invalid` holds, when each is refused as a `T`
/// with the words that its `rust` states and has a `because`; otherwise the
/// first that is read, or refused in other words, and why.
pub fn refused<T: DeserializeOwned>(invalid: &str) -> Result<usize, String> {
    let invalid: Vec<Invalid> = serde_json::from_str(invalid).map_err(|error| error.to_string())?;
    for Invalid {
        example,
        because,
        rust,
    } in &invalid
    {
        if !because.ends_with('.') {
            return Err(format!(
                "an invalid example has no sentence that says why: {example}"
            ));
        }
        let Err(error) = serde_json::from_str::<T>(example) else {
            return Err(format!("an invalid example was read: {example}"));
        };
        let error = error.to_string();
        let said = error
            .rsplit_once(" at line ")
            .map_or(error.as_str(), |(said, _)| said);
        if said != rust {
            return Err(format!("refused for `{said}`, not for `{rust}`: {example}"));
        }
    }
    Ok(invalid.len())
}

/// Every valid output is written back byte for byte, and both kinds of output are
/// there.
///
/// Scenario: the outputs that every language reads as valid, one a line, as a
/// command prints them.
///
/// Expected behavior:
/// - every line is read, and written back by `Output::line` byte for byte;
/// - the lines hold at least one refusal and at least one output that is not.
#[test]
fn every_valid_output_is_written_back_byte_for_byte_and_both_kinds_are_there() {
    let outputs: Vec<Output> = written_back(OUTPUT_VALID).unwrap();
    let refusals = outputs
        .iter()
        .filter(|output| matches!(output.outcome(), Outcome::Refusal { .. }))
        .count();
    assert!(refusals > 0 && refusals < outputs.len());
}

/// Every valid description is written back byte for byte, and each kind of
/// description is there.
///
/// Scenario: the descriptions that every language reads as valid, one a line.
///
/// Expected behavior:
/// - every line is read, and written back by the JSON library byte for byte;
/// - the lines hold a leaf, a tree, a word, a reason, a code, an event, a
///   setting, a name an output holds, a skill, the program's version, and a
///   description of a kind that this version does not know.
#[test]
fn every_valid_description_is_written_back_byte_for_byte_and_each_kind_is_there() {
    let descriptions: Vec<Description> = written_back(DESCRIPTION_VALID).unwrap();
    let kinds: Vec<&str> = descriptions
        .iter()
        .map(|described| match described {
            Description::Leaf(_) => "leaf",
            Description::Tree(_) => "tree",
            Description::Word(_) => "word",
            Description::Reason(_) => "reason",
            Description::Code(_) => "code",
            Description::Event(_) => "event",
            Description::Setting(_) => "setting",
            Description::Output(_) => "output",
            Description::Skill(_) => "skill",
            Description::Version(_) => "version",
            Description::Unknown(..) => "unknown",
            _ => "a kind that this test does not name",
        })
        .collect();
    for kind in [
        "leaf", "tree", "word", "reason", "code", "event", "setting", "output", "skill", "version",
        "unknown",
    ] {
        assert!(kinds.contains(&kind), "no valid example of a {kind}");
    }
}

/// Every number of a free value is held exactly when it is read and written back.
///
/// Scenario: four outputs whose free values hold numbers with a fraction or an
/// exponent, each with the numbers that a reader must hold at their places.
///
/// Expected behavior:
/// - each of the four lines is read as an output that holds each stated number at
///   its place, the same to the bit, and still holds it when written back and
///   read again.
#[test]
fn every_number_of_a_free_value_is_held_exactly_when_read_and_written_back() {
    assert_eq!(numbers_held(OUTPUT_NUMBERS), Ok(NUMBERS));
}

/// Every output that a later version wrote is written back without what it added.
///
/// Scenario: eight outputs that each carry what a later version added, each with
/// the line that this version writes back: among them a known reason that carries
/// another member of `answers`, as a later version that moved it would write, written
/// back with that member; and two whose `answers` is no member's name, a list and the
/// empty text, written back with their reason's own member.
///
/// Expected behavior:
/// - each of the eight lines differs from its line written back, is read, and is
///   written back as that line, which is itself written back byte for byte.
#[test]
fn every_newer_output_is_written_back_without_what_it_added() {
    assert_eq!(newer_written_back::<Output>(OUTPUT_NEWER), Ok(8));
}

/// Every description that a later version wrote is written back without what it
/// added.
///
/// Scenario: two descriptions that each carry what a later version added, each
/// with the line that this version writes back.
///
/// Expected behavior:
/// - each of the two lines differs from its line written back, is read, and is
///   written back as that line, which is itself written back byte for byte.
#[test]
fn every_newer_description_is_written_back_without_what_it_added() {
    assert_eq!(newer_written_back::<Description>(DESCRIPTION_NEWER), Ok(2));
}

/// Every `false` and every empty list that a writer leaves out is read, and left out when written
/// back.
///
/// Scenario: an act that says it asks for no wake; and nine cards, each of which states one field
/// as `false` or as an empty list: whether it is safe to repeat, shares state, may be woken or is
/// woken by arrivals, its skills, what it accepts and what it gives, and one skill's tags and
/// examples; each with the line that this version writes back.
///
/// Expected behavior:
/// - each line differs from its line written back, is read, and is written back as that line,
///   which is itself written back byte for byte: one act and nine signals.
#[test]
fn every_false_and_every_empty_list_that_a_writer_leaves_out_is_read() {
    assert_eq!(newer_written_back::<Act>(ACT_LEFT_OUT), Ok(1));
    assert_eq!(newer_written_back::<Signal>(SIGNAL_LEFT_OUT), Ok(9));
}

/// Every invalid output is refused, in the words that its example states.
///
/// Scenario: 56 outputs that every language must refuse, each with `because`, a
/// sentence that says why it is invalid, and `rust`, what this crate's reader
/// says of it.
///
/// Expected behavior:
/// - each of the 56 examples has a `because` that ends with a full stop;
/// - each is refused, and the reader's words, without the place in the line, are
///   its `rust`.
#[test]
fn every_invalid_output_is_refused_for_its_reason() {
    assert_eq!(refused::<Output>(OUTPUT_INVALID), Ok(56));
}

/// Every invalid description is refused, in the words that its example states.
///
/// Scenario: 52 descriptions that every language must refuse, each with
/// `because`, a sentence that says why it is invalid, and `rust`, what this
/// crate's reader says of it.
///
/// Expected behavior:
/// - each of the 52 examples has a `because` that ends with a full stop;
/// - each is refused, and the reader's words, without the place in the line, are
///   its `rust`.
#[test]
fn every_invalid_description_is_refused_for_its_reason() {
    assert_eq!(refused::<Description>(DESCRIPTION_INVALID), Ok(52));
}
