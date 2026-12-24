// SPDX-License-Identifier: Apache-2.0
//! The operator's read of a space's health, `GET /v1/spaces/{space}/health`: what the machine
//! shows, with the release and the count of dropped lines the host states; `not_holder` for a
//! principal that is not the space's owner; and, like every call, nothing without the token.

use std::sync::atomic::Ordering;

use machine::Health;
use wire::{
    Health as Answered, HealthAside, HealthCourier, HealthDoor, HealthDoors, Natural, Open, Reason,
    Text,
};

use crate::routes::{a_seat, answering};
use crate::scripted::Asked;
use crate::served::{ANA, QUICK, SPACE, Served, VERSION};

/// What the plane shows of a space with one door unreached, at 80, the oldest due at 72.
fn shown() -> Health {
    let door = HealthDoor::new(Text::new("hold-3").unwrap(), Text::new("agent/run").ok());
    Health {
        at: Natural::from(80),
        waiting: None,
        doors: HealthDoors::new(vec![door], 0),
        courier: HealthCourier::new(Some(72)),
        set_aside: HealthAside::new(Vec::new(), 0),
    }
}

/// The space's owner is answered what the plane shows, with the release and the count of dropped
/// lines its host states, and the machine is asked as the call's principal.
///
/// Scenario: a server whose host states the release `0.0.0-served`, whose log has dropped three
/// lines, over a machine that shows one door unreached; its principal reads `dev`'s health with
/// `GET`.
///
/// Expected behavior:
/// - it is answered 200, as JSON, with what the plane shows, the release, three lines dropped and
///   the sentence on what callers chose;
/// - the machine was asked the space's health once, by the call's principal.
#[test]
fn the_owner_is_answered_what_the_plane_shows_with_the_release_and_the_dropped_lines() {
    let served = Served::start(answering(a_seat()).healthy(Some(shown())), QUICK);
    served.dropped.store(3, Ordering::SeqCst);

    let answer = served
        .call("GET", &format!("/v1/spaces/{SPACE}/health"), "")
        .send();

    let shown = shown();
    let expected = Answered::new(
        shown.at,
        Text::new(VERSION).unwrap(),
        shown.waiting,
        shown.doors,
        shown.courier,
        shown.set_aside,
        Natural::from(3),
    );
    assert_eq!(
        (answer.status, answer.header("content-type")),
        (200, Some("application/json")),
        "{answer:?}"
    );
    assert_eq!(
        serde_json::from_str::<Answered>(&answer.body).unwrap(),
        expected
    );
    assert_eq!(
        served.machine.asked(),
        [Asked {
            call: "health",
            principal: ANA.to_owned(),
            asserted: std::collections::BTreeMap::new(),
            value: String::new(),
        }]
    );
}

/// A principal that is not the space's owner is refused `not_holder`, as one that does not hold
/// what it reads; a call without the token is refused before the machine is asked; and the route
/// takes `GET` alone.
///
/// Scenario: a server over a machine that shows the caller nothing, as for a principal that is
/// not the owner; its principal reads `dev`'s health, then reads it with no `authorization`, then
/// sends it a `POST`.
///
/// Expected behavior:
/// - the first is answered 409 `not_holder`;
/// - the second 401 `unauthenticated`;
/// - the third 405, its `Allow` `GET`;
/// - the machine was asked once.
#[test]
fn another_principal_is_refused_not_holder_and_a_call_without_the_token_is_refused_first() {
    let served = Served::start(answering(a_seat()).healthy(None), QUICK);
    let path = format!("/v1/spaces/{SPACE}/health");

    let other = served.call("GET", &path, "").send();
    let tokenless = served
        .call("GET", &path, "")
        .without("authorization")
        .send();
    let posted = served.call("POST", &path, "").send();

    assert_eq!(
        (other.status, other.problem().refusal().reason()),
        (409, &Open::Known(Reason::NotHolder))
    );
    assert_eq!(
        (tokenless.status, tokenless.problem().refusal().reason()),
        (401, &Open::Known(Reason::Unauthenticated))
    );
    assert_eq!((posted.status, posted.header("allow")), (405, Some("GET")));
    assert_eq!(served.machine.asked().len(), 1);
}
