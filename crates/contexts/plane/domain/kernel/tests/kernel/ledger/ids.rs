// SPDX-License-Identifier: Apache-2.0
//! The ids the plane makes for the facts an act makes (§9, clause 3): one word for every kind.

use munus_kernel::shape::ledger::{Id, Name};

/// An id the plane makes is one word for every kind of fact it counts, a kind named in two words
/// included: its word, each space a hyphen, then its count.
///
/// Scenario: the id made for the third fact of each kind the plane counts: `set`, `task`, `gated
/// act`, `hold`, `message` and `grant`.
///
/// Expected behavior:
/// - each is `<word>-3`, `gated act`'s `gated-act-3`;
/// - none holds a space, so a line of the command line takes each as one word.
#[test]
fn an_id_the_plane_makes_is_one_word_for_every_kind() {
    let kinds = ["set", "task", "gated act", "hold", "message", "grant"];

    let made: Vec<Id> = (kinds.iter())
        .map(|kind| Id::made(&Name((*kind).to_owned()), 3))
        .collect();

    let ids: Vec<&str> = made.iter().map(|id| id.0.as_str()).collect();
    assert_eq!(
        ids,
        [
            "set-3",
            "task-3",
            "gated-act-3",
            "hold-3",
            "message-3",
            "grant-3"
        ]
    );
    assert!(ids.iter().all(|id| !id.contains(char::is_whitespace)));
}
