// SPDX-License-Identifier: Apache-2.0
//! The scope's owner acting as no seat on a task, and cancelling the root of copies, a message or a
//! set (§1.1, §4.5, §4.7): refused `not_owed` on what another principal sent, open or closed, and
//! on a message that opened no task; stopped as not built on what it sent itself as one of its
//! seats, on what does not exist and in a capacity; and its rounds.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::send::Topic;
use munus_kernel::saying::task;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Missing, NotBuilt};
use munus_kernel::shape::ledger::{Id, Time};
use munus_kernel::shape::parties::Capacity;
use munus_kernel::shape::saying::{ClosingRule, Rest};

use crate::saying::acts::{AGENTS, one, refusal, send, sent};
use crate::saying::world::World;
use crate::talk::{kinds, made, seat};

/// The scope's owner, acting as no seat, on a task another principal sent: its cancel and its
/// amend are refused `not_owed`; any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana sends `x` to bo, opening `task-1` (§1.1, §4.5, §8.1; the text's table of the
/// places that read two ways: "the scope's owner's `cancel` of a task | refused `not_owed`"). The
/// owner, as no seat, cancels `task-1` and amends it; cy, as no seat, cancels it.
///
/// Expected behavior:
/// - the owner's cancel and amend are refused `not_owed`;
/// - cy's cancel is refused `not_holder`;
/// - `task-1` stays waiting.
#[test]
fn the_scope_s_owner_acting_as_no_seat_is_refused_not_owed() {
    let mut world = sent(&seat("agent", "bo"));

    let canceled = world.act("owner", None, Stated::Cancel(Canceling::Task(one())));
    let amended = world.act(
        "owner",
        None,
        Stated::Amend(Amend {
            task: one(),
            deadline: Time(10),
        }),
    );
    let stranger = world.act("cy", None, Stated::Cancel(Canceling::Task(one())));

    assert_eq!(
        (canceled, amended, stranger),
        (
            Ok(Err(refusal("not_owed"))),
            Ok(Err(refusal("not_owed"))),
            Ok(Err(refusal("not_holder"))),
        )
    );
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Waiting)
    );
}

/// The scope's owner, acting as no seat, on a task it sent itself as one of its seats, is no
/// stranger to it: the reference model decides its cancel and its amend as the sender's own acts,
/// and admits them. The kernel has not built that act, and stops it as not built rather than
/// refuse it `not_owed`.
///
/// Scenario: the owner takes `agent/owner` and, as it, sends `x` to bo, opening `task-1`; then, as
/// no seat, cancels `task-1` and amends its deadline (§1.1, §4.5, §7).
///
/// Expected behavior:
/// - the cancel and the amend each stop as not built, naming the owner's act on a task it sent as
///   a seat;
/// - `task-1` stays waiting.
#[test]
fn the_scope_s_owner_acting_as_no_seat_on_a_task_it_sent_stops_as_not_built() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let take = Take {
        seat: seat("agent", "owner"),
        incarnation: None,
    };
    world.must("owner", None, Stated::Take(Taking::Seat(take)));
    world.must(
        "owner",
        Some(seat("agent", "owner")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    let canceled = world.act("owner", None, Stated::Cancel(Canceling::Task(one())));
    let amended = world.act(
        "owner",
        None,
        Stated::Amend(Amend {
            task: one(),
            deadline: Time(10),
        }),
    );

    let unbuilt =
        NotBuilt("an act on a task made as no seat by the scope's owner, who sent it as a seat");
    assert_eq!((canceled, amended), (Err(unbuilt), Err(unbuilt)));
    assert_eq!(
        world.task(&one()).map(task::position),
        Some(task::Position::Waiting)
    );
}

/// A space where `sender` made each of `said` as its agent's seat; the owner takes `agent/owner`
/// first, where it is the sender.
pub(super) fn spoken(sender: &str, said: Vec<Stated>) -> World {
    let at = seat("agent", sender);
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    if sender == "owner" {
        let take = Take {
            seat: at.clone(),
            incarnation: None,
        };
        world.must("owner", None, Stated::Take(Taking::Seat(take)));
    }
    for stated in said {
        world.must(sender, Some(at.clone()), stated);
    }
    world
}

/// Spaces where `sender` sent `x` to `review/space` in two copies as its agent's seat, one with no
/// line and one under the line `one`, each with the root a cancel of them names: the message, or
/// the set. The owner takes `agent/owner` first, where it is the sender.
fn roots(sender: &str) -> Vec<(World, Canceling)> {
    let review = crate::saying::acts::sets::review();
    let mut copied = send(&review, Vec::new());
    copied.copies = 2;
    let lined = crate::saying::acts::sets::lined(&review, 2, ClosingRule::One, Rest::Cancel);
    vec![
        (
            spoken(sender, vec![Stated::Send(copied)]),
            Canceling::Message(id("message-1")),
        ),
        (spoken(sender, vec![lined]), Canceling::Set(id("set-1"))),
    ]
}

/// The ask of bo, expecting ana and bo, under the line `all`: it opens `set-1`, and its message
/// `message-1` opens no task.
pub(super) fn ask() -> Stated {
    let expected = crate::send::ask::members(&["ana", "bo"]);
    crate::send::ask::stated(crate::send::ask::asking(
        &seat("agent", "bo"),
        &expected,
        ClosingRule::All,
    ))
}

/// Spaces where `sender`, as its agent's seat, made a message that opened no task, each with that
/// message: its ask (`message-1`), or `x` sent to bo and then a message about the task it opened,
/// `task-1`, which joins it (`message-2`, §4.3).
fn untasked(sender: &str) -> Vec<(World, Canceling)> {
    let mut about = send(&seat("agent", "bo"), Vec::new());
    about.about = Some(Topic::Fact(one()));
    let joined = vec![
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
        Stated::Send(about),
    ];
    vec![
        (
            spoken(sender, vec![ask()]),
            Canceling::Message(id("message-1")),
        ),
        (spoken(sender, joined), Canceling::Message(id("message-2"))),
    ]
}

/// The id `text`.
pub(super) fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// The scope's owner, acting as no seat, cancels the root of copies another principal sent, the
/// message or the set under a line: each is refused `not_owed`, as the reference model refuses
/// it; any other party acting as no seat is refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` there in two copies, in one space with
/// no line and in another under the line `one`. In each, the owner, as no seat, cancels the root:
/// the message `message-1`, or the set `set-1`; and di, as no seat, cancels it too (§1.1, §4.5,
/// §4.7, §8.1).
///
/// Expected behavior:
/// - the owner's cancels are refused `not_owed`, and di's `not_holder`;
/// - nothing is recorded in either space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_root_another_sent_is_refused_not_owed() {
    for (mut world, root) in roots("cy") {
        let before = world.state.entries.len();

        let owner = world.act("owner", None, Stated::Cancel(root.clone()));
        let stranger = world.act("di", None, Stated::Cancel(root.clone()));

        assert_eq!(
            (owner, stranger),
            (Ok(Err(refusal("not_owed"))), Ok(Err(refusal("not_holder")))),
            "{root:?}"
        );
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}

/// The scope's owner, acting as no seat, cancels the root of copies it sent itself as one of its
/// seats: the reference model admits it as the sender's own cancel; the kernel has not built that
/// act, and stops it as not built rather than refuse it.
///
/// Scenario: ana and bo bind `review/space`; the owner takes `agent/owner` and, as it, sends `x`
/// there in two copies, in one space with no line and in another under the line `one`. In each,
/// the owner, as no seat, cancels the root, the message `message-1` or the set `set-1` (§1.1,
/// §4.5, §4.7).
///
/// Expected behavior:
/// - each cancel stops as not built, naming the owner's cancel of a message or of a set it sent as
///   a seat;
/// - nothing is recorded in either space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_root_it_sent_stops_as_not_built() {
    let words = [
        "a cancel of a message made as no seat by the scope's owner, who sent it as a seat",
        "a cancel of a set made as no seat by the scope's owner, who sent it as a seat",
    ];
    for ((mut world, root), words) in roots("owner").into_iter().zip(words) {
        let before = world.state.entries.len();

        let came = world.act("owner", None, Stated::Cancel(root.clone()));

        assert_eq!(came, Err(NotBuilt(words)), "{root:?}");
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}

/// The scope's owner, acting as no seat, cancels a message that opened no task, an ask's or one
/// about a task, whoever sent it: each is refused `not_owed`, as the reference model refuses a
/// cancel of a message that opened no copy; any other party acting as no seat is refused
/// `not_holder`.
///
/// Scenario: ana and bo bind `review/space`. In one space cy, as `agent/cy`, asks bo, expecting ana
/// and bo (`message-1`); in another, cy sends `x` to bo and then a message about `task-1`
/// (`message-2`). The owner, as `agent/owner`, does the same in two spaces more. In each, the
/// owner, as no seat, cancels the message; and di, as no seat, cancels it too (§1.1, §4.3, §4.5,
/// §4.7).
///
/// Expected behavior:
/// - the owner's cancels are refused `not_owed`, of its own messages too, which opened no task;
/// - di's are refused `not_holder`;
/// - nothing is recorded in any space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_message_that_opened_no_task_is_refused_not_owed() {
    for sender in ["cy", "owner"] {
        for (mut world, root) in untasked(sender) {
            let before = world.state.entries.len();

            let owner = world.act("owner", None, Stated::Cancel(root.clone()));
            let stranger = world.act("di", None, Stated::Cancel(root.clone()));

            assert_eq!(
                (owner, stranger),
                (Ok(Err(refusal("not_owed"))), Ok(Err(refusal("not_holder")))),
                "{sender}: {root:?}"
            );
            assert_eq!(world.state.entries.len(), before, "{sender}: {root:?}");
        }
    }
}

/// The scope's owner, acting as no seat, cancels an ask's set: refused `not_owed` where another
/// principal asked, and stopped as not built where it asked itself as one of its seats, which the
/// reference model admits as the asker's own cancel; any other party acting as no seat is refused
/// `not_holder`.
///
/// Scenario: ana and bo bind `review/space`; in one space cy, as `agent/cy`, asks bo, expecting ana
/// and bo, opening `set-1`; in another the owner asks the same as `agent/owner`. In each, the
/// owner, as no seat, cancels `set-1`; and di, as no seat, cancels it too (§1.1, §4.5, §4.7).
///
/// Expected behavior:
/// - the owner's cancel of cy's set is refused `not_owed`;
/// - its cancel of its own stops as not built, naming the owner's cancel of a set it sent as a seat;
/// - di's are refused `not_holder`;
/// - nothing is recorded in either space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_an_ask_s_set_is_decided_by_who_asked() {
    let own =
        NotBuilt("a cancel of a set made as no seat by the scope's owner, who sent it as a seat");
    for (sender, expected) in [("cy", Ok(Err(refusal("not_owed")))), ("owner", Err(own))] {
        let mut world = spoken(sender, vec![ask()]);
        let root = Canceling::Set(id("set-1"));
        let before = world.state.entries.len();

        let owner = world.act("owner", None, Stated::Cancel(root.clone()));
        let stranger = world.act("di", None, Stated::Cancel(root));

        assert_eq!(
            (owner, stranger),
            (expected, Ok(Err(refusal("not_holder")))),
            "{sender}"
        );
        assert_eq!(world.state.entries.len(), before, "{sender}");
    }
}

/// The scope's owner, acting as no seat, cancels the root of copies another principal sent and has
/// canceled already: it is refused `not_owed`, not `closed`, since whose it is decides before
/// whether it is open, as the reference model decides it; any other party acting as no seat is
/// refused `not_holder`.
///
/// Scenario: ana and bo bind `review/space`; cy sends `x` there in two copies, in one space with no
/// line and in another under the line `one`, and cancels the root as `agent/cy`: the message
/// `message-1`, or the set `set-1`. In each, the owner, as no seat, cancels the root again; and di,
/// as no seat, cancels it too (§1.1, §4.5, §4.7; §8.1, "Whose before what").
///
/// Expected behavior:
/// - the owner's cancels are refused `not_owed`, and di's `not_holder`;
/// - nothing is recorded after cy's cancel.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_a_closed_root_another_sent_is_refused_not_owed() {
    for (mut world, root) in roots("cy") {
        world.must(
            "cy",
            Some(seat("agent", "cy")),
            Stated::Cancel(root.clone()),
        );
        let before = world.state.entries.len();

        let owner = world.act("owner", None, Stated::Cancel(root.clone()));
        let stranger = world.act("di", None, Stated::Cancel(root.clone()));

        assert_eq!(
            (owner, stranger),
            (Ok(Err(refusal("not_owed"))), Ok(Err(refusal("not_holder")))),
            "{root:?}"
        );
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}

/// A cancel made as no seat of a message or a set that does not exist: the scope's owner's stops as
/// not built, as a cancel made as a seat does, where the reference model has no answer for it; any
/// other party acting as no seat is refused `not_holder` before anything is looked up, and learns
/// nothing of which ids exist.
///
/// Scenario: ana and bo bind `review/space`, and nothing is sent. The owner, as no seat, cancels
/// the message `message-9` and the set `set-9`; di, as no seat, cancels each too (§1.1; §8.1,
/// "Whose before what").
///
/// Expected behavior:
/// - the owner's cancels stop as not built, naming a message or a set that does not exist;
/// - the one of the set stops at a lookup that missed, which named a set; the message's does not;
/// - di's are refused `not_holder`;
/// - nothing is recorded.
#[test]
fn a_cancel_made_as_no_seat_of_a_root_that_does_not_exist_stops_for_the_owner_alone() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let before = world.state.entries.len();
    for (root, missing, missed) in [
        (
            Canceling::Message(id("message-9")),
            "an act on a message that does not exist",
            None,
        ),
        (
            Canceling::Set(id("set-9")),
            "an act on a set that does not exist",
            Some(Missing::Set),
        ),
    ] {
        let owner = world.act("owner", None, Stated::Cancel(root.clone()));
        let stranger = world.act("di", None, Stated::Cancel(root.clone()));

        assert_eq!(
            (owner, stranger),
            (Err(NotBuilt(missing)), Ok(Err(refusal("not_holder")))),
            "{root:?}"
        );
        assert_eq!(
            world.missed("owner", None, Stated::Cancel(root.clone())),
            missed,
            "{root:?}"
        );
    }
    assert_eq!(world.state.entries.len(), before);
}

/// The scope's owner's cancel made as no seat in a capacity it names stops as not built, whatever
/// it names, as an act on a task in a capacity does; any other party's is refused `not_holder`
/// first.
///
/// Scenario: ana sends `x` to bo, opening `task-1`; in two spaces more cy sends `x` to
/// `review/space` in two copies, with no line and under the line `one`. In each, the owner, as no
/// seat and naming the capacity of `review/space`, cancels the task, the message `message-1` or
/// the set `set-1`; and di does the same (§1.1, §2, §8.1).
///
/// Expected behavior:
/// - the owner's cancels stop as not built, naming an act in a capacity;
/// - di's are refused `not_holder`;
/// - nothing is recorded in any space.
#[test]
fn the_scope_s_owner_cancelling_as_no_seat_in_a_capacity_stops_as_not_built() {
    let mut cases = vec![(sent(&seat("agent", "bo")), Canceling::Task(one()))];
    cases.extend(roots("cy"));
    for (mut world, root) in cases {
        let before = world.state.entries.len();
        let mut came = Vec::new();
        for who in ["owner", "di"] {
            let mut act = made(
                who,
                None,
                &format!("in-capacity-{who}"),
                Stated::Cancel(root.clone()),
            );
            act.capacity = Some(Capacity::Seat(crate::saying::acts::sets::review()));
            came.push(world.decided(&act));
        }

        assert_eq!(
            came,
            [
                Err(NotBuilt(
                    "an act in a capacity it names, on a task or a turn"
                )),
                Ok(Err(refusal("not_holder"))),
            ],
            "{root:?}"
        );
        assert_eq!(world.state.entries.len(), before, "{root:?}");
    }
}

/// A cancel made as no seat names the scope's owner in its third round, ahead of what it names, and
/// what the owner's rule reads of it and nothing more, and is decided once that round is answered,
/// whatever it names: a task, a message or a set (the kernel's two halves; §1.1, §8.1).
///
/// Scenario: ana sends `x` to bo, opening `task-1`; in two spaces more cy sends `x` to
/// `review/space` in two copies, with no line and under the line `one`. In each, the owner, as no
/// seat, cancels the task, the message `message-1` or the set `set-1`, and its rounds are read.
///
/// Expected behavior:
/// - each asks the principal, then the entry under its id;
/// - then the owner, ahead of the task; of the message and its copies; or of the set;
/// - and asks no round more: no revision, and nothing that waits on the set.
#[test]
fn a_cancel_made_as_no_seat_names_the_scope_s_owner_first_in_its_third_round() {
    let mut cases = vec![(sent(&seat("agent", "bo")), Canceling::Task(one()))];
    cases.extend(roots("cy"));

    let rounds: Vec<Vec<String>> = cases
        .into_iter()
        .map(|(world, root)| kinds(&world.rounds("owner", None, Stated::Cancel(root))))
        .collect();

    assert_eq!(
        rounds,
        [
            ["Principal", "Entry", "Owner Task"],
            ["Principal", "Entry", "Owner Message Copies"],
            ["Principal", "Entry", "Owner Set"],
        ]
    );
}
