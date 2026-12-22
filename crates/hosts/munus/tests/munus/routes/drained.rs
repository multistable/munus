// SPDX-License-Identifier: Apache-2.0
//! A call whose body is past the bound, refused, is decided through the client every time: the
//! server reads its body off before it answers, so the client reads the refusal and never a reset
//! it would have to call unsure.

use api_http::Bounds;
use client::{Class, Client, Failure};
use wire::{Act, Receipt, Text};

use super::served::{World, act, dev};

/// How many times each call is made.
const TIMES: usize = 20;

/// The bounds of the server: a body of 512 KiB, past what the loopback's buffers hold, so that a
/// body left unread is still being sent when the server closes.
const BOUNDS: Bounds = Bounds {
    body: 524_288,
    ..Bounds::STANDARD
};

/// Ana's send to `agent/bo`, under `id`, whose content is past the bound on a body of 512 KiB and
/// within twice it.
fn over(id: &str) -> Act {
    let said = "a".repeat(600_000);
    act(&format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo"],"content":"{said}"}}"#
    ))
}

/// The status each of `outcomes` was refused with where it was decided, and how many were left
/// unsure or answered otherwise.
fn tallied(outcomes: &[Result<Receipt, Failure>]) -> (Vec<u16>, usize) {
    let mut decided = Vec::new();
    let mut otherwise = 0;
    for outcome in outcomes {
        match outcome {
            Err(failure) if failure.retry().is_none() => match failure.class() {
                Class::Refused(problem) => decided.push(problem.status()),
                Class::Unauthenticated => decided.push(401),
                Class::Transport(_) | Class::NotTheShape { .. } | Class::Withheld(_) => {
                    otherwise += 1;
                }
                // A class a later client adds fails the test, which does not know it.
                _ => panic!(
                    "the client failed with a class this test does not know: {:?}",
                    failure.class()
                ),
            },
            _ => otherwise += 1,
        }
    }
    (decided, otherwise)
}

/// The same act sent `TIMES` times through `client` to `space`, each a call of its own.
fn made(client: &Client, space: &Text, act: &Act) -> Vec<Result<Receipt, Failure>> {
    (0..TIMES).map(|_| client.act(space, act)).collect()
}

/// An act whose body is past the bound is refused 413 and decided, every time it is made.
///
/// Scenario: a space served over HTTP, whose bound on a body is 512 KiB; ana's client sends a send
/// whose content is 600,000 bytes twenty times, each a call of its own.
///
/// Expected behavior:
/// - each of the twenty is refused 413, decided, with no retry handed back: none is unsure.
#[test]
fn an_act_past_the_bound_is_refused_413_and_decided_every_time() {
    let world = World::bounded("routes-over", &["ana", "bo"], BOUNDS);

    let outcomes = made(&world.client("ana"), &dev(), &over("o1"));

    assert_eq!(tallied(&outcomes), (vec![413; TIMES], 0));
}

/// A call past the bound that lacks the token is refused and decided, every time it is made.
///
/// Scenario: a space served over HTTP, whose bound on a body is 512 KiB; a client with another
/// token sends the act whose content is 600,000 bytes twenty times.
///
/// Expected behavior:
/// - each of the twenty fails unauthenticated, decided, with no retry handed back: none is
///   unsure.
#[test]
fn a_call_past_the_bound_that_lacks_the_token_is_decided_every_time() {
    let world = World::bounded("routes-over-token", &["ana", "bo"], BOUNDS);
    let stranger = Client::new(
        world.address,
        "dev_ffffffffffffffffffffffffffffffff",
        &Text::new("ana").unwrap(),
    )
    .unwrap();

    let outcomes = made(&stranger, &dev(), &over("o2"));

    assert_eq!(tallied(&outcomes), (vec![401; TIMES], 0));
}

/// A call past the bound to a space not served is refused 404 and decided, every time it is made.
///
/// Scenario: a space served over HTTP, whose bound on a body is 512 KiB; ana's client sends the act
/// whose content is 600,000 bytes twenty times to a space not served.
///
/// Expected behavior:
/// - each of the twenty is refused 404, decided, with no retry handed back: none is unsure.
#[test]
fn a_call_past_the_bound_to_a_space_not_served_is_decided_every_time() {
    let world = World::bounded("routes-over-space", &["ana", "bo"], BOUNDS);

    let outcomes = made(
        &world.client("ana"),
        &Text::new("elsewhere").unwrap(),
        &over("o3"),
    );

    assert_eq!(tallied(&outcomes), (vec![404; TIMES], 0));
}
