// SPDX-License-Identifier: Apache-2.0
//! The bounds on what a caller gives and on what a refusal gives back, so
//! that no line is answered slowly or at a length the caller chose.

use serde_json::{Map, Value};

pub mod address;

/// The most words that a line holds after the program's name; a longer line
/// is refused at once, before any search, so that the reader's work is
/// bounded by `WORDS` times [`ARGUMENT`].
pub const WORDS: usize = 64;

/// The most characters that a word of the line holds; a longer word is
/// refused before any search. A leaf's declared text may bound its own
/// parameters lower, as `describe`'s `name` does, or higher, to [`DIRECTORY`] at
/// most, as `serve`'s `--data` does, and every word of its line may then be
/// as long: each of its own values is still held to its own bound, and no
/// word past this one is searched for.
pub const ARGUMENT: usize = 128;

/// The most characters of a word that names a directory of the file system:
/// as many bytes as the longest name of a file Linux takes, `PATH_MAX`, so
/// that every such name of Linux and of macOS, whose longest is 1,024 bytes,
/// fits.
pub const DIRECTORY: usize = 4_096;

/// The most characters of the caller's own text that a refusal carries in
/// one place; a longer text is cut there, and [`MARK`] says that it was.
pub const ECHO: usize = 128;

/// What ends a text that was cut.
pub const MARK: char = '…';

/// The most bytes that the line of any output but a success holds, its
/// newline aside: a refusal's arguments are echoed, and its literal retry is
/// left out where it would carry the line past this. The census holds every
/// line it runs to it.
pub const REFUSAL: usize = 4_096;

/// Returns `text`, or its first [`ECHO`] characters and [`MARK`] when it is longer.
pub(crate) fn cut(text: &str) -> String {
    match text.char_indices().nth(ECHO) {
        Some((end, _)) => format!("{}{MARK}", text.get(..end).unwrap_or_default()),
        None => text.to_owned(),
    }
}

/// Returns `args`, the arguments of a line, as a refusal echoes them: each text of them cut as
/// [`cut`] cuts it, and every other value as it is.
pub(crate) fn echoed(args: Map<String, Value>) -> Map<String, Value> {
    args.into_iter()
        .map(|(key, value)| (key, echoed_value(value)))
        .collect()
}

/// Returns `value` with each text in it cut as [`cut`] cuts it.
fn echoed_value(value: Value) -> Value {
    match value {
        Value::String(text) => Value::String(cut(&text)),
        Value::Array(values) => Value::Array(values.into_iter().map(echoed_value).collect()),
        Value::Object(held) => Value::Object(echoed(held)),
        Value::Null | Value::Bool(_) | Value::Number(_) => value,
    }
}

/// Returns whether `words` are more than a line may hold, or one of them longer than a word may be.
pub(crate) fn past(words: &[&str]) -> bool {
    past_for(words, ARGUMENT)
}

/// Returns whether `words` are more than a line may hold, or one of them longer than `widest`
/// characters, the bound of a line of a leaf that declares one up to [`DIRECTORY`].
pub(crate) fn past_for(words: &[&str], widest: usize) -> bool {
    passed(words, widest).is_some()
}

/// A bound of a line that a line passed, with its value: the one a refusal of it names, so that its
/// caller knows what to make smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Passed {
    /// More words than a line holds after the program's name: [`WORDS`].
    Words(usize),
    /// A word longer than the line's leaf takes: its bound in characters, [`ARGUMENT`] or the
    /// leaf's wider one, up to [`DIRECTORY`].
    Characters(usize),
}

/// Returns the bound that `words` pass, where they pass one: more words than a line may hold,
/// before a word longer than `widest` characters, up to [`DIRECTORY`]; none where they pass none.
pub(crate) fn passed(words: &[&str], widest: usize) -> Option<Passed> {
    let widest = widest.min(DIRECTORY);
    if words.len() > WORDS {
        Some(Passed::Words(WORDS))
    } else if words.iter().any(|word| word.chars().nth(widest).is_some()) {
        Some(Passed::Characters(widest))
    } else {
        None
    }
}

/// Returns whether `word` is longer than a word of the line may be.
pub(crate) fn too_long(word: &str) -> bool {
    word.chars().nth(ARGUMENT).is_some()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        ARGUMENT, DIRECTORY, ECHO, Passed, WORDS, cut, echoed, passed, past, past_for, too_long,
    };

    /// A text past `ECHO` is cut and marked, and a text no longer is kept whole.
    ///
    /// Scenario: two texts of the two-byte character `é`, one of `ECHO` characters and one
    /// of five more.
    ///
    /// Expected behavior:
    /// - the longer text is cut to `ECHO` characters and one more;
    /// - it ends with `…`;
    /// - the text of `ECHO` characters is kept as it is.
    #[test]
    fn a_text_past_the_echo_is_cut_and_marked_and_a_shorter_one_is_kept() {
        let long = "é".repeat(ECHO + 5);
        let cut_long = cut(&long);
        assert_eq!(cut_long.chars().count(), ECHO + 1);
        assert!(cut_long.ends_with('…'));
        assert_eq!(cut(&"é".repeat(ECHO)), "é".repeat(ECHO));
    }

    /// A refusal echoes each text of a line's arguments cut, and every other value whole.
    ///
    /// Scenario: the arguments of a line: a text `data` of `DIRECTORY` characters, a text
    /// `space` of `ECHO` characters, the number `port`, the flag `yes`, and `to`, a list of a
    /// text of one more than `ECHO` characters and of `b`.
    ///
    /// Expected behavior:
    /// - the arguments are echoed, asserted whole: `data` and the list's first text cut to
    ///   `ECHO` characters and `…`, and every other value as it was, under the same keys.
    #[test]
    fn a_refusal_echoes_each_text_of_the_arguments_cut_and_every_other_value_whole() {
        let args = json!({
            "data": "d".repeat(DIRECTORY),
            "space": "s".repeat(ECHO),
            "port": 7117,
            "yes": true,
            "to": ["t".repeat(ECHO + 1), "b"]
        });
        let cut_to = |text: &str| format!("{}…", text.repeat(ECHO));
        assert_eq!(
            args.as_object().cloned().map(echoed),
            json!({
                "data": cut_to("d"),
                "space": "s".repeat(ECHO),
                "port": 7117,
                "yes": true,
                "to": [cut_to("t"), "b"]
            })
            .as_object()
            .cloned()
        );
    }

    /// A word past `ARGUMENT` characters is too long, and a word of exactly `ARGUMENT` is not.
    ///
    /// Scenario: a word of `ARGUMENT` characters and a word of one more.
    ///
    /// Expected behavior:
    /// - the word of `ARGUMENT` characters is not too long;
    /// - the word of one more is too long.
    #[test]
    fn a_word_past_the_argument_s_bound_is_too_long() {
        assert!(!too_long(&"a".repeat(ARGUMENT)));
        assert!(too_long(&"a".repeat(ARGUMENT + 1)));
    }

    /// A line past the bound on its words, or on one word, is past the bounds.
    ///
    /// Scenario: three lines: `WORDS` words of `ARGUMENT` characters each; `WORDS` and one
    /// more words of one character; and two words, the second of `ARGUMENT` and one more
    /// characters.
    ///
    /// Expected behavior:
    /// - the line of `WORDS` words at the bound is not past;
    /// - the line of one word more is past;
    /// - the line with one word too long is past.
    #[test]
    fn a_line_past_the_bound_on_words_or_on_a_word_is_past() {
        let word = "a".repeat(ARGUMENT);
        assert!(!past(&vec![word.as_str(); WORDS]));
        assert!(past(&vec!["a"; WORDS + 1]));
        assert!(past(&["a", &"a".repeat(ARGUMENT + 1)]));
    }

    /// A leaf's wider bound admits a word up to it, and never past `DIRECTORY`.
    ///
    /// Scenario: three words, of `DIRECTORY` characters, of one more, and of `ARGUMENT` and one more
    /// characters, each read as a line under the bound of a leaf that declares a directory, `DIRECTORY`,
    /// and under one that declares more than `DIRECTORY`.
    ///
    /// Expected behavior:
    /// - under `DIRECTORY`, the word of `DIRECTORY` characters and the word of `ARGUMENT` and one more
    ///   are not past, and the word of one more than `DIRECTORY` is;
    /// - under more than `DIRECTORY`, the word of one more than `DIRECTORY` is still past.
    #[test]
    fn a_wider_bound_admits_a_word_up_to_it_and_never_past_a_directory_s() {
        let directory = "a".repeat(DIRECTORY);
        let longer = "a".repeat(DIRECTORY + 1);
        let wide = "a".repeat(ARGUMENT + 1);
        assert!(!past_for(&[directory.as_str()], DIRECTORY));
        assert!(!past_for(&[wide.as_str()], DIRECTORY));
        assert!(past_for(&[longer.as_str()], DIRECTORY));
        assert!(past_for(&[longer.as_str()], 2 * DIRECTORY));
    }

    /// A line names the bound it passed, with its value: the words of a line before the characters
    /// of a word, a leaf's wider bound up to `DIRECTORY`.
    ///
    /// Scenario: five lines: `WORDS` words; one word more; one more again, each word of `ARGUMENT`
    /// and one more characters; two words, the second of `ARGUMENT` and one more characters; and one
    /// word of `DIRECTORY` and one more characters under a bound of more than `DIRECTORY`.
    ///
    /// Expected behavior:
    /// - the line of `WORDS` words passes none;
    /// - the line of one word more passes `Words(WORDS)`, and so does the one whose words are too
    ///   long besides;
    /// - the line with a word too long passes `Characters(ARGUMENT)`;
    /// - the word past `DIRECTORY` passes `Characters(DIRECTORY)`.
    #[test]
    fn a_line_names_the_bound_it_passed_and_its_value() {
        let long = "a".repeat(ARGUMENT + 1);
        let longer = "a".repeat(DIRECTORY + 1);

        let found = [
            passed(&vec!["a"; WORDS], ARGUMENT),
            passed(&vec!["a"; WORDS + 1], ARGUMENT),
            passed(&vec![long.as_str(); WORDS + 1], ARGUMENT),
            passed(&["a", long.as_str()], ARGUMENT),
            passed(&[longer.as_str()], 2 * DIRECTORY),
        ];

        assert_eq!(
            found,
            [
                None,
                Some(Passed::Words(WORDS)),
                Some(Passed::Words(WORDS)),
                Some(Passed::Characters(ARGUMENT)),
                Some(Passed::Characters(DIRECTORY)),
            ]
        );
    }
}
