// SPDX-License-Identifier: Apache-2.0
//! What a task seen says of each custody it has had (`custodies`): each field where it has one, and
//! none of the list where the task has had none, or a munus older than the field wrote the line.

use munus_wire::{CustodyEnd, CustodySeen, Natural, Open, Seen, Text};

use super::SEEN_VALID;
use crate::fixtures::written_back;

/// A task's answer names each custody the task has had, with what each has and nothing for what it
/// has not, each as it was written.
///
/// Scenario: the valid examples of what is seen: one task a door took and the plane took back, which
/// a holder took again by an act and pulled; one refused, whose custody ended by a word this version
/// does not know; and the others, which name no custody.
///
/// Expected behavior:
/// - the first names both custodies, oldest first: the first handed, never shown and taken back, the
///   second shown, and not ended;
/// - the second's custody ended `a_later_end`, at 6;
/// - every other task names none.
#[test]
fn a_task_names_each_custody_it_has_had() {
    let seen: Vec<Seen> = written_back(SEEN_VALID).unwrap();
    let named: Vec<Vec<CustodySeen>> = (seen.into_iter())
        .filter_map(|seen| {
            let Seen::Task(task) = seen else { return None };
            Some(task.custodies)
        })
        .filter(|custodies| !custodies.is_empty())
        .collect();

    let held = |taken_at| CustodySeen::new(Text::new("coder/bo").unwrap(), Natural::from(taken_at));
    let mut back = held(100);
    back.handed_at = Some(Natural::from(97));
    back.ended = Some(Open::Known(CustodyEnd::TakenBack));
    back.ended_at = Some(Natural::from(86_500));
    let mut lasts = held(90_000);
    lasts.shown_at = Some(Natural::from(90_002));
    let mut later = held(5);
    later.ended = Some(serde_json::from_str(r#""a_later_end""#).unwrap());
    later.ended_at = Some(Natural::from(6));
    assert_eq!(named, [vec![back, lasts], vec![later]]);
}
