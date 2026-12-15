// SPDX-License-Identifier: Apache-2.0
//! The wake a send owes its address, decided by admission (§6.7; §8.4, rule 7): owed where the
//! send asks for one or the card at its address says arrivals wake it, and only where the card
//! says it may be woken; then folded, deferred by the guard or the share, or granted, as its
//! receipt says; a gated send's decided at its pass; and what is not built of it. In `serving`,
//! whose card it reads: the registration's that serves the address, a prefix's included.

mod serving;

use munus_kernel::acts::Stated;
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Digest, Fact, Id, Time};
use munus_kernel::shape::machine::Decision;
use munus_kernel::shape::rules::{
    self, Bound, Clause, Gate, Layer, Modal, Reads, RolloutState, Share,
};
use munus_kernel::shape::seats::{Card, Hold, Holder, Region, Seat, Waking};
use munus_kernel::shape::task::{Deferral, Granted, Owed, Wake};

use crate::saying::acts::{AGENTS, by, one, send};
use crate::saying::world::World;
use crate::talk::{lined, name, scope, seat};

/// bo's agent's seat, the address of every send here.
fn bo() -> Seat {
    seat("agent", "bo")
}

/// The wake `task-1`'s send owed, as `world` keeps it, the first of its arrivals: none where
/// `world` has no `task-1`, and within, none where the send owed none.
pub fn first_wake(world: &World) -> Option<Option<Wake>> {
    world.task(&one()).map(|found| {
        (task::history(found).wakes.first()).map(|arrival| arrival.wake.clone())
    })
}

/// The id of `who`'s registration of its own agent's seat in `world`.
pub fn registration(world: &World, who: &str) -> Id {
    let at = seat("agent", who);
    (world.state.facts.values())
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live))
                if live.region == Region::Seat(at.clone())
                    && matches!(live.holder, Holder::Principal(_)) =>
            {
                Some(live.id.clone())
            }
            Fact::Hold(_)
            | Fact::Task(_)
            | Fact::Message(_)
            | Fact::Role(_)
            | Fact::Gated(_)
            | Fact::Set(_)
            | Fact::Offer(_)
            | Fact::Clause(_) => None,
        })
        .unwrap_or_else(|| panic!("no registration of {at:?}"))
}

/// A card that says what runs at its door is woken as `waking` says.
pub fn card(waking: Waking) -> Card {
    Card {
        repeat_safe: false,
        shared_state: false,
        wait: None,
        waking,
    }
}

/// The world of the four agents, bo's registration giving a card that says `waking`, under the
/// lines on wakes `wakes` a day, a fold of `fold` seconds, and a share of one half.
pub fn woken(waking: Waking, wakes: u32, fold: u64) -> World {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let registration = registration(&world, "bo");
    world.state.cards.insert(registration, card(waking));
    world.lines = vec![
        lined("wakes", Bound::Count(wakes)),
        lined("fold", Bound::Length(Time(fold))),
        lined("wakes share", Bound::Share(Share::new(1, 2).unwrap())),
    ];
    world
}

/// A quiet send of `x` to bo, which asks for no wake.
fn quiet() -> Send {
    send(&bo(), Vec::new())
}

/// A send of `x` to bo that asks for a wake.
pub fn asking() -> Send {
    Send {
        wake: true,
        ..quiet()
    }
}

/// What `who`'s send `stated` to bo at `now`, saying what no other send says, decides of its
/// wake, on its receipt; none for a send that was not admitted.
fn told(world: &mut World, who: &str, mut stated: Send, now: u64) -> Option<Decision> {
    world.now = Time(now);
    stated.content = Digest(format!("x at {now}"));
    match by(world, who, Stated::Send(stated)) {
        Ok(Ok(verdict)) => verdict.receipt.and_then(|receipt| receipt.wake),
        other => panic!("{who}'s send came to {other:?}"),
    }
}

/// A send that asks for a wake, at an address whose card says it may be woken, is granted one: its
/// receipt says so, and the task it opens keeps it, owed from its grant to the end of its fold.
///
/// Scenario: bo's card says bo may be woken when asked; ana sends to bo at 100 asking for a wake,
/// under 12 wakes a day and a fold of 900 seconds; no door serves bo (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - the receipt's wake is granted;
/// - `task-1` keeps the wake granted at 100, its fold ending at 1000, owed and not yet called,
///   with no next call while no door serves bo.
#[test]
fn a_send_that_asks_is_granted_one_wake_which_its_task_keeps() {
    let mut world = woken(Waking::WhenAsked, 12, 900);

    let decided = told(&mut world, "ana", asking(), 100);

    assert_eq!(decided, Some(Decision::Granted));
    let kept = first_wake(&world);
    assert_eq!(
        kept,
        Some(Some(Wake::Granted(Granted {
            at: Time(100),
            ends: Time(1000),
            owed: Some(Owed {
                to: bo(),
                calls: 0,
                next: None,
            }),
        })))
    );
}

/// Quiet is the default: a send that asks for nothing owes no wake, unless the card at its address
/// says arrivals wake it, and then it owes one as if it had asked.
///
/// Scenario: ana sends to bo without asking, where bo's card says bo may be woken when asked, and
/// where it says arrivals wake bo (§8.4, rule 7).
///
/// Expected behavior:
/// - under the first card the receipt says nothing of a wake, and the task keeps none;
/// - under the second the wake is granted.
#[test]
fn a_quiet_send_owes_no_wake_unless_the_card_says_arrivals_wake_its_address() {
    let mut asked = woken(Waking::WhenAsked, 12, 900);
    let mut arrivals = woken(Waking::OnArrival, 12, 900);

    let silent = told(&mut asked, "ana", quiet(), 0);
    let arrived = told(&mut arrivals, "ana", quiet(), 0);

    assert_eq!(silent, None);
    assert_eq!(
        first_wake(&asked),
        Some(None)
    );
    assert_eq!(arrived, Some(Decision::Granted));
}

/// A wake asked at an address whose card says it may not be woken, or that gave no card, is
/// deferred by the card, and counts nothing against the guard.
///
/// Scenario: ana asks bo for a wake where bo's card says bo may not be woken, and where bo's
/// registration gave no card; then, in the first world, the card says bo may be woken and ana
/// asks again, under a line of two wakes a day, her share one (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - each of the first two is deferred by the card, and its task keeps that;
/// - the third is granted: the wake deferred took none of her share.
#[test]
fn a_card_that_may_not_be_woken_defers_the_wake_by_the_card() {
    let mut not = woken(Waking::Not, 2, 0);
    let mut none = woken(Waking::Not, 2, 0);
    none.state.cards.clear();

    let refused = told(&mut not, "ana", asking(), 0);
    let carded = told(&mut none, "ana", asking(), 0);
    let registration = registration(&not, "bo");
    not.state
        .cards
        .insert(registration, card(Waking::WhenAsked));
    let after = told(&mut not, "ana", asking(), 1);

    let deferred = Some(Decision::Deferred(Deferral::Card));
    assert_eq!((refused, carded), (deferred, deferred));
    assert_eq!(
        first_wake(&none),
        Some(Some(Wake::Deferred(Deferral::Card)))
    );
    assert_eq!(after, Some(Decision::Granted));
}

/// A wake asked less than a fold after one granted at its address is folded into it; one asked a
/// whole fold after is granted, the fold counted from the grant.
///
/// Scenario: under a fold of 900 seconds, ana asks bo for a wake at 0, cy at 899 and di at 900
/// (§6.7: "a wake asked less than the fold after one granted at that address is folded into it").
///
/// Expected behavior:
/// - the first is granted, the second folded, the third granted.
#[test]
fn a_wake_inside_the_fold_is_folded_and_one_a_whole_fold_after_is_granted() {
    let mut world = woken(Waking::WhenAsked, 12, 900);

    let decided = [("ana", 0), ("cy", 899), ("di", 900)]
        .map(|(who, now)| told(&mut world, who, asking(), now));

    assert_eq!(
        decided,
        [Decision::Granted, Decision::Folded, Decision::Granted].map(Some)
    );
}

/// The guard counts the wake asked with those of the day before it, and each principal's share is
/// compared exactly, with no rounding.
///
/// Scenario: with no fold, under a line of three wakes a day and a share of one half, so one and a
/// half wakes each: ana asks bo for a wake at 0, ana again at 1, cy at 2, di at 3 and 4, and di
/// again at 86404, a day after 4 (§6.2; §6.7).
///
/// Expected behavior:
/// - ana's first is granted; her second is deferred by the share, two being past one and a half;
/// - cy's and di's first are granted, the third wake of the day within the line; di's second is
///   deferred by the guard, a fourth counted with itself past it;
/// - a day after the last of them, none counts, and di's is granted.
#[test]
fn the_guard_counts_a_wake_with_itself_and_a_share_is_compared_exactly() {
    let mut world = woken(Waking::WhenAsked, 3, 0);

    let decided = [("ana", 0), ("ana", 1), ("cy", 2), ("di", 3), ("di", 4)]
        .map(|(who, now)| told(&mut world, who, asking(), now));
    let later = told(&mut world, "di", asking(), 86_404);

    assert_eq!(
        decided,
        [
            Decision::Granted,
            Decision::Deferred(Deferral::Share),
            Decision::Granted,
            Decision::Granted,
            Decision::Deferred(Deferral::Guard),
        ]
        .map(Some)
    );
    assert_eq!(later, Some(Decision::Granted));
}

/// A gated send that asks for a wake decides nothing while it waits: its receipt says the wake is
/// decided at the pass.
///
/// Scenario: a charter clause gates every send on an approval; ana sends to bo asking for a wake
/// (§5; §8.4, rule 7).
///
/// Expected behavior:
/// - the receipt's wake is to be decided at the pass, and no task is opened.
#[test]
fn a_gated_send_s_wake_is_decided_at_its_pass() {
    let mut world = woken(Waking::WhenAsked, 12, 900);
    world.charter = vec![Clause {
        name: name("two eyes"),
        scope: scope(),
        layer: Layer::Charter,
        modal: Modal::Must,
        rollout: RolloutState::Enforce,
        reads: Reads::Nothing,
        effect: rules::Effect::Gate(Gate::Approval(Vec::new())),
    }];

    let decided = told(&mut world, "ana", asking(), 0);

    assert_eq!(decided, Some(Decision::AtThePass));
    assert_eq!(world.task(&one()), None);
}

/// What admission has not built of a wake stops the send as not built, and never passes it: a wake
/// asked by a send of several copies, or by a message that joins a task; and one owed at an
/// address of a selection.
///
/// Scenario: where bo's card says arrivals wake bo, ana's send to `review/space`, a seat of two
/// places, asking for a wake in two copies; a quiet send to bo, then one asking for a wake about
/// the task it opened, which joins it; and a quiet send to a selection of bo and cy (§4.3, §4.7;
/// §8.4, rule 7).
///
/// Expected behavior:
/// - each stops as not built, in the words of what is not built.
#[test]
fn a_wake_that_admission_has_not_built_stops_the_send() {
    let mut world = woken(Waking::OnArrival, 12, 900);
    let review = seat("review", "space");
    let copies = by(
        &mut world,
        "ana",
        Stated::Send(Send {
            to: Addressed::Seat(review),
            copies: 2,
            ..asking()
        }),
    );
    let silent = by(&mut world, "ana", Stated::Send(quiet()));
    assert!(matches!(silent, Ok(Ok(_))), "{silent:?}");
    let about = by(
        &mut world,
        "ana",
        Stated::Send(Send {
            about: Some(Topic::Fact(one())),
            content: Digest("about it".to_owned()),
            ..asking()
        }),
    );
    let selection = by(
        &mut world,
        "ana",
        Stated::Send(Send {
            to: Addressed::Selection(vec![bo(), seat("agent", "cy")]),
            content: Digest("to both".to_owned()),
            ..quiet()
        }),
    );

    let stopped = |what: &'static str| Err(NotBuilt(what));
    assert_eq!(
        copies.map(|_| ()),
        stopped("a wake owed by a send of several copies (§4.7; §8.4, rule 7)")
    );
    assert_eq!(
        about.map(|_| ()),
        stopped("a wake owed by a message that joins a task (§4.3; §8.4, rule 7)")
    );
    assert_eq!(
        selection.map(|_| ()),
        stopped("a wake owed at an address of a selection (§4.7; §8.4, rule 7)")
    );
}
