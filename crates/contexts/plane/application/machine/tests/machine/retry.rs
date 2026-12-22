// SPDX-License-Identifier: Apache-2.0
//! A retry under an act's id, through the machine on the embedded store (§8.1, step 2; §9, clause
//! 3): a client that lost its answer, by a reply lost on its way back, by its own end or by the
//! machine's, makes the act again under its id and is answered with the first act, its own entry
//! where it landed a take on its way, and never another author's under the same id; a second act
//! is never made, whichever of two writers commits first; and another act under the id is refused
//! `id_conflict`, writing nothing.

use kernel::acts::Made;
use kernel::shape::act::Act;
use kernel::shape::ask::Verdict;
use kernel::shape::ledger::{Digest, Entry, Id, Outcome};
use kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_machine::{Admission, BLOCK, Failed};
use store::{Anchor, Error};
use store_suite::Point as Lost;

use crate::moving::Point;
use crate::space::{
    World, agent, answer, answered, declare, lines, made, name, principal, register, send,
};

/// A space where the owner declared `agent`, and `bo` and `ana` each took a seat of it.
fn registered(place: &str) -> World {
    let mut world = World::new(place, lines());
    for (who, stated) in [
        ("owner", declare()),
        ("bo", register("bo")),
        ("ana", register("ana")),
    ] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// `ana`'s send of `content` to `agent/bo`, as `agent/ana`, under the id `send-1`, whose digest
/// is its content, as a client makes the id and the digest before it sends.
fn sending(content: &str) -> Made {
    Made {
        digest: Digest(content.to_owned()),
        ..made(
            "ana",
            Some(agent("ana")),
            "send-1",
            send(agent("bo"), content),
        )
    }
}

/// What the world's machine answers `made`, made by `who`.
fn by(world: &World, who: &str, made: &Made) -> Result<Admission, Failed> {
    answered(world.machine.admit(&principal(who), made, b"content"))
}

/// What a retry's receipt names, where the act was answered as a retry; none otherwise.
fn retried(came: &Result<Admission, Failed>) -> Option<Referred> {
    match came {
        Ok(Admission::Retried { verdict }) => verdict.receipt.clone().map(|receipt| receipt.refers),
        Ok(
            Admission::Landed { .. }
            | Admission::Refused { .. }
            | Admission::Chartered { .. }
            | Admission::LimitChartered { .. },
        )
        | Err(_) => None,
    }
}

/// The ids of the ledger's entries, in revision order.
fn ids(world: &World) -> Vec<String> {
    world.ledger().into_iter().map(|entry| entry.id.0).collect()
}

/// The fact the ledger's entry under `id` made last: a send's task, a take's hold.
fn made_under(world: &World, id: &str) -> Option<Referred> {
    let ledger = world.ledger();
    let entry = ledger.iter().find(|entry| entry.id.0 == id)?;
    entry
        .effects
        .last()
        .map(|effect| Referred::One(effect.fact.clone()))
}

/// The ledger's entries under `id`, in revision order.
fn under(world: &World, id: &str) -> Vec<Entry> {
    (world.ledger().into_iter())
        .filter(|entry| entry.id.0 == id)
        .collect()
}

/// What a retry is answered with: the act's own entry, `own`, as recorded, and what it answered,
/// carrying nothing else.
fn as_recorded(own: Entry, receipt: Option<Receipt>) -> Admission {
    Admission::Retried {
        verdict: Box::new(Verdict {
            due: Vec::new(),
            landed: None,
            act: Ok(own),
            follows: Vec::new(),
            facts: Vec::new(),
            measures: Vec::new(),
            budgets: Vec::new(),
            heads: Vec::new(),
            turns: Vec::new(),
            receipt,
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: true,
        }),
    }
}

/// A send whose answer was lost on its way back is made again under its id and answered with
/// the one act: nothing is written, no id is made and no revision issued.
///
/// Scenario: the store commits `ana`'s send of `status?` under `send-1`, and its answer is lost
/// (the suite's `BeforeTheAnswer`); her client, told only that the send may have landed, makes it
/// again under `send-1` with the same digest (§8.1, steps 2 and 6; §11, P7: one act for each
/// author and id, which a retry returns, writing nothing).
///
/// Expected behavior:
/// - the first is answered unsure, with the store's `Unavailable`;
/// - the retry is answered as a retry, naming `task-1`, the task the send opened;
/// - the ledger and the anchor are as the first send left them, its entry once in the ledger.
#[test]
fn a_send_whose_answer_was_lost_is_answered_again_with_the_one_act() {
    let world = registered("the answer to a send lost");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = by(&world, "ana", &sending("status?"));
    let (ledger, anchor) = (world.ledger(), answered(world.anchor().read()));
    let again = by(&world, "ana", &sending("status?"));

    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(
        retried(&again),
        Some(Referred::One(Id("task-1".to_owned())))
    );
    assert_eq!(
        (world.ledger(), answered(world.anchor().read())),
        (ledger, anchor)
    );
    assert_eq!(ids(&world), ["act-1", "act-2", "act-3", "send-1"]);
}

/// A retry with other content under the id is another act: it is refused `id_conflict`, naming
/// the task the first opened, and writes nothing.
///
/// Scenario: `ana` sends `status?` under `send-1`, which lands, and then sends `are you there?`
/// under `send-1`, with its own digest (§8.1, step 2; §9, clause 3; §11, P7).
///
/// Expected behavior:
/// - the second is refused `id_conflict`, naming `task-1`, with nothing committed on its way;
/// - it is counted, as every refusal is, once;
/// - the ledger is as the first send left it.
#[test]
fn a_retry_with_other_content_is_refused_id_conflict_and_writes_nothing() {
    let world = registered("reworded");
    let first = by(&world, "ana", &sending("status?"));
    let ledger = world.ledger();

    let again = by(&world, "ana", &sending("are you there?"));

    assert!(matches!(first, Ok(Admission::Landed { .. })));
    let Ok(Admission::Refused {
        verdict,
        at,
        counted,
    }) = again
    else {
        panic!("not refused: {again:?}");
    };
    let conflict = Refusal {
        code: name("id_conflict"),
        rule: None,
        values: Values::Recorded(Id("task-1".to_owned())),
    };
    assert_eq!((verdict.act.err(), at, counted), (Some(conflict), None, 1));
    assert_eq!(world.ledger(), ledger);
}

/// A machine that ends between its commit and its answer leaves the one act it committed, which
/// the retry finds through the machine that serves the space next.
///
/// Scenario: the store commits `ana`'s send under `send-1` and the machine's answer never comes
/// back, as when its process ends after the commit (the suite's `BeforeTheAnswer`); her client
/// makes the send again under `send-1` through another machine on the same store and anchor, as
/// after a restart (§8.1, steps 2 and 6; §11, P7).
///
/// Expected behavior:
/// - the first is answered unsure;
/// - the retry, through the other machine, is answered as a retry, naming the task the ledger's
///   one send opened;
/// - the ledger holds the send once.
#[test]
fn a_machine_that_ends_between_its_commit_and_its_answer_leaves_one_act_to_the_retry() {
    let world = registered("killed");
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = by(&world, "ana", &sending("status?"));
    let restarted = world.another();
    let again = answered(restarted.admit(&principal("ana"), &sending("status?"), b"content"));

    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(retried(&again), made_under(&world, "send-1"));
    assert_eq!(ids(&world), ["act-1", "act-2", "act-3", "send-1"]);
}

/// A machine that ends before its commit leaves nothing, and the retry makes the one act, under
/// an id of a task never made before.
///
/// Scenario: `ana`'s send under `send-1` fails before the store commits it (the suite's
/// `BeforeTheCommit`), which the machine cannot tell from a lost answer; her client makes the send
/// again under `send-1` through another machine on the same store and anchor (§8.1, steps 2 and 6;
/// §9, clause 3; §11, P7).
///
/// Expected behavior:
/// - the first is answered unsure;
/// - the retry lands as the act, and opens `task-65`: the first machine moved the anchor a block
///   ahead of `task-1` before the commit that failed, and the other takes what it reads of the anchor
///   as used, so no id is made twice whether or not a commit landed;
/// - the ledger holds the send once.
#[test]
fn a_machine_that_ends_before_its_commit_leaves_the_retry_to_make_the_one_act() {
    let world = registered("unmade");
    world.machine.store().inner().arm(Lost::BeforeTheCommit);

    let first = by(&world, "ana", &sending("status?"));
    let restarted = world.another();
    let again = answered(restarted.admit(&principal("ana"), &sending("status?"), b"content"));

    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    let Ok(Admission::Landed { verdict, .. }) = again else {
        panic!("the retry did not land: {again:?}");
    };
    let opened = verdict.receipt.map(|receipt| receipt.refers);
    let past = format!("task-{}", BLOCK + 1);
    assert_eq!(opened, Some(Referred::One(Id(past))));
    assert_eq!(ids(&world), ["act-1", "act-2", "act-3", "send-1"]);
}

/// Two sends under one key at once make one act: the one whose commit finds the head moved decides
/// again, finds the other's act under its key, and is answered as its retry.
///
/// Scenario: as `ana`'s send under `send-1` is about to commit, another machine on the same store
/// and anchor commits the same send under `send-1`, as a client that sent twice to two machines
/// would (§8.1, steps 2 and 6; §9, clause 2; §11, P7).
///
/// Expected behavior:
/// - the other's lands;
/// - the first's commit is not made: it is answered as a retry, naming the task the other's opened;
/// - the ledger holds the send once.
#[test]
fn two_sends_under_one_key_at_once_make_one_act_and_the_later_is_its_retry() {
    let world = registered("racing");
    let another = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let came = answered(another.admit(&principal("ana"), &sending("status?"), b"content"));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    });

    let came = by(&world, "ana", &sending("status?"));

    assert_eq!(retried(&came), made_under(&world, "send-1"));
    assert!(retried(&came).is_some());
    assert_eq!(ids(&world), ["act-1", "act-2", "act-3", "send-1"]);
}

/// A take of a seat made as no seat is retried through the machine under the seat it takes, the
/// author its entry is recorded under.
///
/// Scenario: the store commits `cy`'s take of `agent/cy` in its own name, as no seat, under
/// `take-1`, and its answer is lost; `cy` makes the take again under `take-1` (§8.1, step 2;
/// §9, clause 3; §11, P7).
///
/// Expected behavior:
/// - the first is answered unsure;
/// - the retry is answered as a retry, naming the hold the take began;
/// - the ledger holds the take once.
#[test]
fn a_take_made_as_no_seat_is_retried_under_the_seat_it_takes() {
    let mut world = World::new("taken", lines());
    assert!(matches!(
        world.act("owner", None, declare()),
        Ok(Admission::Landed { .. })
    ));
    let take = Made {
        digest: Digest("cy's take".to_owned()),
        ..made("cy", None, "take-1", register("cy"))
    };
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = by(&world, "cy", &take);
    let again = by(&world, "cy", &take);

    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    assert_eq!(retried(&again), made_under(&world, "take-1"));
    assert!(retried(&again).is_some());
    assert_eq!(ids(&world), ["act-1", "take-1"]);
}

/// An answer that landed a take on its way is retried as the answer: its own entry, never the take
/// recorded before it under its id, and nothing is written.
///
/// Scenario: `ana` sends `status?` to `agent/bo`, which opens `task-1`; `bo` answers `task-1`,
/// which he has not taken, under `answer-1`, so the answer lands a take of it on its way, both
/// entries under its key; the store commits it and its answer is lost (the suite's
/// `BeforeTheAnswer`); `bo` makes the answer again under `answer-1`, with the same digest (§8.1,
/// step 2; §9, clause 3; §11, P7).
///
/// Expected behavior:
/// - the first is answered unsure, with the store's `Unavailable`;
/// - the ledger holds a take and then the answer under `answer-1`;
/// - the retry is answered as a retry with the answer's own entry as the ledger holds it, no
///   receipt, and nothing else;
/// - the ledger is as the first left it.
#[test]
fn an_answer_that_landed_a_take_is_retried_as_the_answer_and_never_the_take() {
    let world = registered("answered");
    let sent = by(&world, "ana", &sending("status?"));
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    let answering = Made {
        digest: Digest("on main".to_owned()),
        ..made("bo", Some(agent("bo")), "answer-1", answer("task-1"))
    };
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);

    let first = by(&world, "bo", &answering);
    let (ledger, recorded) = (world.ledger(), under(&world, "answer-1"));
    let again = by(&world, "bo", &answering);

    assert_eq!(first, Err(Failed::Unsure(Error::Unavailable)));
    let acts: Vec<Act> = recorded.iter().map(|entry| entry.act).collect();
    assert_eq!(acts, [Act::Take, Act::Answer]);
    let own = recorded.last().cloned().unwrap();
    assert_eq!(again, Ok(as_recorded(own, None)));
    assert_eq!(world.ledger(), ledger);
}

/// Two authors under one id are two acts, and a retry by one is answered with its own act, never
/// the other's: a retry reads only the entries recorded under its own key.
///
/// Scenario: `ana` sends `status?` to `agent/bo` under `send-1`, which opens `task-1`; `bo` then
/// sends `and you?` to `agent/ana` under `send-1` too, an id that is his as much as hers; `ana`
/// makes her send again under `send-1`, with its digest (§8.1, step 2; §9, clause 3; §11, P7: one
/// act for each author and id).
///
/// Expected behavior:
/// - `bo`'s send lands as an act of its own, opening `task-2`;
/// - `ana`'s retry is answered as a retry with her own entry under `send-1`, naming `task-1`;
/// - the ledger is as `bo`'s send left it, with the two sends under `send-1`, hers first.
#[test]
fn two_authors_under_one_id_are_two_acts_and_a_retry_is_answered_with_its_own() {
    let world = registered("two authors");
    let sent = by(&world, "ana", &sending("status?"));
    assert!(matches!(sent, Ok(Admission::Landed { .. })), "{sent:?}");
    let his = Made {
        digest: Digest("and you?".to_owned()),
        ..made(
            "bo",
            Some(agent("bo")),
            "send-1",
            send(agent("ana"), "and you?"),
        )
    };

    let other = by(&world, "bo", &his);
    let ledger = world.ledger();
    let again = by(&world, "ana", &sending("status?"));

    let Ok(Admission::Landed { verdict, .. }) = other else {
        panic!("bo's send did not land: {other:?}");
    };
    let opened = verdict.receipt.map(|receipt| receipt.refers);
    assert_eq!(opened, Some(Referred::One(Id("task-2".to_owned()))));
    let recorded = under(&world, "send-1");
    let digests: Vec<&str> = (recorded.iter())
        .map(|entry| entry.digest.0.as_str())
        .collect();
    assert_eq!(digests, ["status?", "and you?"]);
    let hers = Receipt {
        refers: Referred::One(Id("task-1".to_owned())),
        outcome: Some(Outcome::Admitted),
        wake: None,
        incarnation: None,
    };
    assert_eq!(again, Ok(as_recorded(recorded[0].clone(), Some(hers))));
    assert_eq!(world.ledger(), ledger);
}
