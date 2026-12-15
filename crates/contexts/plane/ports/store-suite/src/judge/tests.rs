// SPDX-License-Identifier: Apache-2.0
//! The judgments, over answers built by hand: each holds what a right store answers, finds
//! each answer a wrong store could give, and says what it found in words a person can act on.

use kernel::shape::ledger::{Bookmark, Id, Signal, Time};
use store::{Commit, Era, Error, Moved, Read, Recorded, Row};

use super::{
    Answered, chained, entry_seen_whole, equal, head, landed, moved_head, moved_signals,
    never_back, one_landed, one_revision, refused, rows, step_whole, unread,
};
use crate::fixture::{EMPTY, at, author, entry, head_after, linked};

/// Returns a read at a head, of rows of an id and the bytes given.
fn read_of(at: Bookmark, found: &[(&str, &[u8])]) -> Read {
    Read {
        era: Era(0),
        head: at,
        rows: found
            .iter()
            .map(|(id, written)| Row {
                id: Id((*id).to_owned()),
                written: written.to_vec(),
            })
            .collect(),
    }
}

/// Returns what a commit answered to the step `the step`.
fn answering(answer: Result<Commit, Error>) -> Answered {
    Answered {
        answer,
        step: "the step".to_owned(),
    }
}

/// A commit is judged by its whole answer, and what is found names the step.
///
/// Scenario: what a store answers to a commit, a landing at a head, the head moved, signals
/// changed or a refusal, each held against what was due, and against an answer of another kind,
/// at another head, or with signals in another order.
///
/// Expected behavior:
/// - each answer due is held;
/// - a landing at another head, the head moved where a landing was due, other signals, the same
///   signals in another order, and another refusal are each found;
/// - what is found names the step, what the commit answered and what was due.
#[test]
fn a_commit_is_judged_by_its_whole_answer() {
    let (t1, t2) = (Id("t1".to_owned()), Id("t2".to_owned()));
    let two = vec![
        (Signal::Heartbeat, t1.clone()),
        (Signal::Progress, t2.clone()),
    ];
    let swapped = vec![(Signal::Progress, t2), (Signal::Heartbeat, t1)];
    let signals = |changed| answering(Ok(Commit::Moved(Moved::Signal { changed })));

    let held = [
        landed(&answering(Ok(Commit::Landed(at(1, 2)))), at(1, 2)),
        moved_head(
            &answering(Ok(Commit::Moved(Moved::Head { now: at(1, 3) }))),
            at(1, 3),
        ),
        moved_signals(&signals(two.clone()), two.clone()),
        refused(&answering(Err(Error::NotNext)), Error::NotNext),
    ];
    let found = [
        landed(&answering(Ok(Commit::Landed(at(1, 3)))), at(1, 2)),
        landed(
            &answering(Ok(Commit::Moved(Moved::Head { now: at(1, 2) }))),
            at(1, 2),
        ),
        moved_signals(&signals(Vec::new()), two.clone()),
        moved_signals(&signals(swapped), two),
        refused(&answering(Err(Error::TimeBehind)), Error::NotNext),
    ];

    assert_eq!(held, [Ok(()), Ok(()), Ok(()), Ok(())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
    assert_eq!(
        found[0],
        Err(
            "the step was answered `Landed` at (1, 3), where `Landed` at (1, 2) was due".to_owned()
        )
    );
    assert_eq!(
        found[4],
        Err("the step was answered `time_behind`, where `not_next` was due".to_owned())
    );
}

/// Rows are judged whole, each once, in any order.
///
/// Scenario: a read that found two rows, held against the same two in the other order, against
/// one of them alone, against the two and one of them again, and against the two with other bytes
/// for one.
///
/// Expected behavior:
/// - the same rows in another order are held;
/// - a row missing, a row more and a row with other bytes are each found.
#[test]
fn rows_are_judged_whole_each_once_in_any_order() {
    let found = read_of(at(1, 1), &[("a", b"1"), ("b", b"2")]);

    let other_order = rows("the read", &found, &[("b", b"2"), ("a", b"1")]);
    let wrong = [
        rows("the read", &found, &[("a", b"1")]),
        rows("the read", &found, &[("a", b"1"), ("b", b"2"), ("a", b"1")]),
        rows("the read", &found, &[("a", b"1"), ("b", b"3")]),
    ];

    assert_eq!(other_order, Ok(()));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// What is found of rows names the read, their lengths and the first difference, and is short.
///
/// Scenario: a read in `a` by the entries under `large` that found a mebibyte of one byte
/// value, where the same mebibyte with its last byte changed was due.
///
/// Expected behavior:
/// - what is found names the read, says each row's length and the start of its bytes, and the
///   row and byte at which they first differ;
/// - it holds fewer than four hundred characters.
#[test]
fn what_is_found_of_rows_names_the_read_and_the_first_difference_and_is_short() {
    let large = vec![0xA5_u8; 1 << 20];
    let mut other = large.clone();
    if let Some(last) = other.last_mut() {
        *last = 0;
    }
    let found = read_of(at(1, 3), &[("large", &large)]);

    let said = rows(
        "the read in `a` by the entries under the id `large`",
        &found,
        &[("large", &other)],
    );

    let said = said.unwrap_err();
    let start = "\\xa5".repeat(24);
    assert_eq!(
        said,
        format!(
            "the read in `a` by the entries under the id `large` found 1 rows [`large` (1048576 \
             bytes `{start}…`)], where 1 rows [`large` (1048576 bytes `{start}…`)] were due; they \
             first differ at row 0, at byte 1048575 of `large`"
        )
    );
    assert!(said.len() < 400, "{}", said.len());
}

/// A read is judged at the head it gives, and what is found names the read.
///
/// Scenario: a read at the head of revision 2, held against that head, and against the head of
/// revision 3 and of another generation.
///
/// Expected behavior:
/// - its own head is held;
/// - the other two are each found, and what is found names the read and both heads.
#[test]
fn a_read_is_judged_at_the_head_it_gives() {
    let found = read_of(at(1, 2), &[]);

    let own = head("the read", &found, at(1, 2));
    let later = head("the read", &found, at(1, 3));
    let other = head("the read", &found, at(2, 2));

    assert_eq!(own, Ok(()));
    assert_eq!(
        later,
        Err("the read gave the head at (1, 2), where (1, 3) was due".to_owned())
    );
    assert_eq!(
        other,
        Err("the read gave the head at (1, 2), where (2, 2) was due".to_owned())
    );
}

/// Of writers that raced on one head, exactly one lands and each other is told where.
///
/// Scenario: four answers to commits made at once on the head of revision 2: one landing at
/// revision 3 and three told the head moved there; then two landings; a loser that was not
/// answered; a loser told of another head; and none landed.
///
/// Expected behavior:
/// - the first is held, and gives the head of revision 3;
/// - each of the others is found.
#[test]
fn of_racing_writers_exactly_one_lands_and_each_other_is_told_where() {
    let expected = at(1, 2);
    let won = Ok(Commit::Landed(at(1, 3)));
    let lost = Ok(Commit::Moved(Moved::Head { now: at(1, 3) }));
    let elsewhere = Ok(Commit::Moved(Moved::Head { now: at(1, 4) }));

    let right = one_landed(
        &[lost.clone(), won.clone(), lost.clone(), lost.clone()],
        expected,
    );
    let wrong = [
        one_landed(
            &[won.clone(), won.clone(), lost.clone(), lost.clone()],
            expected,
        ),
        one_landed(
            &[
                won.clone(),
                Err(Error::Unavailable),
                lost.clone(),
                lost.clone(),
            ],
            expected,
        ),
        one_landed(&[won, elsewhere, lost.clone(), lost.clone()], expected),
        one_landed(&[lost.clone(), lost.clone(), lost.clone(), lost], expected),
    ];

    assert_eq!(right, Ok(at(1, 3)));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// A whole step is seen with its facts at its end.
///
/// Scenario: reads of the workload's two facts, `steps` and `size`: none at the empty head; step
/// 3 with its size, 4, at the end of step 3; the same facts at a revision inside step 3; step 3
/// with a size that is not its own; `steps` alone; and no fact at a head past the empty one.
///
/// Expected behavior:
/// - the first gives step 0 and the second step 3;
/// - each of the others is found.
#[test]
fn a_whole_step_is_seen_with_its_facts_at_its_end() {
    let three = head_after(3);
    let inside = at(1, three.revision.0 - 1);

    let none = step_whole(&read_of(EMPTY, &[]));
    let whole = step_whole(&read_of(three, &[("steps", b"3"), ("size", b"4")]));
    let wrong = [
        step_whole(&read_of(inside, &[("steps", b"3"), ("size", b"4")])),
        step_whole(&read_of(three, &[("steps", b"3"), ("size", b"2")])),
        step_whole(&read_of(three, &[("steps", b"3")])),
        step_whole(&read_of(three, &[])),
    ];

    assert_eq!(none, Ok(0));
    assert_eq!(whole, Ok(3));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// An entry is seen only once its step has ended.
///
/// Scenario: reads by the id of the first entry of workload step 3, which runs from revision 6
/// to revision 9: found at the end of step 3 and later, not found at the end of step 2, found
/// inside step 3, and not found inside it.
///
/// Expected behavior:
/// - found at the end and later, and not found before, are held;
/// - found and not found inside the step are each found.
#[test]
fn an_entry_is_seen_only_once_its_step_has_ended() {
    let entry_of: &[(&str, &[u8])] = &[("s3e0", b"s3e0")];

    let held = [
        entry_seen_whole(&read_of(at(1, 9), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 12), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 5), &[]), 3),
    ];
    let found = [
        entry_seen_whole(&read_of(at(1, 7), entry_of), 3),
        entry_seen_whole(&read_of(at(1, 6), &[]), 3),
    ];

    assert_eq!(held, [Ok(()), Ok(()), Ok(())]);
    assert!(found.iter().all(Result::is_err), "{found:?}");
}

/// One read is judged at one revision.
///
/// Scenario: reads of three facts that each step moves together to its number: none at the empty
/// head; all three at 4 at the head of revision 4; two at 4 and one at 3; two rows of three; and
/// all three at 4 at the head of revision 5.
///
/// Expected behavior:
/// - the first gives step 0 and the second step 4;
/// - each of the others is found.
#[test]
fn one_read_is_judged_at_one_revision() {
    let four: &[(&str, &[u8])] = &[("f0", b"4"), ("f1", b"4"), ("f2", b"4")];

    let none = one_revision(&read_of(EMPTY, &[]), 3);
    let whole = one_revision(&read_of(at(1, 4), four), 3);
    let wrong = [
        one_revision(
            &read_of(at(1, 4), &[("f0", b"4"), ("f1", b"3"), ("f2", b"4")]),
            3,
        ),
        one_revision(&read_of(at(1, 4), &[("f0", b"4"), ("f1", b"4")]), 3),
        one_revision(&read_of(at(1, 5), four), 3),
    ];

    assert_eq!(none, Ok(0));
    assert_eq!(whole, Ok(4));
    assert!(wrong.iter().all(Result::is_err), "{wrong:?}");
}

/// Returns a chain of four entries, each naming the one before it, as committed.
fn chain() -> Vec<Recorded> {
    let names = ["e0", "e1", "e2", "e3"];
    names
        .iter()
        .enumerate()
        .map(|(place, name)| {
            let previous = place.checked_sub(1).map_or("none", |before| names[before]);
            entry(at(1, 1), 1, &author("p"), name, &linked(name, previous))
        })
        .collect()
}

/// A chain is whole only as it was committed, in its order.
///
/// Scenario: a chain of four entries, each naming the one before it, read back as committed;
/// then with the bytes of one changed, with two swapped, with one dropped, and with the last
/// read as other bytes that still name the entry before it; and a chain committed with an
/// entry that names the wrong one before it, read back as committed.
///
/// Expected behavior:
/// - the chain as committed is held;
/// - the changed, the swapped, the dropped and the other chain read back are each found;
/// - the chain committed with a wrong link is found.
#[test]
fn a_chain_is_whole_only_as_it_was_committed_in_its_order() {
    let committed = chain();
    let read: Vec<Vec<u8>> = committed
        .iter()
        .map(|entry| entry.written.clone())
        .collect();
    let mut changed = read.clone();
    changed[2].push(b'!');
    let mut swapped = read.clone();
    swapped.swap(1, 2);
    let mut dropped = read.clone();
    dropped.remove(1);
    let mut other = read.clone();
    other[3] = linked("e9", "e2");
    let mut misnamed = committed.clone();
    misnamed[2].written = linked("e2", "e0");
    let misnamed_read: Vec<Vec<u8>> = misnamed.iter().map(|entry| entry.written.clone()).collect();

    let whole = chained(&committed, &read);
    let broken = [
        chained(&committed, &changed),
        chained(&committed, &swapped),
        chained(&committed, &dropped),
        chained(&committed, &other),
    ];
    let unlinked = chained(&misnamed, &misnamed_read);

    assert_eq!(whole, Ok(()));
    assert!(broken.iter().all(Result::is_err), "{broken:?}");
    assert!(unlinked.is_err(), "{unlinked:?}");
}

/// What is found of a chain names the entry, and the link or the byte that is wrong.
///
/// Scenario: the chain of four entries committed with its third naming the first as the one
/// before it, read back as committed; and the chain read back with the third's bytes changed.
///
/// Expected behavior:
/// - the wrong link is said as what the entry names before it and what was due;
/// - the changed bytes are said as each side's length and start, and the first byte that
///   differs.
#[test]
fn what_is_found_of_a_chain_names_the_wrong_link_or_byte() {
    let mut misnamed = chain();
    misnamed[2].written = linked("e2", "e0");
    let misnamed_read: Vec<Vec<u8>> = misnamed.iter().map(|entry| entry.written.clone()).collect();
    let committed = chain();
    let mut changed: Vec<Vec<u8>> = committed
        .iter()
        .map(|entry| entry.written.clone())
        .collect();
    changed[2] = linked("e2", "e7");

    let link = chained(&misnamed, &misnamed_read);
    let bytes = chained(&committed, &changed);

    assert_eq!(
        link,
        Err(
            "entry 2 of the chain, `e2`, names `e0` as the entry before it, where `e1` was due"
                .to_owned()
        )
    );
    assert_eq!(
        bytes,
        Err(
            "entry 2 of the chain, `e2`, reads back as 17 bytes `entry e2 after e7`, where 17 \
             bytes `entry e2 after e1` was committed; they first differ at byte 16"
                .to_owned()
        )
    );
}

/// A time that runs back is found, and one that stays or moves on is held.
///
/// Scenario: the store's time read at 10 and then at 10, at 11, and at 9.
///
/// Expected behavior:
/// - 10 then 10 and 10 then 11 are held;
/// - 10 then 9 is found, and what is found names both and where the later was read.
#[test]
fn a_time_that_runs_back_is_found() {
    let stays = never_back("on the handle", Time(10), Time(10));
    let moves = never_back("on the handle", Time(10), Time(11));
    let back = never_back("on the handle", Time(10), Time(9));

    assert_eq!((stays, moves), (Ok(()), Ok(())));
    assert_eq!(
        back,
        Err("the store's time ran back from 10 to 9 on the handle".to_owned())
    );
}

/// Two values are judged one, and what differs is said.
///
/// Scenario: a count of 2 held against 2 and against 3.
///
/// Expected behavior:
/// - 2 against 2 is held;
/// - 2 against 3 is found, in words that name what was counted and both values.
#[test]
fn two_values_are_judged_one_and_what_differs_is_said() {
    let same = equal("the count", &2, &2);
    let other = equal("the count", &2, &3);

    assert_eq!(same, Ok(()));
    assert_eq!(other, Err("the count is 2, where 3 was due".to_owned()));
}

/// What one read at one revision found is said in words that do not grow with what it found.
///
/// Scenario: a read of the wide facts at the head of revision 100 from a store that keeps a row
/// for every value a fact ever had in place of its last, so that each of the fifty facts reads at
/// every value from 1 to 100.
///
/// Expected behavior:
/// - it is found, and what is found says how many rows against how many were due, how many
///   values from which to which, and the first row off the value of the head's step;
/// - it holds fewer than four hundred characters.
#[test]
fn what_one_read_at_one_revision_found_is_said_in_words_that_do_not_grow() {
    let mut kept = Vec::new();
    for k in 1..=100_u64 {
        for f in 0..50 {
            kept.push((format!("f{f}"), k.to_string().into_bytes()));
        }
    }
    let every: Vec<(&str, &[u8])> = kept
        .iter()
        .map(|(id, written)| (id.as_str(), written.as_slice()))
        .collect();

    let said = one_revision(&read_of(at(1, 100), &every), 50);

    let said = said.unwrap_err();
    assert_eq!(
        said,
        "one read of the wide facts at the head at (1, 100) found 5000 rows, where 50 \
         rows at 100, the step of that head, were due; they hold 100 values from 1 to 100 and 0 \
         rows that write no number, and the first row off it is `f0` at 1"
    );
    assert!(said.len() < 400, "{}", said.len());
}

/// A reader that made no read after a commit is named, with the commit and the looks.
///
/// Scenario: reader 1 beside a writer made no read after commit 7 while the writer looked for it
/// ten million times.
///
/// Expected behavior:
/// - what is found names the reader, the commit and the looks, and says its read did not
///   return.
#[test]
fn a_reader_that_made_no_read_after_a_commit_is_named() {
    let found = unread(1, 7, 10_000_000);

    assert_eq!(
        found,
        "reader 1 beside the writer made no read after commit 7, in 10000000 looks of the writer \
         giving way: its read did not return; if the store is right and slow, raise \
         `Factory::patience`"
    );
}
