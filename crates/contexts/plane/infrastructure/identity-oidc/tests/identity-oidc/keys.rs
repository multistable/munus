// SPDX-License-Identifier: Apache-2.0
//! The reads of an issuer's keys: at its first token; again for a `kid` the keys lack, or once
//! they are old, never twice within the floor; the last keys kept while a read fails, until they
//! are an hour old; and a read that hangs, which holds up only the calls that wait for it.

use std::task::{Context, Poll, Waker};

use identity::{Check, Identity as _, Unidentified};
use munus_identity_oidc::{FLOOR, FRESH, KEPT};
use serde_json::json;

use crate::fixture::{Adapter, Fixture, PLATFORM, Signer, bearer, principal, signed};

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
/// Scenario: the platform's issuer, its token taken at the start, and again at the floor; its set
/// then answers 500; tokens issued as they are read, once the keys are old, a second later, a
/// second short of the hour, and at the hour; the set then answers again, and a token is read past
/// the floor.
///
/// Expected behavior:
/// - at the floor the token is taken, and the keys, not yet old, are not read;
/// - once old, the token is taken, the failed read tried once beside it;
/// - a second later the token is taken, and nothing is read within the floor of that read;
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
    assert_eq!(at(FLOOR), Ok(principal("pl:operator:7")));
    assert_eq!(platform.keys.reads(), 1);

    platform.keys.answer(500, String::new());
    assert_eq!(at(FRESH), Ok(principal("pl:operator:7")));
    assert_eq!(platform.keys.reads(), 2);
    assert_eq!(at(FRESH + 1), Ok(principal("pl:operator:7")));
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

/// A token whose key is held is answered at once, also once the keys are old: they are read again
/// beside it, and a read that hangs holds it up no more than one that answers; while that read is
/// in flight, no other begins.
///
/// Scenario: the platform's issuer, its token taken at the start; its set then holds each request
/// unanswered; the token is read once the keys are old, and again a floor later, while the read
/// begun beside the first still hangs; then the set answers.
///
/// Expected behavior:
/// - both are taken within a second;
/// - the keys are read once beside the first, and not beside the second.
#[test]
fn a_held_key_is_answered_at_once_while_its_keys_are_read() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let token = platform.token("operator:7");
    assert_eq!(adapter.identify(&token), Ok(principal("pl:operator:7")));

    platform.keys.hang();
    adapter.at(FRESH);
    let first = adapter.promptly(&token);
    let hanging = adapter.until(|| platform.keys.reads() == 2);
    adapter.at(FRESH + FLOOR);
    let second = adapter.promptly(&token);
    platform.keys.publish(&[platform.signer.jwk(&platform.kid)]);

    assert_eq!(first, Some(Ok(principal("pl:operator:7"))));
    assert!(hanging, "the keys were not read beside the first");
    assert_eq!(second, Some(Ok(principal("pl:operator:7"))));
    assert!(adapter.settled());
    assert_eq!(platform.keys.reads(), 2);
}

/// Calls that wait for a read at once share it: ten tokens of a key the issuer has begun to sign
/// with, asked at once while its set hangs, all wait for the one read, and are each taken once it
/// answers.
///
/// Scenario: the platform's issuer, its token taken at the start; its set then holds each request
/// unanswered; past the floor, ten tokens of a second key are asked at once; once the set has been
/// read again, it answers with both keys.
///
/// Expected behavior:
/// - while the set hangs, none of the ten is answered;
/// - the set is read once for the ten;
/// - each is taken.
#[test]
fn calls_that_wait_at_once_share_one_read() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let rotated = Signer::ec();
    let second = signed(
        &rotated,
        &json!({ "alg": "ES256", "kid": "pl-key-2" }),
        &platform.claims("operator:8"),
    );
    assert_eq!(
        adapter.identify(&platform.token("operator:7")),
        Ok(principal("pl:operator:7"))
    );

    platform.keys.hang();
    adapter.at(FLOOR);
    let calls = adapter.spawned(&vec![second; 10]);
    let hanging = adapter.until(|| platform.keys.reads() == 2);
    let waiting = calls.iter().filter(|call| !call.is_finished()).count();
    platform
        .keys
        .publish(&[platform.signer.jwk(&platform.kid), rotated.jwk("pl-key-2")]);
    let answers = adapter.answers(calls);

    assert!(hanging, "the keys were not read again");
    assert_eq!(waiting, 10);
    assert_eq!(answers, vec![Some(Ok(principal("pl:operator:8"))); 10]);
    assert!(adapter.settled());
    assert_eq!(platform.keys.reads(), 2);
}

/// A read of one issuer's keys that hangs delays no call of another: the cluster's first token,
/// whose keys must be read, is taken within a second while a call of the platform waits for its
/// set, which hangs.
///
/// Scenario: the platform's issuer, whose set holds each request unanswered, and the cluster's;
/// the platform's first token is asked, and once its set has been read, the cluster's first token.
///
/// Expected behavior:
/// - the cluster's token is taken within a second;
/// - the platform's call still waits.
#[test]
fn a_hanging_read_never_delays_another_issuer() {
    let (platform, cluster) = (Fixture::platform(), Fixture::cluster());
    let adapter = Adapter::over(&[&platform, &cluster]);
    let workload = cluster.token("system:serviceaccount:runtime:registrar");

    platform.keys.hang();
    let waiting = adapter.spawned(&[platform.token("operator:7")]);
    let hanging = adapter.until(|| platform.keys.reads() == 1);
    let taken = adapter.promptly(&workload);

    assert!(hanging, "the platform's keys were not read");
    assert_eq!(
        taken,
        Some(Ok(principal("eks:system:serviceaccount:runtime:registrar")))
    );
    assert!(waiting.iter().all(|call| !call.is_finished()));
}

/// With no runtime current, no read can begin, and a call that would wait for one is answered at
/// its first poll: the read ends as it begins, and the call, which waits for that end, is woken by
/// it, never left waiting with nothing to wake it.
///
/// Scenario: the platform's issuer, its keys never read; a call of its token is polled once, with
/// no runtime current.
///
/// Expected behavior:
/// - that poll answers it, refused unavailable for `https://platform.example/auth`;
/// - the set is not read.
#[test]
fn with_no_runtime_a_call_that_would_wait_is_answered_at_its_first_poll() {
    let platform = Fixture::platform();
    let adapter = Adapter::over(&[&platform]);
    let presented = bearer(&platform.token("operator:7"));

    let mut call = adapter.oidc.identify(&presented);
    let polled = call.as_mut().poll(&mut Context::from_waker(Waker::noop()));

    assert_eq!(
        polled,
        Poll::Ready(Err(Unidentified::Unavailable(PLATFORM.to_owned())))
    );
    assert_eq!(platform.keys.reads(), 0);
}
