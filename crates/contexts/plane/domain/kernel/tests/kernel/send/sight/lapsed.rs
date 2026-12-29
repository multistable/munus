// SPDX-License-Identifier: Apache-2.0
//! An act that asks sight, by an author whose registration ends on its way (§8.1, step 4; §8.3).
//! The holds that sight rests on belong to step 4, so they are brought up to date with its chain
//! before the seat is judged again. The refusal then keeps their ends with the registration's, all
//! of them its author's own facts, in the order of the takes that began them, whichever is the
//! registration, and again while one end makes another due, until none is left. This holds on
//! every path that asks sight: an `assign`, a message about a task, a set or a message, and an
//! answer of a set; and only there, since a cancel of a set or an addition to an ask asks none.
//! Step 4 comes before the lookups, and the ends of holds before the deadlines of sets.

use munus_kernel::acts::{Answering, Asking, Assigned, Canceling, Releasing, Stated, Taking};
use munus_kernel::saying::ask::{Addition, Answer, Member};
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::saying::task;
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Breaks, Hold, Holder, Lease};

use crate::saying::acts::{AGENTS, bare, one, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::send::ask::{asking, members, stated};
use crate::talk::{name, principal, seat};

/// The id of the first fact of `world` that `fact` matches.
fn found(world: &World, fact: fn(&Fact) -> bool) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, each)| fact(each).then(|| id.clone()))
        .expect("the fact")
}

/// The selection of `review/space` and `agent/cy`, sent `either of you` under the line `one`.
fn selection() -> Send {
    Send {
        to: Addressed::Selection(vec![seat("review", "space"), seat("agent", "cy")]),
        set: Some(Closing {
            line: ClosingRule::One,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        content: Digest("either of you".to_owned()),
        ..send(&seat("agent", "cy"), Vec::new())
    }
}

/// A space in which bo binds `review/space` as `agent/bo`. ana sent `x` to `review/space`, opening
/// `task-1`, then the selection. Returns the space, the message that opened `task-1` and the
/// selection's set.
fn sent() -> (World, Id, Id) {
    let mut world = World::new(&AGENTS, &["bo"]);
    let ana = Some(seat("agent", "ana"));
    world.must(
        "ana",
        ana.clone(),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let message = found(&world, |fact| matches!(fact, Fact::Message(_)));
    world.must("ana", ana, Stated::Send(selection()));
    let set = found(&world, |fact| matches!(fact, Fact::Set(_)));
    (world, message, set)
}

/// Gives each of `roles` a lease of 100 seconds of silence that work breaks, and sets the time to
/// 150: every hold of them taken at 0 and not worked under since has lapsed, at 100.
fn lapse(world: &mut World, roles: &[&str]) {
    for role in roles {
        if let Some(role) = world.state.roles.get_mut(&name(role)) {
            role.lease = Some(Lease {
                silence: Time(100),
                breaks: Breaks::Work,
            });
        }
    }
    world.now = Time(150);
}

/// As `sent`, with `agent` and `review` given the lease of `lapse`: bo's registration and its hold
/// of `review/space` have both lapsed.
fn lapsing() -> (World, Id, Id) {
    let (mut world, message, set) = sent();
    lapse(&mut world, &["agent", "review"]);
    (world, message, set)
}

/// The acts bo makes as `agent/bo` that ask sight of a thread: an `assign` of `task-1`; a message
/// to `agent/cy` about `task-1`, about `set` or about `message`; and an answer of `set`.
fn seeing(set: &Id, message: &Id) -> [Stated; 5] {
    let cy = seat("agent", "cy");
    [
        Stated::Assign(Assigned::Task(one())),
        Stated::Send(about(&cy, &one().0)),
        Stated::Send(about(&cy, &set.0)),
        Stated::Send(about(&cy, &message.0)),
        Stated::Answer(Answering::Set(Answer {
            set: set.clone(),
            kind: name("answer"),
        })),
    ]
}

/// Whether `holder` is bo, by its registration.
fn bo(holder: &Holder) -> bool {
    *holder == Holder::Principal(principal("bo"))
}

/// Whether `holder` is bo's seat, by a binding.
fn bos_seat(holder: &Holder) -> bool {
    *holder == Holder::Seat(seat("agent", "bo"))
}

/// The id of bo's live hold that `holder` matches: its registration, or its binding.
fn bos(world: &World, holder: fn(&Holder) -> bool) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, fact)| match fact {
            Fact::Hold(Hold::Live(live)) => holder(&live.holder).then(|| id.clone()),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .expect("bo's hold")
}

/// An act's code, and what each entry it appended said first, with the facts it names.
type Kept = (Option<String>, Vec<(Said, Vec<Id>)>);

/// The code of `came`'s refusal, and what each entry appended since `before` said first, with the
/// facts it names.
fn kept(world: &World, before: usize, came: &Came) -> Kept {
    let code = match came {
        Ok(Ok(_)) => Some("admitted".to_owned()),
        Ok(Err(refusal)) => Some(refusal.code.0.clone()),
        Err(_) => None,
    };
    let said = world.state.entries[before..]
        .iter()
        .map(|entry| {
            let named = entry.effects.iter().map(|effect| effect.fact.clone());
            (entry.declared.said[0].clone(), named.collect())
        })
        .collect();
    (code, said)
}

/// An act that asks sight, by an author whose registration and whose hold of the thread's seat
/// lapsed together, is refused `not_holder` with both ends, the registration's first.
///
/// Scenario: as `lapsing`. At 150, as `agent/bo`, bo makes one act: it assigns `task-1`, sends
/// `agent/cy` a message about `task-1`, about the set or about the message that opened `task-1`,
/// or answers the set (§8.1, step 4: the seat again once what fell due on its way is recorded;
/// §8.3: the holds that sight rests on are step 4's). What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of bo's registration, `lapsed`, then the end of its hold of
///   `review/space`, `lapsed`, in the order of their takes, and nothing else.
#[test]
fn an_act_asking_sight_whose_author_s_registration_and_hold_lapsed_together_keeps_both_ends() {
    let (world, message, set) = lapsing();
    let registration = bos(&world, bo);
    let binding = bos(&world, bos_seat);

    for stated in seeing(&set, &message) {
        let mut world = world.clone();
        let before = world.state.entries.len();
        let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());

        assert_eq!(
            kept(&world, before, &came),
            (
                Some("not_holder".to_owned()),
                vec![
                    (bare("lapsed"), vec![registration.clone()]),
                    (bare("lapsed"), vec![binding.clone()])
                ]
            ),
            "{stated:?}"
        );
    }
}

/// Each act in `acts`, by bo as `agent/bo` on a copy of `world`, with its code and what each entry
/// it appended said first, with the facts it names.
fn each(world: &World, acts: &[Stated]) -> Vec<Kept> {
    acts.iter()
        .map(|stated| {
            let mut world = world.clone();
            let before = world.state.entries.len();
            let came = world.act("bo", Some(seat("agent", "bo")), stated.clone());
            kept(&world, before, &came)
        })
        .collect()
}

/// The ends on an act's way follow the order of the takes that began the holds, whichever is the
/// registration: one taken again after the hold that sight rests on ends after that hold.
///
/// Scenario: as `sent`; then bo releases its registration of `agent/bo` and takes the seat again,
/// so that its registration is younger than its hold of `review/space`; then as `lapse`, for
/// `agent` and `review`. At 150, as `agent/bo`, bo makes one act: each of the acts that ask sight
/// that the previous test makes, and a take of `task-1` (§8.1, step 4; §8.2: within one kind, the
/// order of the revisions that made the facts). What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of bo's hold of `review/space`, `lapsed`, then of its registration,
///   `lapsed`, and nothing else.
#[test]
fn the_ends_on_an_act_s_way_follow_the_order_of_the_takes_whichever_hold_is_the_registration() {
    let (mut world, acts) = registered_again();
    lapse(&mut world, &["agent", "review"]);
    let registration = bos(&world, bo);
    let binding = bos(&world, bos_seat);

    let came = each(&world, &acts);

    let ends = vec![
        (bare("lapsed"), vec![binding]),
        (bare("lapsed"), vec![registration]),
    ];
    assert_eq!(came, vec![(Some("not_holder".to_owned()), ends); 6]);
}

/// As `sent`; then bo releases its registration of `agent/bo` and takes the seat again, so that
/// its registration is younger than its hold of `review/space`. Returns the space, and the acts
/// bo makes as `agent/bo` that ask sight of a thread, as `seeing` lists them, and a take of
/// `task-1`.
fn registered_again() -> (World, Vec<Stated>) {
    let (mut world, message, set) = sent();
    let first = bos(&world, bo);
    let bo_seat = Some(seat("agent", "bo"));
    let release = Release { hold: first };
    world.must("bo", bo_seat, Stated::Release(Releasing::Hold(release)));
    let again = Take {
        seat: seat("agent", "bo"),
        incarnation: None,
    };
    world.must("bo", None, Stated::Take(Taking::Seat(again)));
    let mut acts = seeing(&set, &message).to_vec();
    acts.push(Stated::Take(Taking::Task(one())));
    (world, acts)
}

/// Step 4 brings the holds an act names until none is left to end: a registration's end on the
/// way leaves its seat unattended, so a hold that seat holds whose lease presence breaks lapses
/// in the same step, though it was taken before the registration and brought while it stood.
///
/// Scenario: as `registered_again`; then `agent` is given the lease of `lapse`, and `review` a
/// lease that presence breaks, with no silence; at 150 bo's registration has lapsed, and nobody
/// else attends `agent/bo`. As `agent/bo`, bo makes one act: each of the acts that ask sight, and
/// a take of `task-1` (§3.2: such a lease's silence runs from the last end of a registration of
/// its seat; §8.1, step 4; §8.2). What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of bo's registration, `lapsed`, then of its hold of `review/space`,
///   `lapsed`, and nothing else.
#[test]
fn a_hold_whose_lease_presence_breaks_lapses_once_its_seat_s_registration_ends_on_the_way() {
    let (mut world, acts) = registered_again();
    lapse(&mut world, &["agent"]);
    if let Some(review) = world.state.roles.get_mut(&name("review")) {
        review.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Presence,
        });
    }
    let registration = bos(&world, bo);
    let binding = bos(&world, bos_seat);

    let came = each(&world, &acts);

    let ends = vec![
        (bare("lapsed"), vec![registration]),
        (bare("lapsed"), vec![binding]),
    ];
    assert_eq!(came, vec![(Some("not_holder".to_owned()), ends); 6]);
}

/// Step 4 comes before the lookups: a message about a thread to a role that is not declared
/// records the end of a hold its sight rests on, then is refused for the lookup that missed.
///
/// Scenario: as `sent`, then as `lapse` for `review` alone: bo's registration stands, its hold of
/// `review/space` has lapsed. At 150, as `agent/bo`, bo sends `nobody/x`, of a role no one
/// declared, a message about `task-1`, about the selection's set or about the message that opened
/// `task-1` (§8.1, "Which refusal": the seat, then step 4, then the lookups; §8.3). What varies is
/// the thread.
///
/// Expected behavior:
/// - each is refused `undeclared`;
/// - each records the end of bo's hold of `review/space`, `lapsed`, and nothing else.
#[test]
fn a_message_to_a_role_not_declared_records_first_the_end_of_a_hold_its_sight_rests_on() {
    let (mut world, message, set) = sent();
    lapse(&mut world, &["review"]);
    let binding = bos(&world, bos_seat);
    let nobody = seat("nobody", "x");
    let acts = [one(), set, message].map(|fact| Stated::Send(about(&nobody, &fact.0)));

    let came = each(&world, &acts);

    let end = vec![(bare("lapsed"), vec![binding])];
    assert_eq!(came, vec![(Some("undeclared".to_owned()), end); 3]);
}

/// The ends of holds come before the deadlines of sets: an answer of an ask whose deadline has
/// come, by a seat whose hold that sight of the ask rests on lapsed on its way, records that
/// hold's end, then the ask's close, then its own entry.
///
/// Scenario: a space in which bo binds `review/space` as `agent/bo`; ana asks `review/space`,
/// expecting `agent/bo` and `agent/cy`, under `all`, its deadline at 120; then as `lapse`, for
/// `review` alone. At 150, as `agent/bo`, bo answers the ask (§8.1, step 4; §8.2; §8.3).
///
/// Expected behavior:
/// - the answer is admitted;
/// - it records the end of bo's hold of `review/space`, `lapsed`, then the ask's close,
///   `expired`, then its own entry, stating `late`.
#[test]
fn a_late_answer_records_the_end_of_a_hold_its_sight_rests_on_before_the_set_s_close() {
    let mut world = World::new(&AGENTS, &["bo"]);
    let mut ask = asking(
        &seat("review", "space"),
        &members(&["bo", "cy"]),
        ClosingRule::All,
    );
    ask.deadline = Some(Time(120));
    world.must("ana", Some(seat("agent", "ana")), stated(ask));
    let set = found(&world, |fact| matches!(fact, Fact::Set(_)));
    lapse(&mut world, &["review"]);
    let binding = bos(&world, bos_seat);
    let answer = Stated::Answer(Answering::Set(Answer {
        set: set.clone(),
        kind: name("answer"),
    }));

    let came = each(&world, &[answer]);

    let entries = vec![
        (bare("lapsed"), vec![binding]),
        (bare("expired"), vec![set.clone()]),
        (bare("late"), vec![set]),
    ];
    assert_eq!(came, vec![(Some("admitted".to_owned()), entries)]);
}

/// A cancel of a set and an addition to an ask judge whose the set is by its sender, and ask no
/// sight of it: by an author whose registration lapses on its way, each records that end alone,
/// and not the end of a hold that sight of the set would rest on.
///
/// Scenario: a space in which bo binds `review/space` as `agent/bo`; as `agent/bo`, bo sends the
/// selection, and asks `agent/ana`, expecting `review/space` and `agent/cy`, under `all`; then as
/// `lapse`, for `agent` and `review`. At 150, as `agent/bo`, bo makes one act: it cancels the
/// selection's set, cancels the ask, or adds `agent/di` to the ask (§4.7; §8.1, step 4; §8.3).
/// What varies is the act.
///
/// Expected behavior:
/// - each is refused `not_holder`;
/// - each records the end of bo's registration, `lapsed`, and nothing else, though its hold of
///   `review/space` lapsed too.
#[test]
fn a_cancel_or_an_addition_by_the_sender_asks_no_sight_and_keeps_its_registration_s_end_alone() {
    let mut world = World::new(&AGENTS, &["bo"]);
    let bo_seat = Some(seat("agent", "bo"));
    world.must("bo", bo_seat.clone(), Stated::Send(selection()));
    let expected = [seat("review", "space"), seat("agent", "cy")].map(Member::Seat);
    let ask = asking(&seat("agent", "ana"), &expected, ClosingRule::All);
    world.must("bo", bo_seat, stated(ask));
    let (selected, asked) = (Id("set-1".to_owned()), Id("set-2".to_owned()));
    lapse(&mut world, &["agent", "review"]);
    let registration = bos(&world, bo);
    let addition = Addition {
        set: asked.clone(),
        members: members(&["di"]),
    };
    let acts = [
        Stated::Cancel(Canceling::Set(selected)),
        Stated::Cancel(Canceling::Set(asked)),
        Stated::Ask(Asking::Addition(addition)),
    ];

    let came = each(&world, &acts);

    let end = vec![(bare("lapsed"), vec![registration])];
    assert_eq!(came, vec![(Some("not_holder".to_owned()), end); 3]);
}

/// A message that joined a task is seen by any seat that sees the task, so the holds of the task's
/// seat are among those its sight rests on: an act asking sight of the message, by an author whose
/// registration lapses on its way, records their ends with the registration's.
///
/// Scenario: a space in which bo and di each bind `review/space` as their agent's seat; ana sends
/// `x` to `review/space`, opening `task-1`; as `agent/di`, di takes `task-1` and sends ana a
/// message about it, which joins it; then as `lapse`, for `agent` and `review`. At 150, as
/// `agent/bo`, bo sends `agent/cy` a message about di's message (§4.3; §8.1, step 4; §8.3).
///
/// Expected behavior:
/// - it is refused `not_holder`;
/// - it records the end of bo's registration, `lapsed`, then of its hold of `review/space`,
///   `lapsed`, in the order of their takes, and nothing else.
#[test]
fn sight_of_a_message_that_joined_a_task_rests_on_the_holds_of_the_task_s_seat() {
    let mut world = World::new(&AGENTS, &["bo", "di"]);
    let to = seat("review", "space");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&to, Vec::new())),
    );
    let di = Some(seat("agent", "di"));
    world.must("di", di.clone(), Stated::Take(Taking::Task(one())));
    world.must(
        "di",
        di,
        Stated::Send(about(&seat("agent", "ana"), &one().0)),
    );
    let joined = world
        .task(&one())
        .map(|found| task::history(found).joined.clone());
    let joined = joined
        .and_then(|ids| ids.first().cloned())
        .expect("the joined message");
    lapse(&mut world, &["agent", "review"]);
    let registration = bos(&world, bo);
    let binding = bos(&world, bos_seat);

    let came = each(
        &world,
        &[Stated::Send(about(&seat("agent", "cy"), &joined.0))],
    );

    let ends = vec![
        (bare("lapsed"), vec![registration]),
        (bare("lapsed"), vec![binding]),
    ];
    assert_eq!(came, vec![(Some("not_holder".to_owned()), ends)]);
}
