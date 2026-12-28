// SPDX-License-Identifier: Apache-2.0
//! A task that three of an agent's sessions in a row died showing, through the wire: the next pull
//! that names it sets it aside in its own step and shows the rest, its sender is told, a redrive
//! starts its count again, and its deadline still ends it (§4.5, §4.6); two set aside in one pull
//! go in the order of the head; a seat whose only open task is set aside, which a wait on it waits
//! out; and a step on the task that lands while the pull is made, in
//! `aside/raced.rs`.

mod raced;

use std::ops::Range;
use std::pin::pin;
use std::task::Poll;

use kernel::shape::act::Act;
use kernel::shape::ledger::Name;
use kernel::shape::machine::Reaction;
use munus_machine::{Acted, Awaited, Failed, Heard, follow};
use wire::Refusal;

use super::super::moved::{acting, field, lands, position};
use super::super::reads::viewed;
use super::super::signals::{ANA, BO, RULE, kept, pulling, signalled};
use super::showing_in;
use crate::journey::wait::bells::Bells;
use crate::journey::wait::{follows, poll};
use crate::space::{World, agent, answered, lines};

/// Ana's send to `agent/bo` with the deadline 7200, which opens `task-1`: what bo's sessions die
/// showing.
const POISON: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo",["deadline","7200"]],"content":"status?"}"#;

/// Ana's second send to `agent/bo`, which opens `task-2`.
const SECOND: &str = r#"{"id":"a2","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"a report, please"}"#;

/// A space where, each act made through the wire, the owner declared `agent`, bo and ana
/// registered, ana sent bo `task-1` with a deadline, and bo took it.
fn poisoned(place: &str) -> World {
    let world = World::new(place, lines());
    for (by, line) in [("owner", RULE), ("bo", BO), ("ana", ANA), ("ana", POISON)] {
        lands(&world, by, line);
    }
    lands(&world, "bo", &acting("bo", "b2", "take", "task-1", ""));
    world
}

/// Bo's session `n`, which registers again at his seat and so ends, unfinished, every turn of the
/// session before it: a take of `agent/bo`, under the id `s<n>`.
fn session(n: u32) -> String {
    format!(r#"{{"id":"s{n}","act":"take","as":{{"seat":"agent/bo"}},"declared":["agent/bo"]}}"#)
}

/// Each of bo's `sessions` in a row pulls `fetch` into a turn of its own, `crash-<n>`, and dies
/// before it attends, followed at his seat by the next; returns what each pull was answered. The
/// session after them is at his seat then.
fn die(world: &World, sessions: Range<u32>, fetch: &[&str]) -> Vec<String> {
    (sessions.map(|n| {
        let shown = kept(signalled(
            world,
            "bo",
            &pulling(&format!("crash-{n}"), fetch),
        ));
        lands(world, "bo", &session(n + 1));
        shown
    }))
    .collect()
}

/// The items of the head of `agent/<who>` as `who` reads it through the wire.
fn head(world: &World, who: &str) -> String {
    let read = format!(r#"{{"as":{{"seat":"agent/{who}"}},"of":{{"head":"agent/{who}"}}}}"#);
    viewed(world, who, &read).unwrap().unwrap()
}

/// A head that holds `items`, each a word and a task, as the wire writes it.
fn holding(items: &[(&str, &str)]) -> String {
    let items: Vec<String> = (items.iter())
        .map(|(word, fact)| format!(r#"{{"word":"{word}","fact":"{fact}"}}"#))
        .collect();
    format!(r#"{{"head":{{"items":[{}]}}}}"#, items.join(","))
}

/// The items of the head of the scope's `owner` seat, as the owner reads it through the wire, as
/// no seat (§4.6).
fn owner_s_head(world: &World) -> String {
    let read = r#"{"as":"owner","of":{"head":"owner/work"}}"#;
    viewed(world, "owner", read).unwrap().unwrap()
}

/// What the owner's wait on `task-1`, made as `"owner"` through the wire for no time, is answered,
/// as the wire writes it: a read of whether it has ended (§1.3).
fn owner_waits(world: &World) -> String {
    let read: wire::Read =
        serde_json::from_str(r#"{"as":"owner","of":{"task":"task-1"}}"#).unwrap();
    let awaited = answered(
        world
            .machine
            .waited(&super::super::who("owner"), &read, Some(0)),
    );
    let Ok(Awaited::Answered(waited)) = awaited else {
        panic!("the owner's wait came to no answer: {awaited:?}");
    };
    serde_json::to_string(&waited).unwrap()
}

/// The owner's redrive of `task-1`, an `assign` of it, made through the wire as `"owner"` under the
/// id `id`.
fn redrive(world: &World, id: &str) -> Result<Acted, Failed> {
    let line =
        format!(r#"{{"id":"{id}","act":"assign","as":"owner","declared":[["task","task-1"]]}}"#);
    super::super::spoken(world, "owner", &line)
}

/// The fourth pull that names a task three sessions in a row died showing sets it aside in its own
/// step and shows the other tasks it names, and its sender and the scope's owner are told.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: through the wire, bo took `task-1`. Two of his sessions in a row pull it into a turn
/// and die before they attend, each followed by the next at his seat; then ana sends bo `task-2`,
/// and he takes it, and his third session pulls both and dies too. His fourth session, as his tools
/// do, pulls both into `fourth`.
///
/// Expected behavior:
/// - the third session's pull shows both;
/// - the fourth's shows `task-2`, with what it says, and not `task-1`;
/// - `task-1` reads `set_aside` to ana, who sent it, and to the space's owner, as no seat;
/// - ana's head holds its `aside`, and so does the scope's `owner` seat, as the owner reads it
///   through the wire, as no seat, each once;
/// - bo's head holds the two tasks alone: the agent is served nothing of the set-aside;
/// - the ledger's last entry is the plane's `set aside` of `task-1`.
#[test]
fn the_fourth_pull_sets_the_task_aside_shows_the_others_and_tells_its_sender() {
    let world = poisoned("aside-fourth");
    die(&world, 1..3, &["task-1"]);
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    let third = die(&world, 3..4, &["task-1", "task-2"]);

    let fourth = kept(signalled(
        &world,
        "bo",
        &pulling("fourth", &["task-1", "task-2"]),
    ));

    assert_eq!(third, [showing_in("crash-3", &["task-1", "task-2"])]);
    assert_eq!(fourth, showing_in("fourth", &["task-2"]));
    assert_eq!(position(&world, "task-1"), "set_aside");
    let as_owner = r#"{"as":"owner","of":{"task":"task-1"}}"#;
    let owner_s = viewed(&world, "owner", as_owner).unwrap().unwrap();
    assert!(owner_s.contains(r#""position":"set_aside""#), "{owner_s}");
    assert_eq!(head(&world, "ana"), holding(&[("aside", "task-1")]));
    assert_eq!(owner_s_head(&world), holding(&[("aside", "task-1")]));
    let tasks = [("task", "task-1"), ("task", "task-2")];
    assert_eq!(head(&world, "bo"), holding(&tasks));
    let last = world.ledger().pop().unwrap();
    let effects: Vec<&str> = (last.effects.iter())
        .map(|effect| effect.fact.0.as_str())
        .collect();
    assert_eq!(
        (last.act, effects),
        (Act::Reaction(Reaction::SetAside), vec!["task-1"])
    );
}

/// The line is read at each pull that names the task, and never by the courier in between.
///
/// Holds `shown-before-done`.
///
/// Scenario: through the wire, three of bo's sessions in a row die showing `task-1`; ana sends bo
/// `task-2`, and he takes it. The clock passes an hour, and the courier passes. Bo's fourth session
/// pulls `task-2` alone into `fourth`, then `task-1` into it.
///
/// Expected behavior:
/// - after the courier's pass `task-1` still reads `taken`, and nothing was served to ana;
/// - the pull of `task-2` alone shows it, and `task-1` still reads `taken`;
/// - the pull that names `task-1` shows `task-2` still, and sets `task-1` aside.
#[test]
fn the_line_is_read_at_each_pull_that_names_the_task_and_never_by_the_courier() {
    let world = poisoned("aside-read-at-the-pull");
    die(&world, 1..4, &["task-1"]);
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    world.at(3_600);
    world.react().unwrap();
    let passed = (position(&world, "task-1"), head(&world, "ana"));

    let other = kept(signalled(&world, "bo", &pulling("fourth", &["task-2"])));
    let unnamed = position(&world, "task-1");
    let named = kept(signalled(&world, "bo", &pulling("fourth", &["task-1"])));

    assert_eq!(passed, ("taken".to_owned(), holding(&[])));
    assert_eq!(other, showing_in("fourth", &["task-2"]));
    assert_eq!(unnamed, "taken");
    assert_eq!(named, showing_in("fourth", &["task-2"]));
    assert_eq!(position(&world, "task-1"), "set_aside");
}

/// A redrive starts the task's count again: it is shown afresh, and set aside again only after
/// three more sessions die showing it.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: through the wire, three of bo's sessions in a row die showing `task-1`, and his fourth
/// session's pull of it sets it aside. The scope's owner redrives it, an `assign` made through the
/// wire, and sends the same act again under its id; bo takes it again. His fourth session and the
/// two after it pull it and die, and the next pulls it into `again`.
///
/// Expected behavior:
/// - the redrive lands, opening nothing, and `task-1` reads `waiting`;
/// - the same act again is answered the same receipt, and the ledger holds no more entries;
/// - each of the three pulls after it shows `task-1`, with what it says;
/// - the pull into `again` shows nothing, and `task-1` reads `set_aside`;
/// - ana's head holds two `aside`s of `task-1`, one for each time it was set aside.
#[test]
fn a_redrive_starts_the_count_again_and_the_task_is_shown_afresh() {
    let world = poisoned("aside-redriven");
    die(&world, 1..4, &["task-1"]);
    kept(signalled(&world, "bo", &pulling("fourth", &["task-1"])));

    let redriven = redrive(&world, "o2");
    let length = world.ledger().len();
    let again_sent = redrive(&world, "o2");
    let resent = world.ledger().len();
    let waiting = position(&world, "task-1");
    lands(&world, "bo", &acting("bo", "b4", "take", "task-1", ""));
    let afresh = die(&world, 4..7, &["task-1"]);
    let again = kept(signalled(&world, "bo", &pulling("again", &["task-1"])));

    let Ok(Acted::Receipt(receipt)) = &redriven else {
        panic!("the redrive did not land: {redriven:?}");
    };
    assert!(receipt.opened.is_empty(), "{receipt:?}");
    assert_eq!(again_sent, redriven);
    assert_eq!(resent, length);
    assert_eq!(waiting, "waiting");
    let shown = (4..7).map(|n| showing_in(&format!("crash-{n}"), &["task-1"]));
    assert_eq!(afresh, shown.collect::<Vec<_>>());
    assert_eq!(again, showing_in("again", &[]));
    assert_eq!(position(&world, "task-1"), "set_aside");
    let told = [("aside", "task-1"), ("aside", "task-1")];
    assert_eq!(head(&world, "ana"), holding(&told));
}

/// A redrive through the wire is refused, and changes nothing, for a task that is not set aside,
/// for one who sees the task and has no power over it, and for a task that does not exist or that
/// its author may not see, the two alike; one that carries content stops as not built.
///
/// Scenario: through the wire, bo took `task-1`, which ana sent him. The owner redrives it, as
/// `owner`; ana, its sender, as `agent/ana`, and bo, its holder, as `agent/bo`, redrive it; cy, who
/// registers at `agent/cy` and may not see it, redrives it; the owner redrives `task-9`, which
/// names nothing, and redrives `task-1` with content (§4.5; §8.1, "Whose before what"; §12).
///
/// Expected behavior:
/// - the owner's is refused `not_set_aside`; ana's and bo's `no_power`; cy's and the owner's of
///   `task-9` `no_such_fact`, each by no guard;
/// - the one with content stops as not built, naming the form the machine reads;
/// - the ledger holds no more entries than cy's registration.
#[test]
fn a_redrive_is_refused_by_the_task_s_state_by_power_and_by_sight() {
    let world = poisoned("aside-refused");
    lands(
        &world,
        "cy",
        r#"{"id":"c1","act":"take","as":{"seat":"agent/cy"},"declared":["agent/cy"]}"#,
    );
    let before = world.ledger().len();
    let by = |who: &str, made_as: &str, task: &str, more: &str| {
        let line = format!(
            r#"{{"id":"r-{who}-{task}","act":"assign","as":{made_as},"declared":[["task","{task}"]]{more}}}"#
        );
        super::super::spoken(&world, who, &line)
    };
    let refused = |refusal: Refusal| {
        Ok(Acted::Refused {
            refusal,
            rule: None,
        })
    };

    let answers = [
        by("owner", r#""owner""#, "task-1", ""),
        by("ana", r#"{"seat":"agent/ana"}"#, "task-1", ""),
        by("bo", r#"{"seat":"agent/bo"}"#, "task-1", ""),
        by("cy", r#"{"seat":"agent/cy"}"#, "task-1", ""),
        by("owner", r#""owner""#, "task-9", ""),
    ];
    let content = by("owner", r#""owner""#, "task-1", r#","content":"again""#);

    assert_eq!(
        answers,
        [
            refused(Refusal::not_set_aside()),
            refused(Refusal::no_power()),
            refused(Refusal::no_power()),
            refused(Refusal::no_such_fact()),
            refused(Refusal::no_such_fact()),
        ]
    );
    assert!(
        matches!(&content, Err(Failed::NotBuilt(why)) if why.contains("carries no content")),
        "{content:?}"
    );
    assert_eq!(world.ledger().len(), before);
}

/// A task set aside still ends at its deadline, and its sender is told that ending.
///
/// Holds `endings-reach-the-sender`.
///
/// Scenario: through the wire, three of bo's sessions in a row die showing `task-1`, whose deadline
/// is 7200, and his fourth session's pull of it sets it aside. Nobody redrives it. The courier
/// passes a second before the deadline, then at it.
///
/// Expected behavior:
/// - before the deadline, `task-1` still reads `set_aside`, and the owner's wait on it has not
///   ended: set aside is no ending (§4.5);
/// - at the deadline it ends `expired`, and ana's head holds its `aside`, then its `ending`;
/// - the owner's wait on it has then ended, with what the owner sees of it: closed, `expired`.
#[test]
fn a_task_set_aside_still_ends_at_its_deadline() {
    let world = poisoned("aside-expired");
    die(&world, 1..4, &["task-1"]);
    kept(signalled(&world, "bo", &pulling("fourth", &["task-1"])));

    world.at(7_199);
    world.react().unwrap();
    let before = position(&world, "task-1");
    let waited_before = owner_waits(&world);
    world.at(7_200);
    world.react().unwrap();
    let waited_after = owner_waits(&world);

    assert_eq!(before, "set_aside");
    assert_eq!(
        waited_before,
        r#"{"waited":"not_ended","seen":[{"task":{"position":"set_aside","unattended":true,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"0","deadline":"7200","custodies":[{"seat":"agent/bo","taken_at":"0","shown_at":"0","ended":"taken_back","ended_at":"0"}]}}]}"#
    );
    assert_eq!(
        waited_after,
        r#"{"waited":"ended","seen":[{"task":{"position":"closed","ending":"expired","unattended":false,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"0","ended_at":"7200","deadline":"7200","custodies":[{"seat":"agent/bo","taken_at":"0","shown_at":"0","ended":"taken_back","ended_at":"0"}]}}]}"#
    );
    assert_eq!(
        field(&world, "task-1", "ending").as_deref(),
        Some("expired")
    );
    let told = [("aside", "task-1"), ("ending", "task-1")];
    assert_eq!(head(&world, "ana"), holding(&told));
}

/// The task set aside is never shown again: its runtime no longer holds it, so a later pull that
/// names it is refused whole, and a pull of the rest alone shows them; the agent reads it set
/// aside only where it reads it by its id.
///
/// Holds `shown-before-done`.
///
/// Scenario: through the wire, three of bo's sessions in a row die showing `task-1`; ana sends bo
/// `task-2`, and he takes it; his fourth session pulls both into `fourth`, which sets `task-1`
/// aside. The same session then pulls both again into `fourth`, then `task-2` alone into it, and
/// reads `task-1` by its id.
///
/// Expected behavior:
/// - the pull of both again is refused `not_held`, by no guard, as the kernel's pull of `task-1`
///   is;
/// - the pull of `task-2` alone shows it;
/// - bo reads `task-1` at `set_aside`.
#[test]
fn the_task_set_aside_is_never_shown_again_and_its_agent_reads_it_only_by_its_id() {
    let world = poisoned("aside-named-again");
    die(&world, 1..4, &["task-1"]);
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    kept(signalled(
        &world,
        "bo",
        &pulling("fourth", &["task-1", "task-2"]),
    ));

    let both = signalled(&world, "bo", &pulling("fourth", &["task-1", "task-2"]));
    let kernel = world.pull("bo", agent("bo"), "fourth", &["task-1"]);
    let rest = kept(signalled(&world, "bo", &pulling("fourth", &["task-2"])));

    let read = r#"{"as":{"seat":"agent/bo"},"of":{"task":"task-1"}}"#;
    let seen = viewed(&world, "bo", read).unwrap().unwrap();

    let not_held = Heard::Refused {
        refusal: Refusal::not_held(),
        rule: None,
    };
    assert_eq!(both, Ok(not_held));
    let refused = kernel.unwrap().kept.err().map(|refusal| refusal.code);
    assert_eq!(refused, Some(Name("not_held".to_owned())));
    assert_eq!(rest, showing_in("fourth", &["task-2"]));
    let seen: serde_json::Value = serde_json::from_str(&seen).unwrap();
    assert_eq!(seen["task"]["position"], "set_aside");
}

/// Two tasks at their line in one pull are set aside in the order of the seat's head, whatever the
/// order the pull names them in.
///
/// Holds `shown-before-done`.
///
/// Scenario: through the wire, ana sent bo `task-1`, then `task-2`, and he took both; three of his
/// sessions in a row die showing both. His fourth session pulls `task-2` and `task-1`, named in
/// that order, into `fourth`.
///
/// Expected behavior:
/// - the pull shows nothing;
/// - the ledger's last two entries are the plane's `set aside` of `task-1`, then of `task-2`, at
///   revisions one after the other;
/// - ana's head holds the `aside` of `task-1`, then of `task-2`, and so does the owner's seat.
#[test]
fn two_tasks_at_their_line_are_set_aside_in_the_order_of_the_head() {
    let world = poisoned("aside-two");
    lands(&world, "ana", SECOND);
    lands(&world, "bo", &acting("bo", "b3", "take", "task-2", ""));
    die(&world, 1..4, &["task-1", "task-2"]);

    let fourth = kept(signalled(
        &world,
        "bo",
        &pulling("fourth", &["task-2", "task-1"]),
    ));

    assert_eq!(fourth, showing_in("fourth", &[]));
    let ledger = world.ledger();
    let last: Vec<(u64, &str)> = (ledger[ledger.len() - 2..].iter())
        .filter(|entry| entry.act == Act::Reaction(Reaction::SetAside))
        .map(|entry| (entry.revision.0, entry.effects[0].fact.0.as_str()))
        .collect();
    let first = ledger[ledger.len() - 2].revision.0;
    assert_eq!(last, [(first, "task-1"), (first + 1, "task-2")]);
    let told = [("aside", "task-1"), ("aside", "task-2")];
    assert_eq!(head(&world, "ana"), holding(&told));
    assert_eq!(owner_s_head(&world), holding(&told));
}

/// A seat whose only open task is set aside waits its whole time: a task set aside waits under no
/// region, since no runtime can take it until a person offers it again, so a wait on the seat is
/// never answered `waiting` for it.
///
/// Scenario: through the wire, three of bo's sessions in a row die showing `task-1`, and his fourth
/// pull of it sets it aside; the follower runs; at 0 bo waits on his own seat for 30 seconds; the
/// clock moves to 30, then to 31, the follower polled after each.
///
/// Expected behavior:
/// - `task-1` is set aside;
/// - the wait is held at 0 and at 30;
/// - at 31 it is answered `not_ended`, the seat seen with nothing waiting.
#[test]
fn a_seat_whose_only_open_task_is_set_aside_waits_its_whole_time() {
    let world = poisoned("aside-seat-waits");
    die(&world, 1..4, &["task-1"]);
    let _fourth = kept(signalled(&world, "bo", &pulling("fourth", &["task-1"])));
    let bells = Bells::new(world.clock());
    let machine = world.nudged(bells.clone());
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let read: wire::Read =
        serde_json::from_str(r#"{"as":{"seat":"agent/bo"},"of":{"seat":"agent/bo"}}"#).unwrap();
    let bo = super::super::who("bo");
    let mut wait = pin!(machine.waited(&bo, &read, Some(30)));

    let begun = poll(wait.as_mut()).is_pending();
    world.at(30);
    follows(follower.as_mut());
    let before = poll(wait.as_mut()).is_pending();
    world.at(31);
    follows(follower.as_mut());
    let after = poll(wait.as_mut());

    assert_eq!(position(&world, "task-1"), "set_aside");
    assert_eq!((begun, before), (true, true));
    let Poll::Ready(Ok(Awaited::Answered(waited))) = after else {
        panic!("the wait came to {after:?}");
    };
    let waited = serde_json::to_value(waited).unwrap();
    assert_eq!(waited["waited"], "not_ended", "{waited}");
    assert_eq!(
        waited["seen"][0]["seat"]["waiting"],
        serde_json::json!([]),
        "{waited}"
    );
}
