// SPDX-License-Identifier: Apache-2.0
//! The wire's words for each act and reaction of the kernel's, and for each way a task ends.

use kernel::shape::act::Act;
use kernel::shape::machine::REACTIONS;
use kernel::shape::task::{By, Canceled, Ending as How, Reason};
use wire::{ActName, Detail, Ending};

use super::{how, word};

/// Each act of the kernel's, in the order §7 lists them.
const ACTS: [Act; 22] = [
    Act::Take,
    Act::Hand,
    Act::Send,
    Act::Ask,
    Act::Promise,
    Act::Assign,
    Act::Amend,
    Act::Release,
    Act::Refuse,
    Act::Answer,
    Act::Report,
    Act::Attend,
    Act::Cancel,
    Act::Revoke,
    Act::Post,
    Act::Witness,
    Act::Apply,
    Act::Watch,
    Act::Rule,
    Act::Grant,
    Act::Open,
    Act::Redact,
];

/// Each act and each reaction of the kernel's has its own word of the wire, and every word of the
/// wire is one's: an act to hand on what its author holds is `transfer`, and the plane's hand at a
/// door `hand`.
///
/// Scenario: the acts of §7, then the reactions of §8.2, each in the order its section lists them,
/// which is the order of the wire's list.
///
/// Expected behavior:
/// - their words are the wire's whole list, in its order.
#[test]
fn each_act_and_reaction_has_its_own_word_of_the_wire() {
    let all = ACTS
        .into_iter()
        .chain(REACTIONS.into_iter().map(Act::Reaction));

    let words: Vec<ActName> = all.map(word).collect();

    assert_eq!(words, ActName::ALL);
}

/// Each way a task ends has the wire's word and detail of §4.5's table.
///
/// Scenario: each ending of the kernel's: completed by attention, an answer and a report; refused
/// as declined, failed and gone; canceled by the party it is owed to and at its set's close; and
/// expired.
///
/// Expected behavior:
/// - each is the word and the detail asserted, none for a party's cancel and for an expiry.
#[test]
fn each_ending_has_its_word_and_its_detail() {
    let each = [
        (
            How::Completed(By::Attention),
            Ending::Completed,
            Some(Detail::Attention),
        ),
        (
            How::Completed(By::Answer),
            Ending::Completed,
            Some(Detail::Answer),
        ),
        (
            How::Completed(By::Report),
            Ending::Completed,
            Some(Detail::Report),
        ),
        (
            How::Refused(Reason::Declined),
            Ending::Refused,
            Some(Detail::Declined),
        ),
        (
            How::Refused(Reason::Failed),
            Ending::Refused,
            Some(Detail::Failed),
        ),
        (
            How::Refused(Reason::Gone),
            Ending::Refused,
            Some(Detail::Gone),
        ),
        (How::Canceled(Canceled::Party), Ending::Canceled, None),
        (
            How::Canceled(Canceled::Close),
            Ending::Canceled,
            Some(Detail::AtTheClose),
        ),
        (How::Expired, Ending::Expired, None),
    ];

    for (ending, word, detail) in each {
        assert_eq!(how(ending), (word, detail), "{ending:?}");
    }
}
