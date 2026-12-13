// SPDX-License-Identifier: Apache-2.0
//! The machine as a driving adapter reaches it, through `Speak` alone: each call answered as the
//! machine answers it itself, nothing there as nothing seen, and only its own space served.

use std::collections::BTreeMap;

use munus_machine::{Failed, Speak};
use wire::{NothingSeen, Read, Seen, Signal, Text};

use super::signals::taken;
use super::{act, who};
use crate::space::{answered, register};

/// Cy's reads, as `agent/cy`, of `task-1`, which bo holds, and of `task-9`, which names nothing.
const UNSEEN: [&str; 2] = [
    r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-1"}}"#,
    r#"{"as":{"seat":"agent/cy"},"of":{"task":"task-9"}}"#,
];

/// What `speaker` sees of the read `line`, made by `by`, through `Speak` alone.
fn viewed<M: Speak>(speaker: &M, by: &str, line: &str) -> Result<Seen, Failed> {
    let read: Read = serde_json::from_str(line).unwrap();
    answered(Speak::viewed(speaker, &who(by), &read))
}

/// Whether `speaker` serves the space named `space`, through `Speak` alone.
fn serves<M: Speak>(speaker: &M, space: &str) -> bool {
    speaker.serves_named(&Text::new(space).unwrap())
}

/// Through `Speak`, a machine answers an act, a signal and a read as it answers each itself, and
/// nothing there as nothing seen.
///
/// Scenario: a space where bo took `task-1` and `task-2`, sent by ana, and cy holds `agent/cy`.
/// Through `Speak` alone, ana sends bo a third message, which the machine is then sent again
/// itself; bo pulls `task-1` in the turn `u1` and the machine is sent the same pull; bo reads
/// `task-1`, through each; and cy reads `task-1`, which she may not see, and `task-9`, which names
/// nothing, each through `Speak` and through the machine itself.
///
/// Expected behavior:
/// - the act's receipt is the one its retry is answered, and the pull's answer the one the same
///   pull is answered again;
/// - bo's read of `task-1` sees through `Speak` what the machine sees itself;
/// - cy's two reads each see nothing, `{"nothing":{}}`, through `Speak`, where the machine itself
///   answers none for each.
#[test]
fn through_speak_a_machine_answers_each_call_as_itself_and_nothing_as_nothing_seen() {
    let mut world = taken("speaks-each");
    assert!(world.act("cy", None, register("cy")).is_ok());
    let third = act(
        r#"{"id":"a3","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"and?"}"#,
    );
    let pull: Signal = serde_json::from_str(
        r#"{"pull":{"as":{"seat":"agent/bo"},"turn":"u1","tasks":["task-1"]}}"#,
    )
    .unwrap();
    let read_1 = r#"{"as":{"seat":"agent/bo"},"of":{"task":"task-1"}}"#;

    let sent = answered(Speak::act(
        &world.machine,
        &who("ana"),
        &BTreeMap::new(),
        &third,
    ));
    let sent_again = answered(world.machine.act(&who("ana"), &BTreeMap::new(), &third));
    let pulled = answered(Speak::heard(&world.machine, &who("bo"), &pull));
    let pulled_again = answered(world.machine.heard(&who("bo"), &pull));
    let through = viewed(&world.machine, "bo", read_1);
    let itself = answered(
        world
            .machine
            .viewed(&who("bo"), &serde_json::from_str(read_1).unwrap()),
    );
    let unseen = UNSEEN.map(|line| viewed(&world.machine, "cy", line));
    let unseen_itself = UNSEEN.map(|line| {
        answered(
            world
                .machine
                .viewed(&who("cy"), &serde_json::from_str(line).unwrap()),
        )
    });

    assert!(sent.is_ok(), "{sent:?}");
    assert_eq!(sent, sent_again);
    assert!(pulled.is_ok(), "{pulled:?}");
    assert_eq!(pulled, pulled_again);
    assert_eq!(through.map(Some), itself);
    let nothing = Ok(Seen::Nothing(NothingSeen::new()));
    assert_eq!(unseen, [nothing.clone(), nothing]);
    assert_eq!(unseen_itself, [Ok(None), Ok(None)]);
    let line = serde_json::to_string(unseen[0].as_ref().unwrap()).unwrap();
    assert_eq!(line, r#"{"nothing":{}}"#);
}

/// Through `Speak`, a machine serves the space it was made for, named as a route names it, and no
/// other.
///
/// Scenario: a machine made for the space `work`, asked through `Speak` whether it serves `work`,
/// `Work`, `work ` with a space after it, and `dev`.
///
/// Expected behavior:
/// - it serves `work` alone.
#[test]
fn through_speak_a_machine_serves_the_space_it_was_made_for_and_no_other() {
    let world = taken("speaks-space");

    let served = ["work", "Work", "work ", "dev"].map(|space| serves(&world.machine, space));

    assert_eq!(served, [true, false, false, false]);
}
