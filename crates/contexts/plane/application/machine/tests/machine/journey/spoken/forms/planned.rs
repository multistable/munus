// SPDX-License-Identifier: Apache-2.0
//! A plan as a `send` states it (§5): `["plan", true]` reads as the kernel's plan of the send, to
//! one seat or to a list, and `["expires", "<time>"]` beside it as when it expires, an instant of
//! the ledger's time, apart from its deadline; a plan that asks for a wake stops as not built, as
//! the kernel stops it, and writes nothing. An `apply` states its plan's digest as `["plan",
//! "<digest>"]` alone, and reads as the kernel's apply of that digest.

use kernel::acts::Stated;
use kernel::saying::parent::Said as Turned;
use kernel::saying::send::Addressed;
use kernel::shape::ledger::{Digest, Time};
use munus_machine::{Acted, Failed};

use super::listed::{by_bo, sent};
use crate::journey::spoken::spoken;
use crate::space::{World, agent, declare, lines, register};

/// `stated`, a send, made a plan that expires at `expires`, where it states one.
fn planned(mut stated: Stated, expires: Option<u64>) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.plan = true;
        send.expires = expires.map(Time);
    }
    stated
}

/// A plan reads as the kernel's plan of its send, to a list or to one seat, with the expiry it
/// states, apart from its deadline.
///
/// Scenario: bo's plans of `hi`, each made as `{"seat":"agent/bo"}`: to the list `agent/cy`,
/// `agent/ana`, expiring at `3600`, under `turn: none`; and to `agent/ana` alone, with the
/// deadline `90` and no expiry (§5).
///
/// Expected behavior:
/// - the first is read as the kernel's send to the selection of `agent/cy` then `agent/ana`, a
///   plan, expiring at 3600, under `turn: none`, with no deadline;
/// - the second as the kernel's send to `agent/ana`, a plan, with the deadline 90 and no expiry;
/// - each under its line's id and digest.
#[test]
fn a_plan_reads_as_the_kernel_s_plan_of_its_send_with_the_expiry_it_states() {
    let listed = r#"{"id":"p1","act":"send","as":{"seat":"agent/bo"},"declared":[["agent/cy","agent/ana"],["expires","3600"],["plan",true],["turn","none"]],"content":"hi"}"#;
    let alone = r#"{"id":"p2","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["deadline","90"],["plan",true]],"content":"hi"}"#;
    let both = Addressed::Selection(vec![agent("cy"), agent("ana")]);
    let ana = Addressed::Seat(agent("ana"));

    let (read, expected): (Vec<_>, Vec<_>) = [
        by_bo(
            listed,
            planned(sent(both, listed, None, Some(Turned::None)), Some(3600)),
        ),
        by_bo(alone, planned(sent(ana, alone, Some(90), None), None)),
    ]
    .into_iter()
    .unzip();

    assert_eq!(read, expected);
}

/// A plan that asks for a wake stops as not built, in the kernel's words, and writes nothing.
///
/// Scenario: a space where bo and ana are registered; bo plans `hi` to `agent/ana`, asking for a
/// wake (§5; §8.4, rule 7).
///
/// Expected behavior:
/// - it stops as not built: a plan that asks for a wake;
/// - the ledger holds what it held before.
#[test]
fn a_plan_that_asks_for_a_wake_stops_as_not_built_and_writes_nothing() {
    let mut world = World::new("planned-wake", lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        world.act(who, None, stated).unwrap();
    }
    let line = r#"{"id":"p3","act":"send","as":{"seat":"agent/bo"},"declared":["agent/ana",["plan",true]],"content":"hi","wake":true}"#;
    let before = world.ledger();

    let came: Result<Acted, Failed> = spoken(&world, "bo", line);

    assert_eq!(
        came,
        Err(Failed::NotBuilt(
            "a plan that asks for a wake (§8.4, rule 7)".to_owned()
        ))
    );
    assert_eq!(world.ledger(), before);
}

/// An apply reads as the kernel's apply of the digest it states.
///
/// Scenario: bo's apply of a plan's digest, made as `{"seat":"agent/bo"}`, stating the pair `plan`
/// alone and carrying no content (§5).
///
/// Expected behavior:
/// - it is read as the kernel's `apply` of that digest, as a text, under the line's id and digest.
#[test]
fn an_apply_reads_as_the_kernel_s_apply_of_the_digest_it_states() {
    let digest = format!("sha256:{}", "c".repeat(64));
    let line = format!(
        r#"{{"id":"y1","act":"apply","as":{{"seat":"agent/bo"}},"declared":[["plan","{digest}"]]}}"#
    );

    let (read, expected) = by_bo(&line, Stated::Apply(Digest(digest.clone())));

    assert_eq!(read, expected);
}
