// SPDX-License-Identifier: Apache-2.0
//! What a `rule` leaves of a role where it does not state it, through the built program against a
//! running munus: how the role's seats match is kept as the role has it, and no role has a lease,
//! whether a `rule` states `none` or nothing (§3.2, §3.3).

use serde_json::Value;

use super::{Place, leaf, rule_of, served_with};
use crate::serve::held::moved;

/// Ten years, in seconds.
const YEARS: u64 = 315_360_000;

/// Rules `role` at the server on `port` with `more` and no other option, which must land.
fn again(place: &Place, port: &str, role: &str, more: &[&str]) {
    let words = [&["rule", role, "--data", "data", "--port", port], more].concat();
    let ruled = leaf(place, "setup", &words);
    assert_eq!(ruled["ok"], true, "{ruled}");
}

/// Starts a session of `role` at `key`, and returns what `register` prints.
fn starts(place: &Place, port: &str, role: &str, key: &str) -> Value {
    let words = ["register", "--role", role, "--data", "data", "--port", port];
    leaf(place, key, &words)
}

/// A role ruled again with no `--match` keeps the match it has; one first ruled with none is
/// matched exactly.
///
/// Scenario: a running munus; `runner` ruled with `--match prefix` and `exact` with no `--match`,
/// each `--eligible any --scope key`, and each ruled again with `--scope key` alone; then, of each,
/// a session at the key `x` and one at `x/y`.
///
/// Expected behavior:
/// - both of `exact`'s start;
/// - of `runner`'s the first starts, and the second is refused `full`, its seat covered.
#[test]
fn a_role_ruled_again_with_no_match_keeps_the_one_it_has() {
    let place = Place::made("ruled-match");
    let (_running, port) = served_with(&place, 0, &[]);
    let port = port.to_string();
    let prefix = leaf(
        &place,
        "setup",
        &rule_of(&port, &["runner", "--match", "prefix"]),
    );
    let exact = leaf(&place, "setup", &rule_of(&port, &["exact"]));
    assert_eq!((&prefix["ok"], &exact["ok"]), (&true.into(), &true.into()));
    for role in ["runner", "exact"] {
        again(&place, &port, role, &["--scope", "key"]);
    }

    for (role, second) in [("exact", None), ("runner", Some("full"))] {
        let over = starts(&place, &port, role, &format!("{role}-x"));
        let under = starts(&place, &port, role, &format!("{role}-x/y"));
        assert_eq!(over["ok"], true, "{over}");
        assert_eq!(under["error"]["reason"].as_str(), second, "{under}");
    }
}

/// No role has a lease: one ruled with `--lease none`, one ruled with no `--lease`, and each ruled
/// again the other way, keep a session's hold live however long it is silent.
///
/// Scenario: a running munus on the held clock; `stated` ruled with `--lease none` and `silent`
/// with no `--lease`; then `stated` ruled again with no `--lease`, and `silent` with `--lease
/// none`; a session of each starts, and the clock is moved ten years on.
///
/// Expected behavior:
/// - each session's hold is live.
#[test]
fn a_role_ruled_with_no_lease_has_none_at_first_and_later() {
    let place = Place::made("ruled-lease");
    let (running, port) = served_with(&place, 0, &["--clock", "held"]);
    let port = port.to_string();
    let stated = leaf(
        &place,
        "setup",
        &rule_of(&port, &["stated", "--lease", "none"]),
    );
    let silent = leaf(&place, "setup", &rule_of(&port, &["silent"]));
    assert_eq!((&stated["ok"], &silent["ok"]), (&true.into(), &true.into()));
    again(&place, &port, "stated", &["--match", "exact"]);
    again(&place, &port, "silent", &["--lease", "none"]);

    let holds = ["stated", "silent"].map(|role| {
        let registered = starts(&place, &port, role, role);
        let hold = registered["result"]["register"]["hold"].as_str();
        (role, hold.unwrap_or_default().to_owned())
    });
    let (_, now) = moved(&running, 0);
    let (status, _) = moved(&running, now.unwrap() + YEARS);

    assert_eq!(status, 200);
    for (role, hold) in holds {
        let read = leaf(&place, role, &["read", "hold", &hold]);
        assert_eq!(read["result"]["hold"]["live"], true, "{role}: {read}");
    }
}
