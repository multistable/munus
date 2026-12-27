// SPDX-License-Identifier: Apache-2.0
//! What a read of a seat costs the store, by the rows it gives: by what waits there, and never by
//! its square; and what an act made as a seat costs it, whatever waits there.

use serde_json::json;

use super::held::sent;
use super::paged::paged;
use crate::journey::spoken::who;
use crate::showing::landed;
use crate::space::{World, agent, answered, send, take};

/// The rows bo's `read` is given at a seat of its own space where `count` tasks wait.
fn given(name: &str, count: usize, read: impl Fn(&mut World)) -> usize {
    let mut world = sent(&format!("{name}-{count}"), count);
    let before = world.machine.store().rows();
    read(&mut world);
    world.machine.store().rows() - before
}

/// A read of a seat, whole or a page, and a wait on it each cost by what waits there: as many rows
/// for each task more, however many wait already.
///
/// Scenario: ana sent bo 10 tasks, in another space 20, and in a third 40; in each, bo reads his
/// seat, whole and with `first` 5, and waits on it, counting the rows the store gives.
///
/// Expected behavior:
/// - each gives, from 20 to 40, at most twice the rows more that it gives from 10 to 20.
#[test]
fn a_read_of_a_seat_and_a_wait_on_it_cost_by_what_waits_there() {
    let whole = |world: &mut World| drop(paged(world, "seat", &json!({})).unwrap());
    let page = |world: &mut World| drop(paged(world, "seat", &json!({ "first": 5 })).unwrap());
    let wait = |world: &mut World| {
        let line = r#"{"as":{"seat":"agent/bo"},"of":{"seat":"agent/bo"}}"#;
        let read = serde_json::from_str(line).unwrap();
        answered(world.machine.waited(&who("bo"), &read, Some(0))).unwrap();
    };
    let costs = [
        ("whole", [10, 20, 40].map(|n| given("whole", n, whole))),
        ("page", [10, 20, 40].map(|n| given("page", n, page))),
        ("wait", [10, 20, 40].map(|n| given("wait", n, wait))),
    ];

    for (name, [ten, twenty, forty]) in costs {
        assert!(
            forty - twenty <= 2 * (twenty - ten),
            "{name}: {ten}, {twenty} and {forty} rows"
        );
    }
}

/// An act made as a seat costs the same whatever waits there: who acts is found by the holds over
/// the seat, and none of the tasks that wait at it is read.
///
/// Scenario: ana sent bo 5 tasks, and in another space 50; in each, bo takes `task-1`, and in two
/// more sends ana a message, counting the rows the store gives.
///
/// Expected behavior:
/// - the take gives as many rows with 50 waiting as with 5, and so does the send.
#[test]
fn an_act_made_as_a_seat_costs_the_same_whatever_waits_there() {
    let takes = |world: &mut World| {
        landed(world.act("bo", Some(agent("bo")), take("task-1")));
    };
    let sends = |world: &mut World| {
        landed(world.act("bo", Some(agent("bo")), send(agent("ana"), "done")));
    };

    let took = [5, 50].map(|count| given("takes", count, takes));
    let said = [5, 50].map(|count| given("sends", count, sends));

    assert_eq!((took[0], said[0]), (took[1], said[1]));
}
