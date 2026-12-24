// SPDX-License-Identifier: Apache-2.0
//! What `doctor`'s result says of its checks: each closed list takes the words its type writes.

use super::checks::{Acts, Id, State};
use crate::describe::told::tests::constants;

/// Each closed list `doctor`'s result holds, each member with its text, takes the words its type
/// writes, in the type's order.
///
/// Scenario: a check's `id`, its `state` and whose move mends it, `acts`, by their pointers in
/// `doctor`'s result; and the words the result writes for every check of `Id::ALL`, for each
/// state, `ok`, a failure and an unread check, and for each move, the operator's and a
/// registrant's.
///
/// Expected behavior:
/// - each list's constants are those words, in that order, each with a text.
#[test]
fn each_list_of_the_checks_takes_the_words_its_type_writes() {
    let check = "/properties/doctor/properties/checks/items/properties";
    let ids: Vec<&str> = Id::ALL.iter().map(|id| id.name()).collect();
    let states = [
        State::Ok,
        State::operator("wrong".to_owned(), "mend"),
        State::Unread("waits on `server`".to_owned()),
    ];
    let states: Vec<&str> = states.iter().map(|state| state.told().0).collect();
    let registrant = Acts::Registrant {
        registration: "hold-1".to_owned(),
        seat: None,
    };
    let acts = [Acts::Operator, registrant];
    let acts: Vec<&str> = acts.iter().map(|acts| acts.told().0).collect();

    for (key, words) in [("id", ids), ("state", states), ("acts", acts)] {
        assert_eq!(
            constants("doctor", &format!("{check}/{key}")),
            words,
            "`{key}`"
        );
    }
}
