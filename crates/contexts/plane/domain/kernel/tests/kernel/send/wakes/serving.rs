// SPDX-License-Identifier: Apache-2.0
//! The card a send's wake reads is the receiver's: the card of the registration that serves its
//! address, a prefix that covers it included (§8.4, rule 7). Of one principal's registrations that
//! cover a seat, the one of exactly that seat serves, else the one begun first (§3.1); the
//! registrations of several principals are a pool (§3.4), whatever their cards say; where the one
//! that serves gave no card, nothing there may be woken; and a joining message and a selection read
//! the same card, so a card by prefix that says arrivals wake it owes the first a wake at a key it
//! covers, and stops the second.

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Digest, Id, Time};
use munus_kernel::shape::machine::{Decision, Referred};
use munus_kernel::shape::rules::{Bound, Share};
use munus_kernel::shape::seats::{Match, Places, Seat, Waking};
use munus_kernel::shape::task::{Deferral, Wake};

use super::{card, owing};
use crate::saying::acts::{by, one, send};
use crate::saying::world::World;
use crate::talk::{declaration, lined, live_hold, name, seat};
use crate::time::waits::gating;

/// The seat `runner/<point>`.
fn runner(point: &str) -> Seat {
    seat("runner", point)
}

/// A space in which ana registered `agent/ana`, and the owner declared `runner`, a role whose
/// seats are its keys, matched by prefix, of `places` places; under 12 wakes a day, a fold of 900
/// seconds and a share of one half.
fn space_of(places: u32) -> World {
    let mut world = World::new(&["ana"], &[]);
    let runner = Rule::Role {
        name: name("runner"),
        declaration: Declaration {
            places: Some(Places {
                lower: 1,
                upper: Some(places),
            }),
            matching: Some(Match::Prefix),
            ..declaration()
        },
    };
    world.must("owner", None, Stated::Rule(runner));
    world.lines = vec![
        lined("wakes", Bound::Count(12)),
        lined("fold", Bound::Length(Time(900))),
        lined("wakes share", Bound::Share(Share::new(1, 2).unwrap())),
    ];
    world
}

/// Has `who` register `runner/<point>`, its card saying what runs at its door is woken as
/// `waking` says, or giving none; returns the registration.
fn registered(world: &mut World, who: &str, point: &str, waking: Option<Waking>) -> Id {
    let take = Take {
        seat: runner(point),
        incarnation: None,
    };
    let taken = world.must(who, None, Stated::Take(Taking::Seat(take)));
    let registration = taken.facts.iter().find_map(live_hold).unwrap();
    if let Some(waking) = waking {
        world.state.cards.insert(registration.clone(), card(waking));
    }
    registration
}

/// A send of `content` to `to` that asks for no wake.
fn quiet(to: &Seat, content: &str) -> Send {
    Send {
        content: Digest(content.to_owned()),
        ..send(to, Vec::new())
    }
}

/// A send of `content` to `to` that asks for a wake.
fn waking(to: &Seat, content: &str) -> Send {
    Send {
        wake: true,
        ..quiet(to, content)
    }
}

/// What ana's send `stated` came to: the decision its receipt says, none where it owes no wake.
fn decided(world: &mut World, stated: Send) -> Option<Decision> {
    match by(world, "ana", Stated::Send(stated)) {
        Ok(Ok(verdict)) => verdict.receipt.and_then(|receipt| receipt.wake),
        other => panic!("ana's send came to {other:?}"),
    }
}

/// A registration by prefix serves every seat its prefix covers, and its card is the receiver's
/// there: a card saying arrivals wake what runs at its door makes a quiet send to a key under it
/// owe a wake, granted.
///
/// Scenario: `runner` of one place; the runtime registers `runner/pool`, its card saying arrivals
/// wake what runs there, so it may be woken; ana sends `runner/pool/k0` a task asking for no wake,
/// then `runner/pool` one (§2; §3.4; §8.4, rule 7: "where the receiver's card declares that
/// arrivals wake it; and then only where the card says that the receiver may be woken").
///
/// Expected behavior:
/// - the send to `runner/pool/k0` owes a wake, granted, named by `task-1` and owed at that key;
/// - the send to `runner/pool`, the prefix's own point, is granted one too.
#[test]
fn a_prefix_registration_s_card_owes_a_wake_at_each_key_it_covers() {
    let mut world = space_of(1);
    registered(&mut world, "runtime", "pool", Some(Waking::OnArrival));

    let under = decided(&mut world, quiet(&runner("pool/k0"), "to a key"));
    let owed = owing(&world);
    let own = decided(&mut world, quiet(&runner("pool"), "to its point"));

    assert_eq!(under, Some(Decision::Granted));
    assert_eq!(owed, [(one(), runner("pool/k0"))]);
    assert_eq!(own, Some(Decision::Granted));
}

/// Of one principal's registrations that cover a seat, its acts there are made under the one of
/// exactly that seat, else the one begun first, and that one serves the seat: its card, and no
/// other, says whether arrivals wake it.
///
/// Scenario: `runner` of two places; in two spaces the runtime registers `runner/pool`, then
/// `runner/pool/k0`, one card saying arrivals wake what runs there and the other that it is woken
/// only when asked, the other way round in the second space; in each, ana sends a task asking no
/// wake to `runner/pool/k0`, which both cover and the second is of, then to `runner/pool/k0/x`,
/// which both cover and neither is of (§3.1: "An act at a seat that more than one hold of its
/// author covers is made under the hold of exactly that seat, and otherwise under the one of them
/// begun first"; §3.4; §8.4, rule 7).
///
/// Expected behavior:
/// - where `runner/pool/k0`'s card says arrivals wake it, the send there is granted a wake, and the
///   one to `runner/pool/k0/x` owes none, as `runner/pool`'s card says;
/// - the other way round, the send to `runner/pool/k0` owes none, and the one to
///   `runner/pool/k0/x` is granted a wake.
#[test]
fn of_one_principal_s_registrations_the_one_of_exactly_the_seat_serves_else_the_first_begun() {
    let came = [
        (Waking::WhenAsked, Waking::OnArrival),
        (Waking::OnArrival, Waking::WhenAsked),
    ]
    .map(|(prefix, key)| {
        let mut world = space_of(2);
        registered(&mut world, "runtime", "pool", Some(prefix));
        registered(&mut world, "runtime", "pool/k0", Some(key));
        [
            decided(&mut world, quiet(&runner("pool/k0"), "of it")),
            decided(&mut world, quiet(&runner("pool/k0/x"), "under it")),
        ]
    });

    assert_eq!(
        came,
        [
            [Some(Decision::Granted), None],
            [None, Some(Decision::Granted)],
        ]
    );
}

/// Of two prefixes of one principal that cover a seat, neither of exactly it, the one begun first
/// serves it, whichever is wider.
///
/// Scenario: `runner` of two places; the runtime registers `runner/pool/k0`, its card saying
/// arrivals wake what runs there, then `runner/pool`, its card saying it is woken only when asked;
/// ana sends a task asking no wake to `runner/pool/k0/x`, which both cover, then to
/// `runner/pool/k1`, which only `runner/pool` covers (§3.1: "and otherwise under the one of them
/// begun first"; §8.4, rule 7).
///
/// Expected behavior:
/// - the send to `runner/pool/k0/x` is granted a wake, as `runner/pool/k0`'s card says;
/// - the one to `runner/pool/k1` owes none, as `runner/pool`'s card says.
#[test]
fn of_two_prefixes_of_one_principal_over_a_seat_the_one_begun_first_serves_however_narrow() {
    let mut world = space_of(2);
    registered(&mut world, "runtime", "pool/k0", Some(Waking::OnArrival));
    registered(&mut world, "runtime", "pool", Some(Waking::WhenAsked));

    let under = decided(&mut world, quiet(&runner("pool/k0/x"), "under both"));
    let beside = decided(&mut world, quiet(&runner("pool/k1"), "under one"));

    assert_eq!([under, beside], [Some(Decision::Granted), None]);
}

/// The registrations of several principals that serve one seat are a pool's, whichever covers it
/// by prefix: a wake owed there is not built, whatever their cards say.
///
/// Scenario: `runner` of two places; in three spaces the runtime registers `runner/pool` and
/// another principal `runner/pool/k0`; both cards say arrivals wake what runs there, or only the
/// runtime's, the other giving none, or only the other's; in each, ana sends `runner/pool/k0` a
/// task asking no wake (§3.4: "several runtimes run at one address, which is a pool"; §8.4, rule
/// 7).
///
/// Expected behavior:
/// - in each space, the send stops as not built, a wake at a pool.
#[test]
fn the_registrations_of_two_principals_serving_one_seat_are_a_pool_whose_wake_is_not_built() {
    let arrives = Some(Waking::OnArrival);
    let came = [(arrives, arrives), (arrives, None), (None, arrives)].map(|(prefix, key)| {
        let mut world = space_of(2);
        registered(&mut world, "runtime", "pool", prefix);
        registered(&mut world, "other", "pool/k0", key);
        let stated = quiet(&runner("pool/k0"), "to a pool");
        by(&mut world, "ana", Stated::Send(stated)).map(|_| ())
    });

    let pool = "a wake owed at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert_eq!(
        came,
        [
            Err(NotBuilt(pool)),
            Err(NotBuilt(pool)),
            Err(NotBuilt(pool))
        ]
    );
}

/// The registrations of several principals of exactly one seat are a pool: a wake asked there is
/// not built where a card among theirs says it may be woken, since which of them receives decides
/// it; where none does, it is deferred by the card, as each of theirs would defer it.
///
/// Scenario: `runner` of two places; in five spaces the runtime and another principal each register
/// `runner/pool/k0`, giving no card; one card saying it may not be woken and none; two such cards;
/// one card saying it is woken when asked and none; and one saying it may not be woken beside one
/// saying it is woken when asked; in each, ana sends `runner/pool/k0` a task asking for a wake
/// (§3.4; §8.4, rule 7: "and then only where the card says that the receiver may be woken").
///
/// Expected behavior:
/// - in the first three, where no card says it may be woken, the wake is deferred by the card;
/// - in the last two, the send stops as not built, a wake at a pool.
#[test]
fn a_wake_asked_at_a_pool_is_deferred_where_no_card_may_wake_it_and_else_not_built() {
    let (not, asked) = (Some(Waking::Not), Some(Waking::WhenAsked));
    let shapes = [
        (None, None),
        (not, None),
        (not, not),
        (asked, None),
        (not, asked),
    ];
    let came = shapes.map(|(one, other)| {
        let mut world = space_of(2);
        registered(&mut world, "runtime", "pool/k0", one);
        registered(&mut world, "other", "pool/k0", other);
        let stated = waking(&runner("pool/k0"), "to a pool");
        by(&mut world, "ana", Stated::Send(stated)).map(|came| {
            (came.ok())
                .and_then(|verdict| verdict.receipt)
                .and_then(|receipt| receipt.wake)
        })
    });

    let deferred = Ok(Some(Decision::Deferred(Deferral::Card)));
    let pool = Err(NotBuilt(
        "a wake owed at an address that the registrations of several principals serve, a pool \
         (§3.4; §8.4, rule 7)",
    ));
    assert_eq!(came, [deferred, deferred, deferred, pool, pool]);
}

/// Where the registration that serves a seat gave no card, nothing there may be woken: a quiet
/// send owes no wake, and a wake asked is deferred by the card, whatever card another registration
/// of the same principal that covers the seat gave.
///
/// Scenario: `runner` of two places; in one space the runtime registers `runner/pool` and gives no
/// card; in another it registers `runner/pool` with a card saying arrivals wake what runs there,
/// then `runner/pool/k0`, giving none; in each, ana sends `runner/pool/k0` a task asking no wake,
/// then one asking for one (§3.1; §8.4, rule 7: "and then only where the card says that the
/// receiver may be woken").
///
/// Expected behavior:
/// - in each space, the quiet send owes no wake, and the wake asked is deferred by the card.
#[test]
fn a_seat_whose_serving_registration_gave_no_card_owes_no_wake_and_defers_one_asked() {
    let came = [false, true].map(|carded_prefix| {
        let mut world = space_of(2);
        if carded_prefix {
            registered(&mut world, "runtime", "pool", Some(Waking::OnArrival));
            registered(&mut world, "runtime", "pool/k0", None);
        } else {
            registered(&mut world, "runtime", "pool", None);
        }
        [
            decided(&mut world, quiet(&runner("pool/k0"), "quiet")),
            decided(&mut world, waking(&runner("pool/k0"), "asking")),
        ]
    });

    let deferred = Some(Decision::Deferred(Deferral::Card));
    assert_eq!(came, [[None, deferred]; 2]);
}

/// A gated send's wake, decided at its pass, reads the card of the registration that serves its
/// address there, a prefix that covers it included.
///
/// Scenario: `runner` of one place; the runtime registers `runner/pool`, its card saying what runs
/// there is woken when asked; the charter's clause `two eyes` gates every send on the owner's
/// approval; ana sends `runner/pool/k0` a task asking for a wake, and the owner approves it (§5;
/// §8.4, rule 7: "A gated send's wake is decided at its pass").
///
/// Expected behavior:
/// - the send's receipt says its wake is decided at the pass;
/// - once approved, the one task its pass opens keeps that its wake was granted, and it is owed at
///   `runner/pool/k0`.
#[test]
fn a_gated_send_s_wake_at_its_pass_reads_the_card_of_the_prefix_serving_its_address() {
    let mut world = space_of(1);
    registered(&mut world, "runtime", "pool", Some(Waking::WhenAsked));
    world.charter = vec![gating(&[])];
    let stated = waking(&runner("pool/k0"), "gated");

    let sent = match by(&mut world, "ana", Stated::Send(stated)) {
        Ok(Ok(verdict)) => verdict.receipt,
        other => panic!("ana's send came to {other:?}"),
    };
    let gated = match sent.as_ref().map(|receipt| &receipt.refers) {
        Some(Referred::One(gated)) => gated.clone(),
        other => panic!("the gated send referred to {other:?}"),
    };
    let approved = world.act("owner", None, Stated::Witness(Witnessed::Approval(gated)));
    let kept: Vec<_> = (world.tasks().into_iter())
        .map(|found| (task::history(found).wakes.first()).map(|arrival| arrival.wake.clone()))
        .collect();
    let owed: Vec<Seat> = owing(&world).into_iter().map(|(_, to)| to).collect();

    assert_eq!(
        sent.and_then(|receipt| receipt.wake),
        Some(Decision::AtThePass)
    );
    assert!(matches!(approved, Ok(Ok(_))), "{approved:?}");
    assert_eq!(kept, [Some(Wake::Ended)]);
    assert_eq!(owed, [runner("pool/k0")]);
}

/// A message that joins a task, and a send to a selection, read the card of the registration that
/// serves each address, a prefix's included: where a card by prefix says arrivals wake what runs
/// there, a quiet message that joins a task at a key it covers owes a wake, decided as a send's
/// is, and a quiet send to a selection that holds one owes a wake that is not built.
///
/// Scenario: `runner` of one place; the runtime registers `runner/pool`, its card saying arrivals
/// wake what runs there; ana sends `runner/pool/k0` a task asking no wake, then a message asking
/// none about that task, which joins it, and a task asking none to the selection `runner/pool/k0`
/// and `runner/pool/k1` (§4.3, §4.7; §8.4, rule 7: "or where the receiver's card declares that
/// arrivals wake it").
///
/// Expected behavior:
/// - the first send is granted a wake;
/// - the joining message owes one too, granted, since no call was made there and no door is open;
/// - the send to the selection stops as not built, a wake owed at an address of a selection.
#[test]
fn a_prefix_card_saying_arrivals_wake_owes_a_quiet_join_a_wake_and_stops_a_selection_under_it() {
    let mut world = space_of(1);
    registered(&mut world, "runtime", "pool", Some(Waking::OnArrival));
    let first = decided(&mut world, quiet(&runner("pool/k0"), "opens a task"));
    let joined = Send {
        about: Some(Topic::Fact(one())),
        ..quiet(&runner("pool/k0"), "about it")
    };
    let selection = Send {
        to: Addressed::Selection(vec![runner("pool/k0"), runner("pool/k1")]),
        ..quiet(&runner("pool/k0"), "to both")
    };

    let joins = decided(&mut world, joined);
    let came = by(&mut world, "ana", Stated::Send(selection)).map(|_| ());

    assert_eq!(first, Some(Decision::Granted));
    assert_eq!(joins, Some(Decision::Granted));
    assert_eq!(
        came,
        Err(NotBuilt(
            "a wake owed at an address of a selection (§4.7; §8.4, rule 7)"
        ))
    );
}
