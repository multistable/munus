// SPDX-License-Identifier: Apache-2.0
//! The examples that `munus read` states, each run as it is written against a running munus: a
//! plane that a test scripts answers a read that no server does.

use serde_json::Value;

use super::planned::{ran, seated};
use super::{Place, served};

/// Each example that `munus describe read --full` prints is a line that a running munus answers.
///
/// Scenario: a running munus, where the principal that owns the space starts a session: the one
/// session whose reads the plane answers both as its seat and with `--as owner`, which anyone
/// else's is told nothing for; and each example, run there as it is written.
///
/// Expected behavior:
/// - the leaf states an example;
/// - each prints a result, and none a refusal.
#[test]
fn each_example_of_read_is_answered_by_a_running_munus() {
    let place = Place::made("stated");
    let (_running, _) = seated(&place, &["owner"], served(&place));
    let described = ran(&place, "owner", &["describe", "read", "--full"]);
    let examples: Vec<&str> = (described["result"]["leaf"]["examples"].as_array())
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();

    let refused: Vec<(&str, Value)> = (examples.iter())
        .map(|example| {
            let words: Vec<&str> = example.split(' ').skip(1).collect();
            (*example, ran(&place, "owner", &words))
        })
        .filter(|(_, line)| line["ok"] != true)
        .collect();

    assert!(!examples.is_empty(), "{described}");
    assert_eq!(refused, Vec::new());
}
