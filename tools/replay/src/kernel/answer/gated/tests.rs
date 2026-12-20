// SPDX-License-Identifier: Apache-2.0
//! The driver's answers about gated acts: the act by its id, a plan by its seat and its digest, a
//! plan's digest, the repeats guard's count of the messages that wait at their gates, and the
//! rules a step that states a gate is answered with.

use kernel::project::Project;
use kernel::shape::act::{Act, Form, Gated, Opens};
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Digest, Generation, Grouped, Id, Measure, Name, Space, Time};
use kernel::shape::parties::{Party, Principal};
use kernel::shape::rules::{Effect, Gate, Layer, Reads, RolloutState, Scope};
use kernel::shape::seats::Seat;
use serde_json::{Value, json};

use crate::driver::Built;
use crate::form::Query;
use crate::kernel::answer::gated::plan_digest;
use crate::kernel::answer::{Handed, answer};
use crate::kernel::tests::{after, gated_send as waiting, unlined};
use crate::kernel::{Kernel, Seeing, read, spell};

/// Returns the seat the kit writes as `text`, in the kit's space.
fn seat(text: &str) -> Seat {
    spell::seat(&json!(text), &Space(Name("kit".to_owned()))).unwrap()
}

/// Returns the driver's answer to `question` over `space`.
fn answered(space: &Kernel, question: &Question) -> Answers {
    let mut into = Answers::default();
    answer(space, &mut Handed::new(), question, &mut into).unwrap();
    into
}

/// The group of the repeats guard of ana's messages of `x` to bo, about nothing, at `now`.
fn group(now: u64) -> (Measure, Vec<Grouped>, Time) {
    (
        Measure {
            name: Name("repeats".to_owned()),
        },
        vec![
            Grouped::Party(Party::Seat(seat("agent/ana"))),
            Grouped::Party(Party::Seat(seat("agent/bo"))),
            Grouped::Digest(Digest(crate::names::canonical(&json!("x")))),
            Grouped::About(None),
        ],
        Time(now),
    )
}

/// A message that waits at its gate counts for the repeats guard from its admission, within the
/// window, and the count besides it leaves it out.
///
/// Scenario: in the space where ana's send of `x` to bo waits at its gate as `gated act-1`,
/// admitted at 0, the driver counts ana's group of the repeats guard to bo at 0 and a day later,
/// and at 0 besides `gated act-1` and besides another id (§6.7: a message counts while it waits
/// at its gate; §5: the repeats guard leaves the act itself out).
///
/// Expected behavior:
/// - at 0 the count is 1, and a day later, at the window's length, it is 0;
/// - besides `gated act-1` the count is 0, and besides any other id it is 1.
#[test]
fn a_message_waiting_at_its_gate_counts_for_repeats_and_the_count_besides_it_leaves_it_out() {
    let space = waiting();
    let id = Id("gated act-1".to_owned());
    let count = |now: u64| {
        *answered(&space, &Question::Measure(group(now)))
            .get::<kind::Measure>(&group(now))
            .unwrap()
    };
    let besides = |id: &Id| {
        let (measure, grouped, now) = group(0);
        let key = (measure, grouped, now, id.clone());
        *answered(&space, &Question::Without(key.clone()))
            .get::<kind::Without>(&key)
            .unwrap()
    };

    assert_eq!((count(0), count(86_400)), (1, 0));
    assert_eq!(
        (besides(&id), besides(&Id("gated act-9".to_owned()))),
        (0, 1)
    );
}

/// A gated act is answered by the id the plane made for it, and read by its author as the seat it
/// acted as.
///
/// Scenario: in the space where ana's send of `x` to bo waits at its gate as `gated act-1`, the
/// driver answers the gated act `gated act-1` and `gated act-9`, which no act made, and reads
/// `gated act-1` (§5, §8.3).
///
/// Expected behavior:
/// - `gated act-1` is the act that waits, and `gated act-9` is none;
/// - its read is its state, `waiting`, its expiry a day after its admission, and no set.
#[test]
fn a_gated_act_is_answered_by_its_id_and_read_by_its_author() {
    let space = waiting();
    let id = Id("gated act-1".to_owned());
    let missing = Id("gated act-9".to_owned());

    let found = answered(&space, &Question::Gated(id.clone()));
    let none = answered(&space, &Question::Gated(missing.clone()));
    let seen = read(
        &Seeing::<Project>::new(&space),
        &Query::Gated(Value::String(id.0.clone())),
    );

    let Some(Some(Gated::Waiting(waiting))) = found.get::<kind::Gated>(&id) else {
        panic!("no gated act waits: {found:?}");
    };
    assert_eq!(waiting.id, id);
    assert_eq!(none.get::<kind::Gated>(&missing), Some(&None));
    assert_eq!(
        seen,
        Ok(Built::Answered(
            json!({"state": "waiting", "expires": 86_400, "after": null})
        ))
    );
}

/// A step that states a gate starts from a table in which the rules that may match a send are
/// answered: the lines in force, and one enforced clause of the charter that gates so.
///
/// Scenario: the space where ana's send waits; the step's gate is an approval by cy, and then the
/// step states none (§5: an act waits because a rule says so, and the kit states what a rule
/// decided).
///
/// Expected behavior:
/// - with the gate, the table answers the rules of a send in the space: the lines in force as the
///   space started, then the charter's clause `gate`, enforced, reading nothing and gating on an
///   approval by cy;
/// - with none, the table answers nothing.
#[test]
fn a_step_that_states_a_gate_is_answered_with_one_charter_s_clause_that_gates_so() {
    let space = waiting();
    let key = (Scope::Space(Space(Name("kit".to_owned()))), Act::Send);
    let gate = Gate::Approval(vec![Principal(Name("cy".to_owned()))]);

    let ruled = super::ruled(&space, Some(gate.clone()));
    let clauses = ruled.get::<kind::Rules>(&key).unwrap();

    let (charter, lines) = clauses.split_last().unwrap();
    assert_eq!(lines, space.start.clauses().as_slice());
    assert_eq!(charter.name.0, "gate");
    assert_eq!(
        (
            charter.layer,
            charter.rollout,
            charter.reads.clone(),
            charter.effect.clone()
        ),
        (
            Layer::Charter,
            RolloutState::Enforce,
            Reads::Nothing,
            Effect::Gate(gate)
        )
    );
    assert_eq!(super::ruled(&space, None), Answers::default());
}

/// A space whose guards have no line but repeats, in which ana and bo registered their agents'
/// seats and ana planned `x` to `agent/bo`, waiting as `gated act-1`.
fn planned() -> Kernel {
    after(
        &unlined(),
        &[
            json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
            json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
            json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
            json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "plan": true}),
        ],
    )
}

/// A plan is answered by the seat it was made as and its digest: the plan that seat last made
/// under it; another seat finds none under the same digest.
///
/// Scenario: in the space where ana's plan of `x` to `agent/bo` waits as `gated act-1`, the driver
/// answers the plan under `agent/ana` and its digest, and under `agent/bo` and the same digest
/// (§5).
///
/// Expected behavior:
/// - under `agent/ana` it is `gated act-1`, which waits, opening a plan of that digest;
/// - under `agent/bo` it is none.
#[test]
fn a_plan_is_answered_by_its_seat_and_digest_and_not_for_another_seat() {
    let space = planned();
    let Some(Gated::Waiting(made)) = found_waiting(&space) else {
        panic!("no plan waits");
    };
    let Opens::Plan(opened) = &made.opens else {
        panic!("the act opens no plan");
    };
    let own = (seat("agent/ana"), opened.digest.clone());
    let other = (seat("agent/bo"), opened.digest.clone());

    let found = answered(&space, &Question::Plan(own.clone()));
    let none = answered(&space, &Question::Plan(other.clone()));

    assert_eq!(
        found.get::<kind::Plan>(&own),
        Some(&Some(Gated::Waiting(made.clone())))
    );
    assert_eq!(none.get::<kind::Plan>(&other), Some(&None));
}

/// Returns the gated act `gated act-1` of `space`.
fn found_waiting(space: &Kernel) -> Option<Gated> {
    super::found(space, &Id("gated act-1".to_owned()))
}

/// A plan's digest covers every part of its form: one form has one digest, and forms that differ
/// in the epoch alone, or in the seat alone, have two.
///
/// Scenario: the form of ana's plan of `x` to `agent/bo` against the epoch 1; the same against the
/// epoch 2; and the same made as `agent/bo` (§5; §9, clause 11).
///
/// Expected behavior:
/// - the form's digest is the same each time it is asked;
/// - the other two digests differ from it and from each other.
#[test]
fn a_plans_digest_covers_its_epoch_and_its_seat() {
    let form = Form {
        seat: seat("agent/ana"),
        to: vec![seat("agent/bo")],
        content: Digest("x".to_owned()),
        epoch: Generation(1),
        deadline: None,
        copies: 1,
        about: None,
        set: None,
        context: None,
    };
    let later = Form {
        epoch: Generation(2),
        ..form.clone()
    };
    let other = Form {
        seat: seat("agent/bo"),
        ..form.clone()
    };

    let digests = [plan_digest(&form), plan_digest(&later), plan_digest(&other)];

    assert_eq!(plan_digest(&form), digests[0]);
    assert_ne!(digests[0], digests[1]);
    assert_ne!(digests[0], digests[2]);
    assert_ne!(digests[1], digests[2]);
}
