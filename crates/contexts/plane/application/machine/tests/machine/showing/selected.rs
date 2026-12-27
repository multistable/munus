// SPDX-License-Identifier: Apache-2.0
//! A send to a selection, each act, signal and read in the wire's words: one act whose first value
//! is the list of the seats opens a task for each in the list's order, and its receipt names their
//! message, their root, with no outcome, and each address that nobody holds; each addressee's turn
//! shows the selection's digest and how many seats it holds, and a read of the message lists the
//! seats, which a seat outside the list cannot read; a list that names a seat twice, one past the
//! burst counting each seat, one past the line on selections, one that asks for a wake, an empty
//! list, a list about a fact and, as the machine reads no copies yet, one stating copies are not
//! admitted; and a thousand seats are admitted in one act. A wait on the message names each task it
//! opened by its id (`selected/waited.rs`), or a page of them (`selected/paged.rs`).

mod paged;
mod waited;

use std::collections::BTreeMap;

use munus_machine::{Acted, Failed, Heard, Standing};
use wire::{Act, Read, Selection, Signal, Text};

use crate::space::{World, answered};

/// The owner's `rule` of the role `agent`, whose seats are keys, open to any principal.
const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// The text of `word`.
pub(super) fn text(word: &str) -> Text {
    Text::new(word).unwrap()
}

/// What the machine answers the act the wire's line `line` carries, made by `by`.
pub(super) fn acted(world: &World, by: &str, line: &str) -> Result<Acted, Failed> {
    let act: Act = serde_json::from_str(line).unwrap();
    answered(world.machine.act(&text(by), &BTreeMap::new(), &act))
}

/// The line of what `by` sees of the thing `of` names, as its own seat, through the wire; none
/// where it sees nothing.
pub(super) fn seen(world: &World, by: &str, of: &str) -> Option<String> {
    let line = format!(r#"{{"as":{{"seat":"agent/{by}"}},"of":{of}}}"#);
    let read: Read = serde_json::from_str(&line).unwrap();
    let seen = answered(world.machine.viewed(&text(by), &read)).unwrap();
    seen.map(|seen| serde_json::to_string(&seen).unwrap())
}

/// The line of what bo's pull of `task` into the turn `u` kept.
fn pulled(world: &World, task: &str) -> String {
    let line =
        format!(r#"{{"pull":{{"as":{{"seat":"agent/bo"}},"turn":"u","tasks":["{task}"]}}}}"#);
    let signal: Signal = serde_json::from_str(&line).unwrap();
    match answered(world.machine.heard(&text("bo"), &signal)) {
        Ok(Heard::Kept(kept)) => serde_json::to_string(&kept).unwrap(),
        other => panic!("the pull kept nothing: {other:?}"),
    }
}

/// The digest of the selection of the seats `agent/<point>` of `points`, in their order.
fn digest(points: &[&str]) -> String {
    let seats = (points.iter()).map(|point| text(&format!("agent/{point}")));
    Selection::new(seats.collect())
        .digest()
        .unwrap()
        .as_str()
        .to_owned()
}

/// ana's send of `status?` under the id `id` to the seats `agent/<point>` of `points`, in their
/// order, in the list form, with `more` after the list.
fn to_each(id: &str, points: &[&str], more: &str) -> String {
    let seats: Vec<String> = (points.iter())
        .map(|point| format!(r#""agent/{point}""#))
        .collect();
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":[[{}]{more}],"content":"status?"}}"#,
        seats.join(",")
    )
}

/// The receipt's line, or the refusal's, of what an act came to.
fn line_of(came: Result<Acted, Failed>) -> String {
    match came {
        Ok(Acted::Receipt(receipt)) => serde_json::to_string(&receipt).unwrap(),
        Ok(Acted::Refused { refusal, rule }) => format!(
            "refused {} by {}",
            serde_json::to_string(refusal.reason()).unwrap(),
            rule.as_ref().map_or("no guard", Text::as_str)
        ),
        Err(failed) => panic!("the act failed: {failed:?}"),
    }
}

/// A space whose lines stand at their defaults, but `burst` at `count` a minute and `rate` at
/// twice as many an hour, set by the owner; `agent` declared, and the seats of `seated` registered.
pub(super) fn world(name: &str, count: u32, seated: &[&str]) -> World {
    let world = World::new(name, Standing::defaults());
    let rate = count * 2;
    let limit = format!(
        r#"{{"id":"o2","act":"rule","as":"owner","declared":[["limit",[["burst","{count}/1m"],["rate","{rate}/1h"]]]]}}"#
    );
    for line in [RULE, &limit] {
        assert!(acted(&world, "owner", line).is_ok(), "{line}");
    }
    for who in seated {
        let line = format!(
            r#"{{"id":"r-{who}","act":"take","as":{{"seat":"agent/{who}"}},"declared":["agent/{who}"]}}"#
        );
        assert!(acted(&world, who, &line).is_ok(), "{line}");
    }
    world
}

/// One act to a selection opens a task for each seat in the list's order, and its receipt, as a
/// retry's, names their message, their root, with no outcome, where a send to one seat's carries
/// `admitted`.
///
/// Scenario: a space where ana and bo are registered; ana sends `status?` to `agent/cy`,
/// `agent/bo` and `agent/dee`, in that order, in the list form; then makes the same act again under
/// its id; then sends `a report, please` to `agent/bo` alone (§4.7; §13, the read `{receipt}`).
///
/// Expected behavior:
/// - the send to the selection opens `task-1` for cy, `task-2` for bo and `task-3` for dee, bo
///   reading `task-2` and not `task-1`; its receipt names `message-1`, holds no `outcome` and says
///   that nobody holds cy's and dee's; the retry is answered the same receipt;
/// - the send to one seat opens `task-4`, its receipt's outcome `admitted`.
#[test]
fn a_send_to_a_selection_opens_a_task_for_each_seat_in_its_order_and_carries_no_outcome() {
    let world = world("selected-opens", 10, &["ana", "bo"]);
    let line = to_each("a1", &["cy", "bo", "dee"], "");

    let first = line_of(acted(&world, "ana", &line));
    let again = line_of(acted(&world, "ana", &line));
    let one = line_of(acted(
        &world,
        "ana",
        r#"{"id":"a2","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"a report, please"}"#,
    ));

    let digest = r#""digest":"sha256:"#;
    assert!(first.contains(digest), "{first}");
    let (_, opened) = first.split_once(r#"","opened""#).unwrap();
    assert_eq!(
        opened,
        r#":[{"kind":"message","fact":"message-1"}],"unheld":["agent/cy","agent/dee"]}"#
    );
    assert_eq!(again, first);
    let bo = |task: &str| seen(&world, "bo", &format!(r#"{{"task":"{task}"}}"#)).is_some();
    assert_eq!((bo("task-1"), bo("task-2")), (false, true));
    assert!(
        one.ends_with(r#"","outcome":"admitted","opened":[{"kind":"task","fact":"task-4"}]}"#),
        "{one}"
    );
}

/// An addressee's turn shows the message with the selection's digest and how many seats it holds,
/// and no seat; a read of the message lists each seat in the list's order.
///
/// Scenario: a space where ana and bo are registered; ana sends `status?` to `agent/cy`,
/// `agent/bo` and `agent/dee`, in that order; bo takes `task-2`, pulls it into the turn `u`, then
/// reads `message-1` (§4.7, §8.3; §13, the read `{message}`).
///
/// Expected behavior:
/// - the turn shows `task-2` with the message, its `selection` the digest of the three seats in
///   their order and the count `3`, and no `to`;
/// - the read gives the same message, its `selection` also listing `agent/cy`, `agent/bo` and
///   `agent/dee` in that order.
#[test]
fn an_addressee_s_turn_shows_a_selection_s_digest_and_count_and_its_read_lists_the_seats() {
    let world = world("selected-shown", 10, &["ana", "bo"]);
    assert!(acted(&world, "ana", &to_each("a1", &["cy", "bo", "dee"], "")).is_ok());
    let take =
        r#"{"id":"b1","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-2"]]}"#;
    assert!(acted(&world, "bo", take).is_ok());

    let turn = pulled(&world, "task-2");
    let read = seen(&world, "bo", r#"{"message":"message-1"}"#);

    let selection = format!(r#""digest":"{}","count":"3""#, digest(&["cy", "bo", "dee"]));
    let message = |selection: &str| {
        format!(
            r#"{{"author":"agent/ana","text":"status?","id":"message-1","act":"a1","principal":"ana","selection":{{{selection}}},"thread":"message-1","at":"0"}}"#
        )
    };
    assert_eq!(
        turn,
        format!(
            r#"{{"pull":{{"turn":"u","shown":[{{"task":"task-2","message":{}}}]}}}}"#,
            message(&selection)
        )
    );
    let listed = format!(r#"{selection},"to":["agent/cy","agent/bo","agent/dee"]"#);
    assert_eq!(read, Some(format!(r#"{{"message":{}}}"#, message(&listed))));
}

/// Each addressee of a selection sees its message and its own task, and a seat outside the list
/// sees neither.
///
/// Scenario: a space where ana, bo, cy and eve are registered; ana sends `status?` to `agent/bo`
/// and `agent/cy`; bo, cy and eve each read `message-1`, and `task-1`, bo's (§4.7; §8.3).
///
/// Expected behavior:
/// - bo and cy each read the message;
/// - bo reads `task-1`, and cy does not, since it is bo's;
/// - eve reads neither.
#[test]
fn an_addressee_of_a_selection_sees_its_message_and_a_seat_outside_it_does_not() {
    let world = world("selected-seen", 10, &["ana", "bo", "cy", "eve"]);
    assert!(acted(&world, "ana", &to_each("a1", &["bo", "cy"], "")).is_ok());
    let message = r#"{"message":"message-1"}"#;
    let task = r#"{"task":"task-1"}"#;

    let read = |who: &str| (seen(&world, who, message), seen(&world, who, task));
    let (bo, cy, eve) = (read("bo"), read("cy"), read("eve"));

    assert!(bo.0.is_some() && bo.1.is_some(), "{bo:?}");
    assert!(cy.0.is_some() && cy.1.is_none(), "{cy:?}");
    assert_eq!(eve, (None, None));
}

/// A selection that names a seat twice is refused whole, and one of more seats than the burst
/// allows is refused by it, each seat counting once; one of as many lands.
///
/// Scenario: a space whose burst is 3 a minute and rate 6 an hour, where ana is registered;
/// ana sends to `agent/bo`, `agent/cy` and `agent/bo`; then to four seats; then to three (§4.7,
/// §6.7, §8.1).
///
/// Expected behavior:
/// - the first is refused `selection_repeats`, by no guard;
/// - the second is refused `burst`, by the guard `burst`;
/// - the third lands, its receipt naming `message-1`, since neither refused act made a message, and
///   the three seats, which nobody holds.
#[test]
fn a_selection_that_repeats_a_seat_or_passes_the_burst_is_refused_whole() {
    let world = world("selected-refused", 3, &["ana"]);

    let twice = line_of(acted(
        &world,
        "ana",
        &to_each("a1", &["bo", "cy", "bo"], ""),
    ));
    let four = line_of(acted(
        &world,
        "ana",
        &to_each("a2", &["bo", "cy", "dee", "eve"], ""),
    ));
    let three = line_of(acted(
        &world,
        "ana",
        &to_each("a3", &["bo", "cy", "dee"], ""),
    ));

    assert_eq!(twice, r#"refused "selection_repeats" by no guard"#);
    assert_eq!(four, r#"refused "burst" by burst"#);
    assert!(
        three.ends_with(
            r#""opened":[{"kind":"message","fact":"message-1"}],"unheld":["agent/bo","agent/cy","agent/dee"]}"#
        ),
        "{three}"
    );
}

/// A send to a selection that asks for a wake stops as not built and writes nothing: a send to
/// more than one seat wakes no one in this version.
///
/// Scenario: a space where ana is registered; ana sends `status?` to `agent/bo` and `agent/cy`,
/// asking for a wake (§4.7; §8.4, rule 7).
///
/// Expected behavior:
/// - it stops as not built, naming a wake owed at an address of a selection;
/// - a read of `message-1` by bo, an addressee, sees nothing: the send wrote nothing.
#[test]
fn a_send_to_a_selection_that_asks_for_a_wake_stops_as_not_built() {
    let world = world("selected-woken", 10, &["ana", "bo"]);
    let line =
        to_each("a1", &["bo", "cy"], "").replace(r#","content""#, r#","wake":true,"content""#);

    let came = acted(&world, "ana", &line);

    assert_eq!(
        came,
        Err(Failed::NotBuilt(
            "a wake owed at an address of a selection (§4.7; §8.4, rule 7)".to_owned()
        ))
    );
    assert_eq!(seen(&world, "bo", r#"{"message":"message-1"}"#), None);
}

/// A send to a thousand seats is admitted in one act, within the time a test is allowed.
///
/// Scenario: a space whose burst is a thousand a minute and rate two thousand an hour, on the
/// embedded store, where ana is registered; ana sends `status?` to the thousand seats
/// `agent/k0000` to `agent/k0999`, none held, in one act. `verify` holds the test to four seconds
/// (TEST-027).
///
/// Expected behavior:
/// - the send lands, its receipt naming `message-1`, the root of its thousand copies (§4.7), and
///   the thousand addresses, none held, in their order.
#[test]
fn a_send_to_a_thousand_seats_is_admitted_in_one_act() {
    let world = world("selected-thousand", 1000, &["ana"]);
    let points: Vec<String> = (0..1000).map(|n| format!("k{n:04}")).collect();
    let points: Vec<&str> = points.iter().map(String::as_str).collect();

    let came = line_of(acted(&world, "ana", &to_each("a1", &points, "")));

    let addresses: Vec<String> = (points.iter())
        .map(|point| format!(r#""agent/{point}""#))
        .collect();
    let named = format!(
        r#""opened":[{{"kind":"message","fact":"message-1"}}],"unheld":[{}]}}"#,
        addresses.join(",")
    );
    assert!(came.ends_with(&named), "{came}");
}

/// A selection of one seat more than the line on selections allows, at its default, is refused
/// by that line, whole.
///
/// Scenario: a space whose lines stand at their defaults, `selections` at 10,000 seats among them,
/// but the burst and the rate, raised past the send; ana, registered, sends `status?` to the
/// 10,001 seats `agent/k00000` to `agent/k10000` in one act (§4.7, §6.7).
///
/// Expected behavior:
/// - it is refused `selection_cap` by the guard `selections`;
/// - a read of `message-1` by ana sees nothing: the send wrote nothing.
#[test]
fn a_selection_one_seat_past_the_line_on_selections_is_refused_by_it() {
    let world = world("selected-capped", 10_001, &["ana"]);
    let points: Vec<String> = (0..=10_000).map(|n| format!("k{n:05}")).collect();
    let points: Vec<&str> = points.iter().map(String::as_str).collect();

    let came = line_of(acted(&world, "ana", &to_each("a1", &points, "")));

    assert_eq!(came, r#"refused "selection_cap" by selections"#);
    assert_eq!(seen(&world, "ana", r#"{"message":"message-1"}"#), None);
}

/// A send to an empty list and one to a list about a fact are each refused for what a selection
/// cannot be, and write nothing; one to a list in two copies stops where the machine reads a send,
/// which states no copies yet, whether to a seat or to a list.
///
/// Scenario: a space where ana and bo are registered; ana sends `status?` to an empty list; then
/// to `agent/bo` and `agent/cy` about the task `task-9`; then to them in two copies (§4.7, §8.1).
///
/// Expected behavior:
/// - the first two are refused `empty_selection` and `about_on_a_selection`, each by no guard;
/// - the third stops as not built, in the words of the send's form;
/// - a read of `message-1` by bo sees nothing.
#[test]
fn a_send_to_no_seats_or_about_a_fact_is_refused_and_one_in_copies_is_not_read() {
    let world = world("selected-refused", 10, &["ana", "bo"]);
    let none = to_each("a1", &[], "");
    let about = to_each("a2", &["bo", "cy"], r#",["about",["task","task-9"]]"#);
    let copies = to_each("a3", &["bo", "cy"], r#",["copies","2"]"#);

    let came = [&none, &about].map(|send| line_of(acted(&world, "ana", send)));
    let stopped = acted(&world, "ana", &copies);

    let refused = |reason: &str| format!(r#"refused "{reason}" by no guard"#);
    assert_eq!(
        came,
        ["empty_selection", "about_on_a_selection"].map(refused)
    );
    let Err(Failed::NotBuilt(stop)) = stopped else {
        panic!("a send in copies came to {stopped:?}");
    };
    assert!(
        stop.starts_with("the machine reads a `send` that states the seat it is to"),
        "{stop}"
    );
    assert_eq!(seen(&world, "bo", r#"{"message":"message-1"}"#), None);
}
