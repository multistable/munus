// SPDX-License-Identifier: Apache-2.0
//! The ids the plane makes for the facts an act makes (§9, clause 3): one word for every kind.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use munus_kernel::admit::MADE as COUNTED;
use munus_kernel::shape::ledger::{Id, Name};

/// How the kernel asks the plane for an id it makes: its `Made` question, named by the constant
/// that holds the kind's word.
const ASKED: &str = "kind::Made>((Name(";

/// The constants `MADE` is built from, by name, each as the kernel asks its `Made` question.
const NAMED: [&str; 5] = ["SET", "TASK", "GATED", "HOLD", "MESSAGE"];

/// Returns the name of the constant of each `Made` question in the Rust files under `folder`.
fn asked_under(folder: &Path, found: &mut BTreeSet<String>) {
    let mut paths: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|each| each.unwrap().path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            asked_under(&path, found);
        } else if path.extension().is_some_and(|ending| ending == "rs") {
            let text = fs::read_to_string(&path).unwrap();
            for rest in text.split(ASKED).skip(1) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_uppercase() || *c == '_')
                    .collect();
                found.insert(name);
            }
        }
    }
}

/// Returns the id the plane makes for the `count`-th fact of the kind `word`.
fn made(word: &str, count: u64) -> String {
    Id::made(&Name(word.to_owned()), count).0
}

/// The kernel's list of the words it makes ids of names every word it asks a `Made` question of,
/// and no other.
///
/// Scenario: every `Made` question in the kernel's source, read as the name of the constant that
/// holds its word; and the list `MADE`, which is built from the constants `SET`, `TASK`, `GATED`,
/// `HOLD` and `MESSAGE`, in that order.
///
/// Expected behavior:
/// - the questions name those five constants, and no other;
/// - the list holds their five words, each once.
#[test]
fn the_list_of_the_words_the_kernel_makes_ids_of_is_every_word_it_asks_of() {
    let mut asked = BTreeSet::new();

    asked_under(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut asked,
    );

    assert_eq!(asked, NAMED.iter().map(|name| (*name).to_owned()).collect());
    assert_eq!(COUNTED, ["set", "task", "gated act", "hold", "message"]);
}

/// An id the plane makes is one word for every kind of fact it counts, a kind named in two words
/// included: its word, each space a hyphen, then its count.
///
/// Scenario: the id made for the third fact of each kind the kernel counts.
///
/// Expected behavior:
/// - each is `<word>-3`, `gated act`'s `gated-act-3`;
/// - none holds a space, so a line of the command line takes each as one word.
#[test]
fn an_id_the_plane_makes_is_one_word_for_every_kind() {
    let ids: Vec<String> = COUNTED.iter().map(|kind| made(kind, 3)).collect();

    assert_eq!(
        ids,
        ["set-3", "task-3", "gated-act-3", "hold-3", "message-3"]
    );
    assert!(ids.iter().all(|id| !id.contains(char::is_whitespace)));
}

/// Every space of a kind's word becomes a hyphen, not its first alone.
///
/// Scenario: the id made for the third fact of a kind named in three words, `a b c`.
///
/// Expected behavior:
/// - it is `a-b-c-3`.
#[test]
fn every_space_of_a_kind_s_word_is_a_hyphen() {
    assert_eq!(made("a b c", 3), "a-b-c-3");
}

/// No two kinds the plane counts give one id, at any one count or at two.
///
/// Scenario: the ids made for the first twelve facts of each kind the kernel counts.
///
/// Expected behavior:
/// - the sixty ids are sixty texts.
#[test]
fn no_two_kinds_the_plane_counts_give_one_id() {
    let made: Vec<String> = (COUNTED.iter())
        .flat_map(|kind| (1..=12).map(move |count| made(kind, count)))
        .collect();

    let distinct: BTreeSet<&String> = made.iter().collect();
    assert_eq!(distinct.len(), made.len());
}

/// The count an id the plane made is read back from it, for every kind it counts, and no other id
/// reads as one.
///
/// Scenario: for each kind the kernel counts, the ids made for its first, ninth, sixty-fifth and
/// largest fact, each read back under its own word; then texts near such an id, each read under
/// `task`: another kind's id, the word alone, no count, a count with a sign, a leading zero or a
/// letter, a count past the largest, and the word after another.
///
/// Expected behavior:
/// - each made id reads back as the count it was made with;
/// - none of the texts near one reads as a count.
#[test]
fn the_count_of_a_made_id_is_read_back_and_no_other_id_reads_as_one() {
    let counts = [1, 9, 65, u64::MAX];
    let task = Name("task".to_owned());
    let near = [
        "set-3",
        "task",
        "task-",
        "task-+3",
        "task-03",
        "task-3a",
        "task-18446744073709551616",
        "gated-task-3",
    ];

    let read_back: Vec<Option<u64>> = COUNTED
        .iter()
        .flat_map(|kind| {
            let word = Name((*kind).to_owned());
            counts
                .iter()
                .map(move |count| Id::made(&word, *count).count_of(&word))
        })
        .collect();
    let read: Vec<Option<u64>> = near
        .iter()
        .map(|text| Id((*text).to_owned()).count_of(&task))
        .collect();

    let expected: Vec<Option<u64>> = COUNTED.iter().flat_map(|_| counts.map(Some)).collect();
    assert_eq!(read_back, expected);
    assert_eq!(read, vec![None; near.len()]);
}
