// SPDX-License-Identifier: Apache-2.0
//! A `take` of a seat in its taker's own name, decided by admission (§3.3, §8.1): its rounds,
//! the hold it begins, its refusals, and each check it meets that is not built.

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Fact, Generation, Id, Revision, Signal, Time};
use munus_kernel::shape::machine::{Receipt, Referred};
use munus_kernel::shape::parties::{Author, Capacity};
use munus_kernel::shape::seats::{
    Breaks, Eligible, Hold, Holder, Lease, Live, Match, Places, Region, Role, Token,
};

use crate::talk::{
    agent, at, converse, declaration, kinds, made, name, principal, refusal, refused_whole,
    registration, scope, seat, world,
};

/// ana's take of `agent/ana`, under the id `t1`.
pub fn take() -> Made {
    made(
        "ana",
        None,
        "t1",
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "ana"),
            incarnation: None,
        })),
    )
}

/// A world for ana's take of `agent/ana`, its role `role`, its seat held by `holders`, with
/// `begun` holds begun there and the answers read at revision 1.
pub fn taking(role: Option<Role>, holders: Vec<Hold>, begun: u64) -> Answers {
    let ana = seat("agent", "ana");
    let mut world = world(&["ana"], "t1", &[ana.clone(), seat("agent", "bo")]);
    world.put::<kind::Role>(name("agent"), role);
    world.put::<kind::Roles>((), vec![name("agent")]);
    world.put::<kind::Holders>(ana.clone(), holders.clone());
    for hold in &holders {
        world.put::<kind::Sourced>(crate::talk::held(hold).clone(), Vec::new());
        world.put::<kind::Worked>(crate::talk::held(hold).clone(), None);
        world.put::<kind::Hold>(crate::talk::held(hold).clone(), Some(hold.clone()));
    }
    world.put::<kind::Overlapping>(Region::Seat(ana.clone()), holders);
    world.put::<kind::Revoked>((principal("ana"), scope()), false);
    world.put::<kind::Offered>((ana.clone(), principal("ana")), false);
    world.put::<kind::Begun>(Region::Seat(ana), begun);
    world.put::<kind::Revision>((), at(1));
    world.put::<kind::Made>((name("hold"), 1), Id("hold-1".to_owned()));
    world
}

/// The role `agent` with `change` made to it.
pub fn agent_with(change: impl FnOnce(&mut Role)) -> Role {
    let mut role = agent();
    change(&mut role);
    role
}

/// A take of an agent's free seat is admitted in five rounds, and begins a registration of one
/// place whose token is the revision of its entry.
///
/// Scenario: ana takes `agent/ana` in her own name at time 0, in a world where `agent` is
/// declared with one place for any principal, no hold covers the seat or has begun there,
/// and the answers are read at revision 1 (§3.3).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Role`, `Revoked`, `Revision` and
///   `Made`, then, the region its role's `match` makes of the seat being known, `Overlapping`
///   and `Begun`, then, where it begins a registration, `Waking`, the wakes owed under it;
/// - its entry is admitted at revision 2, by ana as `agent/ana`, whose effect is `hold-1`;
/// - it begins `hold-1`, ana's live registration of `agent/ana`, of one unit, at generation
///   1, whose token is the space's generation 1 with the revision 2;
/// - its receipt is `hold-1`, with no outcome.
#[test]
fn a_take_of_a_free_seat_is_admitted_and_begins_a_registration_whose_token_is_its_revision() {
    let (verdict, rounds) = converse::<Admit>(&take(), &taking(Some(agent()), Vec::new(), 0));

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Role Revoked Revision Made",
            "Overlapping Begun",
            "Waking"
        ]
    );
    let entry = verdict.act.clone().unwrap();
    assert_eq!(
        (entry.revision, entry.author, entry.effects.len()),
        (
            Revision(2),
            Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            1
        )
    );
    assert_eq!(
        verdict.facts,
        [Fact::Hold(Hold::Live(Live {
            id: Id("hold-1".to_owned()),
            holder: Holder::Principal(principal("ana")),
            region: Region::Seat(seat("agent", "ana")),
            units: 1,
            limit: Some(1),
            generation: Generation(1),
            token: Token {
                generation: Generation(1),
                revision: Some(Revision(2)),
            },
            began: Time(0),
            taken: Revision(2),
            renewed: Time(0),
            source: None,
        }))]
    );
    assert_eq!(
        verdict.receipt,
        Some(Receipt {
            refers: Referred::One(Id("hold-1".to_owned())),
            outcome: None,
            wake: None,
            incarnation: Some(Generation(1)),
        })
    );
}

/// A take of a seat of more places, where a hold has begun before, begins the next
/// generation, and its token orders nothing.
///
/// Scenario: ana takes `agent/ana` where `agent` has two places, bo's registration already
/// holds one of them, and one hold has begun at the seat (§3.3, rule 3).
///
/// Expected behavior:
/// - the hold it begins is at generation 2;
/// - its token is the space's generation 1, with no revision: it orders nothing.
#[test]
fn a_take_of_a_seat_of_more_places_begins_the_next_generation_and_its_token_orders_nothing() {
    let pool = agent_with(|role| {
        role.places = Places {
            lower: 1,
            upper: Some(2),
        };
    });
    let bo = Hold::Live(registration("bo", &seat("agent", "ana"), 1));

    let (verdict, _) = converse::<Admit>(&take(), &taking(Some(pool), vec![bo], 1));

    let facts = verdict.unwrap().facts;
    let [Fact::Hold(Hold::Live(live))] = facts.as_slice() else {
        panic!("no hold begun");
    };
    assert_eq!(live.generation, Generation(2));
    assert_eq!(
        live.token,
        Token {
            generation: Generation(1),
            revision: None,
        }
    );
}

/// A principal that may not take a seat is refused: `revoked`, or `not_eligible` for a seat
/// that is no agent's or a role that does not name it.
///
/// Scenario: a table of ana's take of `agent/ana`, each in the world above with one thing
/// changed: ana is revoked in the space (§10); `agent`'s seats are not its keys (§3.1);
/// `agent` names only bo as eligible; or `agent` takes its default, eligible to its declarer,
/// the owner, and to whom a seat is offered, and nothing is offered to ana (§3.2). What
/// varies is that thing.
///
/// Expected behavior:
/// - the first is refused `revoked`, and each other `not_eligible`, each with no rule.
#[test]
fn a_principal_that_may_not_take_a_seat_is_refused_revoked_or_not_eligible() {
    let mut revoked = taking(Some(agent()), Vec::new(), 0);
    revoked.put::<kind::Revoked>((principal("ana"), scope()), true);
    let declared = |declaration: &Declaration| {
        declare::role(name("agent"), declaration, principal("owner")).unwrap()
    };
    let cases = [
        (revoked, "revoked"),
        (
            taking(
                Some(declared(&Declaration {
                    keys: Some(false),
                    ..declaration()
                })),
                Vec::new(),
                0,
            ),
            "not_eligible",
        ),
        (
            taking(
                Some(agent_with(|role| {
                    role.eligible = Eligible::Principals(vec![principal("bo")]);
                })),
                Vec::new(),
                0,
            ),
            "not_eligible",
        ),
        (
            taking(
                Some(agent_with(|role| {
                    role.eligible = Eligible::Declarer;
                })),
                Vec::new(),
                0,
            ),
            "not_eligible",
        ),
    ];

    for (world, code) in cases {
        let (verdict, _) = converse::<Admit>(&take(), &world);
        assert_eq!(refusal(&verdict.unwrap()), Some((code, None)), "{code}");
    }
}

/// Each check that a take meets and that is not built stops it as not built, and never
/// passes it.
///
/// Scenario: a table of a take of `agent/ana`, each in the world above with one thing
/// changed: it names a capacity; `agent` matches by interval, so that a take names its interval
/// and no seat; or bo's registration covers the seat under a lease that presence breaks after a
/// silence, which the model starts counting when its courier first looks (§3.1, §3.2). What
/// varies is that thing.
///
/// Expected behavior:
/// - each stops as not built, at the check it changed, in the specification's words, and
///   gives no verdict.
#[test]
fn each_check_a_take_meets_and_that_is_not_built_stops_it_and_never_passes_it() {
    let ana = seat("agent", "ana");
    let mut in_capacity = take();
    in_capacity.capacity = Some(Capacity::Seat(seat("review", "space")));
    let bo = || vec![Hold::Live(registration("bo", &ana, 1))];
    let interval = agent_with(|role| role.matching = Match::Interval);
    let mut present = taking(
        Some(agent_with(|role| {
            role.lease = Some(Lease {
                silence: Time(90),
                breaks: Breaks::Presence,
            });
        })),
        bo(),
        1,
    );
    present.put::<kind::Signal>((Signal::Heartbeat, Id("bo's hold".to_owned())), None);
    let cases = [
        (
            in_capacity,
            taking(Some(agent()), Vec::new(), 0),
            "an act in a capacity",
        ),
        (
            take(),
            taking(Some(interval), Vec::new(), 0),
            "a take of an interval, which names its interval and no seat",
        ),
        (
            take(),
            present,
            "a lease broken by presence, with a silence",
        ),
    ];

    for (act, world, why) in cases {
        let (decided, _) = converse::<Admit>(&act, &world);
        assert_eq!(decided.map(|_| ()), Err(NotBuilt(why)), "{why}");
    }
}

/// A refused take's verdict carries nothing of its own.
///
/// Scenario: two of ana's takes of `agent/ana` that admission refuses, with nothing falling
/// due on their way: one while ana is revoked in the space (§10), one of a role that names only
/// bo as eligible (§3.2). What varies is the refusal (§1.1).
///
/// Expected behavior:
/// - each verdict is its refusal whole, `revoked` and `not_eligible`: no entry, and no fact,
///   budget, measure, head, receipt or signal.
#[test]
fn a_refused_take_s_verdict_carries_nothing_of_its_own() {
    let mut revoked = taking(Some(agent()), Vec::new(), 0);
    revoked.put::<kind::Revoked>((principal("ana"), scope()), true);
    let only_bo = taking(
        Some(agent_with(|role| {
            role.eligible = Eligible::Principals(vec![principal("bo")]);
        })),
        Vec::new(),
        0,
    );

    for (world, code) in [(revoked, "revoked"), (only_bo, "not_eligible")] {
        let (verdict, _) = converse::<Admit>(&take(), &world);
        assert_eq!(verdict, Ok(refused_whole(code, None)), "{code}");
    }
}

/// A registration of a seat whose `places` has no upper end, beside another principal's, stops as
/// not built where it crosses that hold.
///
/// Scenario: ana takes `agent/ana` in her own name, where `agent`'s `places` is `any`, from 0
/// with no upper end, and bo's registration already covers `agent/ana`; the model serves a
/// `crossing` to the head of each of the two holders (§3.1, §4.6, §8.1).
///
/// Expected behavior:
/// - the take stops as not built, as a crossing of a registration, which the model serves to its
///   principal and to no seat's head, and gives no verdict.
#[test]
fn a_registration_that_crosses_another_hold_stops_as_not_built() {
    let any = agent_with(|role| {
        role.places = Places {
            lower: 0,
            upper: None,
        };
    });
    let bo = Hold::Live(registration("bo", &seat("agent", "ana"), 1));

    let (decided, _) = converse::<Admit>(&take(), &taking(Some(any), vec![bo], 1));

    assert_eq!(
        decided.map(|_| ()),
        Err(NotBuilt(
            "a crossing of a registration, served to its principal and no seat"
        ))
    );
}
