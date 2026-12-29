// SPDX-License-Identifier: Apache-2.0
//! The order in which values kept together write the rows of the facts they name.

use kernel::shape::ledger::{Bookmark, Generation, Id, Name, Revision, Signal, Space, Time};
use store::Kept;

use super::{Keeping, named, ordered};

/// Values kept together are written in the order of the ids of the facts they name, whatever order they
/// are given in, each still over the value it was read at.
///
/// Scenario: three values are given for the facts `b`, `c` and `a`, `c` alone read as standing.
///
/// Expected behavior:
/// - they are in the order `a`, `b`, `c`, and `c` is still over its bytes.
#[test]
fn values_kept_together_are_written_in_the_order_of_the_facts_they_name() {
    let space = Space(Name("s1".to_owned()));
    let decided = Bookmark {
        generation: Generation(1),
        revision: Revision(1),
    };
    let keeping = |about: &str| {
        let kept = Kept {
            at: Time(1),
            value: Vec::new(),
            due: Some(Time(2)),
        };
        let named = named(&space, Signal::Looked, &Id(about.to_owned()));
        Keeping::of(named, kept, decided).unwrap()
    };
    let read: &[u8] = b"read";

    let ordered = ordered(vec![
        (keeping("b"), None),
        (keeping("c"), Some(read)),
        (keeping("a"), None),
    ]);

    let abouts: Vec<_> = (ordered.iter())
        .map(|(keeping, read)| (keeping.named[2].as_slice(), *read))
        .collect();
    assert_eq!(
        abouts,
        [
            (&b"a"[..], None),
            (&b"b"[..], None),
            (&b"c"[..], Some(read))
        ]
    );
}
