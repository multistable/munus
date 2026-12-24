// SPDX-License-Identifier: Apache-2.0
//! What a collector of the operator's metrics is given of a space, through the machine: the
//! space's health as the operator's own read of it computes it, each list cut to none and its
//! count whole, and the refusals the store counted, by the name of each reason; nothing for any
//! other principal; and no count of a code the wire's registry does not word.

use kernel::shape::ledger::{Id, Name};
use kernel::shape::machine::{Refusal, Values};
use kernel::shape::parties::Author;
use munus_machine::{Health, Metrics};
use store::Beside as _;
use wire::{Natural, Text};

use super::spoken;
use crate::courier::doors::{declared, register, registered};
use crate::space::{World, answered, lines, principal, space};

/// A world with the role `agent` matched by prefix, ana at `agent/ana`, and the runtime registered
/// at `agent/run` with its door open, its wait 2 seconds; and the runtime's registration.
fn opened(place: &str) -> (World, Id) {
    let mut world = World::new(place, lines());
    world.act("owner", None, declared()).unwrap();
    registered(world.act("ana", None, register("ana")));
    let registration = registered(world.act("runtime", None, register("run")));
    super::health::open(&world, "runtime", &registration);
    (world, registration)
}

/// What a collector is given as `who` at the world's time; none where it is given nothing.
fn metrics(world: &World, who: &str) -> Option<Metrics> {
    answered(world.machine.metrics(&Text::new(who).unwrap())).unwrap()
}

/// The space's health as `who` reads it at the world's time.
fn health(world: &World, who: &str) -> Option<Health> {
    answered(world.machine.health(&Text::new(who).unwrap())).unwrap()
}

/// Ana's act `id`, a send as `agent/ana` to `to`, which says `work`, by `deadline` where one is
/// given.
fn send(id: &str, to: &str, deadline: Option<u64>) -> String {
    let by = deadline.map_or_else(String::new, |at| format!(r#",["deadline","{at}"]"#));
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["{to}"{by}],"content":"work"}}"#
    )
}

/// The owner is given the space's health as its own read of it computes it, each list cut to none
/// and its count whole, and the refusals the store counted, by the name of each reason, through
/// the tests' store, which hands its read of the counts on.
///
/// Scenario: the runtime's door open at `agent/run`, its wait 2 seconds. Ana sends `agent/run/k0`
/// a message at 0, by 200; the courier rings it at 10, and its hand runs out unanswered at 13, so
/// the door reads `unreached` and the key's next attempt falls due at 72. Ana sends twice to a
/// role nobody declared, and once again under the id of her first send with other words. The owner
/// is given the metrics at 80, then reads the space's health (§8.3, §12).
///
/// Expected behavior:
/// - the health given is the health read, but for the list of doors, cut to none and its count 1;
/// - the task waiting was opened at 0, its deadline 200, and what waits for the courier fell due at
///   72;
/// - the refusals are `id_conflict` 1 and `undeclared` 2, in the order of their names.
#[test]
fn the_owner_is_given_the_health_read_cut_to_counts_and_the_refusals_by_reason() {
    let (world, _) = opened("metrics-owner");
    spoken(&world, "ana", &send("a1", "agent/run/k0", Some(200))).unwrap();
    world.at(10);
    assert_eq!(world.react().unwrap().bells().len(), 1);
    world.at(13);
    world.react().unwrap();
    for (id, to) in [
        ("a2", "nobody/x"),
        ("a3", "nobody/y"),
        ("a1", "agent/run/k9"),
    ] {
        spoken(&world, "ana", &send(id, to, None)).unwrap();
    }
    world.at(80);

    let given = metrics(&world, "owner").unwrap();
    let read = health(&world, "owner").unwrap();

    let mut cut = read.clone();
    cut.doors.unreached.clear();
    cut.doors.more = Natural::from(1);
    assert_eq!(given.health, cut);
    let waiting = given.health.waiting.unwrap();
    assert_eq!(
        (
            waiting.opened_at,
            waiting.deadline,
            given.health.courier.oldest_due
        ),
        (
            Some(Natural::from(0)),
            Some(Natural::from(200)),
            Some(Natural::from(72))
        )
    );
    assert_eq!(
        given.refusals,
        Some(vec![("id_conflict", 1), ("undeclared", 2)])
    );
}

/// A principal that is not the space's owner is given nothing, as an agent at work or as the
/// runtime whose door has stopped answering, and nothing of the store's counts is read for it.
///
/// Scenario: the world of the test above at 80, ana's refusal counted; ana and the runtime are
/// each given the metrics; then the owner is (§8.3, §12).
///
/// Expected behavior:
/// - each is given nothing, and the store's counts of refusals were read for neither;
/// - for the owner they are read once.
#[test]
fn a_principal_that_is_not_the_owner_is_given_nothing() {
    let (world, _) = opened("metrics-not-owner");
    spoken(&world, "ana", &send("a2", "nobody/x", None)).unwrap();
    world.at(80);

    let given = [metrics(&world, "ana"), metrics(&world, "runtime")];
    let read = world.machine.store().refusals_read();
    metrics(&world, "owner").unwrap();

    assert_eq!(given, [None, None]);
    assert_eq!((read, world.machine.store().refusals_read()), (0, 1));
}

/// A code the wire's registry does not word, as a release before this one may have counted, is
/// given no count and fails nothing; the worded code beside it is given.
///
/// Scenario: the store counts `withdrawn`, a code the registry does not hold, once and `burst`
/// once, each of the space; the owner is given the metrics.
///
/// Expected behavior:
/// - the refusals are `burst` 1 alone.
#[test]
fn a_code_the_registry_does_not_word_is_given_no_count_and_fails_nothing() {
    let world = World::new("metrics-unworded", lines());
    let store = world.store();
    let owner = Author::Owner(principal("owner"));
    for code in ["withdrawn", "burst"] {
        let refusal = Refusal {
            code: Name(code.to_owned()),
            rule: None,
            values: Values::None,
        };
        answered(store.count(&space(), &refusal, &owner)).unwrap();
    }

    let given = metrics(&world, "owner").unwrap();

    assert_eq!(given.refusals, Some(vec![("burst", 1)]));
}
