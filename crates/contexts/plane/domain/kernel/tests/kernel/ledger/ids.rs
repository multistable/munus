// SPDX-License-Identifier: Apache-2.0
//! The ids the plane makes for the facts an act makes (§9, clause 3): one word for every kind.

use std::collections::BTreeSet;

use munus_kernel::shape::ledger::{Id, Name};

/// The words of the kinds whose facts the kernel asks the plane to count, each as the kernel asks
/// it: `set`, `task` and `message` (`admit/send/opens.rs`), `gated act` (`admit/send/gated.rs`)
/// and `hold` (`admit/take.rs`). The kernel keeps them in those modules, none of them public, and
/// holds no table of them to read here.
const COUNTED: [&str; 5] = ["set", "task", "gated act", "hold", "message"];

/// Returns the id the plane makes for the `count`-th fact of the kind `word`.
fn made(word: &str, count: u64) -> String {
    Id::made(&Name(word.to_owned()), count).0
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
