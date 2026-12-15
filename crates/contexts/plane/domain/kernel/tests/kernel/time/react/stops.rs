// SPDX-License-Identifier: Apache-2.0
//! What the courier's pass has not built (§8.2, steps 2, 3, 5 and 6, and the end of a hold's
//! source): each, where it has fallen due, holds its fact, which the pass records nothing of and
//! names, and the rest of the pass is decided without it, so that no reaction is recorded in part
//! and no fact stops the whole pass.

use munus_kernel::acts::Stated;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest};
use munus_kernel::shape::seats::Hold;
use munus_kernel::shape::task::{Reply, Task};

use super::{leased, registration};
use crate::saying::acts::sets::under;
use crate::saying::acts::{AGENTS, one, send};
use crate::saying::world::World;
use crate::talk::seat;
use crate::time::waits::gating;

/// A space under a lease of 10 that work breaks, in which ana and bo registered at 0 and ana sent
/// bo `task-1` with a deadline of 5, with `task-1` changed by `change`.
fn sent(change: fn(Task) -> Task) -> World {
    let mut world = leased(10, None, &["ana", "bo"]);
    let mut stated = send(&seat("agent", "bo"), Vec::new());
    stated.deadline = Some(Time(5));
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(stated));
    let found = world.task(&one()).cloned().expect("task-1");
    let facts = [Fact::Task(change(found))];
    world.state = munus_kernel::ledger::state::stated(std::mem::take(&mut world.state), &facts);
    world
}

/// `found` with a question open on it since 0, its time to reply by 3.
fn asked(mut found: Task) -> Task {
    if let Task::Waiting(waiting) = &mut found {
        waiting.history.pause.reply = Some(Reply {
            since: Time(0),
            by: Time(3),
            asked: munus_kernel::shape::ledger::Revision(0),
        });
    }
    found
}

/// `found` as a copy under the set `set-1`.
fn copied(mut found: Task) -> Task {
    if let Task::Waiting(waiting) = &mut found {
        waiting.history.set = Some(Id("set-1".to_owned()));
    }
    found
}

/// `found` as it is.
const fn kept(found: Task) -> Task {
    found
}

/// Each reaction a pass has not built holds its fact where it has fallen due, and the pass records
/// the reactions it has built beside it.
///
/// Scenario: under a lease of 10 that work breaks, ana and bo registered at 0, and ana sent bo
/// `task-1` with a deadline of 5; the courier passes at 100,000, past every end, where also: a
/// question on `task-1` waits since 0 for a reply by 3 (§5, step 3); `task-1` is a copy under a
/// line (steps 5 and 6); ana's registration names a source (§5, step 1); a send of ana's that a
/// charter's clause gates waits, past its expiry of 24 hours (§5, step 2). And, in a space where cy
/// sent `review/space` two copies under a line, whose copies are then taken out of the state so
/// that the set alone falls due, the courier passes past their set's deadline of 1,000 (§4.7, step
/// 5). What varies is the reaction.
///
/// Expected behavior:
/// - each pass holds one fact, the one whose reaction is not built, in words that name its step;
/// - no entry it records names that fact, which stands in the state as it stood;
/// - in each space but the set's, it records the ends it has built beside it: the ledger holds
///   more entries than before it.
#[test]
fn each_reaction_a_pass_has_not_built_holds_its_fact_and_the_rest_of_the_pass_lands() {
    let mut sourced = sent(kept);
    let ana = registration(&sourced, "ana");
    if let Some(Fact::Hold(Hold::Live(live))) = sourced.state.facts.get_mut(&ana) {
        live.source = Some(Id("a source".to_owned()));
    }
    let mut gated = sent(kept);
    gated.charter = vec![gating(&[])];
    let mut waits = send(&seat("agent", "bo"), Vec::new());
    waits.content = Digest("y".to_owned());
    gated.must("ana", Some(seat("agent", "ana")), Stated::Send(waits));
    let waiting = (gated.state.facts.iter())
        .find_map(|(id, fact)| matches!(fact, Fact::Gated(_)).then(|| id.clone()))
        .expect("a gated act");
    let mut set = under(ClosingRule::One, Rest::Cancel);
    for copy in ["task-1", "task-2"] {
        set.state.facts.remove(&Id(copy.to_owned()));
    }
    let lined = (set.state.facts.iter())
        .find_map(|(id, fact)| matches!(fact, Fact::Set(_)).then(|| id.clone()))
        .expect("a set");
    let cases = [
        (sent(asked), one(), "step 3", true),
        (sent(copied), one(), "steps 5 and 6", true),
        (sourced, ana, "its source", true),
        (gated, waiting, "step 2", true),
        (set, lined, "steps 5 and 6", false),
    ];
    for (mut world, fact, words, beside) in cases {
        let before = world.state.entries.len();
        let stood = world.state.facts.get(&fact).cloned();
        world.now = Time(100_000);

        let reacted = world
            .react()
            .expect("a pass that holds what it has not built");

        assert_eq!(reacted.held.len(), 1, "{words}: {:?}", reacted.held);
        assert_eq!(reacted.held[0].fact, fact, "{words}");
        assert!(
            reacted.held[0].words.contains(words),
            "{words}: {:?}",
            reacted.held
        );
        let named = |entry: &munus_kernel::shape::ledger::Entry| {
            entry.effects.iter().any(|effect| effect.fact == fact)
        };
        assert!(!reacted.due.iter().any(named), "{words}: {:?}", reacted.due);
        assert_eq!(world.state.facts.get(&fact), stood.as_ref(), "{words}");
        assert_eq!(world.state.entries.len() > before, beside, "{words}");
    }
}

/// A pass with nothing due records nothing, and asks the revision and what is due, then nothing.
///
/// Scenario: in the space where ana, bo, cy and di registered and ana and bo bound `review/space`,
/// with nothing but holds with no lease and no term, the courier passes at 5 (§8.2).
///
/// Expected behavior:
/// - its one round asks `Revision`, `Due` and `RunOut`; it records nothing.
#[test]
fn a_pass_with_nothing_due_asks_what_is_due_and_records_nothing() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    world.now = Time(5);
    let before = world.state.entries.len();

    let rounds = world.passes();
    let reacted = world.react().expect("a pass built");

    assert_eq!(crate::talk::kinds(&rounds), ["Revision Due RunOut"]);
    assert_eq!(reacted, munus_kernel::shape::ask::Reacted::default());
    assert_eq!(world.state.entries.len(), before);
}

/// A fact answered as due that falls due at no time is a fault of the answers, not a reaction:
/// a fact of a kind that is never due, a closed task owed no wake, and a live hold whose role has
/// neither a lease nor a term. A closed task owed a wake is no such fact: it falls due for its
/// wake alone (§8.4, rule 7).
///
/// Scenario: the pass is decided at 5 on answers that give the revision, the role `agent`, which
/// has neither a lease nor a term, and, as due, in turn: the role itself; `task-1`, which ana sent
/// bo, asking for no wake, and then canceled; ana's live registration of `agent/ana`; and the same
/// closed task, given a wake granted at 0 and owed, its next call at 5 (§8.2).
///
/// Expected behavior:
/// - the decisions on the role, on the closed task owed no wake and on the registration are each
///   a fault, in words that say the fact falls due at no time;
/// - the decision on the closed task owed a wake is no fault.
#[test]
fn a_fact_answered_as_due_that_falls_due_at_no_time_is_a_fault() {
    use munus_kernel::acts::Canceling;
    use munus_kernel::react::React;
    use munus_kernel::saying::task;
    use munus_kernel::shape::ask::{Answers, decide, kind};
    use munus_kernel::shape::ledger::{Bookmark, Generation, Revision};
    use munus_kernel::shape::task::{Granted, Owed, Wake};
    let mut canceled = sent(kept);
    canceled.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Cancel(Canceling::Task(one())),
    );
    let closed = canceled.task(&one()).cloned().expect("task-1");
    let live = crate::talk::registration("ana", &seat("agent", "ana"), 1);
    let agent = crate::talk::agent();
    let owed = match closed.clone() {
        Task::Closed(mut ended) => {
            ended.history.wake = Some(Wake::Granted(Granted {
                at: Time(0),
                ends: Time(900),
                owed: Some(Owed {
                    calls: 0,
                    next: Some(Time(5)),
                }),
            }));
            Task::Closed(ended)
        }
        found @ (Task::Waiting(_) | Task::Gated(_) | Task::Taken(_) | Task::Working(_)) => {
            panic!("task-1 is not closed: {found:?}")
        }
    };
    assert_eq!(task::history(&closed).wake, None);
    assert_eq!(munus_kernel::seats::read::due(&agent, &live), None);

    let decided: Vec<_> = [
        Fact::Role(agent.clone()),
        Fact::Task(closed),
        Fact::Hold(Hold::Live(live)),
        Fact::Task(owed),
    ]
    .into_iter()
    .map(|due| {
        let mut known = Answers::default();
        known.put::<kind::Revision>(
            (),
            Bookmark {
                generation: Generation(1),
                revision: Revision(1),
            },
        );
        known.put::<kind::Role>(crate::talk::name("agent"), Some(agent.clone()));
        known.put::<kind::Due>(Time(5), vec![due]);
        decide::<React>(&crate::talk::space(), Time(5), &known)
    })
    .collect();

    let faults: Vec<bool> = (decided.iter())
        .map(|decided| {
            matches!(decided, Err(fault) if fault.0 == "a fact answered as due that falls due at no time")
        })
        .collect();
    assert_eq!(faults, [true, true, true, false], "{decided:?}");
}
