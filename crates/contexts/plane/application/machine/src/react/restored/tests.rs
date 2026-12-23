// SPDX-License-Identifier: Apache-2.0
//! What a start owes its store, judged from the eras and the heads alone.

use kernel::shape::ledger::{Bookmark, Generation, Revision};
use store::Era;

use super::{Judged, judged};

/// The place at the generation `generation` and the revision `revision`.
const fn at(generation: u64, revision: u64) -> Bookmark {
    Bookmark {
        generation: Generation(generation),
        revision: Revision(revision),
    }
}

/// Each state a start can find is judged as the module says, a head exactly at the anchor's
/// highest revision issued among them, and a space with no entry at the first generation and past
/// it.
///
/// Scenario: an anchor at the era 2, the generation 3 and the revision 100 issued, beside: a store
/// at the era 2 whose head is at (3, 40), and one at (3, 100); a store at the era 5 whose head is
/// at (3, 40), and one at (2, 10); a store at the era 2 whose head is at (2, 90), at (1, 5), and
/// one with no entry; a head at (3, 101), at (4, 50), and at (4, 101) under the era 5; a store at
/// the era 1. Then, each beside a store with no entry at the anchor's era: an anchor at the first
/// era, 0, and the first generation, which issued 64 revisions, and one that issued none; one at
/// the era 1 and the first generation, which issued 128; and one at the era 1 and the generation
/// 2, which issued none.
///
/// Expected behavior:
/// - at the anchor's era within what it holds, the head exactly at the revision issued among
///   them: standing;
/// - at a later era: an era begun, whatever generation the copy's head is at;
/// - at the anchor's era, the head at a generation before the anchor's, or none past the first
///   generation: owed;
/// - a head past the revision issued, or at a generation past the anchor's, under either era: the
///   anchor behind;
/// - the store at an earlier era: the era behind;
/// - with no entry at the first generation: standing, whatever the era and the revisions issued.
#[test]
fn each_state_a_start_finds_is_judged_as_it_should_be() {
    use Judged::{AnchorBehind, Begun, EraBehind, Owed, Standing};

    let anchored = at(3, 100);
    let judge = |store: u64, head: Bookmark| judged(Era(store), head, Era(2), anchored);
    let empty = |era: u64, anchored: Bookmark| judged(Era(era), at(0, 0), Era(era), anchored);

    let found = [
        judge(2, at(3, 40)),
        judge(2, at(3, 100)),
        judge(5, at(3, 40)),
        judge(5, at(2, 10)),
        judge(2, at(2, 90)),
        judge(2, at(1, 5)),
        judge(2, at(0, 0)),
        judge(2, at(3, 101)),
        judge(2, at(4, 50)),
        judge(5, at(4, 101)),
        judge(1, at(3, 40)),
        empty(0, at(1, 64)),
        empty(0, at(1, 0)),
        empty(1, at(1, 128)),
        empty(1, at(2, 0)),
    ];

    assert_eq!(
        found,
        [
            Standing,
            Standing,
            Begun,
            Begun,
            Owed,
            Owed,
            Owed,
            AnchorBehind,
            AnchorBehind,
            AnchorBehind,
            EraBehind,
            Standing,
            Standing,
            Standing,
            Owed,
        ]
    );
}
