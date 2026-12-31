// SPDX-License-Identifier: Apache-2.0
//! A signal of the kit, dispatched by its name.

use serde_json::{Map, Value, json};

use super::step;
use crate::driver::{Built, Driver};
use crate::kernel::KernelDriver;

/// Returns what the signal's arm makes of `given` over a fresh space: the words of what is not
/// built, or of a fault, `answered` where it is answered, and none where the step is no signal's.
fn taken(given: &Value) -> Option<String> {
    let Ok(Built::Answered(space)) = KernelDriver.new(&Map::new()) else {
        panic!("no space");
    };
    let given = given.as_object().cloned().unwrap_or_default();
    step(&space, &given).map(|taken| match taken {
        Ok(Built::NotBuilt(what)) => what,
        Ok(Built::Answered((_, observed))) => {
            format!("{}, {} entries", observed.outcome, observed.entries.len())
        }
        Err(fault) => fault.0,
    })
}

/// A heartbeat reaches its decider, a pull and a cursor their own arms, each other signal stops
/// as not built in its own words, and a step that is no signal is left to the driver's other arms.
///
/// Scenario: a fresh space given each of the five signals of §1.3 and one the kit does not name,
/// each by `bo` about `@hold1`, which does not exist, and a step of time (§1.3; §3.3). A pull and
/// a cursor are built, and neither takes a field `hold`.
///
/// Expected behavior:
/// - the heartbeat reaches the kernel's decider, which stops it as one that names no hold;
/// - progress, a wait and the unnamed signal are not built, in the words `signal <its name>`;
/// - a pull and a cursor reach their own arms, which say the field `hold` is not built;
/// - the step of time is no signal's.
#[test]
fn each_signal_is_dispatched_by_its_name_and_a_step_that_is_none_is_left() {
    let heartbeat = json!({"do": "signal", "signal": "heartbeat", "by": "bo", "hold": "@hold1"});
    assert_eq!(
        taken(&heartbeat),
        Some("signal heartbeat: a heartbeat that names no hold".to_owned())
    );
    for name in ["progress", "wait", "nudge"] {
        let signal = json!({"do": "signal", "signal": name, "by": "bo", "hold": "@hold1"});
        assert_eq!(taken(&signal), Some(format!("signal {name}")), "{name}");
    }
    for name in ["cursor", "pull"] {
        let signal = json!({"do": "signal", "signal": name, "by": "bo", "hold": "@hold1"});
        assert_eq!(
            taken(&signal),
            Some(format!("signal {name}: the field `hold`")),
            "{name}"
        );
    }
    assert_eq!(taken(&json!({"do": "time", "advance": 5})), None);
}

/// A step of a signal that names none is no signal of the kit, and is not built in words that say
/// so.
///
/// Scenario: a fresh space given a signal by `bo` about `@hold1` that names no signal, and one
/// whose name is a number (§1.3).
///
/// Expected behavior:
/// - each is not built, in the words of a signal that names none.
#[test]
fn a_signal_that_names_none_is_not_built() {
    for signal in [
        json!({"do": "signal", "by": "bo", "hold": "@hold1"}),
        json!({"do": "signal", "signal": 7, "by": "bo", "hold": "@hold1"}),
    ] {
        assert_eq!(taken(&signal), Some(super::NAMELESS.to_owned()), "{signal}");
    }
}

/// Returns a space whose guards have no line but repeats, in which bo took `agent/bo`, ana took
/// `agent/ana`, bo sent `x` to `agent/ana`, and ana took `task-1`.
fn held() -> crate::kernel::Kernel {
    use crate::kernel::tests::{after, unlined};
    after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "send", "by": "bo", "as": "agent/bo", "to": "agent/ana", "content": "x"}),
            json!({"do": "act", "act": "take", "by": "ana", "as": "agent/ana", "task": "task-1"}),
        ],
    )
}

/// A pull and a cursor are heard by their deciders, and what each keeps is folded into the space;
/// a refused one is observed refused, with its refusal.
///
/// Scenario: ana holds `task-1` at `agent/ana` (§4.6). She pulls `u` fetching nothing, then pulls
/// `u` fetching `task-1`, and shows her cursor through `task-1`.
///
/// Expected behavior:
/// - the pull fetching nothing is observed `refused`, `fetch_unnamed`;
/// - the pull fetching `task-1` is observed `ok`, and the space keeps one turn;
/// - the cursor is observed `ok`, and the space keeps one task as shown.
#[test]
fn a_pull_and_a_cursor_are_heard_and_folded_and_a_refused_one_is_observed_refused() {
    let space = held();
    let signal = |given: Value| given.as_object().cloned().unwrap_or_default();

    let unnamed = step(
        &space,
        &signal(
            json!({"do": "signal", "signal": "pull", "by": "ana", "as": "agent/ana", "turn": "u", "fetch": []}),
        ),
    );
    let pulled = step(
        &space,
        &signal(
            json!({"do": "signal", "signal": "pull", "by": "ana", "as": "agent/ana", "turn": "u", "fetch": ["task-1"]}),
        ),
    );
    let Some(Ok(Built::Answered((space, pull)))) = pulled else {
        panic!("the pull was not heard: {pulled:?}");
    };
    let shown = step(
        &space,
        &signal(json!({"do": "signal", "signal": "cursor", "by": "ana", "shown": "task-1"})),
    );
    let Some(Ok(Built::Answered((space, cursor)))) = shown else {
        panic!("the cursor was not heard: {shown:?}");
    };

    let refused = match unnamed {
        Some(Ok(Built::Answered((_, observed)))) => Some((
            observed.outcome,
            observed.refusal.map(|refusal| refusal.to_string()),
        )),
        Some(Ok(Built::NotBuilt(_)) | Err(_)) | None => None,
    };
    assert_eq!(
        refused.as_ref().map(|(outcome, _)| outcome.as_str()),
        Some("refused")
    );
    assert!(
        refused
            .and_then(|(_, refusal)| refusal)
            .is_some_and(|refusal| refusal.contains("fetch_unnamed"))
    );
    assert_eq!((pull.outcome.as_str(), space.state.turns.len()), ("ok", 1));
    assert_eq!(
        (cursor.outcome.as_str(), space.state.reported.len()),
        ("ok", 1)
    );
}
