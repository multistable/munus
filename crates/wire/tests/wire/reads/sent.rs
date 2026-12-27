// SPDX-License-Identifier: Apache-2.0
//! What a seat seen says the seat sent (`sent`): its open tasks, that it sent none, or nothing at
//! all, which is not the same.

use munus_wire::{Natural, Open, Position, Seen, SentSeen, Text};

use super::SEEN_VALID;
use crate::fixtures::written_back;

/// A seat's answer that names what the seat sent, one that says it sent nothing still open, and one
/// that does not say are read apart, each as it was written.
///
/// Scenario: the valid examples of what is seen: of three seats, one names two tasks it sent, the
/// second at a position this version does not know, and two do not say what they sent; and a seat
/// whose `sent` is an empty list.
///
/// Expected behavior:
/// - of the first two seats nothing is known of what they sent;
/// - the third sent `t4` to `agent/bo`, `waiting` since 12, and `t2`, at the text
///   `a_later_position` since 30, in that order;
/// - the empty list reads as nothing sent, and is written back.
#[test]
fn what_a_seat_sent_is_named_empty_or_not_said() {
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let none = r#"{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[],"sent":[]}}"#;
    let empty: Vec<Seen> = written_back(none).unwrap();
    let sent = |seen: &[Seen]| -> Vec<Option<Vec<SentSeen>>> {
        (seen.iter())
            .filter_map(|seen| {
                if let Seen::Seat(seat) = seen {
                    Some(seat.sent.clone())
                } else {
                    None
                }
            })
            .collect()
    };

    let task = |id: &str, to: &str, position, opened_at| {
        let (id, to) = (Text::new(id).unwrap(), Text::new(to).unwrap());
        SentSeen::new(id, to, position, Natural::from(opened_at))
    };
    let later = serde_json::from_str::<Open<Position>>(r#""a_later_position""#).unwrap();
    let both = vec![
        task("t4", "agent/bo", Open::Known(Position::Waiting), 12),
        task("t2", "review/cases/case-1", later, 30),
    ];
    assert_eq!(sent(&seen), [None, None, Some(both)]);
    assert_eq!(sent(&empty), [Some(Vec::new())]);
}
