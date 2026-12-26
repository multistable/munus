// SPDX-License-Identifier: Apache-2.0
//! A take beyond a free place (§3.3, §8.1): a take of a hold its taker already has, a full place
//! and who holds it, a role that matches by prefix, the first register where no role stands, and
//! what a renewal and a new start serve at a seat of no upper end.

mod declaring;

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Verdict, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Fact, Generation, Id, Revision, Time};
use munus_kernel::shape::machine::{Referred, Values};
use munus_kernel::shape::seats::{
    Ended, Ending, Hold, Holder, Lapse, Live, Match, Region, Role, Token,
};

use crate::bind::{bind, binding_world, team};
use crate::take::{agent_with, take, taking};
use crate::talk::{agent, converse, name, principal, registration, scope, seat, space};

/// ana's take of `agent/ana` presenting `incarnation`.
pub fn presenting(incarnation: Option<Generation>) -> Made {
    let mut made = take();
    made.stated = Stated::Take(Taking::Seat(Take {
        seat: seat("agent", "ana"),
        incarnation,
    }));
    made
}

/// `live` ended at time 0 as `ending` says.
pub fn ended(live: &Live, ending: Ending) -> Hold {
    Hold::Ended(Ended {
        id: live.id.clone(),
        holder: live.holder.clone(),
        region: live.region.clone(),
        units: live.units,
        generation: live.generation,
        ended: Time(0),
        ending,
    })
}

/// The code and the values of a verdict's refusal, where it is one.
pub fn refused(verdict: &Verdict) -> Option<(&str, &Values)> {
    verdict
        .act
        .as_ref()
        .err()
        .map(|refusal| (refusal.code.0.as_str(), &refusal.values))
}

/// A take of a registration its taker already has starts it again where it presents no
/// incarnation or another than the live one, renews it where it presents the live one, and is
/// superseded where it presents an older one.
///
/// Scenario: ana holds `agent/ana` by her registration of generation 1, taken at revision 1, and
/// takes it again at time 0, the answers read at revision 1, presenting no incarnation, the
/// incarnation 2, the incarnation 1, and the incarnation 0 (§3.3, rule 1 and its sentence on the
/// same principal; §8.1).
///
/// Expected behavior:
/// - with none, and with 2, the registration is started again: generation 2, its token fixed by
///   this take's entry at revision 2, its first take and its start kept, and its receipt is it;
/// - with 1, it is renewed: its generation and its token as they were;
/// - with 0, the take is refused `superseded`, with no rule.
#[test]
fn a_take_of_its_own_registration_starts_it_again_renews_it_or_is_superseded() {
    let own = registration("ana", &seat("agent", "ana"), 1);
    let world = taking(Some(agent()), vec![Hold::Live(own.clone())], 1);
    let started = Hold::Live(Live {
        generation: Generation(2),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(2)),
        },
        ..own.clone()
    });
    let decided = |incarnation| {
        converse::<Admit>(&presenting(incarnation), &world)
            .0
            .unwrap()
    };

    for incarnation in [None, Some(Generation(2))] {
        let again = decided(incarnation);
        assert_eq!(
            again.facts,
            [Fact::Hold(started.clone())],
            "{incarnation:?}"
        );
        assert_eq!(
            again.receipt.map(|receipt| receipt.refers),
            Some(Referred::One(own.id.clone()))
        );
    }
    assert_eq!(
        decided(Some(Generation(1))).facts,
        [Fact::Hold(Hold::Live(own.clone()))]
    );
    let old = decided(Some(Generation(0)));
    assert_eq!(refused(&old), Some(("superseded", &Values::None)));
}

/// A take of a full place is refused with who holds it, a lapse inside its role's delay among
/// them; a released hold, a lapse with no delay and a place to spare take no place.
///
/// Scenario: a table of ana's take of `agent/ana`, of one place, where bo's registration of it
/// is live; has lapsed at time 0 under a delay of 10; has lapsed with no delay; was released
/// under a delay of 10; and is live where `agent` has two places (§3.3, rules 1 and 2). What
/// varies is bo's hold and the role.
///
/// Expected behavior:
/// - the first two are refused `full`, naming bo as the holder;
/// - each other is admitted.
#[test]
fn a_full_place_is_refused_with_its_holders_and_a_lapse_inside_its_delay_among_them() {
    let bo = registration("bo", &seat("agent", "ana"), 1);
    let delayed = || agent_with(|role| role.delay = Some(Time(10)));
    let two = agent_with(|role| role.places.upper = Some(2));
    let full = Values::Holders(vec![Holder::Principal(principal("bo"))]);
    let cases = [
        (agent(), Hold::Live(bo.clone()), Some(("full", &full))),
        (
            delayed(),
            ended(&bo, Ending::Lapse(Lapse::Lease)),
            Some(("full", &full)),
        ),
        (agent(), ended(&bo, Ending::Lapse(Lapse::Lease)), None),
        (delayed(), ended(&bo, Ending::Release), None),
        (two, Hold::Live(bo.clone()), None),
    ];

    for (role, hold, expected) in cases {
        let world = taking(Some(role), vec![hold.clone()], 1);
        let verdict = converse::<Admit>(&take(), &world).0.unwrap();
        assert_eq!(refused(&verdict), expected, "{hold:?}");
    }
}

/// A take of a role that matches by prefix holds the prefix, and meets a hold of a seat under it.
///
/// Scenario: `agent` matches by prefix, of one place; ana takes `agent/ana`, where nothing is
/// held under it, and where bo's registration holds `agent/ana/x` (§3.1, §3.2, `match`).
///
/// Expected behavior:
/// - the first begins ana's registration of the prefix `ana` of `agent`;
/// - the second is refused `full`, naming bo.
#[test]
fn a_take_of_a_role_that_matches_by_prefix_holds_the_prefix_and_meets_a_seat_under_it() {
    let prefix = Region::Prefix {
        space: space(),
        role: name("agent"),
        prefix: name("ana"),
    };
    let under = registration("bo", &seat("agent", "ana/x"), 1);
    let world = |holds: Vec<Hold>| {
        let mut world = taking(
            Some(agent_with(|role| role.matching = Match::Prefix)),
            Vec::new(),
            0,
        );
        world.put::<kind::Overlapping>(prefix.clone(), holds);
        world.put::<kind::Begun>(prefix.clone(), 0);
        world
    };

    let free = converse::<Admit>(&take(), &world(Vec::new())).0.unwrap();
    let met = converse::<Admit>(&take(), &world(vec![Hold::Live(under)]))
        .0
        .unwrap();

    let [Fact::Hold(Hold::Live(taken))] = free.facts.as_slice() else {
        panic!("no hold begun: {:?}", free.facts);
    };
    assert_eq!(taken.region, prefix);
    assert_eq!(
        refused(&met),
        Some((
            "full",
            &Values::Holders(vec![Holder::Principal(principal("bo"))])
        ))
    );
}

/// The first register in a space that holds no role declares its role, and a take of a role not
/// declared otherwise is refused `undeclared` with the nearest names, or first `not_holder` where it
/// is made as a seat its taker does not attend.
///
/// Scenario: ana takes `agent/ana` where the space holds no role at all; where its owner declared
/// `agents` alone; and, as `agent/ana`, where it holds none (§3.2, the paragraph on a register that
/// declares its role; §8.1).
///
/// Expected behavior:
/// - the first is admitted: it declares `agent` as an agent, its declarer ana, with the defaults,
///   states the pair `declared` and `agent`, and begins ana's registration of `agent/ana`;
/// - the second is refused `undeclared`, its nearest names `agents`;
/// - the third, made as a seat, is no register, and is refused `not_holder`: where no role stands its
///   taker attends no seat, and the seat comes before the role is looked up.
#[test]
fn the_first_register_declares_its_role_and_another_take_of_no_role_is_undeclared() {
    let empty = || {
        let mut world = taking(None, Vec::new(), 0);
        world.put::<kind::Roles>((), Vec::new());
        world.put::<kind::Declarers>((), Vec::new());
        world.put::<kind::Owner>(scope(), Some(principal("owner")));
        world.put::<kind::Chain>((principal("ana"), seat("agent", "ana"), None), None);
        world
    };
    let mut near = empty();
    near.put::<kind::Roles>((), vec![name("agents")]);
    near.put::<kind::Declarers>((), vec![principal("owner")]);
    let mut as_seat = take();
    as_seat.seat = Some(seat("agent", "ana"));

    let first = converse::<Admit>(&take(), &empty()).0.unwrap();
    let missed = converse::<Admit>(&take(), &near).0.unwrap();
    let seated = converse::<Admit>(&as_seat, &empty()).0.unwrap();

    let declared = declare::role(
        name("agent"),
        &Declaration {
            keys: Some(true),
            ..Declaration::default()
        },
        principal("ana"),
    )
    .unwrap();
    let [Fact::Role(role), Fact::Hold(Hold::Live(taken))] = first.facts.as_slice() else {
        panic!("no role and hold: {:?}", first.facts);
    };
    assert_eq!(
        (role, &taken.holder, &taken.region),
        (
            &declared,
            &Holder::Principal(principal("ana")),
            &Region::Seat(seat("agent", "ana"))
        )
    );
    assert_eq!(
        first.act.map(|entry| entry.declared.fields),
        Ok(vec![(name("declared"), Said::Name(name("agent")))])
    );
    assert_eq!(
        refused(&missed),
        Some(("undeclared", &Values::Nearest(vec![name("agents")])))
    );
    assert_eq!(refused(&seated), Some(("not_holder", &Values::None)));
}

/// `who`'s registration of the prefix `point` of `agent`, taken at revision `revision`.
fn of_prefix(who: &str, point: &str, revision: u64) -> Live {
    Live {
        region: Region::Prefix {
            space: space(),
            role: name("agent"),
            prefix: name(point),
        },
        ..registration(who, &seat("agent", point), revision)
    }
}

/// A world for ana's take of the prefix `ana` of `agent`, matched by prefix with `upper` places,
/// whose region meets `holds`.
fn by_prefix(upper: u32, holds: Vec<Hold>) -> munus_kernel::shape::ask::Answers {
    let prefix = Region::Prefix {
        space: space(),
        role: name("agent"),
        prefix: name("ana"),
    };
    let mut world = taking(
        Some(agent_with(|role| {
            role.matching = Match::Prefix;
            role.places.upper = Some(upper);
        })),
        Vec::new(),
        0,
    );
    world.put::<kind::Overlapping>(prefix.clone(), holds);
    world.put::<kind::Begun>(prefix, 0);
    world
}

/// The places a take counts are those of its deepest seat; a full refusal names its holders in
/// order; and a hold of another region of the same taker is no renewal.
///
/// Scenario: `agent` matched by prefix; ana takes the prefix `ana`: with two places, where cy holds
/// `ana/y` and bo `ana/x`, two seats apart under it; with one place, where the same two hold; and
/// with two places, where ana's own registration holds `ana/x` (§3.1; §3.3, rules 1 and 2).
///
/// Expected behavior:
/// - beside two seats apart, no seat holds more than two, and the take begins a new hold;
/// - with one place it is refused `full`, naming bo, then cy;
/// - beside her own registration of `ana/x`, it begins a new hold, and renews nothing.
#[test]
fn a_take_counts_its_deepest_seat_names_its_holders_in_order_and_renews_only_its_own_region() {
    let apart = || {
        vec![
            Hold::Live(of_prefix("cy", "ana/y", 2)),
            Hold::Live(of_prefix("bo", "ana/x", 1)),
        ]
    };
    let begun = |verdict: &Verdict| match verdict.facts.as_slice() {
        [Fact::Hold(Hold::Live(taken))] => Some(taken.id.clone()),
        _ => None,
    };

    let two = converse::<Admit>(&take(), &by_prefix(2, apart()))
        .0
        .unwrap();
    let one = converse::<Admit>(&take(), &by_prefix(1, apart()))
        .0
        .unwrap();
    let own = converse::<Admit>(
        &take(),
        &by_prefix(2, vec![Hold::Live(of_prefix("ana", "ana/x", 1))]),
    )
    .0
    .unwrap();

    assert_eq!(begun(&two), Some(Id("hold-1".to_owned())));
    assert_eq!(
        refused(&one),
        Some((
            "full",
            &Values::Holders(vec![
                Holder::Principal(principal("bo")),
                Holder::Principal(principal("cy")),
            ])
        ))
    );
    assert_eq!(begun(&own), Some(Id("hold-1".to_owned())));
}

/// A take that renews a hold at a seat of no upper end serves no crossing, and one that starts a
/// registration again there crosses as a new hold does.
///
/// Scenario: `team`'s `places` is `any`; bo takes `team/x` as `agent/bo`, where `agent/bo` already
/// binds it and `agent/cy` binds it too. And `agent`'s `places` is `any`; ana takes `agent/ana`
/// where her registration and bo's both hold it, presenting her live incarnation, presenting none,
/// and presenting another (§3.3, rules 1 and 6; §4.6).
///
/// Expected behavior:
/// - the binding's renewal is admitted, and serves nothing;
/// - the registration's renewal is admitted, and serves nothing;
/// - each new start stops as not built, as a crossing of a registration, which the model serves
///   to its principal and to no seat's head.
#[test]
fn a_renewal_serves_no_crossing_and_a_new_start_crosses_as_a_new_hold() {
    let any = munus_kernel::shape::seats::Places {
        lower: 0,
        upper: None,
    };
    let bound = |who: &str| Live {
        id: Id(format!("{who}'s binding")),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        ..registration(who, &seat("agent", who), 4)
    };
    let bindings = vec![Hold::Live(bound("bo")), Hold::Live(bound("cy"))];
    let own = registration("ana", &seat("agent", "ana"), 1);
    let registrations = vec![
        Hold::Live(own.clone()),
        Hold::Live(registration("bo", &seat("agent", "ana"), 2)),
    ];
    let pool = agent_with(|role| role.places = any);

    let renewed = converse::<Admit>(
        &bind(),
        &binding_world(
            Some(Role {
                places: any,
                ..team(1)
            }),
            bindings,
            2,
        ),
    )
    .0
    .unwrap();
    let again = converse::<Admit>(
        &presenting(Some(own.generation)),
        &taking(Some(pool.clone()), registrations.clone(), 2),
    )
    .0
    .unwrap();
    let started = |incarnation| {
        converse::<Admit>(
            &presenting(incarnation),
            &taking(Some(pool.clone()), registrations.clone(), 2),
        )
        .0
        .map(|_| ())
    };

    assert_eq!((renewed.act.is_ok(), renewed.heads.len()), (true, 0));
    assert_eq!((again.act.is_ok(), again.heads.len()), (true, 0));
    let unserved = Err(munus_kernel::shape::ask::NotBuilt(
        "a crossing of a registration, served to its principal and no seat",
    ));
    assert_eq!(started(None), unserved);
    assert_eq!(started(Some(Generation(2))), unserved);
}

/// A take made as a seat its taker no longer attends is refused `not_holder` with nothing recorded,
/// though it presents an incarnation below its seat's hold at the place and an end is due there.
///
/// Scenario: `desk` has two places under a lease of 100 that work breaks and no heartbeat keeps
/// alive; bo binds `desk/x` as `agent/bo` at 70, and cy binds it as `agent/cy` at 700; at 790, when
/// bo's binding ran out at 170, cy releases his registration and takes `desk/x` as `agent/cy`,
/// presenting the incarnation 0 (§8.1: step 3, `p` must attend `a`, before steps 4 and 5).
///
/// Expected behavior:
/// - the take is refused `not_holder`;
/// - it records nothing.
#[test]
fn a_take_as_a_seat_not_attended_is_refused_not_holder_before_it_is_superseded() {
    use munus_kernel::acts::{Releasing, rule::Rule};
    let mut world = crate::saying::world::World::default();
    let mut desk = crate::talk::declaration();
    desk.keys = Some(false);
    desk.places = Some(munus_kernel::shape::seats::Places {
        lower: 1,
        upper: Some(2),
    });
    desk.lease = Some(munus_kernel::shape::seats::Lease {
        silence: Time(100),
        breaks: munus_kernel::shape::seats::Breaks::Work,
    });
    desk.keepalive = Some(false);
    for (named, declared) in [("agent", crate::talk::declaration()), ("desk", desk)] {
        let declaration = declared;
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role {
                name: name(named),
                declaration,
            }),
        );
    }
    let seat_take = |point: &str, incarnation: Option<u64>| {
        let seat = seat(if point == "x" { "desk" } else { "agent" }, point);
        Stated::Take(Taking::Seat(Take {
            seat,
            incarnation: incarnation.map(Generation),
        }))
    };
    world.must("bo", None, seat_take("bo", None));
    let registered = world.must("cy", None, seat_take("cy", None));
    world.now = Time(70);
    world.must("bo", Some(seat("agent", "bo")), seat_take("x", None));
    world.now = Time(700);
    world.must("cy", Some(seat("agent", "cy")), seat_take("x", None));
    world.now = Time(790);
    let hold = registered
        .act
        .ok()
        .and_then(|entry| entry.effects.first().map(|effect| effect.fact.clone()))
        .unwrap();
    let release = munus_kernel::seats::end::Release { hold };
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        Stated::Release(Releasing::Hold(release)),
    );
    let before = world.state.entries.len();

    let came = world.act("cy", Some(seat("agent", "cy")), seat_take("x", Some(0)));

    assert_eq!(
        came.map(|came| came.map(|_| ()).map_err(|refusal| refusal.code)),
        Ok(Err(name("not_holder")))
    );
    assert_eq!(world.state.entries.len(), before);
}

/// A space at 120 in which cy's registration of `runner/cy`, under a lease of 100 that work breaks,
/// has run out while di's has not, cy having bound `lock/y` as that seat at 0; and the id of cy's
/// registration.
fn lapsing() -> (crate::saying::world::World, Id) {
    use crate::saying::returned::take;
    use munus_kernel::acts::rule::Rule;
    use munus_kernel::shape::seats::{Breaks, Lease, Places};
    let mut world = crate::saying::world::World::default();
    let mut runner = crate::talk::declaration();
    runner.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    runner.lease = Some(Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    });
    runner.keepalive = Some(false);
    let mut lock = crate::talk::declaration();
    lock.keys = Some(false);
    for (named, declaration) in [("runner", runner), ("lock", lock)] {
        let name = name(named);
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role { name, declaration }),
        );
    }
    let registered = world.must("cy", None, take("runner", "cy"));
    let registration = registered
        .act
        .ok()
        .and_then(|entry| entry.effects.first().map(|effect| effect.fact.clone()))
        .unwrap();
    world.must("cy", Some(seat("runner", "cy")), take("lock", "y"));
    world.now = Time(50);
    world.must("di", None, take("runner", "cy"));
    world.now = Time(120);
    (world, registration)
}

/// A take whose registration ends on its way is refused `not_holder` for the seat it is made as,
/// once that end is recorded, before its role is looked up and before its incarnation is read.
///
/// Scenario: `runner`, whose seats are its keys, of two places under a lease of 100 that work
/// breaks, and `lock`; cy registers `runner/cy` and binds `lock/y` as that seat at 0, at generation
/// 1, and di registers `runner/cy` at 50. At 120, when cy's registration has run out and di's has
/// not, cy takes `lokc/y`, of a role not declared, as `runner/cy`; and, in that same space, `lock/y`
/// as `runner/cy` presenting the incarnation 0 (§2; §8.1, "Which refusal").
///
/// Expected behavior:
/// - each take is refused `not_holder`;
/// - each records one entry, the plane's end of cy's registration and of no other hold.
#[test]
fn a_take_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_its_role_and_incarnation()
 {
    use munus_kernel::shape::act::Act;
    use munus_kernel::shape::machine::Reaction;
    let undeclared = crate::saying::returned::take("lokc", "y");
    let superseded = Stated::Take(Taking::Seat(Take {
        seat: seat("lock", "y"),
        incarnation: Some(Generation(0)),
    }));
    for stated in [undeclared, superseded] {
        let (mut world, registration) = lapsing();
        let before = world.state.entries.len();
        let came = world.act("cy", Some(seat("runner", "cy")), stated.clone());
        let code = came.map(|came| came.err().map(|refusal| refusal.code));
        let recorded: Vec<_> = world.state.entries[before..]
            .iter()
            .map(|entry| {
                let facts: Vec<_> = entry
                    .effects
                    .iter()
                    .map(|effect| effect.fact.clone())
                    .collect();
                (entry.act, facts)
            })
            .collect();
        assert_eq!(
            (code, recorded),
            (
                Ok(Some(name("not_holder"))),
                vec![(Act::Reaction(Reaction::End), vec![registration])]
            ),
            "{stated:?}"
        );
    }
}
