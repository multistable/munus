// SPDX-License-Identifier: Apache-2.0
//! The words that `describe` answers against the specification's own table of words.
//!
//! The specification is read when the test runs, from beside the crate in the
//! repository. Built outside the repository, the crate needs no specification,
//! since its words are committed in `src/words.rs`; its tests then fail here,
//! naming the path where the specification was looked for, so that a check
//! that could not run is never taken for one that passed.

use serde_json::Value;

use crate::spec;

/// The committed module of words.
const MODULE: &str = include_str!("../../src/words.rs");

/// Returns the specification's table of words, or the sentence that fails the test, saying where it looked.
fn table() -> Result<spec::Table, String> {
    let path = spec::path();
    let text = std::fs::read_to_string(&path).map_err(|error| {
        format!(
            "The specification is not beside the crate at `{}` ({error}), so its words cannot be checked: run this test in the repository.",
            path.display()
        )
    })?;
    spec::table(&text)
}

/// The committed words are the specification's table of words.
///
/// Scenario: the committed `src/words.rs`, beside the module that the table of words of §12,
/// read from `docs/spec/kernel.md` as the repository holds it, writes.
///
/// Expected behavior:
/// - the committed module is the written one, byte for byte.
#[test]
fn the_committed_words_are_the_specification_s_table() {
    assert!(
        MODULE == spec::module(&table().unwrap()),
        "`crates/cli/cli/src/words.rs` is not the specification's table of words. Run `cargo run -p munus-cli --example words`, which rewrites it from `docs/spec/kernel.md`."
    );
}

/// `describe` answers each word of the specification's table with its meaning and its section.
///
/// Scenario: the specification's table of words, §12 of `docs/spec/kernel.md` in version 6,
/// holds thirty-one words, and `describe word <word>` is asked of each in turn.
///
/// Expected behavior:
/// - each answer's `result.word` is the word, its meaning as the table writes it, and `§12`;
/// - the table is read from §12;
/// - the table holds thirty-one words.
#[test]
fn describe_answers_each_word_with_its_meaning_and_its_section() {
    let table = table().unwrap();
    let tree = munus_cli::tree().unwrap();
    for (word, meaning) in &table.rows {
        let words = ["describe".to_owned(), "word".to_owned(), word.clone()];
        let answered = munus_cli::answer(
            &tree,
            &words,
            &munus_cli::Settings::default(),
            &munus_cli::SystemClock,
        )
        .unwrap();
        let line = serde_json::to_value(answered.output()).unwrap();
        let expected =
            serde_json::json!({ "word": word, "meaning": meaning, "section": table.section });
        assert_eq!(line["result"]["word"], expected, "{word}");
    }
    assert_eq!(table.section, "§12");
    assert_eq!(table.rows.len(), 31);
}

/// The reader refuses a specification without its table of words.
///
/// Scenario: four texts given to the reader of the table: one with no section `Words`; one
/// whose section `## 12. Words` holds no table; one whose table writes its word without bold;
/// and one whose section `## 3. Words` holds a table of one word in bold, `plane`, meaning
/// `the machine`.
///
/// Expected behavior:
/// - the text with no section is refused;
/// - the section with no table is refused;
/// - the table without bold is refused, with a sentence that holds the word `bold`;
/// - the last is read as the section `§3`, with one row;
/// - that row's meaning is `the machine`.
#[test]
fn the_reader_refuses_a_specification_without_its_table() {
    assert!(spec::table("# A text\n\n## 1. Other\n").is_err());
    assert!(spec::table("## 12. Words\n\nNo table.\n").is_err());
    let unbolded = "## 12. Words\n\n| Word | Meaning |\n|---|---|\n| plane | the machine |\n";
    assert_eq!(
        spec::table(unbolded)
            .err()
            .map(|error| error.contains("bold")),
        Some(true)
    );
    let read =
        spec::table("## 3. Words\n\n| Word | Meaning |\n|---|---|\n| **plane** | the machine |\n")
            .unwrap();
    assert_eq!((read.section.as_str(), read.rows.len()), ("§3", 1));
    assert_eq!(Value::from(read.rows[0].1.clone()), "the machine");
}
