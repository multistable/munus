// SPDX-License-Identifier: Apache-2.0
//! The world of answers a gated act's tests are asked in: ana's send of `x` to bo, which a clause
//! of the space's charter gates, and the approvals of the gated act `gated-1` it waits as.

use munus_kernel::acts::{Made, Stated, Witnessed};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::shape::act;
use munus_kernel::shape::ask::{Answers, Asked, Decider, NotBuilt, decide, kind};
use munus_kernel::shape::ledger::{Digest, Grouped, Id, Measure, Time};
use munus_kernel::shape::parties::{Attributes, Chain, Credential, Party};
use munus_kernel::shape::rules::{Clause, Effect, Gate, Layer, Modal, Reads, RolloutState};
use munus_kernel::shape::seats::{Hold, Region, Seat};

use crate::talk::{line, made, name, principal, registration, scope, seat, sending};

/// Calls `D` at `now` until it returns its output or stops as not built, answering each round's
/// questions from `world`, as `talk::converse` does at 0.
pub fn converse_at<D: Decider>(
    happened: &D::Happened,
    now: Time,
    world: &Answers,
) -> Result<D::Output, NotBuilt> {
    let mut known = Answers::default();
    for _ in 0..16 {
        match decide::<D>(happened, now, &known).unwrap() {
            Asked::Output(output) => return Ok(output),
            Asked::NotBuilt(what) => return Err(what),
            Asked::Missed(missed) => return Err(missed.stop),
            Asked::Questions(questions) => {
                for question in &questions {
                    assert!(known.fill(question, world), "no answer to {question:?}");
                }
            }
        }
    }
    panic!("no output after 16 rounds")
}

/// Returns the act that waits as `gated-1`: ana's send of `x` to bo, gated on an approval that
/// names no witness, admitted at 0 and expiring a day on.
pub fn waiting() -> act::Waiting {
    match crate::talk::gated("gated-1") {
        act::Gated::Waiting(waiting) => waiting,
        act::Gated::Passed(_) | act::Gated::Ended(_) => panic!("`talk::gated` waits"),
    }
}

/// The charter's clause in force that gates a send on an approval by `witnesses`.
pub fn gating(witnesses: &[&str]) -> Clause {
    Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: Effect::Gate(Gate::Approval(
            witnesses.iter().map(|who| principal(who)).collect(),
        )),
    }
}

/// Ana's send of `x` to bo under the id `s1`, stating no deadline and no expiry.
pub fn send() -> Made {
    made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        Stated::Send(Send {
            to: Addressed::Seat(seat("agent", "bo")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
    )
}

/// The world of `sending` with `clauses` in force, and the id `gated-1` made for a gated act.
pub fn gated_world(clauses: Vec<Clause>) -> Answers {
    let mut world = sending(clauses, 0);
    world.put::<kind::Made>((name("gated act"), 1), Id("gated-1".to_owned()));
    world
}

/// The approval of `gated-1` by `who`, as `at`, under the id `a1`.
pub fn approval(who: &str, at: Option<Seat>) -> Made {
    made(
        who,
        at,
        "a1",
        Stated::Witness(Witnessed::Approval(Id("gated-1".to_owned()))),
    )
}

/// The group the repeats guard counts at the pass of `gated-1`, and that act itself, which it leaves
/// out.
pub fn besides() -> (Measure, Vec<Grouped>, Id) {
    (
        Measure {
            name: name("repeats"),
        },
        vec![
            Grouped::Party(Party::Seat(seat("agent", "ana"))),
            Grouped::Party(Party::Seat(seat("agent", "bo"))),
            Grouped::Digest(Digest("x".to_owned())),
            Grouped::About(None),
        ],
        Id("gated-1".to_owned()),
    )
}

/// The world in which an approval of `gated` is decided: that of ana's send, with the line of the
/// repeats guard in force, `counted` messages besides it in its group, at 0 as at 10; the owner `owner`, and bo,
/// cy and dee each attending their agent's seat, no wake owed there; nothing recorded under `a1`.
pub fn approving(gated: act::Gated, counted: i64) -> Answers {
    let mut world = sending(vec![line("repeats")], 0);
    world.put::<kind::Principal>(
        Credential("owner".to_owned()),
        (principal("owner"), Attributes::new()),
    );
    world.put::<kind::Principal>(
        Credential("dee".to_owned()),
        (principal("dee"), Attributes::new()),
    );
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    for (who, revision) in [("ana", 2), ("bo", 3), ("cy", 4), ("dee", 5)] {
        let at = seat("agent", who);
        world.put::<kind::Entry>(
            (principal(who), Some(at.clone()), Id("a1".to_owned())),
            None,
        );
        world.put::<kind::Chain>(
            (principal(who), at.clone(), None),
            Some(Chain {
                registration: registration(who, &at, revision),
                binding: None,
            }),
        );
        world.put::<kind::Holders>(
            at.clone(),
            vec![Hold::Live(registration(who, &at, revision))],
        );
        world.put::<kind::Waking>(Region::Seat(at), Vec::new());
    }
    world.put::<kind::Entry>((principal("owner"), None, Id("a1".to_owned())), None);
    world.put::<kind::Gated>(Id("gated-1".to_owned()), Some(gated));
    let (measure, group, besides) = besides();
    for now in [Time(0), Time(10)] {
        let asked = (measure.clone(), group.clone(), now, besides.clone());
        world.put::<kind::Without>(asked, counted);
    }
    world.put::<kind::Holders>(
        seat("agent", "bo"),
        vec![Hold::Live(registration("bo", &seat("agent", "bo"), 3))],
    );
    world
}
