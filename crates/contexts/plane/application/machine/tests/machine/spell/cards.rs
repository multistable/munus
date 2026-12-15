// SPDX-License-Identifier: Apache-2.0
//! A card, what the plane keeps of what a runtime says of itself (§8.4, §12), read back whole from
//! the bytes its signal keeps, alone or beside what it says its address is for.

use kernel::shape::ledger::Time;
use kernel::shape::seats::{Card, Waking};
use munus_machine::spell::{Unread, door};

use super::values::role;

/// What a card says its address is for, as the wire writes it.
pub const SAYS: &str =
    r#"{"name":"Sums","skills":[{"id":"sums","summary":"Adds \"whole\" numbers."}]}"#;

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

/// A card kept beside what it says its address is for reads back whole, the words as they came; the
/// plane's own read of it gives the card alone, and one kept before a card said anything says
/// nothing.
///
/// Scenario: each card above, spelled alone and beside its words, a text of JSON that holds quotes
/// of its own; and the bytes of a card beside no text.
///
/// Expected behavior:
/// - each card reads back equal either way, beside its words where it was kept beside them, and
///   with none where it was not;
/// - bytes whose words are no text are refused.
#[test]
fn a_card_kept_beside_what_it_says_reads_back_whole() {
    let alone: Vec<_> = (cards().iter())
        .map(|card| door::read_carded(&door::card(card)))
        .collect();
    let beside: Vec<_> = (cards().iter())
        .map(|card| door::carded(card, SAYS))
        .map(|bytes| (door::read_card(&bytes), door::read_carded(&bytes)))
        .collect();
    let spoilt = String::from_utf8(door::carded(&cards()[0], "x")).unwrap();
    let spoilt = door::read_carded(spoilt.replace(r#""x""#, "5").as_bytes());

    let (no_words, words) = ((None::<String>), Some(SAYS.to_owned()));
    assert_eq!(
        alone,
        (cards().into_iter())
            .map(|card| Ok((card, no_words.clone())))
            .collect::<Vec<_>>()
    );
    assert_eq!(
        beside,
        (cards().into_iter())
            .map(|card| (Ok(card), Ok((card, words.clone()))))
            .collect::<Vec<_>>()
    );
    assert_eq!(spoilt, Err(Unread("a text that is no string".to_owned())));
}
