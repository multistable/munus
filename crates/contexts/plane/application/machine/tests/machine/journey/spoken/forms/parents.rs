// SPDX-License-Identifier: Apache-2.0
//! A `send` that names its parent, one of the tasks its turn fetched (§10), each act as the wire
//! carries it: at once to one seat, to a list, and as a plan with its apply, the task it opens is
//! made under the task it names, and its chain counted from there; about a task, the parent is read
//! only where the send opens one; and the parents that §10's table refuses, and the forms of one
//! that the machine does not read, each of which writes nothing.

use kernel::project::{Seen, Thing};
use kernel::saying::task as read;
use kernel::shape::ledger::Id;
use munus_machine::{Acted, Admission, Failed};
use serde_json::Value;
use wire::{FactKind, Open, Receipt, Refusal};

use crate::journey::spoken::spoken;
use crate::space::{World, agent, attend, declare, lines, register, send, take};

/// A space where bo, at `agent/bo`, has three tasks of ana's in hand, and his turn `u` fetched the
/// first two alone: `task-2`, which she sent under no turn, and `task-3`, which she sent in a turn
/// of her own that fetched `task-1`, so that its chain is one task longer; `task-4` he took and
/// never fetched. Cy, who sent ana `task-1`, and dee are registered too.
fn fetched_two(place: &str) -> World {
    let mut world = World::new(place, lines());
    for (who, seated, stated) in [
        ("owner", false, declare()),
        ("bo", false, register("bo")),
        ("ana", false, register("ana")),
        ("cy", false, register("cy")),
        ("dee", false, register("dee")),
        ("cy", true, send(agent("ana"), "start")),
        ("ana", true, take("task-1")),
    ] {
        let came = world.act(who, seated.then(|| agent(who)), stated);
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
    world.pull("ana", agent("ana"), "a", &["task-1"]).unwrap();
    for (id, turn) in [("a1", "none"), ("a2", "a"), ("a3", "none")] {
        let line = format!(
            r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["agent/bo",["turn","{turn}"]],"content":"{id}"}}"#
        );
        landed(&world, "ana", &line);
    }
    for task in ["task-2", "task-3", "task-4"] {
        let came = world.act("bo", Some(agent("bo")), take(task));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    }
    world
        .pull("bo", agent("bo"), "u", &["task-2", "task-3"])
        .unwrap();
    world
}

/// The line of bo's act `send` under the id `id`, stating `declared`, whose content is its id.
fn sends(id: &str, declared: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/bo"}},"declared":[{declared}],"content":"{id}"}}"#
    )
}

/// The receipt of `who`'s act `line`, which lands.
fn landed(world: &World, who: &str, line: &str) -> Receipt {
    match spoken(world, who, line) {
        Ok(Acted::Receipt(receipt)) => receipt,
        other => panic!("{line} did not land: {other:?}"),
    }
}

/// Each fact `receipt` says its act opened, by its kind and its id.
fn opened(receipt: &Receipt) -> Vec<(FactKind, &str)> {
    (receipt.opened.iter())
        .map(|fact| match &fact.kind {
            Open::Known(kind) => (*kind, fact.fact.as_str()),
            Open::Unknown(kind) => panic!("an opened fact of the kind `{}`", kind.as_str()),
        })
        .collect()
}

/// What the task `task`, which bo sent, was made under: its parent, the turn its send named, and
/// how many tasks its chain holds as far as it.
fn under(world: &World, task: &str) -> (Option<String>, Option<String>, u32) {
    let seen = world.read("bo", agent("bo"), Thing::Task(Id(task.to_owned())));
    let Ok(Seen::Task { task: found, .. }) = seen else {
        panic!("bo reads {seen:?} of {task}");
    };
    let (envelope, history) = (read::envelope(&found), read::history(&found));
    (
        (envelope.source.parent.as_ref()).map(|parent| parent.0.clone()),
        history.turn.as_ref().map(|turn| turn.0.clone()),
        history.stamp.depth,
    )
}

/// What a task is made under whose parent is `parent`, sent in the turn `u`, `depth` tasks deep.
fn of(parent: &str, depth: u32) -> (Option<String>, Option<String>, u32) {
    (Some(parent.to_owned()), Some("u".to_owned()), depth)
}

/// A send in a turn that fetched several tasks opens its task under the one it names.
///
/// Scenario: bo's turn `u` fetched `task-2`, the first of its chain, and `task-3`, the second of
/// its own; in it he sends to `agent/cy`, to whom he has sent nothing, twice, naming as the parent
/// first `task-2`, then `task-3` (§10).
///
/// Expected behavior:
/// - each send is answered a receipt that names the one task it opened;
/// - the parent of each is the task its send named, under the turn `u`;
/// - each is one task deeper than its parent: the second of its chain, and the third.
#[test]
fn a_send_in_a_turn_that_fetched_several_opens_its_task_under_the_one_it_names() {
    let world = fetched_two("parents-at-once");
    let first = sends(
        "s1",
        r#""agent/cy",["parent",["task","task-2"]],["turn","u"]"#,
    );
    let second = sends(
        "s2",
        r#""agent/cy",["parent",["task","task-3"]],["turn","u"]"#,
    );

    let receipts = [&first, &second].map(|line| landed(&world, "bo", line));

    assert_eq!(opened(&receipts[0]), [(FactKind::Task, "task-5")]);
    assert_eq!(opened(&receipts[1]), [(FactKind::Task, "task-6")]);
    assert_eq!(under(&world, "task-5"), of("task-2", 2));
    assert_eq!(under(&world, "task-6"), of("task-3", 3));
}

/// A send to a list opens the task at each of its seats under the one parent it names.
///
/// Scenario: bo's turn `u` fetched `task-2` and `task-3`; in it he sends to the list `agent/cy`,
/// `agent/dee`, naming as the parent `task-3`, the second of its chain (§4.7, §10).
///
/// Expected behavior:
/// - the send is answered a receipt that names the one message of its copies;
/// - the task at each seat has the parent `task-3`, under the turn `u`, and is the third of its
///   chain.
#[test]
fn a_send_to_a_list_opens_each_task_under_the_parent_it_names() {
    let world = fetched_two("parents-listed");
    let line = sends(
        "s1",
        r#"["agent/cy","agent/dee"],["parent",["task","task-3"]],["turn","u"]"#,
    );

    let receipt = landed(&world, "bo", &line);

    let kinds: Vec<FactKind> = opened(&receipt).iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, [FactKind::Message]);
    let made = ["task-5", "task-6"].map(|task| under(&world, task));
    assert_eq!(made, [of("task-3", 3), of("task-3", 3)]);
}

/// A plan keeps the parent it names, and its apply opens its tasks under it, though the turn it
/// was made in has ended.
///
/// Scenario: bo's turn `u` fetched `task-2` and `task-3`; in it he plans a send to the list
/// `agent/cy`, `agent/dee`, naming as the parent `task-3`; then he attends `u`, and applies the
/// plan by the digest its receipt gives (§5, §10).
///
/// Expected behavior:
/// - the plan is answered a receipt that names the gated act it waits as;
/// - the apply is answered a receipt that names the one message of its copies;
/// - the task at each seat has the parent `task-3`, under the turn `u`, and is the third of its
///   chain.
#[test]
fn a_plan_s_apply_opens_its_tasks_under_the_parent_the_plan_named() {
    let mut world = fetched_two("parents-planned");
    let line = sends(
        "s1",
        r#"["agent/cy","agent/dee"],["parent",["task","task-3"]],["plan",true],["turn","u"]"#,
    );

    let planned = landed(&world, "bo", &line);
    let ended = world.act("bo", Some(agent("bo")), attend("u"));
    let digest = planned.plan.as_ref().map(|plan| plan.digest.as_str());
    let apply = format!(
        r#"{{"id":"s2","act":"apply","as":{{"seat":"agent/bo"}},"declared":[["plan","{}"]]}}"#,
        digest.unwrap()
    );
    let applied = landed(&world, "bo", &apply);

    assert!(matches!(ended, Ok(Admission::Landed { .. })), "{ended:?}");
    assert_eq!(opened(&planned), [(FactKind::GatedAct, "gated-act-1")]);
    let kinds: Vec<FactKind> = opened(&applied).iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, [FactKind::Message]);
    let made = ["task-5", "task-6"].map(|task| under(&world, task));
    assert_eq!(made, [of("task-3", 3), of("task-3", 3)]);
}

/// A send about a task reads the parent it names only where it opens a task of its own.
///
/// Scenario: bo's turn `u` fetched `task-2` and `task-3`, and never `task-4`; in it he sends about
/// `task-2`, which ana sent him: to ana, whose message joins the task, naming as the parent
/// `task-4`; and to `agent/cy`, whose message opens a task, naming first none, then `task-4`, then
/// `task-3` (§4.3, §10).
///
/// Expected behavior:
/// - the message to ana lands and opens nothing but itself, though its turn did not fetch the
///   parent it names;
/// - the first to `agent/cy` is refused `parent_unnamed`, though its turn fetched the task it is
///   about, and the second `not_fetched`, by no guard;
/// - the third opens a task under `task-3`, not under `task-2`, which it is about.
#[test]
fn a_send_about_a_task_reads_its_parent_only_where_it_opens_one() {
    let world = fetched_two("parents-about");
    let about = |id: &str, to: &str, parent: &str| {
        sends(
            id,
            &format!(
                r#""agent/{to}",["about",["task","task-2"]],["parent",["task","{parent}"]],["turn","u"]"#
            ),
        )
    };

    let joined = landed(&world, "bo", &about("s1", "ana", "task-4"));
    let unnamed = sends(
        "s2",
        r#""agent/cy",["about",["task","task-2"]],["turn","u"]"#,
    );
    let unnamed = spoken(&world, "bo", &unnamed);
    let unfetched = spoken(&world, "bo", &about("s3", "cy", "task-4"));
    let apart = landed(&world, "bo", &about("s4", "cy", "task-3"));

    let kinds: Vec<FactKind> = opened(&joined).iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, [FactKind::Message]);
    assert_eq!(unnamed, Ok(refused(Refusal::parent_unnamed())));
    assert_eq!(unfetched, Ok(refused(Refusal::not_fetched())));
    let [(FactKind::Task, task)] = opened(&apart)[..] else {
        panic!("the third send to `agent/cy` opened {apart:?}");
    };
    assert_eq!(under(&world, task), of("task-3", 3));
}

/// What an act the plane answers `refusal`, by no guard, comes to.
fn refused(refusal: Refusal) -> Acted {
    Acted::Refused {
        refusal,
        rule: None,
    }
}

/// A parent that §10's table refuses is refused in its reason's words, and writes nothing.
///
/// Scenario: bo's turn `u` fetched `task-2` and `task-3`, and never `task-4`; he sends to
/// `agent/cy`, to whom he has sent nothing, four times: in `u`, naming no parent; in `u`, naming
/// `task-4`; naming `task-2` and no turn; and naming `task-2` under `turn: none` (§10).
///
/// Expected behavior:
/// - the first is refused `parent_unnamed`, the second `not_fetched`, and each of the last two
///   `parent_without_turn`, by no guard;
/// - the ledger holds what it held before them.
#[test]
fn a_parent_the_table_refuses_is_refused_by_its_reason_and_writes_nothing() {
    let world = fetched_two("parents-refused");
    let before = world.ledger();
    let cases = [
        (r#"["turn","u"]"#, Refusal::parent_unnamed()),
        (
            r#"["parent",["task","task-4"]],["turn","u"]"#,
            Refusal::not_fetched(),
        ),
        (
            r#"["parent",["task","task-2"]]"#,
            Refusal::parent_without_turn(),
        ),
        (
            r#"["parent",["task","task-2"]],["turn","none"]"#,
            Refusal::parent_without_turn(),
        ),
    ];

    for (pairs, refusal) in cases {
        let line = sends("s1", &format!(r#""agent/cy",{pairs}"#));
        let came = spoken(&world, "bo", &line);
        assert_eq!(came, Ok(refused(refusal)), "{line}");
    }
    assert_eq!(world.ledger(), before);
}

/// An agent refused `not_fetched` does what its fix says, and its send lands under a task its turn
/// fetched.
///
/// Scenario: bo sends to `agent/cy`, naming as the parent `task-4`, which the turn he names did
/// not fetch: in `u`, which fetched `task-2` and `task-3`; and in `v`, a turn he opens after it,
/// which fetched `task-2` alone. He makes each again as the fix says: in `u` naming `task-3`, one
/// that it fetched, and in `v`, whose fetched task is one, naming none (§10).
///
/// Expected behavior:
/// - the fix is the text below, whole;
/// - each is refused `not_fetched`, by no guard;
/// - made again, the first opens a task under `task-3`, and the second under `task-2`.
#[test]
fn an_agent_refused_not_fetched_does_what_the_fix_says_and_its_send_lands() {
    let world = fetched_two("parents-followed");
    world.pull("bo", agent("bo"), "v", &["task-2"]).unwrap();
    let unfetched = |turn: &str| {
        let pairs = format!(r#""agent/cy",["parent",["task","task-4"]],["turn","{turn}"]"#);
        spoken(&world, "bo", &sends("s1", &pairs))
    };

    let came = ["u", "v"].map(unfetched);
    let several = sends(
        "s2",
        r#""agent/cy",["parent",["task","task-3"]],["turn","u"]"#,
    );
    let alone = sends("s3", r#""agent/cy",["turn","v"]"#);
    let again = [&several, &alone].map(|line| landed(&world, "bo", line));

    assert_eq!(
        Refusal::not_fetched().fix(),
        "Make the act again naming as its parent a task its turn fetched; leave the parent out only where the turn fetched one task at most."
    );
    let not_fetched = || Ok(refused(Refusal::not_fetched()));
    assert_eq!(came, [not_fetched(), not_fetched()]);
    assert_eq!(opened(&again[0]), [(FactKind::Task, "task-5")]);
    assert_eq!(opened(&again[1]), [(FactKind::Task, "task-6")]);
    assert_eq!(under(&world, "task-5"), of("task-3", 3));
    assert_eq!(
        under(&world, "task-6"),
        (Some("task-2".to_owned()), Some("v".to_owned()), 2)
    );
}

/// A parent in a form the machine does not read stops as not built, naming the form it reads, and
/// writes nothing.
///
/// Scenario: bo's turn `u` fetched `task-2` and `task-3`; in it he sends four times, naming a
/// parent: about `task-2`, which the send may only join; to `agent/cy`, by the id `task-3` alone;
/// to `agent/cy`, as the message `message-3`; and to `agent/cy`, as a task by two ids (§1.1, §10).
///
/// Expected behavior:
/// - each stops as not built, saying the form of a `send` that the wire publishes;
/// - the ledger holds what it held before them.
#[test]
fn a_parent_in_a_form_the_machine_does_not_read_stops_as_not_built_and_writes_nothing() {
    let world = fetched_two("parents-unread");
    let before = world.ledger();
    let forms: Vec<Value> = serde_json::from_str(wire::ACT_FORMS).unwrap();
    let form = (forms.iter()).find(|form| form["act"] == "send").unwrap();
    let stop = format!(
        "the machine reads a `send` that states {}, each value before the pairs and the pairs in the order of their names; it reads no other form",
        form["form"].as_str().unwrap()
    );
    let cases = [
        r#""agent/ana",["about",["task","task-2"]],["joins",true],["parent",["task","task-3"]],["turn","u"]"#,
        r#""agent/cy",["parent","task-3"],["turn","u"]"#,
        r#""agent/cy",["parent",["message","message-3"]],["turn","u"]"#,
        r#""agent/cy",["parent",["task","task-2","task-3"]],["turn","u"]"#,
    ];

    for declared in cases {
        let line = sends("s1", declared);
        let came = spoken(&world, "bo", &line);
        assert_eq!(came, Err(Failed::NotBuilt(stop.clone())), "{line}");
    }
    assert_eq!(world.ledger(), before);
}
