// SPDX-License-Identifier: Apache-2.0
//! A card, what the plane keeps of what a runtime says of itself (§8.4, §12), read back whole from
//! the bytes its signal keeps.

use kernel::shape::ledger::Time;
use kernel::shape::seats::{Card, Waking};
use munus_machine::spell::{Unread, door};

use super::values::role;

/// A card of each waking, with no wait and with one of 60 seconds, its truths neither alike.
pub fn cards() -> Vec<Card> {
    [Waking::Not, Waking::WhenAsked, Waking::OnArrival]
        .into_iter()
        .flat_map(|waking| {
            [None, Some(Time(60))].map(|wait| Card {
                repeat_safe: wait.is_some(),
                shared_state: wait.is_none(),
                wait,
                waking,
            })
        })
        .collect()
}

/// A card in each of its cases reads back whole from its bytes, and bytes of another value hold no
/// card.
///
/// Scenario: the cards above, spelled as a card's signal keeps them; and the bytes of a role, read
/// as a card.
///
/// Expected behavior:
/// - each card reads back equal, whole;
/// - the role's bytes read as no card.
#[test]
fn a_card_in_each_of_its_cases_reads_back_whole() {
    let read: Vec<Result<Card, Unread>> = cards()
        .iter()
        .map(|card| door::read_card(&door::card(card)))
        .collect();
    let other = munus_machine::spell::fact(
        &kernel::shape::ledger::Fact::Role(role()),
        super::values::keys(),
    )
    .map(|fact| door::read_card(&fact.written));

    assert_eq!(read, cards().into_iter().map(Ok).collect::<Vec<_>>());
    assert_eq!(other, Ok(Err(Unread("bytes that hold no card".to_owned()))));
}
