// SPDX-License-Identifier: Apache-2.0
//! Spelling 4, read under this build: the bytes written before a task kept when its open question
//! was asked and how many of its questions went unanswered, pinned beside the test as they were,
//! read back as the values they were written from.

use kernel::saying::task;
use kernel::shape::ledger::{Fact, Revision, Time};
use kernel::shape::task::{Pause, Reply, Task};
use munus_machine::spell;

use super::cards::{SAYS, cards};
use super::fifth::before_six;
use super::values::tasks;

/// The pause of every task of the round trip: a question open, and three that went unanswered.
pub const fn pause() -> Pause {
    Pause {
        length: Time(13),
        taken: Time(14),
        reply: Some(Reply {
            since: Time(15),
            by: Time(16),
            asked: Revision(17),
        }),
        unanswered: 3,
    }
}

/// Returns the pause of `then` as a spelling before the fifth is read to have kept it: none of its
/// questions unanswered, and an open one asked at the first place of the order.
pub fn before_five(then: &Task) -> Pause {
    let mut pause = task::history(then).pause;
    pause.unanswered = 0;
    if let Some(reply) = pause.reply.as_mut() {
        reply.asked = Revision(0);
    }
    pause
}

/// Spelling 4's pinned bytes read under this build as what they were written from: each task with
/// no question unanswered and its open question at the first place of the order; and each other
/// value as spelling 5 writes it, which spelling 4 wrote alike but for its number.
///
/// Scenario: every line of `spell/spelling-4.txt`, the round trip's values as the release
/// 0.1.0-alpha.4 wrote them; beside `spell/spelling-5.txt`, the same values as this build writes
/// them.
///
/// Expected behavior:
/// - each of the eight tasks reads back with its send's wake as it was, none of its questions
///   unanswered, its open one asked at 0 and no note of what it read as, and is the task of the
///   round trip once given its pause, its other wakes and its notes;
/// - each other line is the line of spelling 5 for the same value, its number aside, and reads.
#[test]
fn spelling_four_s_pinned_bytes_read_as_what_they_were_written_from() {
    let fourth: Vec<&str> = include_str!("spelling-4.txt").lines().collect();
    let fifth: Vec<&str> = include_str!("spelling-5.txt").lines().collect();
    let written = tasks();
    let mut read = Vec::new();
    let mut others = Vec::new();

    for (line, now) in fourth.iter().zip(&fifth) {
        if line.starts_with("{\"spelling\":4,\"task\":") {
            match spell::read_fact(line.as_bytes()) {
                Ok(Fact::Task(found)) => read.push(found),
                other => panic!("a task of spelling 4 read as {other:?}"),
            }
        } else {
            others.push((line.replacen("\"spelling\":4,", "\"spelling\":5,", 1), *now));
        }
    }

    assert_eq!(read.len(), written.len());
    for (found, then) in read.iter().zip(&written) {
        assert_eq!(task::history(found).wakes, before_six(then));
        assert_eq!(task::history(found).positions, []);
        assert_eq!(task::history(found).pause, before_five(then));
        let mut given = found.clone();
        task::parts_mut(&mut given).1.pause = task::history(then).pause;
        task::parts_mut(&mut given).1.wakes = task::history(then).wakes.clone();
        task::parts_mut(&mut given).1.positions = task::history(then).positions.clone();
        assert_eq!(&given, then);
    }
    for (line, now) in &others {
        assert_eq!(line, now);
    }
}

/// A card that spelling 4 kept, alone or beside what it says its address is for, reads under this
/// build as the card it was written from, with its words as they came.
///
/// Scenario: the lines of `spell/spelling-4.txt` that hold a card: each card of the round trip
/// alone, and then each beside its words, as spelling 4 wrote them (§8.4, §12).
///
/// Expected behavior:
/// - each card alone reads back as its card, with no words;
/// - each beside its words reads back as its card, with the words.
#[test]
fn a_card_kept_in_spelling_four_reads_under_this_build_as_it_was_written() {
    let kept: Vec<_> = (include_str!("spelling-4.txt").lines())
        .filter(|line| line.starts_with("{\"spelling\":4,\"card"))
        .map(|line| spell::door::read_carded(line.as_bytes()))
        .collect();

    let alone = cards().into_iter().map(|card| Ok((card, None)));
    let beside = (cards().into_iter()).map(|card| Ok((card, Some(SAYS.to_owned()))));
    assert_eq!(kept, alone.chain(beside).collect::<Vec<_>>());
}
