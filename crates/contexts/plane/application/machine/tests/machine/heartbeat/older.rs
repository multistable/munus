// SPDX-License-Identifier: Apache-2.0
//! A heartbeat kept in the spelling of a release before this one: what rests on it compares the
//! bytes the store holds, never the heartbeat spelled again.

use kernel::shape::ledger::{Signal, Time};
use munus_machine::{Pass, spell};
use store::{Beside, Keep};

use super::{SILENCE, beat, ends, head, kept, lapsed, registered};
use crate::showing::landed;
use crate::space::{agent, answered, send, space, take};

/// The heartbeat that came at 60, as the release 0.1.0-alpha.4 wrote it, in spelling 4.
const SIXTY: &[u8] = br#"{"spelling":4,"heartbeat":60}"#;

/// An act and a pass that rest on a heartbeat kept in an earlier spelling land.
///
/// Holds `addresses-stay-with-their-holder` and `nothing-stuck`.
///
/// Scenario: `agent` lapses after 90 seconds of silence; `bo` and `ana` register at 0, `ana` sends
/// `status?` to `agent/bo`, and `bo` heartbeats at 60, which the store then holds in the bytes of
/// spelling 4, as a store that an earlier release served does. At 95, past the 90 seconds of `bo`'s
/// registration and within those of his heartbeat, `bo` takes the task, his step resting on the
/// heartbeat; at 400 the courier passes, ending each registration at its last sign of life and its
/// silence (§3.2; §8.1, step 4; §8.2, step 1).
///
/// Expected behavior:
/// - `bo`'s take lands, and records no end of his registration;
/// - the pass lands, its entries the two lapses, `ana`'s and `bo`'s.
#[test]
fn what_rests_on_a_heartbeat_an_earlier_release_kept_lands() {
    let (mut world, registrations) = registered("a heartbeat of spelling 4", &["bo", "ana"]);
    let bo = registrations[0].clone();
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "status?")));
    world.at(60);
    kept(beat(&world, "bo", &bo));
    let older = store::Kept {
        at: Time(60),
        value: SIXTY.to_vec(),
        due: Some(Time(60 + SILENCE)),
    };
    let rewritten = answered(world.another().store().keep_over(
        &space(),
        (Signal::Heartbeat, &bo),
        older,
        head(&world),
        Some(&spell::beat(Time(60))),
    ));

    world.at(95);
    let taken = landed(world.act("bo", Some(agent("bo")), take("task-1")));
    world.at(400);
    let pass = world.react();

    assert_eq!(rewritten, Ok(Keep::Kept));
    assert!(taken.due.is_empty(), "{:?}", taken.due);
    assert!(matches!(pass, Ok(Pass::Landed { .. })), "{pass:?}");
    let words: Vec<String> = ends(pass).into_iter().map(|(_, word, _)| word).collect();
    assert_eq!(words, [lapsed(), lapsed()]);
}
