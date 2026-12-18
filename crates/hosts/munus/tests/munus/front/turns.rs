// SPDX-License-Identifier: Apache-2.0
//! Each task at the agent has a turn of its own at munus: with several open, each question, each
//! last word and each answer is its own task's, said once; and a turn ends with its task, whoever
//! made the task's end, or took it from the front.

use std::cell::Cell;
use std::time::Duration;

use serde_json::{Value, json};

use super::agent::{Agent, Ids};
use super::place::{CARRIED, Place, eventually, on_both};
use super::proxy::Proxy;
use crate::serve::running::{act, dev};

/// Whether the seat comes to have no turn open: munus then takes a send of `bo`'s to `agent/cy`
/// that says nothing of its turn, and refuses it while one is. Asked once the front, behind
/// `proxy`, has asked munus to end a turn, until munus has.
fn no_turn_open(place: &Place, proxy: &Proxy) -> bool {
    let line = json!({ "id": "turnless", "act": "send", "as": { "seat": "agent/bo" }, "declared": ["agent/cy"], "content": "by hand" });
    let send = act(&line.to_string());
    eventually(CARRIED, || !proxy.ids("attend").is_empty())
        && eventually(Duration::from_secs(2), || {
            (place.running.client("bo")).act(&dev(), &send).is_ok()
        })
}

/// Tasks at the agent together are each settled as if alone: with another at work beside them, one's
/// question and its answer, and one's last word, reach the sender once each, and nothing is asked
/// of the agent again.
///
/// Scenario: over each binding, the front taking as many tasks as it does where nothing says; ana
/// sends `slow`, which stays at work at the agent; then `ask`, whose question reaches her, and
/// `break`, which the agent fails with words; she replies `warm` to the question.
///
/// Expected behavior:
/// - `break` ends refused `failed` with the agent's word alone, and `ask` answered after its
///   question and her reply;
/// - `slow` reads `working` still after both;
/// - the agent was sent four messages, one for each of hers.
#[test]
fn tasks_at_the_agent_together_are_each_settled_once() {
    on_both("together", |place, agent| {
        let front = place.front(agent, &[]);
        front.ready();
        let slow = place.send("ana", "a1", &json!("slow"), &[]);
        let working = place.reads("ana", &slow, "working");

        let ask = place.send("ana", "a2", &json!("ask"), &[]);
        let fails = place.send("ana", "a3", &json!("break"), &[]);
        let asked = place.reads("ana", &ask, "input_required");
        let (how, _, _) = place.refused("ana", &fails);
        place.send(
            "ana",
            "a4",
            &json!("warm"),
            &[json!(["about", ["task", ask]])],
        );
        let (_, replied) = place.ended("ana", &ask);
        let still = place.task("ana", &slow);

        let written = front.written();
        assert!(working && asked, "{written}");
        assert_eq!(how, "refused failed", "{written}");
        assert_eq!(still["position"], "working", "{still} {written}");
        assert_eq!(replied, Some(json!("done: ask warm")), "{written}");
        let joined: Vec<Vec<Value>> = ([&ask, &fails].iter())
            .map(|task| place.joined("ana", task))
            .collect();
        let said = [
            vec![json!("which tone?"), json!("warm"), json!("done: ask warm")],
            vec![json!("it broke")],
        ];
        assert_eq!(joined, said, "{written}");
        assert_eq!(agent.sends().len(), 4, "{written}");
    });
}

/// A task that ends at munus ends its turn too, though the front made no end of it: the seat is
/// left with no turn open, and the next task's question is put.
///
/// Scenario: over each binding, ana sends `slow`; once it reads `working` she cancels it; once the
/// front has ended a turn, `bo` sends cy a message by hand that says nothing of its turn, which
/// munus takes only where no turn is open; ana sends `ask`.
///
/// Expected behavior:
/// - bo's message is taken;
/// - the question reaches ana once, and the agent was sent one message for each task.
#[test]
fn a_task_canceled_at_munus_leaves_no_turn_open() {
    on_both("canceled-turn", |place, agent| {
        let proxy = Proxy::passing(place.running.address().port());
        let front = place.front_at(agent, &[], proxy.port.to_string());
        front.ready();
        let gone = place.send("ana", "b1", &json!("slow"), &[]);
        let working = place.reads("ana", &gone, "working");

        place.acted("ana", ("cancel", "b2"), &json!(["task", gone]));
        let ended = no_turn_open(place, &proxy);
        let ask = place.send("ana", "b3", &json!("ask"), &[]);
        let asked = place.reads("ana", &ask, "input_required");

        let written = front.written();
        assert!(working && asked && ended, "{written}");
        assert_eq!(place.joined("ana", &ask), ["which tone?"], "{written}");
        assert_eq!(agent.sends().len(), 2, "{written}");
    });
}

/// A task munus takes from the front ends its turn as well: set aside, it waits for nobody here.
///
/// Scenario: ana sends `slow`; each time it reads `working`, `bo` releases it by hand and the
/// front takes it again, until munus sets it aside, as it does at the twelfth release; once the
/// front has ended a turn, `bo` sends cy a message by hand that says nothing of its turn.
///
/// Expected behavior:
/// - the task reads `set_aside`, and bo's message is taken;
/// - the log says once that munus no longer holds it for the front: no take of the task while its
///   carry went on has it carried again once the carry stops;
/// - the agent was sent one message.
#[test]
fn a_task_munus_set_aside_leaves_no_turn_open() {
    let place = Place::made("aside-turn");
    let agent = Agent::start(Ids::Forgotten);
    let proxy = Proxy::passing(place.running.address().port());
    let front = place.front_at(&agent, &[], proxy.port.to_string());
    front.ready();
    let task = place.send("ana", "c1", &json!("slow"), &[]);

    let released = Cell::new(0);
    let aside = eventually(CARRIED, || {
        let position = place.task("ana", &task)["position"].clone();
        if position == "working" && proxy.ids("take").len() > released.get() {
            released.set(released.get() + 1);
            let id = format!("release-{}", released.get());
            place.acted("bo", ("release", &id), &json!(["task", task]));
        }
        position == "set_aside"
    });
    let ended = no_turn_open(&place, &proxy);

    let written = front.written();
    assert!(aside && ended, "{} {written}", released.get());
    let lost = written
        .matches("munus no longer holds it for this front")
        .count();
    assert_eq!(lost, 1, "{written}");
    assert_eq!(agent.sends().len(), 1, "{written}");
}
