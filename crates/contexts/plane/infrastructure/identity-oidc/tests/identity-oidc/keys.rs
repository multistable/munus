// SPDX-License-Identifier: Apache-2.0
//! The reads of an issuer's keys: at its first token; again for a `kid` the keys lack, or once
//! they are old, never twice within the floor; and the last keys kept while a read fails, until
//! they are an hour old.

use identity::{Check, Unidentified};
use munus_identity_oidc::{FLOOR, FRESH, KEPT};
use serde_json::json;

use crate::fixture::{Adapter, Fixture, PLATFORM, Signer, principal, signed};

/// A token naming a `kid` the keys lack reads the set again at most once within the floor, which
/// counts from the last read tried, so that tokens naming keys at random cost one read a minute
/// and no more.
///
/// Scenario: the platform's issuer, its token taken at the start; then tokens naming an unknown
/// `kid` a second on, at the floor, a second past it, and a second short of twice the floor; then
/// one at twice the floor.
///
/// Expected behavior:
/// - the first token reads the set once;
/// - the unknown `kid` a second on reads nothing, within the floor of that read;
/// - at the floor it reads the set once more; a second past it and a second short of twice the
///   floor, nothing;
/// - at twice the floor it reads it again;
/// - each token of the unknown `kid` is refused `key`.
#[test]
fn an_unknown_kid_reads_the_keys_again_once_within_the_floor() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let unknown = signed(
        &platform.signer,
        &json!({ "alg": "ES256", "kid": "unknown" }),
        &platform.claims("operator:7"),
    );
    let mut reads = Vec::new();

    assert_eq!(
        adapter.identify(&platform.token("operator:7")),
        Ok(principal("pl:operator:7"))
    );
    reads.push(platform.keys.reads());
    for seconds in [1, FLOOR, FLOOR + 1, 2 * FLOOR - 1, 2 * FLOOR] {
        adapter.at(seconds);
        assert_eq!(
            adapter.identify(&unknown),
            Err(Unidentified::Refused(Check::Key))
        );
        reads.push(platform.keys.reads());
    }

    assert_eq!(reads, [1, 1, 2, 2, 2, 3]);
}

/// A key the issuer begins to sign with is found by reading the set again, and keys are read again
/// once they are old.
///
/// Scenario: the platform's issuer, its token taken; it then publishes a second key beside the
/// first, and a token signed by it is read past the floor; then a token of the first key read once
/// the keys are old.
///
/// Expected behavior:
/// - the second key's token is taken, after one more read;
/// - once the keys are old, the next token reads them once more.
#[test]
fn a_new_key_is_found_and_old_keys_are_read_again() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let rotated = Signer::ec();
    platform
        .keys
        .publish(&[platform.signer.jwk(&platform.kid), rotated.jwk("pl-key-2")]);
    assert_eq!(
        adapter.identify(&platform.token("operator:7")),
        Ok(principal("pl:operator:7"))
    );

    let second = signed(
        &rotated,
        &json!({ "alg": "ES256", "kid": "pl-key-2" }),
        &platform.claims("operator:8"),
    );
    platform.keys.publish(&[platform.signer.jwk(&platform.kid)]);
    adapter.at(1);
    assert_eq!(adapter.identify(&second), Ok(principal("pl:operator:8")));
    assert_eq!(platform.keys.reads(), 1);

    let third = Signer::ec();
    platform.keys.publish(&[third.jwk("pl-key-3")]);
    let newest = signed(
        &third,
        &json!({ "alg": "ES256", "kid": "pl-key-3" }),
        &platform.claims("operator:9"),
    );
    adapter.at(FLOOR + 1);
    assert_eq!(adapter.identify(&newest), Ok(principal("pl:operator:9")));
    assert_eq!(platform.keys.reads(), 2);
    adapter.at(FLOOR + 1 + FRESH);
    assert_eq!(adapter.identify(&newest), Ok(principal("pl:operator:9")));
    assert_eq!(platform.keys.reads(), 3);
}

/// While the keys cannot be read, the last keys read are used until they are an hour old; then a
/// token of the issuer is refused as unavailable, naming the issuer; and taken again once the keys
/// can be read.
///
/// Scenario: the platform's issuer, its token taken at the start; its set then answers 500; tokens
/// issued as they are read, once the keys are old, a second short of the hour, and at the hour;
/// the set then answers again, and a token is read past the floor.
///
/// Expected behavior:
/// - once old, the token is taken, the failed read tried once;
/// - a second short of the hour it is taken;
/// - at the hour it is refused unavailable for `https://platform.example/auth`;
/// - once the set answers, past the floor, it is taken.
#[test]
fn keys_that_cannot_be_read_are_kept_for_an_hour_then_refused() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let at = |seconds: u64| {
        adapter.at(seconds);
        adapter.identify(&platform.token_at("operator:7", seconds))
    };
    assert_eq!(at(0), Ok(principal("pl:operator:7")));

    platform.keys.answer(500, String::new());
    assert_eq!(at(FRESH), Ok(principal("pl:operator:7")));
    assert_eq!(platform.keys.reads(), 2);
    assert_eq!(at(KEPT - 1), Ok(principal("pl:operator:7")));
    assert_eq!(
        at(KEPT),
        Err(Unidentified::Unavailable(PLATFORM.to_owned()))
    );

    platform.keys.publish(&[platform.signer.jwk(&platform.kid)]);
    assert_eq!(at(KEPT + FLOOR), Ok(principal("pl:operator:7")));
}

/// An issuer whose keys were never read is unavailable at once, and asked again only past the
/// floor; a set that redirects, answers past its cap, or is no key set is not read.
///
/// Scenario: the platform's issuer whose set answers 500, read twice at the start and once past the
/// floor; then answering 302 to elsewhere, then 200 with 70 KiB, then 200 with a list, each past
/// the floor.
///
/// Expected behavior:
/// - each is refused unavailable for `https://platform.example/auth`;
/// - the set is read once at the start, then once at each step past the floor.
#[test]
fn an_issuer_whose_keys_cannot_be_read_is_unavailable() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let unavailable = Err(Unidentified::Unavailable(PLATFORM.to_owned()));
    let token = platform.token("operator:7");

    platform.keys.answer(500, String::new());
    assert_eq!(adapter.identify(&token), unavailable);
    assert_eq!(adapter.identify(&token), unavailable);
    assert_eq!(platform.keys.reads(), 1);
    let padding = "x".repeat(70 * 1_024);
    let answers = [
        (500, String::new()),
        (302, String::new()),
        (
            200,
            json!({ "keys": [platform.signer.jwk(&platform.kid)], "padding": padding }).to_string(),
        ),
        (200, "[]".to_owned()),
    ];
    for (step, (status, body)) in (1..).zip(answers) {
        platform.keys.answer(status, body);
        adapter.at(step * FLOOR);
        assert_eq!(adapter.identify(&token), unavailable, "{status}");
    }
    assert_eq!(platform.keys.reads(), 5);
}
