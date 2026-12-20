// SPDX-License-Identifier: Apache-2.0
//! An answer of an ask (§4.3, §4.7, §8.1): made under a member's seat, counted once for each
//! principal, its latest kind replacing its earlier one; the set's close where it meets the line;
//! an answer after the close, late; and its refusals in §8.1's order.

use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::saying::ask::Answer;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ledger::{Digest, Fact, Outcome, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::saying::{ClosingRule, Counted, Ending, Rest, Set, SetDefault};
use munus_kernel::shape::seats::Seat;
use munus_kernel::shape::turn::{Item, Served};

use super::{asking, id, members, set, stated};
use crate::saying::acts::{AGENTS, bare, by, refusal, words};
use crate::saying::world::{Came, World};
use crate::talk::{kinds, name, principal, seat};

/// An answer of `set-1` of `kind`.
fn answer(kind: &str) -> Stated {
    Stated::Answer(Answering::Set(Answer {
        set: id("set-1"),
        kind: name(kind),
    }))
}

/// A space of the agents ana, bo, cy and di, in which engine attends `agent/k1` and `agent/k2`, a
/// registration of each, and ana has asked `agent/bo`, expecting `agent/k1`, `agent/k2` and
/// `agent/cy`, under `line`, its deadline at 100.
fn asked(line: ClosingRule) -> World {
    let mut world = World::new(&AGENTS, &[]);
    for point in ["k1", "k2"] {
        let take = Take {
            seat: seat("agent", point),
            incarnation: None,
        };
        world.must("engine", None, Stated::Take(Taking::Seat(take)));
    }
    let mut ask = asking(&seat("agent", "bo"), &members(&["k1", "k2", "cy"]), line);
    ask.deadline = Some(Time(100));
    world.must("ana", Some(seat("agent", "ana")), stated(ask));
    world
}

/// What `who` came to, answering `set-1` of `kind` as `at`.
fn answered(world: &mut World, who: &str, at: &Seat, kind: &str) -> Came {
    world.act(who, Some(at.clone()), answer(kind))
}

/// What the ask's set counts.
fn counted(world: &World) -> Counted {
    match set(world) {
        Set::Open(open) => open.tally.counted,
        Set::Closed(closed) => closed.tally.counted,
    }
}

/// An answer of an ask counts its principal once, under whichever member it is made, its latest
/// kind replacing its earlier one, and leaves no message.
///
/// Scenario: engine attends `agent/k1` and `agent/k2`; ana asks `agent/bo`, expecting `agent/k1`,
/// `agent/k2` and `agent/cy`, under `k_of_n(2)`; engine answers `no` as `agent/k1`, then `yes` as
/// `agent/k2` (§4.7: "A later answer by the same principal replaces its earlier one until the
/// close, under whichever member of the expected set it was made"; §1.1's table of entries, by
/// which an answer of an ask names its set alone and leaves no message).
///
/// Expected behavior:
/// - engine's second answer is one entry, `answer`, by engine as `agent/k2`, stating `yes` and
///   naming `set-1`;
/// - it makes no message and keeps no work;
/// - the set is open, counting engine once, with `yes`.
#[test]
fn an_answer_counts_its_principal_once_with_its_latest_kind_and_leaves_no_message() {
    let mut world = asked(ClosingRule::KOfN(2));
    let k2 = seat("agent", "k2");
    answered(&mut world, "engine", &seat("agent", "k1"), "no")
        .unwrap()
        .unwrap();

    let again = answered(&mut world, "engine", &k2, "yes");

    let Ok(Ok(again)) = again else {
        panic!("not admitted: {again:?}");
    };
    let entry = again.act.as_ref().expect("an entry");
    assert_eq!(
        (
            entry.act,
            &entry.author,
            &entry.declared.said,
            entry
                .effects
                .iter()
                .map(|effect| &effect.fact)
                .collect::<Vec<_>>()
        ),
        (
            Act::Answer,
            &Author::Principal {
                principal: principal("engine"),
                seat: k2,
                capacity: None,
                chain: Vec::new(),
            },
            &vec![bare("yes")],
            vec![&id("set-1")]
        )
    );
    assert!(
        !again
            .facts
            .iter()
            .any(|fact| matches!(fact, Fact::Message(_)))
    );
    assert_eq!(again.worked, None);
    assert!(matches!(set(&world), Set::Open(_)));
    assert_eq!(
        counted(&world),
        Counted::Answers(vec![(principal("engine"), name("yes"))])
    );
}

/// The answer that meets an ask's line closes its set in its step, and tells the asker its one
/// ending.
///
/// Scenario: engine attends `agent/k1` and `agent/k2`; ana asks `agent/bo`, expecting `agent/k1`,
/// `agent/k2` and `agent/cy`, under `k_of_n(2)`; engine answers `no` as `agent/k1` and `yes` as
/// `agent/k2`; then cy answers as `agent/cy` (§4.7; §8.2: a set whose line is met closes in the step
/// of the answer that meets it).
///
/// Expected behavior:
/// - cy's answer is followed by the plane's `close`, stating `completed` and naming `set-1`,
///   applied and due now;
/// - `ending` of `set-1` is served to `agent/ana`, and nothing else;
/// - the set is closed `completed`, counting engine with `yes` and cy with `answer`.
#[test]
fn the_answer_that_meets_the_line_closes_the_set_and_tells_the_asker() {
    let mut world = asked(ClosingRule::KOfN(2));
    for (point, kind) in [("k1", "no"), ("k2", "yes")] {
        answered(&mut world, "engine", &seat("agent", point), kind)
            .unwrap()
            .unwrap();
    }

    let meets = answered(&mut world, "cy", &seat("agent", "cy"), "answer");

    let Ok(Ok(meets)) = meets else {
        panic!("not admitted: {meets:?}");
    };
    let close = meets.follows.first().expect("a close");
    assert_eq!(
        (
            close.author.clone(),
            close.act,
            &close.declared.said,
            close.outcome,
            &close.effects.first().map(|effect| effect.fact.clone())
        ),
        (
            Author::Plane(Plane),
            Act::Reaction(Reaction::Close),
            &vec![bare("completed")],
            Outcome::Applied { due: Time(0) },
            &Some(id("set-1"))
        )
    );
    assert_eq!(
        meets.heads,
        vec![Served {
            seat: seat("agent", "ana"),
            word: Item::Ending,
            fact: id("set-1"),
        }]
    );
    let Set::Closed(closed) = set(&world) else {
        panic!("an open set");
    };
    assert_eq!(
        (closed.ending, closed.tally.counted),
        (
            Ending::Completed,
            Counted::Answers(vec![
                (principal("engine"), name("yes")),
                (principal("cy"), name("answer")),
            ])
        )
    );
}

/// An answer after the ask's close is recorded as late and counts for nothing.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/k1`, `agent/k2` and `agent/cy`, under `one`,
/// is met by cy's answer; then engine answers as `agent/k1` (§4.7: "After the close an answer is
/// recorded as late and counts for nothing"; §13, a set's `late`).
///
/// Expected behavior:
/// - engine's answer is one entry, `answer`, stating `late` and naming `set-1`, with nothing after
///   it;
/// - the set counts cy alone, and holds engine as late.
#[test]
fn an_answer_after_the_close_is_late_and_counts_for_nothing() {
    let mut world = asked(ClosingRule::One);
    answered(&mut world, "cy", &seat("agent", "cy"), "answer")
        .unwrap()
        .unwrap();

    let late = answered(&mut world, "engine", &seat("agent", "k1"), "yes");

    assert_eq!(words(&late), vec![(Act::Answer, vec![bare("late")])]);
    let Set::Closed(closed) = set(&world) else {
        panic!("an open set");
    };
    assert_eq!(
        (closed.tally.counted, closed.tally.late),
        (
            Counted::Answers(vec![(principal("cy"), name("answer"))]),
            vec![principal("engine")]
        )
    );
}

/// An ask that its members' principals cannot meet is never refused: it stays open, and an answer
/// at its deadline closes it `expired` first, and is then late.
///
/// Scenario: engine attends `agent/k1` and `agent/k2`; ana asks `agent/bo`, expecting `agent/k1`,
/// `agent/k2` and `agent/cy`, under `all`, its deadline at 100; engine answers as `agent/k1` and as
/// `agent/k2`, and cy as `agent/cy`; at 100 engine answers again (§4.7's example: "an ask to k1, k2
/// (p1) and k3 (p2), line `all`: 2 counted, not met; at the deadline `expired`"; "An ask is never
/// refused"; §8.1, step 4).
///
/// Expected behavior:
/// - after the three answers the set is open, counting engine and cy;
/// - engine's answer at 100 records first the plane's `close`, stating `expired` and due at 100,
///   then its own entry stating `late`;
/// - the set is closed `expired` with its default, `stop`.
#[test]
fn an_ask_its_principals_cannot_meet_is_never_refused_and_expires_at_its_deadline() {
    let mut world = asked(ClosingRule::All);
    for (who, point) in [("engine", "k1"), ("engine", "k2"), ("cy", "cy")] {
        answered(&mut world, who, &seat("agent", point), "answer")
            .unwrap()
            .unwrap();
    }
    let before = set(&world);
    world.now = Time(100);

    let at_deadline = answered(&mut world, "engine", &seat("agent", "k1"), "answer");

    let Set::Open(open) = before else {
        panic!("a closed set");
    };
    assert_eq!(
        open.tally.counted,
        Counted::Answers(vec![
            (principal("engine"), name("answer")),
            (principal("cy"), name("answer")),
        ])
    );
    let Ok(Ok(verdict)) = at_deadline else {
        panic!("not admitted: {at_deadline:?}");
    };
    let due: Vec<_> = verdict
        .due
        .iter()
        .map(|entry| (entry.act, entry.declared.said.clone(), entry.outcome))
        .collect();
    assert_eq!(
        due,
        vec![(
            Act::Reaction(Reaction::Close),
            vec![bare("expired")],
            Outcome::Applied { due: Time(100) }
        )]
    );
    assert_eq!(
        words(&Ok(Ok(verdict))),
        vec![
            (Act::Reaction(Reaction::Close), vec![bare("expired")]),
            (Act::Answer, vec![bare("late")]),
        ]
    );
    let Set::Closed(closed) = set(&world) else {
        panic!("an open set");
    };
    assert_eq!(closed.ending, Ending::Expired(SetDefault::Stop));
}

/// An answer of a set is refused in §8.1's order: made as a seat its author does not attend, or as
/// no seat, `not_holder`, whatever the set; then a set its author does not see, as an answer of a
/// task it may not read; then a set of copies, then a seat that is no member.
///
/// Scenario: in a space of the agents ana, bo, cy and di, where engine attends `agent/k1` and
/// `agent/k2` and ana has asked `agent/bo`, expecting `agent/k1`, `agent/k2` and `agent/cy`; a
/// table of cases: di answers as `agent/cy`, a member it does not attend; di answers as
/// `agent/k9`, no member, which it does not attend; di answers stating no seat; di answers as
/// `agent/di`, which is no member; and, apart, bo answers as `agent/bo`, and di as `agent/bo`,
/// which it does not attend, the set of copies that ana's send to the selection of `agent/bo` and
/// `agent/cy` under `all` opened, and di answers it stating no seat; and ana answers the ask as
/// `agent/ana`, the seat it was sent as (§8.1, step 3 and "Whose before what"; §4.7: a set is seen
/// by the seat it was sent as, a member seat, and a seat a copy is at).
///
/// Expected behavior:
/// - the answers as a seat not attended, a member or not, and the one stating no seat, are each
///   refused `not_holder`, whatever the set;
/// - di's answer as `agent/di`, which sees no set, is refused `not_custodian`, as an answer of a
///   task it may not read;
/// - ana's answer, which sees the ask and is no member, is refused `not_asked`;
/// - bo's answer of the set of copies, at whose seat a copy is, is refused `answer_a_copy`.
#[test]
fn an_answer_of_a_set_is_refused_in_the_text_s_order() {
    let mut world = asked(ClosingRule::One);
    let mut copies = World::new(&AGENTS, &[]);
    let send = Send {
        to: Addressed::Selection(vec![seat("agent", "bo"), seat("agent", "cy")]),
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
        set: Some(Closing {
            line: ClosingRule::All,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        wake: false,
        plan: false,
    };
    copies.must("ana", Some(seat("agent", "ana")), Stated::Send(send));

    let unattended = answered(&mut world, "di", &seat("agent", "cy"), "answer");
    let outside = answered(&mut world, "di", &seat("agent", "k9"), "answer");
    let seatless = world.act("di", None, answer("answer"));
    let stranger = answered(&mut world, "di", &seat("agent", "di"), "answer");
    let sender = answered(&mut world, "ana", &seat("agent", "ana"), "answer");
    let of_copies = by(&mut copies, "bo", answer("answer"));
    let copies_unattended = copies.act("di", Some(seat("agent", "bo")), answer("answer"));
    let copies_seatless = copies.act("di", None, answer("answer"));

    assert_eq!(unattended, Ok(Err(refusal("not_holder"))));
    assert_eq!(outside, Ok(Err(refusal("not_holder"))));
    assert_eq!(seatless, Ok(Err(refusal("not_holder"))));
    assert_eq!(stranger, Ok(Err(refusal("not_custodian"))));
    assert_eq!(sender, Ok(Err(refusal("not_asked"))));
    assert_eq!(of_copies, Ok(Err(refusal("answer_a_copy"))));
    assert_eq!(copies_unattended, Ok(Err(refusal("not_holder"))));
    assert_eq!(copies_seatless, Ok(Err(refusal("not_holder"))));
}

/// An answer of an ask made as a member seat its author does not attend is refused `not_holder`, as
/// an unattended seat is, before anything is brought up to date.
///
/// Scenario: engine attends `agent/k1` and `agent/k2`; ana asks `agent/bo`, expecting `agent/k1`,
/// `agent/k2` and `agent/cy`, under `one`, its deadline at 100; at 100 di answers as `agent/k1`,
/// which it does not attend (§13, where a sentence reads two ways: "an answer to an ask made as a
/// member seat its author does not attend", refused `not_holder`; §8.1, step 3 before step 4).
///
/// Expected behavior:
/// - di's answer is refused `not_holder`;
/// - the ledger holds no entry after the ask's, and the set is still open: its close at its
///   deadline is not recorded.
#[test]
fn an_answer_as_a_member_seat_its_author_does_not_attend_is_refused_not_holder() {
    let mut world = asked(ClosingRule::One);
    world.now = Time(100);
    let before = world.state.entries.len();

    let unattended = answered(&mut world, "di", &seat("agent", "k1"), "answer");

    assert_eq!(unattended, Ok(Err(refusal("not_holder"))));
    // Step 3 before step 4, as §8.1 and the reference model order them.
    assert_eq!(world.state.entries.len(), before);
    assert!(matches!(set(&world), Set::Open(_)));
}

/// An answer of an ask names its reads in its first half, and asks no copies of an ask, at its
/// deadline either.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/k1`, `agent/k2` and `agent/cy`, its deadline at
/// 100; the rounds of cy's answer as `agent/cy` at 100, which records the set's close first (§8.1;
/// the kernel's two halves; an ask opens no task).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Set`,
///   `Waiting` and `Revision`; then what its sight of the ask reads (§8.3): the ask's message and
///   the holds `agent/cy` holds, every seat of the ask read at once; and no `Copies` in any round.
#[test]
fn an_answer_of_an_ask_names_its_reads_and_asks_no_copies() {
    let mut world = asked(ClosingRule::One);
    world.now = Time(100);

    let rounds = world.rounds("cy", Some(seat("agent", "cy")), answer("answer"));

    assert_eq!(
        kinds(&rounds),
        vec![
            "Principal",
            "Entry",
            "Chain Role Holders Set Waiting Revision",
            "Message Held"
        ]
    );
}

/// An ask's line counts over its expected set alone, its escalation left out: under `all` and under
/// `majority` it is met once every expected member's principal has answered.
///
/// Scenario: in a space of the agents ana, bo, cy and di, a table of cases, each in a space of its
/// own: ana asks `agent/bo`, expecting `agent/cy` and `agent/di`, with the escalation `agent/bo`,
/// under `all`; and with the escalation `agent/bo` and `agent/ana`, under `majority`; cy answers,
/// then di (§4.7: "`all` is ... for an ask, every member of the expected set; `majority` is more
/// than half of them").
///
/// Expected behavior:
/// - after cy's answer the set is open;
/// - after di's it is closed `completed`.
#[test]
fn an_ask_s_line_counts_over_its_expected_set_alone_and_not_its_escalation() {
    for (line, escalation) in [
        (ClosingRule::All, vec!["bo"]),
        (ClosingRule::Majority, vec!["bo", "ana"]),
    ] {
        let mut world = World::new(&AGENTS, &[]);
        let mut ask = asking(&seat("agent", "bo"), &members(&["cy", "di"]), line);
        ask.escalation = members(&escalation);
        world.must("ana", Some(seat("agent", "ana")), stated(ask));

        answered(&mut world, "cy", &seat("agent", "cy"), "answer")
            .unwrap()
            .unwrap();
        let after_cy = set(&world);
        answered(&mut world, "di", &seat("agent", "di"), "answer")
            .unwrap()
            .unwrap();

        assert!(matches!(after_cy, Set::Open(_)), "{line:?}: {after_cy:?}");
        let Set::Closed(closed) = set(&world) else {
            panic!("{line:?}: an open set");
        };
        assert_eq!(closed.ending, Ending::Completed, "{line:?}");
    }
}

/// An answer made as a seat of the ask's escalation that is no member of its expected set sees no
/// set: it is refused as an answer of a task it may not read.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana asks `agent/bo`, expecting `agent/cy`,
/// with the escalation `agent/di`; di answers as `agent/di`, which it attends (§4.7: a set is seen
/// by the seat it was sent as and by a member seat, and an escalation's seats are members only once
/// it is put; §8.1, "Whose before what").
///
/// Expected behavior:
/// - di's answer is refused `not_custodian`.
#[test]
fn an_answer_as_a_seat_of_the_escalation_is_refused_as_a_task_it_may_not_read() {
    let mut world = World::new(&AGENTS, &[]);
    let mut ask = asking(&seat("agent", "bo"), &members(&["cy"]), ClosingRule::One);
    ask.escalation = members(&["di"]);
    world.must("ana", Some(seat("agent", "ana")), stated(ask));

    let escalated = answered(&mut world, "di", &seat("agent", "di"), "answer");

    assert_eq!(escalated, Ok(Err(refusal("not_custodian"))));
}

/// An answer made as a seat of the ask's escalation that its author does not attend is refused
/// `not_holder`, as any act made as a seat its author does not attend.
///
/// Scenario: in a space of the agents ana, bo, cy and di, ana asks `agent/bo`, expecting `agent/cy`,
/// with the escalation `agent/di`; bo answers as `agent/di`, which it does not attend (§4.7: the
/// escalation is put as a whole expected set only when the set's default escalates; §8.1, step 3).
///
/// Expected behavior:
/// - bo's answer is refused `not_holder`.
#[test]
fn an_answer_as_a_seat_of_the_escalation_its_author_does_not_attend_is_refused_not_holder() {
    let mut world = World::new(&AGENTS, &[]);
    let mut ask = asking(&seat("agent", "bo"), &members(&["cy"]), ClosingRule::One);
    ask.escalation = members(&["di"]);
    world.must("ana", Some(seat("agent", "ana")), stated(ask));

    let escalated = answered(&mut world, "bo", &seat("agent", "di"), "answer");

    assert_eq!(escalated, Ok(Err(refusal("not_holder"))));
}

/// An ask is seen as the seat it is served at, which is no member: its answer there is refused
/// `not_asked`, the answer of one that sees the ask, and a stranger's as an answer of a task it may
/// not read.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/k1`, `agent/k2` and `agent/cy`; bo answers
/// it as `agent/bo`, and di as `agent/di` (§4.7: an ask is served at the seat it is `to`; §8.3).
///
/// Expected behavior:
/// - bo's answer is refused `not_asked`, and di's `not_custodian`.
#[test]
fn an_ask_is_seen_as_the_seat_it_is_served_at() {
    let mut world = asked(ClosingRule::One);

    let served = answered(&mut world, "bo", &seat("agent", "bo"), "answer");
    let stranger = answered(&mut world, "di", &seat("agent", "di"), "answer");

    assert_eq!(served, Ok(Err(refusal("not_asked"))));
    assert_eq!(stranger, Ok(Err(refusal("not_custodian"))));
}
