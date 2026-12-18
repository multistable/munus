// SPDX-License-Identifier: Apache-2.0
//! The wire's words for each act and reaction of the kernel's.

use kernel::shape::act::Act;
use kernel::shape::machine::REACTIONS;
use wire::ActName;

use super::word;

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
