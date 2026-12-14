// SPDX-License-Identifier: Apache-2.0
//! A retry under an act's id (§8.1, step 2; §9, clause 3): the act's key, its author's principal
//! and seat with its id, as one function gives it for the lookup and for every entry the act
//! records; a retry under the same digest answered with the act as recorded, appending nothing; and
//! another act under the id refused `id_conflict`, or stopped where its answer is not built.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Answering, Made, Stated, Taking, recorded_under};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, NotBuilt, Verdict, kind};
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{Digest, Effect, Entry, Generation, Id, Outcome, Revision, Time};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::parties::{Attributes, Author, Credential};
use munus_kernel::shape::seats::Seat;

use crate::saying::acts::{AGENTS, send};
use crate::saying::world::{Came, World};
use crate::talk::{converse, declaration, kinds, made, name, principal, seat};

/// An act by `who`, as `at`, under the id `id`, whose digest is `digest`.
fn under(who: &str, at: Option<Seat>, id: &str, digest: &str, stated: Stated) -> Made {
    Made {
        digest: Digest(digest.to_owned()),
        ..made(who, at, id, stated)
    }
}

/// `ana`'s send of what `digest` names to `agent/bo`, as `agent/ana`, under the id `id`.
fn sent(id: &str, digest: &str) -> Made {
    let to = seat("agent", "bo");
    under(
        "ana",
        Some(seat("agent", "ana")),
        id,
        digest,
        Stated::Send(send(&to, Vec::new())),
    )
}

/// The verdict an act came to where it was admitted, gated or retried.
fn landed(came: Came) -> Verdict {
    match came {
        Ok(Ok(verdict)) => verdict,
        Ok(Err(refusal)) => panic!("refused {refusal:?}"),
        Err(what) => panic!("not built: {what:?}"),
    }
}

/// The refusal an act came to.
fn refused(came: Came) -> Refusal {
    match came {
        Ok(Err(refusal)) => refusal,
        Ok(Ok(verdict)) => panic!("not refused: {verdict:?}"),
        Err(what) => panic!("not built: {what:?}"),
    }
}

/// `id_conflict`, naming the fact `recorded`.
fn conflict(recorded: &str) -> Refusal {
    Refusal {
        code: name("id_conflict"),
        rule: None,
        values: Values::Recorded(Id(recorded.to_owned())),
    }
}

/// A retry under an act's id, with the digest it was recorded with, is answered with the act as
/// recorded, and appends nothing.
///
/// Scenario: `ana` sends `agent/bo` a task as `agent/ana` under the id `s1`, and the send is
/// made again, as a client that lost its answer makes it, under the same id and digest (§8.1,
/// step 2; §9, clause 3).
///
/// Expected behavior:
/// - the retry is answered as a retry, with the first send's own entry and its receipt, the task
///   it opened, as admitted;
/// - it appends no entry, and the space's state is as the first send left it.
#[test]
fn a_retry_under_its_id_answers_the_act_as_recorded_and_appends_nothing() {
    let mut world = World::new(&AGENTS, &[]);
    let first = landed(world.decided(&sent("s1", "x")));
    let before = world.state.clone();

    let again = landed(world.decided(&sent("s1", "x")));

    assert!(again.retried);
    assert_eq!((&again.act, &again.receipt), (&first.act, &first.receipt));
    assert_eq!(
        again.receipt,
        Some(Receipt {
            refers: Referred::One(Id("task-1".to_owned())),
            outcome: Some(Outcome::Admitted),
            wake: None,
        })
    );
    assert_eq!(again.entries().count(), 0);
    assert_eq!(world.state, before);
}

/// Another act under an id already recorded, by its digest or by its word, is refused
/// `id_conflict`, naming what the act recorded refers to, and appends nothing.
///
/// Scenario: `ana` sends `agent/bo` a task under `s1`, and sends again under `s1` with other
/// words; `bo` takes the task under `k`, and then answers it under `k`, with the same digest as
/// the take's, as a caller whose digest leaves out the act's word would (§8.1, step 2; §9,
/// clause 3).
///
/// Expected behavior:
/// - the reworded send is refused `id_conflict`, naming `task-1`, the task the first opened;
/// - the answer is refused `id_conflict`, naming `task-1`, the task the take took;
/// - neither appends an entry.
#[test]
fn another_act_under_an_id_already_recorded_is_refused_naming_what_the_act_refers_to() {
    let mut world = World::new(&AGENTS, &[]);
    landed(world.decided(&sent("s1", "x")));
    let task = Id("task-1".to_owned());
    let bo = Some(seat("agent", "bo"));
    landed(world.decided(&under(
        "bo",
        bo.clone(),
        "k",
        "d",
        Stated::Take(Taking::Task(task.clone())),
    )));
    let before = world.state.entries.len();

    let reworded = refused(world.decided(&sent("s1", "other words")));
    let answered = refused(world.decided(&under(
        "bo",
        bo,
        "k",
        "d",
        Stated::Answer(Answering::Task(task)),
    )));

    assert_eq!(
        (reworded, answered),
        (conflict("task-1"), conflict("task-1"))
    );
    assert_eq!(world.state.entries.len(), before);
}

/// A take of a seat made as no seat is looked up under the seat it takes, the key its entry is
/// recorded under, so that its retry finds it.
///
/// Scenario: `cy` takes `agent/cy-2` in its own name, as no seat, under the id `k`, and makes the
/// take again under `k` (§8.1, step 2; §9, clause 3: the author is the principal and the seat).
///
/// Expected behavior:
/// - the take's key is `cy` at `agent/cy-2` under `k`, and its entry is recorded under that key;
/// - the retry is answered as a retry, with the hold the take began, and appends nothing.
#[test]
fn a_take_made_as_no_seat_is_looked_up_under_the_seat_it_takes() {
    let mut world = World::new(&AGENTS, &[]);
    let taking = Stated::Take(Taking::Seat(Take {
        seat: seat("agent", "cy-2"),
        incarnation: None,
    }));
    let take = under("cy", None, "k", "d", taking);
    let first = landed(world.decided(&take));
    let before = world.state.clone();

    let again = landed(world.decided(&take));

    let key = (
        principal("cy"),
        Some(seat("agent", "cy-2")),
        Id("k".to_owned()),
    );
    assert_eq!(take.key(&principal("cy")), key);
    assert_eq!(first.act.as_ref().ok().and_then(recorded_under), Some(key));
    assert!(again.retried);
    assert_eq!(again.receipt, first.receipt);
    assert_eq!(world.state, before);
}

/// One principal at two seats is two authors: one id names an act of each.
///
/// Scenario: `ana` also takes `agent/ana-2`, and sends `agent/bo` a task as `agent/ana` and then
/// as `agent/ana-2`, each under the id `s1` and with one digest (§9, clause 3).
///
/// Expected behavior:
/// - both are admitted as acts of their own, neither a retry: the first opens `task-1`, the second
///   `task-2`.
#[test]
fn one_principal_at_two_seats_is_two_authors_of_one_id() {
    let mut world = World::new(&AGENTS, &[]);
    let second = Take {
        seat: seat("agent", "ana-2"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(second)));
    let elsewhere = Made {
        seat: Some(seat("agent", "ana-2")),
        ..sent("s1", "x")
    };

    let first = landed(world.decided(&sent("s1", "x")));
    let other = landed(world.decided(&elsewhere));

    assert_eq!((first.retried, other.retried), (false, false));
    let opened = |verdict: &Verdict| verdict.receipt.clone().map(|receipt| receipt.refers);
    assert_eq!(
        (opened(&first), opened(&other)),
        (
            Some(Referred::One(Id("task-1".to_owned()))),
            Some(Referred::One(Id("task-2".to_owned())))
        )
    );
}

/// An act that lands a take on its way is retried as the act: its answer is the act's own entry,
/// and nothing is appended.
///
/// Scenario: `ana` sends `agent/bo` a task, and `bo` answers it, untaken, under the id `a`, which
/// lands the take first; the answer is made again under `a` (§8.1, step 2; §8.4, rule 3).
///
/// Expected behavior:
/// - the first answer records the take and then the answer, both under `bo` at `agent/bo` and `a`;
/// - the retry is answered with the answer's own entry, and no receipt, as the first was;
/// - it appends nothing.
#[test]
fn an_act_that_lands_a_take_is_retried_as_the_act() {
    let mut world = World::new(&AGENTS, &[]);
    landed(world.decided(&sent("s1", "x")));
    let answer = Stated::Answer(Answering::Task(Id("task-1".to_owned())));
    let made = under("bo", Some(seat("agent", "bo")), "a", "d", answer);
    let first = landed(world.decided(&made));
    let before = world.state.clone();

    let again = landed(world.decided(&made));

    let key = Some(made.key(&principal("bo")));
    let keys = [first.landed.as_ref(), first.act.as_ref().ok()]
        .map(|entry| entry.and_then(recorded_under));
    assert_eq!(keys, [key.clone(), key]);
    assert_eq!(again.act.as_ref().map(|entry| entry.act), Ok(Act::Answer));
    assert_eq!((again.act, again.receipt), (first.act, None));
    assert_eq!(world.state, before);
}

/// A retry records nothing, what has fallen due on its author's own chain included.
///
/// Scenario: the owner declares `temp`, whose holds end 5 seconds after their take; `ana` takes
/// `temp/ana` and sends `agent/bo` a task as it under `s1`; at 10 seconds, her hold has come to its
/// term and nothing has recorded its end, and the send is made again under `s1`; then `ana` makes
/// a new send as `temp/ana` under `s2` (§8.1, steps 2 and 4; §9, clause 3).
///
/// Expected behavior:
/// - the retry is answered as a retry, and records nothing that fell due: no entry is appended;
/// - the new send records the end of her hold on its way, which was due all along.
#[test]
fn a_retry_records_nothing_of_what_is_due() {
    let mut world = termed();
    landed(world.decided(&as_temp("s1")));
    world.now = Time(10);
    let before = world.state.entries.len();

    let again = landed(world.decided(&as_temp("s1")));
    let retried = world.state.entries.len() - before;
    let _ = world.decided(&as_temp("s2"));

    assert_eq!((again.retried, again.due.len(), retried), (true, 0, 0));
    let ended = world.state.entries[before..]
        .iter()
        .any(|entry| entry.act != Act::Send);
    assert!(ended, "{:?}", &world.state.entries[before..]);
}

/// A space where the owner declares `temp`, whose holds end 5 seconds after their take, and `ana`
/// takes `temp/ana`, beside the agents of [`World::new`].
fn termed() -> World {
    let mut world = World::new(&AGENTS, &[]);
    let temp = Declaration {
        term: Some(Time(5)),
        ..declaration()
    };
    world.must(
        "owner",
        None,
        Stated::Rule(Rule::Role {
            name: name("temp"),
            declaration: temp,
        }),
    );
    world.must(
        "ana",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("temp", "ana"),
            incarnation: None,
        })),
    );
    world
}

/// `ana`'s send to `agent/bo` as `temp/ana` under the id `id`, whose digest is the id.
fn as_temp(id: &str) -> Made {
    Made {
        seat: Some(seat("temp", "ana")),
        ..sent(id, id)
    }
}

/// A refused act binds nothing: what fell due on its way is recorded as the plane's, and its id is
/// decided again once the act can be admitted.
///
/// Scenario: in [`termed`]'s space, at 10 seconds `ana`'s hold of `temp/ana` has come to its term,
/// and she sends as `temp/ana` under `s1`, which records the hold's end on its way; she then takes
/// `temp/ana` again and sends as it under `s1`, with the same digest (§8.1, steps 2 and 4; §9,
/// clause 3: only an admitted or a gated act is remembered).
///
/// Expected behavior:
/// - the first is refused `not_holder`, and the end of her hold is recorded on its way, under the
///   plane's own key;
/// - the second is admitted as an act of its own, not a retry, and opens a task.
#[test]
fn a_refused_act_binds_nothing_and_its_id_is_decided_again() {
    let mut world = termed();
    world.now = Time(10);
    let before = world.state.entries.len();

    let first = refused(world.decided(&as_temp("s1")));
    let fell = world.state.entries[before..].to_vec();
    world.must(
        "ana",
        None,
        Stated::Take(Taking::Seat(Take {
            seat: seat("temp", "ana"),
            incarnation: None,
        })),
    );
    let again = landed(world.decided(&as_temp("s1")));

    assert_eq!((first.code, fell.is_empty()), (name("not_holder"), false));
    assert!(
        fell.iter().all(|entry| recorded_under(entry).is_none()),
        "{fell:?}"
    );
    assert!(!again.retried);
    assert!(again.receipt.is_some());
}

/// A table world in which `ana` is her credential's principal and `recorded` is the one entry under
/// her key at `agent/ana` and the id `s1`.
fn holding(recorded: &Entry) -> Answers {
    let mut world = Answers::default();
    world.put::<kind::Principal>(
        Credential("ana".to_owned()),
        (principal("ana"), Attributes::new()),
    );
    let key = (
        principal("ana"),
        Some(seat("agent", "ana")),
        Id("s1".to_owned()),
    );
    world.put::<kind::Entry>(key, Some(recorded.clone()));
    world.put::<kind::Entries>(Id("s1".to_owned()), vec![recorded.clone()]);
    world.put::<kind::Task>(Id("task-1".to_owned()), None);
    world
}

/// `ana`'s entry of the act `act` at `agent/ana` under `s1`, whose digest is that of [`sent`]'s,
/// recorded with `outcome` over the facts `effects`.
fn entry(act: Act, outcome: Outcome, effects: &[&str]) -> Entry {
    Entry {
        generation: Generation(1),
        revision: Revision(5),
        time: Time(0),
        author: Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        },
        act,
        declared: Declared::default(),
        id: Id("s1".to_owned()),
        digest: Digest("x".to_owned()),
        outcome,
        effects: effects
            .iter()
            .map(|fact| Effect::from(Id((*fact).to_owned())))
            .collect(),
    }
}

/// A retry asks, once its principal is known, the entry under its key, then every entry under its
/// id, then the task its send opened, for the wake decided of it, and nothing of the act's own
/// checks.
///
/// Scenario: a table world in which `ana`'s send under `s1` is recorded, opening `task-1`, which
/// the world no longer holds, and the send is made again (§8.1, step 2; §8.4, rule 7).
///
/// Expected behavior:
/// - it takes four rounds: the principal, the entry under its key, the entries under its id, and
///   the task;
/// - it is answered as a retry, with the task the send opened.
#[test]
fn a_retry_asks_its_entry_then_the_entries_under_its_id_and_nothing_of_its_checks() {
    let recorded = entry(Act::Send, Outcome::Admitted, &["message-1", "task-1"]);

    let (decided, rounds) = converse::<Admit>(&sent("s1", "x"), &holding(&recorded));

    assert_eq!(kinds(&rounds), ["Principal", "Entry", "Entries", "Task"]);
    let decided = decided.unwrap();
    assert!(decided.retried);
    assert_eq!(
        decided.receipt.map(|receipt| receipt.refers),
        Some(Referred::One(Id("task-1".to_owned())))
    );
}

/// Where what an act answered cannot be read again from its entries, its retry stops as not built,
/// and never passes.
///
/// Scenario: a table of acts recorded under `ana`'s key at `agent/ana` and `s1`, each with the send
/// made again under `s1`: a gated act, which may have passed since; a message that joined a task,
/// whose entry names the task alone; and an answer, under whose id a send of other words is made,
/// the answer referring to no fact for the refusal to name (§8.1, step 2). What varies is the
/// entry, and for the last the digest.
///
/// Expected behavior:
/// - each stops as not built, in the words of what is not built.
#[test]
fn a_retry_whose_answer_its_entries_do_not_say_stops_as_not_built() {
    let table = [
        (
            entry(Act::Send, Outcome::Gated, &["gated-1"]),
            "x",
            "a retry of a gated act, which may have passed since (§8.1, step 2)",
        ),
        (
            entry(Act::Send, Outcome::Admitted, &["task-1"]),
            "x",
            "a retry of a message that joined a task, whose entry names the task and not the message it answered with",
        ),
        (
            entry(Act::Answer, Outcome::Admitted, &["task-1"]),
            "other words",
            "another act under the id of an act that answered with no fact, whose refusal names what that act refers to",
        ),
    ];
    for (recorded, digest, why) in table {
        let (decided, _) = converse::<Admit>(&sent("s1", digest), &holding(&recorded));
        assert_eq!(decided.map(|_| ()), Err(NotBuilt(why)), "{why}");
    }
}
