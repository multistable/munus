// SPDX-License-Identifier: Apache-2.0
//! Each word of the specification's table of words (§12) has exactly one row in `WORDS`, and no
//! row of `WORDS` names a word that the table lacks. The table is read from
//! `docs/spec/kernel.md` as the crate is built, with the repository's one reader of it, which
//! `cli` writes its words with; built outside the repository, the tests do not build. Each
//! reaction of the courier's closed sum has its word of §8.2, in §8.2's order, read from the same
//! text.

use super::WORDS;
use super::machine::{REACTIONS, Reaction};

// Only the reader is used here; where the specification lies is said by `TEXT`.
#[expect(
    dead_code,
    reason = "`path` and `module` are the reader's, for `cli`'s folder and module"
)]
#[path = "../../../../../../cli/cli/tests/cli/spec.rs"]
mod spec;

/// The specification, as the repository holds it.
const TEXT: &str = include_str!("../../../../../../../docs/spec/kernel.md");

/// Each fault of the kernel's words, `words` as word and type, against the table's `rows`: a
/// word with no type, a word with more than one, and a type whose word the table lacks.
fn faults(rows: &[(String, String)], words: &[(&str, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    for (word, _) in rows {
        let types: Vec<&str> = words
            .iter()
            .filter(|(named, _)| named == word)
            .map(|(_, ty)| *ty)
            .collect();
        match types.as_slice() {
            [] => faults.push(format!(
                "`{word}` has no type in the kernel: give it one in `WORDS` of `src/shape/mod.rs`."
            )),
            [_] => {}
            [..] => faults.push(format!(
                "`{word}` has {} types in the kernel, `{}`, and a word has one: keep the one that is its meaning.",
                types.len(),
                types.join("`, `")
            )),
        }
    }
    for (word, ty) in words {
        if !rows.iter().any(|(listed, _)| listed == word) {
            faults.push(format!(
                "`{word}`, the word of `{ty}`, is not in the table of words: a word enters the specification first."
            ));
        }
    }
    faults
}

/// Each word of the table of words has exactly one row in `WORDS`, and each row's word is in the
/// table.
///
/// Scenario: the table of words of §12, read from `docs/spec/kernel.md` as the
/// repository holds it, and the kernel's `WORDS`, each word with its type.
///
/// Expected behavior:
/// - the table read is the one of §12;
/// - no word lacks a row or has two, and no row's word is missing from the table.
#[test]
fn each_word_of_the_table_has_exactly_one_type_and_each_type_s_word_is_in_the_table() {
    let table = spec::table(TEXT).unwrap();

    let faults = faults(&table.rows, WORDS);

    assert_eq!(table.section, "§12");
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A word with no type, a word with two, and a type whose word the table lacks are each a
/// fault.
///
/// Scenario: as the kernel's rule that each word of the table of words of §12 has exactly
/// one type reads them, a table of three words, `plane`, `door` and `card`, beside four
/// words of the kernel: `plane` as `Plane`, `door` as `Door` and again as `Gate`, and `hand`
/// as `Hand`.
///
/// Expected behavior:
/// - the faults are asserted whole, three, in this order, each word for word as here:
///   `door` has 2 types in the kernel, `Door`, `Gate`, and a word has one: keep the one that
///   is its meaning. `card` has no type in the kernel: give it one in `WORDS` of
///   `src/shape/mod.rs`. `hand`, the word of `Hand`, is not in the table of words: a word
///   enters the specification first.
#[test]
fn a_word_with_no_type_with_two_and_a_type_whose_word_is_unlisted_are_each_a_fault() {
    let rows: Vec<(String, String)> = ["plane", "door", "card"]
        .iter()
        .map(|word| ((*word).to_owned(), String::new()))
        .collect();
    let words = [
        ("plane", "Plane"),
        ("door", "Door"),
        ("door", "Gate"),
        ("hand", "Hand"),
    ];

    assert_eq!(
        faults(&rows, &words),
        [
            "`door` has 2 types in the kernel, `Door`, `Gate`, and a word has one: keep the one that is its meaning.",
            "`card` has no type in the kernel: give it one in `WORDS` of `src/shape/mod.rs`.",
            "`hand`, the word of `Hand`, is not in the table of words: a word enters the specification first.",
        ]
    );
}

/// The sentence of §8.2 that gives each reaction its one word in an entry.
const IN_AN_ENTRY: &str = "In an entry each is one word: ";

/// Returns the words of §8.2's sentence on a reaction's word in an entry, in its order; none
/// where the text holds no such sentence.
fn reaction_words(text: &str) -> Option<Vec<&str>> {
    let (_, after) = text.split_once(IN_AN_ENTRY)?;
    let (listed, _) = after.split_once(". ")?;
    Some(
        listed
            .split(", ")
            .map(|word| word.trim_matches('`'))
            .collect(),
    )
}

/// Returns the reaction's place in `REACTIONS`, by a match that names every case, so that a case
/// added later stops the build here until it is placed.
const fn place(reaction: Reaction) -> usize {
    match reaction {
        Reaction::Hand => 0,
        Reaction::Wake => 1,
        Reaction::Pass => 2,
        Reaction::End => 3,
        Reaction::Close => 4,
        Reaction::TakeBack => 5,
        Reaction::SetAside => 6,
        Reaction::ApplyDefault => 7,
        Reaction::RecordBreach => 8,
        Reaction::ChangeStatus => 9,
        Reaction::Reveal => 10,
        Reaction::Overrun => 11,
        Reaction::Gate => 12,
        Reaction::Unanswered => 13,
        Reaction::Restore => 14,
    }
}

/// The reactions are §8.2's closed sum word for word, in its order.
///
/// Scenario: the sentence of §8.2 that gives each reaction of the courier its one word in an
/// entry, read from `docs/spec/kernel.md` as the repository holds it, beside the kernel's
/// `REACTIONS` and each reaction's word.
///
/// Expected behavior:
/// - the sentence is in the text;
/// - the words of `REACTIONS`, in its order, are the sentence's words in its order;
/// - each reaction stands in `REACTIONS` at the place that the match over every case gives it.
#[test]
fn the_reactions_are_the_closed_sum_of_8_2_word_for_word_in_its_order() {
    let listed = reaction_words(TEXT);

    let words: Vec<&str> = REACTIONS.iter().map(|reaction| reaction.word()).collect();

    assert_eq!(listed.as_deref(), Some(words.as_slice()));
    for (at, reaction) in REACTIONS.iter().enumerate() {
        assert_eq!(place(*reaction), at, "{reaction:?}");
    }
}

/// A word of the sentence that the kernel lacks, or one it has that the sentence lacks, is a
/// difference.
///
/// Scenario: as the test of the reactions reads §8.2, a text whose sentence on a reaction's word
/// lists `hand`, `wake` and `end`, and a text with no such sentence.
///
/// Expected behavior:
/// - the first reads as the three words, in its order, which are not the words of `REACTIONS`;
/// - the second reads as none.
#[test]
fn a_sentence_with_other_words_or_none_is_a_difference() {
    let text = "Its reactions are a closed sum. In an entry each is one word: `hand`, `wake`, `end`. Each is the plane's.";

    let listed = reaction_words(text);
    let words: Vec<&str> = REACTIONS.iter().map(|reaction| reaction.word()).collect();

    assert_eq!(listed, Some(vec!["hand", "wake", "end"]));
    assert_ne!(listed.as_deref(), Some(words.as_slice()));
    assert_eq!(reaction_words("No sentence here."), None);
}
