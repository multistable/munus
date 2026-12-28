// SPDX-License-Identifier: Apache-2.0
//! The invariants and the first rung's list: each has a word, a sentence and what the
//! specification states of it, which the specification holds; the first rung's list is the one
//! it is.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use munus_kit::invariant::{ALL, FIRST_RUNG, Part};

/// The specification, joined to the crate's folder so that `verify` sees that these tests read
/// it.
fn specification() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/spec/kernel.md")
}

/// Whether the specification's text states `cited`: a property as the first cell of a row of
/// §11's tables, after its mark where it awaits the model, or a section as a heading.
fn states(text: &str, cited: &str) -> bool {
    if let Some(section) = cited.strip_prefix('§') {
        let depth = if section.contains('.') { "###" } else { "##" };
        text.lines()
            .any(|line| line.starts_with(&format!("{depth} {section} ")))
    } else {
        text.lines().any(|line| {
            line.starts_with(&format!("| {cited} |"))
                || line.starts_with(&format!("| **[awaits the model]** {cited} |"))
        })
    }
}

/// Every invariant has a word of its own, a sentence, and what the specification states of it,
/// each of which the specification holds.
///
/// Scenario: the fifteen invariants, and the specification's text.
///
/// Expected behavior:
/// - the fifteen words are distinct, each in lower case joined by hyphens;
/// - each sentence starts with a capital and ends with a full stop;
/// - each invariant cites at least one property or section, and each property cited is a row of
///   §11's tables and each section a heading of the text.
#[test]
fn every_invariant_has_its_own_word_a_sentence_and_what_the_specification_states() {
    let text = std::fs::read_to_string(specification()).unwrap();
    let words: BTreeSet<&str> = ALL.iter().map(|invariant| invariant.word()).collect();

    assert_eq!(words.len(), ALL.len());
    for invariant in ALL {
        let word = invariant.word();
        assert!(
            word.chars().all(|c| c.is_ascii_lowercase() || c == '-'),
            "{word}"
        );
        let says = invariant.says();
        assert!(
            says.starts_with(|c: char| c.is_ascii_uppercase()) && says.ends_with('.'),
            "{word}: {says}"
        );
        assert!(!invariant.stated().is_empty(), "{word}");
        for cited in invariant.stated() {
            assert!(
                states(&text, cited),
                "{word} cites {cited}, which the text does not state"
            );
        }
    }
}

/// The first rung's list names twelve invariants, each once, whole or in a named part.
///
/// Scenario: the first rung's list, as the kit holds it in one place.
///
/// Expected behavior:
/// - it names these twelve, in this order, each once;
/// - nine are whole: `one-act-per-id`, `shown-before-done`, `endings-reach-the-sender`,
///   `canceled-stays-canceled`, `loops-are-cut-off`, `wakes-within-budget`,
///   `explained-on-one-read`, `addresses-stay-with-their-holder` and `tells-are-free`;
/// - three are in the part each names: `nothing-lost` until a restore, whose brief to each author
///   is not built, `ended-holds-are-powerless` inside the ledger, and `tampering-is-found` by the
///   hash chain;
/// - it leaves out `audience-only`, `one-close-per-set` and `no-place-overfilled`.
#[test]
fn the_first_rung_names_twelve_invariants_each_once_whole_or_in_a_named_part() {
    let listed: Vec<(&str, Part)> = FIRST_RUNG
        .iter()
        .map(|(invariant, part)| (invariant.word(), *part))
        .collect();
    let left: Vec<&str> = ALL
        .iter()
        .filter(|invariant| !FIRST_RUNG.iter().any(|(listed, _)| listed == *invariant))
        .map(|invariant| invariant.word())
        .collect();

    assert_eq!(
        listed,
        [
            (
                "nothing-lost",
                Part::Only("until a restore, whose brief to each author is not built")
            ),
            ("one-act-per-id", Part::Whole),
            ("shown-before-done", Part::Whole),
            ("endings-reach-the-sender", Part::Whole),
            ("canceled-stays-canceled", Part::Whole),
            ("loops-are-cut-off", Part::Whole),
            ("wakes-within-budget", Part::Whole),
            ("explained-on-one-read", Part::Whole),
            ("ended-holds-are-powerless", Part::Only("inside the ledger")),
            ("addresses-stay-with-their-holder", Part::Whole),
            ("tells-are-free", Part::Whole),
            ("tampering-is-found", Part::Only("by the hash chain")),
        ]
    );
    assert_eq!(
        left,
        ["audience-only", "one-close-per-set", "no-place-overfilled"]
    );
}
