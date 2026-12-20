// SPDX-License-Identifier: Apache-2.0
//! A selection's digest: SHA-256 of its seats under the one key `selection`, in the order a send
//! gives them, against the known answers of `fixtures/digests.json` (§4.7; §9, clause 3).

use std::collections::BTreeSet;

use munus_wire::{Content, Error, Selection, Text};
use serde::Deserialize;
use serde_json::json;

/// The known answers' selections.
#[derive(Deserialize)]
struct Answers {
    selections: Vec<SelectionAnswer>,
}

/// A selection's seats in their order, its hashed form and its digest.
#[derive(Deserialize)]
struct SelectionAnswer {
    selection: Vec<String>,
    hashed: String,
    digest: String,
}

/// Returns the known answers' selections, or why they are not read.
fn answers() -> Result<Vec<SelectionAnswer>, serde_json::Error> {
    serde_json::from_str::<Answers>(super::DIGESTS).map(|answers| answers.selections)
}

/// Returns the selection of `seats`, in their order, or why one of them is no text.
fn of<S: AsRef<str>>(seats: &[S]) -> Result<Selection, Error> {
    let seats = seats.iter().map(|seat| Text::new(seat.as_ref()));
    seats.collect::<Result<_, _>>().map(Selection::new)
}

/// Every selection of the known answers has the hashed form and the digest stated: SHA-256 of its
/// seats under the one key `selection`, in the order given.
///
/// Scenario: four selections, computed apart from this crate: two seats, the same two in the
/// other order, one seat, and a seat whose point holds a letter past ASCII (§4.7).
///
/// Expected behavior:
/// - each is hashed as `{"selection":[…]}` with its seats in its order, and its digest is the one
///   stated;
/// - the two orders of the same seats have two digests.
#[test]
fn every_selection_of_the_known_answers_has_the_hashed_form_and_the_digest_stated() {
    let answers = answers().unwrap();
    let digests: Vec<String> = answers
        .iter()
        .map(|answer| {
            let selection = of(&answer.selection).unwrap();
            assert_eq!(selection.hashed().unwrap(), answer.hashed);
            let digest = selection.digest().unwrap();
            assert_eq!(digest.as_str(), answer.digest);
            digest.as_str().to_owned()
        })
        .collect();

    assert_eq!(answers.len(), 4);
    assert_ne!(digests[0], digests[1]);
}

/// A selection's digest is taken over its seats in the order given: the same seats in any other
/// order are another selection, and the same seats in the same order the same one.
///
/// Scenario: every order of four seats, 24 selections, each made twice; and a content that holds
/// the same list as the first (§4.7; §9, clause 3).
///
/// Expected behavior:
/// - the 24 orders have 24 digests, and each made twice has its one digest both times;
/// - each is hashed with its seats in its order;
/// - the content's digest is none of theirs.
#[test]
fn a_selection_s_digest_is_taken_over_its_seats_in_the_order_given() {
    let seats = ["agent/ana", "agent/bo", "agent/cy", "review/cases/case-1"];
    let mut orders = vec![Vec::new()];
    for _ in 0..seats.len() {
        orders = orders
            .into_iter()
            .flat_map(|order: Vec<&str>| {
                let rest: Vec<&str> = seats
                    .iter()
                    .copied()
                    .filter(|seat| !order.contains(seat))
                    .collect();
                rest.into_iter()
                    .map(move |seat| [order.clone(), vec![seat]].concat())
            })
            .collect();
    }

    let digests: BTreeSet<String> = orders
        .iter()
        .map(|order| {
            let (once, again) = (of(order).unwrap(), of(order).unwrap());
            assert_eq!(once.digest().unwrap(), again.digest().unwrap());
            let listed = order
                .iter()
                .map(|seat| format!("\"{seat}\""))
                .collect::<Vec<_>>();
            assert_eq!(
                once.hashed().unwrap(),
                format!("{{\"selection\":[{}]}}", listed.join(","))
            );
            once.digest().unwrap().as_str().to_owned()
        })
        .collect();
    let content = Content::new(json!(orders[0])).digest().unwrap();

    assert_eq!((orders.len(), digests.len()), (24, 24));
    assert!(!digests.contains(content.as_str()));
}
