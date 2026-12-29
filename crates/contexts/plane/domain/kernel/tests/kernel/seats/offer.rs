// SPDX-License-Identifier: Apache-2.0
//! An offer of a seat by `assign` (§3.2; §3.3, rule 1; §7; §8.1): its rounds and its verdict,
//! whose entry names no fact; who may make one; the take it makes eligible, of its seat by its
//! principal alone and only where the role's `eligible` names whom its declarer or the owner
//! offers; that it stands after its take; and its checks in the order of admission's steps.

use std::collections::BTreeSet;

use munus_kernel::acts::{Assigned, Made, Releasing, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::offer::{self, Assign};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{NotBuilt, Verdict, kind};
use munus_kernel::shape::envelope::{Declared, Said};
use munus_kernel::shape::ledger::{Entry, Fact, Id, Outcome, Revision, Time};
use munus_kernel::shape::machine::{Reaction, Values};
use munus_kernel::shape::parties::{Author, Capacity, Chain};
use munus_kernel::shape::seats::{Eligible, Hold, Holder, Offer, Seat};

use crate::saying::world::World;
use crate::talk::{
    agent, at, converse, declaration, kinds, made, name, principal, registration, scope, seat,
    world,
};

/// An `assign` of `seat` to `to`.
fn assign(seat: Seat, to: &str) -> Stated {
    Stated::Assign(Assigned::Seat(Assign {
        seat,
        to: principal(to),
    }))
}

/// A `take` of `seat`.
fn take(seat: Seat) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat,
        incarnation: None,
    }))
}

/// A `rule` that declares `role`, no agent's, eligible as `eligible` says.
fn rule(role: &str, eligible: Eligible) -> Stated {
    Stated::Rule(munus_kernel::acts::rule::Rule::Role {
        name: name(role),
        declaration: Declaration {
            keys: Some(false),
            eligible: Some(eligible),
            ..declaration()
        },
    })
}

/// `who`'s agent's seat.
fn agent_of(who: &str) -> Seat {
    seat("agent", who)
}

/// The offers a space keeps.
fn offers(world: &World) -> BTreeSet<Offer> {
    world.state.offers.clone()
}

/// The offer of `desk/front` to `who`, as the space keeps it.
fn front_to(who: &str) -> BTreeSet<Offer> {
    BTreeSet::from([offer::of(&seat("desk", "front"), &principal(who))])
}

/// A space in which ana, bo, cy and the owner each attend their agent's seat, and the owner
/// declared `desk`, whose seats are no agent's, eligible to its declarer and to whom it or the
/// owner offers.
fn desk() -> World {
    let mut world = World::new(&["ana", "bo", "cy", "owner"], &[]);
    world.must("owner", None, rule("desk", Eligible::Declarer));
    world
}

/// An assign of a seat by its role's declarer is admitted in three rounds, and keeps the offer,
/// which its entry does not name.
///
/// Scenario: ana attends `agent/ana` and declared `desk`, eligible to its declarer and to whom it
/// or the owner offers; as `agent/ana`, under the id `a1`, she assigns `desk/front` to bo, the
/// answers read at revision 3 (§3.2; §3.3, rule 1; §1.1's table of entry forms).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Owner`,
///   `Role` and `Revision`;
/// - its entry is admitted at revision 4, by ana as `agent/ana`, and states `desk`, `front` and
///   `bo`, with no effect;
/// - the one fact it carries is the offer of `desk/front` to bo, and it carries nothing else, no
///   receipt among it.
#[test]
fn an_assign_of_a_seat_by_its_role_s_declarer_keeps_the_offer_its_entry_does_not_name() {
    let ana = seat("agent", "ana");
    let act = made(
        "ana",
        Some(ana.clone()),
        "a1",
        assign(seat("desk", "front"), "bo"),
    );
    let mut answers = world(&["ana"], "a1", std::slice::from_ref(&ana));
    let chain = Chain {
        registration: registration("ana", &ana, 1),
        binding: None,
    };
    answers.put::<kind::Chain>((principal("ana"), ana.clone(), None), Some(chain));
    answers.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 1))]);
    answers.put::<kind::Role>(name("agent"), Some(agent()));
    answers.put::<kind::Owner>(scope(), Some(principal("owner")));
    let declared = Declaration {
        keys: Some(false),
        eligible: Some(Eligible::Declarer),
        ..declaration()
    };
    answers.put::<kind::Role>(
        name("desk"),
        Some(declare::role(name("desk"), &declared, principal("ana")).unwrap()),
    );
    answers.put::<kind::Revision>((), at(3));

    let (verdict, rounds) = converse::<Admit>(&act, &answers);

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Owner Role Revision"
        ]
    );
    let entry = Entry {
        generation: at(3).generation,
        revision: Revision(4),
        time: Time(0),
        author: Author::Principal {
            principal: principal("ana"),
            seat: ana,
            capacity: None,
            chain: Vec::new(),
        },
        act: Act::Assign,
        declared: Declared {
            said: vec![
                Said::Name(name("desk")),
                Said::Name(name("front")),
                Said::Name(name("bo")),
            ],
            ..Declared::default()
        },
        id: act.id.clone(),
        digest: act.digest.clone(),
        outcome: Outcome::Admitted,
        effects: Vec::new(),
    };
    let offered = Fact::Offer(offer::of(&seat("desk", "front"), &principal("bo")));
    assert_eq!(
        verdict.unwrap(),
        Verdict {
            due: Vec::new(),
            landed: None,
            act: Ok(entry),
            follows: Vec::new(),
            facts: vec![offered],
            measures: Vec::new(),
            budgets: Vec::new(),
            heads: Vec::new(),
            turns: Vec::new(),
            receipt: None,
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: false,
        }
    );
}

/// A seat is offered by its role's declarer or by the scope's owner, with no seat or as one it
/// attends, and anyone else is refused `no_power` and keeps no offer.
///
/// Scenario: a table of assigns of `desk/front` to cy, each in a space in which ana, bo, cy and
/// the owner attend their agent's seats and ana, as `agent/ana`, declared `desk`: by ana as
/// `agent/ana`; by the owner with no seat; by the owner as `agent/owner`; or by bo as `agent/bo`
/// (§3.2, §12's power). What varies is who assigns.
///
/// Expected behavior:
/// - ana's and both of the owner's are admitted, and the space then keeps the offer of
///   `desk/front` to cy;
/// - bo's is refused `no_power`, with no entry, and the space keeps no offer.
#[test]
fn a_seat_is_offered_by_its_role_s_declarer_or_the_owner_and_by_nobody_else() {
    let cases = [
        ("ana", Some(agent_of("ana")), None),
        ("owner", None, None),
        ("owner", Some(agent_of("owner")), None),
        ("bo", Some(agent_of("bo")), Some("no_power")),
    ];

    for (who, as_seat, code) in cases {
        let mut world = World::new(&["ana", "bo", "cy", "owner"], &[]);
        world.must(
            "ana",
            Some(agent_of("ana")),
            rule("desk", Eligible::Declarer),
        );
        let before = world.state.entries.len();
        let came = world.act(who, as_seat.clone(), assign(seat("desk", "front"), "cy"));

        let came = came.unwrap().map(|_| ()).map_err(|refusal| refusal.code.0);
        match code {
            None => {
                assert_eq!(came, Ok(()), "{who} as {as_seat:?}");
                assert_eq!(offers(&world), front_to("cy"), "{who} as {as_seat:?}");
            }
            Some(code) => {
                assert_eq!(came, Err(code.to_owned()), "{who} as {as_seat:?}");
                assert_eq!(world.state.entries.len(), before, "{who} as {as_seat:?}");
                assert!(offers(&world).is_empty(), "{who} as {as_seat:?}");
            }
        }
    }
}

/// An offer makes its principal eligible for its seat alone, whatever seat it takes it as, and it
/// stands after the take, so that the same principal takes the seat again once it released it.
///
/// Scenario: in a space where the owner declared `desk`, eligible to its declarer and to whom it
/// or the owner offers, bo takes `desk/front` as `agent/bo`; the owner assigns `desk/front` to
/// bo; cy takes `desk/front` as `agent/cy`; bo takes `desk/back`, then `desk/front`, as
/// `agent/bo`; he releases that binding and takes `desk/front` again (§3.2; §3.3, rule 1).
///
/// Expected behavior:
/// - bo's take before the offer, cy's take and bo's take of `desk/back` are each refused
///   `not_eligible`;
/// - bo's takes of `desk/front` after the offer are admitted, and his release of it is admitted;
/// - the space keeps the one offer of `desk/front` to bo from the assign to the end.
#[test]
fn an_offer_makes_its_principal_eligible_for_its_seat_alone_and_stands_after_its_take() {
    let mut world = desk();
    let took = |world: &mut World, who: &str, at: &str| {
        world
            .act(who, Some(agent_of(who)), take(seat("desk", at)))
            .unwrap()
            .map(|_| ())
            .map_err(|refusal| refusal.code.0)
    };

    assert_eq!(
        took(&mut world, "bo", "front"),
        Err("not_eligible".to_owned())
    );
    world.must("owner", None, assign(seat("desk", "front"), "bo"));
    assert_eq!(offers(&world), front_to("bo"));
    assert_eq!(
        took(&mut world, "cy", "front"),
        Err("not_eligible".to_owned())
    );
    assert_eq!(
        took(&mut world, "bo", "back"),
        Err("not_eligible".to_owned())
    );
    let taken = world.must("bo", Some(agent_of("bo")), take(seat("desk", "front")));
    let hold = taken.act.unwrap().effects[0].fact.clone();
    assert_eq!(offers(&world), front_to("bo"));
    world.must(
        "bo",
        Some(agent_of("bo")),
        Stated::Release(Releasing::Hold(Release { hold })),
    );
    assert_eq!(offers(&world), front_to("bo"));
    assert_eq!(took(&mut world, "bo", "front"), Ok(()));
    assert_eq!(offers(&world), front_to("bo"));
}

/// An offer makes nobody eligible where the role names those who may take it, or lets anyone take
/// it, and an assign to the role's declarer is admitted all the same.
///
/// Scenario: in a space where the owner attends `agent/owner` and declared `lock`, eligible to cy
/// alone, and `room`, eligible to any principal, the owner assigns `lock/r` to bo, and, as
/// `agent/owner`, `lock/q` to himself; bo takes `lock/r` as `agent/bo`; and dee, to whom nothing is offered, takes `room/x`
/// as `agent/dee` (§3.2; §3.3, rule 1).
///
/// Expected behavior:
/// - both assigns are admitted, and the space keeps both offers;
/// - bo's take of `lock/r` is refused `not_eligible`;
/// - dee's take of `room/x` is admitted.
#[test]
fn an_offer_makes_nobody_eligible_where_the_role_names_its_takers_or_takes_anyone() {
    let mut world = World::new(&["bo", "cy", "dee", "owner"], &[]);
    world.must(
        "owner",
        None,
        rule("lock", Eligible::Principals(vec![principal("cy")])),
    );
    world.must("owner", None, rule("room", Eligible::Any));
    world.must("owner", None, assign(seat("lock", "r"), "bo"));
    world.must(
        "owner",
        Some(agent_of("owner")),
        assign(seat("lock", "q"), "owner"),
    );
    let came = world.act("bo", Some(agent_of("bo")), take(seat("lock", "r")));
    let admitted = world.act("dee", Some(agent_of("dee")), take(seat("room", "x")));

    assert_eq!(
        offers(&world),
        BTreeSet::from([
            offer::of(&seat("lock", "q"), &principal("owner")),
            offer::of(&seat("lock", "r"), &principal("bo")),
        ])
    );
    assert_eq!(
        came.unwrap().map(|_| ()).map_err(|refusal| refusal.code.0),
        Err("not_eligible".to_owned())
    );
    assert!(matches!(admitted, Ok(Ok(_))), "{admitted:?}");
}

/// A role whose seats are no agent's, a term of 10 and any principal eligible, which ana registers
/// at the time 0: `temp`.
fn temp() -> Stated {
    Stated::Rule(munus_kernel::acts::rule::Rule::Role {
        name: name("temp"),
        declaration: Declaration {
            term: Some(Time(10)),
            ..declaration()
        },
    })
}

/// What an assign of a seat came to in one case of the test below, with the entries it added to the
/// ledger and whether ana's registration of `temp/ana` is live after it.
fn ordered(world: &mut World, made: &Made) -> (Result<String, NotBuilt>, Vec<Act>, bool) {
    let before = world.state.entries.len();
    let came = world.decided(made).map(|came| match came {
        Ok(_) => "admitted".to_owned(),
        Err(refusal) => match refusal.values {
            Values::Nearest(names) => format!("{} {names:?}", refusal.code.0),
            Values::None
            | Values::Missed {
                address: _,
                nearest: _,
            }
            | Values::Address(_)
            | Values::Most(_)
            | Values::Unattended {
                address: _,
                count: _,
            }
            | Values::Recorded(_)
            | Values::Left(_)
            | Values::Holders(_)
            | Values::Past { line: _, until: _ }
            | Values::State(_) => refusal.code.0,
        },
    });
    let added = world.state.entries[before..]
        .iter()
        .map(|entry| entry.act)
        .collect();
    let live = world.state.facts.values().any(|fact| match fact {
        Fact::Hold(Hold::Live(live)) => live.holder == Holder::Principal(principal("ana")),
        Fact::Hold(Hold::Ended(_))
        | Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Clause(_)
        | Fact::Set(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => false,
    });
    (came, added, live)
}

/// An assign's checks come in the order of admission's steps: the seat it is made as, then the
/// role it names, each with nothing recorded; a capacity, which is not built; what fell due on its
/// author's registration, recorded first; and last the power.
///
/// Scenario: a table of assigns at the time 20, in a space where bo, cy and the owner attend their
/// agent's seats, the owner declared `desk` and `temp`, a role of a term of 10, ana registered
/// `temp/ana` at 0 and, as `temp/ana`, declared `stall`: dee, who attends nothing,
/// assigns as `agent/dee` the undeclared `nope/x`; bo, as `agent/bo`, assigns the undeclared
/// `agnet/x`, for which he would have no power; the owner names the capacity `hold-1`; ana, as
/// `temp/ana`, assigns `nope/x`; she assigns `stall/a`, whose role she declared; she assigns
/// `desk/front`, for which she has no power (§8.1, steps 3 to 5; §12). What varies is the assign.
///
/// Expected behavior:
/// - dee's is refused `not_holder`, and bo's `undeclared` with the nearest name `agent`, each with
///   no entry and ana's registration live;
/// - the owner's in a capacity stops as not built, as an act in a capacity, with no entry and ana's
///   registration live;
/// - ana's of `nope/x` is refused `undeclared`, with no nearest name, no entry and her
///   registration live;
/// - ana's of `stall/a` and of `desk/front` are each refused `not_holder`, after the plane's `end`
///   of her registration, its one entry, and that registration ended;
/// - no case keeps an offer.
#[test]
fn an_assign_s_checks_come_in_the_order_of_admission_s_steps() {
    let space = || {
        let mut world = World::new(&["bo", "cy", "owner"], &[]);
        world.must("owner", None, rule("desk", Eligible::Declarer));
        world.must("owner", None, temp());
        world.must("ana", None, take(seat("temp", "ana")));
        world.must(
            "ana",
            Some(seat("temp", "ana")),
            rule("stall", Eligible::Any),
        );
        world.now = Time(20);
        world
    };
    let by = |who: &str, at: Option<Seat>, stated: Stated| made(who, at, "z1", stated);
    let mut in_capacity = by("owner", None, assign(seat("desk", "front"), "cy"));
    in_capacity.capacity = Some(Capacity::Hold(Id("hold-1".to_owned())));
    let temp_ana = || Some(seat("temp", "ana"));
    let end = vec![Act::Reaction(Reaction::End)];
    let cases = [
        (
            by(
                "dee",
                Some(agent_of("dee")),
                assign(seat("nope", "x"), "bo"),
            ),
            Ok("not_holder".to_owned()),
            Vec::new(),
            true,
        ),
        (
            by("bo", Some(agent_of("bo")), assign(seat("agnet", "x"), "cy")),
            Ok("undeclared [Name(\"agent\")]".to_owned()),
            Vec::new(),
            true,
        ),
        (
            in_capacity,
            Err(NotBuilt("an act in a capacity")),
            Vec::new(),
            true,
        ),
        (
            by("ana", temp_ana(), assign(seat("nope", "x"), "cy")),
            Ok("undeclared []".to_owned()),
            Vec::new(),
            true,
        ),
        (
            by("ana", temp_ana(), assign(seat("stall", "a"), "cy")),
            Ok("not_holder".to_owned()),
            end.clone(),
            false,
        ),
        (
            by("ana", temp_ana(), assign(seat("desk", "front"), "cy")),
            Ok("not_holder".to_owned()),
            end,
            false,
        ),
    ];

    for (act, came, added, live) in cases {
        let mut world = space();
        assert_eq!(
            ordered(&mut world, &act),
            (came, added, live),
            "{:?}",
            act.stated
        );
        assert!(offers(&world).is_empty(), "{:?}", act.stated);
    }
}
