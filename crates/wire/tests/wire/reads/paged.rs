// SPDX-License-Identifier: Apache-2.0
//! A page of a list on the wire: what a read asks for in `first` and `after`, and the `more` that a
//! seat, a head, a seat's news and a wait's answer carry, in the examples that every language reads
//! as valid.

use munus_wire::{First, Read, Seen, Text, Waited};

use super::{READ_VALID, SEEN_VALID, WAITED_VALID};
use crate::fixtures::written_back;

/// The pages among `pages`, what each valid example says of one, and how many say none.
fn some<T>(pages: impl Iterator<Item = Option<T>>) -> (Vec<T>, usize) {
    let pages: Vec<Option<T>> = pages.collect();
    let none = pages.iter().filter(|page| page.is_none()).count();
    (pages.into_iter().flatten().collect(), none)
}

/// The examples of a page read as the page they give, and every other as none.
///
/// Scenario: the valid examples of a read, of what is seen and of a wait's answer: among them a
/// read of a seat that asks for 100 items after `m1` and one of a seat's news that asks for 2 after
/// `m2`, a seat, a head and a seat's news cut at `m1`, `m2` and `m4`, and a wait on a message cut
/// at `m3`.
///
/// Expected behavior:
/// - of fourteen reads, two ask for a page, the seat's with the most there is as its `first`;
/// - of nine seats, heads and seats' news, a seat carries `m1`, a head `m2` and a seat's news `m4`;
/// - of ten answers, one carries `m3`, and is named and sees as an answer that was not cut.
#[test]
fn a_page_is_asked_for_and_cut_where_its_example_says() {
    let reads: Vec<Read> = written_back(READ_VALID).unwrap();
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let answers: Vec<Waited> = written_back(WAITED_VALID).unwrap();

    let asked = (reads.iter()).map(|read| read.first.zip(read.after.as_ref().map(Text::as_str)));
    let cut = seen.iter().filter_map(|seen| {
        if let Seen::Seat(seat) = seen {
            Some(seat.more.as_ref().map(Text::as_str))
        } else if let Seen::Head(head) = seen {
            Some(head.more.as_ref().map(Text::as_str))
        } else if let Seen::News(news) = seen {
            Some(news.more.as_ref().map(Text::as_str))
        } else {
            None
        }
    });
    let waited = answers.iter().map(|answer| answer.more().map(Text::as_str));

    let two = First::new(2).unwrap();
    assert_eq!(some(asked), (vec![(First::MOST, "m1"), (two, "m2")], 12));
    assert_eq!(some(cut), (vec!["m1", "m2", "m4"], 6));
    assert_eq!(some(waited), (vec!["m3"], 9));
    let page = answers.last().unwrap();
    assert_eq!((page.name(), page.seen().len()), ("not_ended", 1));
}
