// SPDX-License-Identifier: Apache-2.0
//! What falls due on a take's way, recorded before it is decided (§8.1, step 4; §8.2): the plane's
//! end of each hold that ran out at the place or on the taker's chain, in the order of the takes
//! that began them, at the act's time and applied as due at its own; a lease whose silence a
//! renewal starts again; and a take made as a seat its taker does not attend, refused before any
//! of it (step 3). [`together`] holds the chain and the place brought in one order.

mod together;

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Verdict, kind};
use munus_kernel::shape::ledger::{Effect, Fact, Generation, Id, Outcome, Revision, Time};
use munus_kernel::shape::machine::{Reaction, Values};
use munus_kernel::shape::parties::{Author, Plane};
use munus_kernel::shape::seats::{
    Breaks, Ending, Hold, Holder, Lapse, Lease, Live, Region, Role, Token,
};
use munus_kernel::shape::turn::{Item, Served};

use crate::bind::{bind, binding, binding_world, team};
use crate::seats::taking::{ended, refused};
use crate::seats::walk::Walk;
use crate::take::{agent_with, take, taking};
use crate::talk::{converse, live_hold, name, principal, registration, seat};

/// `agent` under a lease that work breaks, of no silence and kept alive by no heartbeat, so that
/// each of its holds has run out by the time of any act, and with `delay` before a lapsed place is
/// free.
fn run_out(delay: Option<Time>) -> Role {
    agent_with(|role| {
        role.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
        role.delay = delay;
    })
}

/// The plane's end of `live` by its lease at revision `revision`, due at time 0.
fn end_of(live: &Live, revision: u64) -> (Revision, Author, Act, Outcome, Vec<Effect>, Id) {
    (
        Revision(revision),
        Author::Plane(Plane),
        Act::Reaction(Reaction::End),
        Outcome::Applied { due: Time(0) },
        vec![Effect::from(live.id.clone())],
        Id(format!("end:{}:1", live.id.0)),
    )
}

/// The parts of each entry that fell due on a verdict's way that `end_of` names.
fn due(verdict: &Verdict) -> Vec<(Revision, Author, Act, Outcome, Vec<Effect>, Id)> {
    verdict
        .due
        .iter()
        .map(|entry| {
            (
                entry.revision,
                entry.author.clone(),
                entry.act,
                entry.outcome,
                entry.effects.clone(),
                entry.id.clone(),
            )
        })
        .collect()
}

/// What fell due on the holds a take's place meets is recorded first, and frees the place unless
/// the role's delay keeps it; a take refused records nothing of another's hold, which is what it
/// acts on (§8.1, "Whose before what").
///
/// Scenario: bo's registration of `agent/ana`, of one place, has run out by its lease at time 0;
/// ana takes the seat, the answers read at revision 1, where `agent` keeps no delay, and where it
/// keeps one of 10 (§3.3, rule 2; §8.1, step 4; §8.2).
///
/// Expected behavior:
/// - in both, the plane's end of bo's hold comes first, at revision 2, by the plane, due at 0,
///   under the id the plane derives, and bo's hold is put as lapsed by its lease;
/// - with no delay, ana's take is admitted after it, at revision 3, and begins her registration
///   at generation 2;
/// - with a delay, it is refused `full`, naming bo, and carries nothing: bo's hold is not ana's.
#[test]
fn what_fell_due_at_the_place_comes_first_and_frees_it_unless_its_delay_keeps_it() {
    let bo = registration("bo", &seat("agent", "ana"), 1);
    let lapsed = Fact::Hold(ended(&bo, Ending::Lapse(Lapse::Lease)));
    let world = |delay| taking(Some(run_out(delay)), vec![Hold::Live(bo.clone())], 1);

    let freed = converse::<Admit>(&take(), &world(None)).0.unwrap();
    let kept = converse::<Admit>(&take(), &world(Some(Time(10))))
        .0
        .unwrap();

    assert_eq!(due(&freed), [end_of(&bo, 2)]);
    assert_eq!(
        freed.act.as_ref().map(|entry| entry.revision),
        Ok(Revision(3))
    );
    let [first, Fact::Hold(Hold::Live(taken))] = freed.facts.as_slice() else {
        panic!("no hold begun: {:?}", freed.facts);
    };
    assert_eq!(
        (first, &taken.holder, taken.generation),
        (&lapsed, &Holder::Principal(principal("ana")), Generation(2))
    );
    assert_eq!(due(&kept), []);
    assert_eq!(
        refused(&kept),
        Some((
            "full",
            &Values::Holders(vec![Holder::Principal(principal("bo"))])
        ))
    );
    assert_eq!(kept.facts, []);
}

/// A binding whose taker's registration fell due on its way is refused `not_holder`, after the
/// registration's end.
///
/// Scenario: bo attends `agent/bo` by a registration taken at revision 3, under a lease of no
/// silence that work breaks, so that it has run out by time 0; bo takes `team/x` as that seat, the
/// answers read at revision 6 (§2; §8.1, step 4).
///
/// Expected behavior:
/// - the plane's end of bo's registration is recorded at revision 7, and the registration put as
///   lapsed by its lease;
/// - the take is refused `not_holder`.
#[test]
fn a_binding_whose_registration_fell_due_on_its_way_is_refused_not_holder_after_its_end() {
    let registration = registration("bo", &seat("agent", "bo"), 3);
    let mut world = binding_world(Some(team(1)), Vec::new(), 0);
    world.put::<kind::Role>(name("agent"), Some(run_out(None)));

    let verdict = converse::<Admit>(&bind(), &world).0.unwrap();

    assert_eq!(due(&verdict), [end_of(&registration, 7)]);
    assert_eq!(
        verdict.facts,
        [Fact::Hold(ended(
            &registration,
            Ending::Lapse(Lapse::Lease)
        ))]
    );
    assert_eq!(refused(&verdict), Some(("not_holder", &Values::None)));
}

/// A binding whose lease presence breaks ends on a take's way where no principal attends the seat
/// that holds it, a registration that fell due on the way and a hold of a seat attending none.
///
/// Scenario: `team` declared with a lease of no silence that presence breaks, and `agent/bo` holds
/// a live binding of `team/x` taken at revision 4; bo attends `agent/bo` by a registration taken
/// at revision 3, under a lease of no silence that work breaks, so that it has run out by time 0;
/// bo takes `team/x` as `agent/bo`, the answers read at revision 6. The seat `agent/bo` is covered
/// by bo's registration alone; by it and cy's live registration, which is on no chain of the
/// take's; and by it and a hold that the seat `agent/cy` holds, no principal's. The registration
/// falls due on the take's chain (§8.1, step 4), and whether the binding falls due then rests on
/// who attends its seat once it has (§3.2, a lease that presence breaks).
///
/// Expected behavior:
/// - covered by bo's registration alone, the plane's end of the registration comes at revision 7
///   and the plane's end of the binding by its lease at revision 8, both at the act's time, both
///   holds are put as lapsed by their lease in that order, and the take is refused `not_holder`;
/// - covered by cy's registration too, only bo's registration ends, at revision 7, and is put as
///   lapsed by its lease, nothing ending the binding, and the take is refused `not_holder`;
/// - covered by a seat's hold too, both end as where bo's registration covers it alone.
#[test]
fn a_binding_whose_lease_presence_breaks_ends_on_the_way_where_no_principal_attends_its_seat() {
    let bo = registration("bo", &seat("agent", "bo"), 3);
    let bound = binding("bo", 4);
    let lapsed = |live: &Live| Fact::Hold(ended(live, Ending::Lapse(Lapse::Lease)));
    let by_presence = Role {
        lease: Some(Lease {
            silence: Time(0),
            breaks: Breaks::Presence,
        }),
        keepalive: false,
        ..team(1)
    };
    let covered = |also: Option<Live>| {
        let mut world = binding_world(
            Some(by_presence.clone()),
            vec![Hold::Live(bound.clone())],
            1,
        );
        world.put::<kind::Role>(name("agent"), Some(run_out(None)));
        let mut covering = vec![Hold::Live(bo.clone())];
        covering.extend(also.map(Hold::Live));
        world.put::<kind::Holders>(seat("agent", "bo"), covering);
        converse::<Admit>(&bind(), &world).0.unwrap()
    };
    let held_by_a_seat = Live {
        id: Id("agent/cy's hold of agent/bo".to_owned()),
        holder: Holder::Seat(seat("agent", "cy")),
        ..bo.clone()
    };

    let alone = covered(None);
    let beside_cy = covered(Some(registration("cy", &seat("agent", "bo"), 2)));
    let beside_a_seat = covered(Some(held_by_a_seat));

    for verdict in [&alone, &beside_a_seat] {
        assert_eq!(due(verdict), [end_of(&bo, 7), end_of(&bound, 8)]);
        assert_eq!(verdict.facts, [lapsed(&bo), lapsed(&bound)]);
        assert_eq!(refused(verdict), Some(("not_holder", &Values::None)));
    }
    assert_eq!(due(&beside_cy), [end_of(&bo, 7)]);
    assert_eq!(beside_cy.facts, [lapsed(&bo)]);
    assert_eq!(refused(&beside_cy), Some(("not_holder", &Values::None)));
}

/// What falls due at a place ends in the order of the takes that began the holds, and a crossing
/// serves the crossed holds in the order of their takes.
///
/// Scenario: two registrations of `agent/ana`, bo's taken at revision 3 and cy's at 1, both run
/// out by their lease of no silence, given in that order, ana taking the seat of two places; and
/// bo's take of `team/x` as `agent/bo`, of no upper end, where `agent/cy` bound it at revision 4
/// and `agent/dee` at revision 2, given in that order (§3.3, rule 6; §4.6; §8.2).
///
/// Expected behavior:
/// - the ends come cy's first, then bo's;
/// - the crossings come for `agent/dee`'s binding first, then `agent/cy`'s, each pair the holder's
///   and then the taker's.
#[test]
fn ends_and_crossings_come_in_the_order_of_the_takes_that_began_their_holds() {
    let (bo, cy) = (
        registration("bo", &seat("agent", "ana"), 3),
        registration("cy", &seat("agent", "ana"), 1),
    );
    let two = agent_with(|role| {
        role.lease = Some(Lease {
            silence: Time(0),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
        role.places.upper = Some(2);
    });
    let bound = |who: &str, revision: u64| Live {
        id: Id(format!("{who}'s binding")),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        limit: None,
        token: Token {
            generation: Generation(1),
            revision: None,
        },
        ..registration(who, &seat("agent", who), revision)
    };
    let any = Role {
        places: munus_kernel::shape::seats::Places {
            lower: 0,
            upper: None,
        },
        ..team(1)
    };
    let crossed = vec![Hold::Live(bound("cy", 4)), Hold::Live(bound("dee", 2))];

    let lapsed = converse::<Admit>(
        &take(),
        &taking(
            Some(two),
            vec![Hold::Live(bo.clone()), Hold::Live(cy.clone())],
            2,
        ),
    )
    .0
    .unwrap();
    let crossing = converse::<Admit>(&bind(), &binding_world(Some(any), crossed, 2))
        .0
        .unwrap();

    let ended: Vec<Vec<Effect>> = lapsed
        .due
        .iter()
        .map(|entry| entry.effects.clone())
        .collect();
    assert_eq!(
        ended,
        [
            vec![Effect::from(cy.id.clone())],
            vec![Effect::from(bo.id.clone())]
        ]
    );
    let served = |at: &str, fact: &str| Served {
        seat: seat("agent", at),
        word: Item::Crossing,
        fact: Id(fact.to_owned()),
    };
    assert_eq!(
        crossing.heads,
        [
            served("dee", "hold-5"),
            served("bo", "dee's binding"),
            served("cy", "hold-5"),
            served("bo", "cy's binding"),
        ]
    );
}

/// A renewal starts its lease's silence again.
///
/// Scenario: on a walk of `agent` of one place, under a lease of 10 that work breaks and no
/// heartbeat keeps alive, ana takes `agent/a` at 0; at 6 she takes it again presenting her live
/// incarnation, which renews it; at 12 bo takes the seat (§3.2; §3.3, rule 1).
///
/// Expected behavior:
/// - ana's second take renews her hold, renewed at 6, at its generation;
/// - bo's take is refused `full`, since ana's lease now runs out at 16, and nothing has ended.
#[test]
fn a_renewal_starts_its_lease_s_silence_again() {
    let role = agent_with(|role| {
        role.name = name("agent");
        role.eligible = munus_kernel::shape::seats::Eligible::Any;
        role.lease = Some(Lease {
            silence: Time(10),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
    });
    let mut walk = Walk::new(role);
    let taking_a = |incarnation| {
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "a"),
            incarnation,
        }))
    };

    let first = walk.act("ana", None, taking_a(None)).unwrap();
    walk.wait(6);
    let renewed = walk
        .act("ana", None, taking_a(Some(Generation(1))))
        .unwrap();
    walk.wait(6);
    let refused_bo = walk.act("bo", None, taking_a(None)).unwrap();

    assert!(first.act.is_ok());
    let [Fact::Hold(Hold::Live(again))] = renewed.facts.as_slice() else {
        panic!("no renewal: {:?}", renewed.facts);
    };
    assert_eq!((again.renewed, again.generation), (Time(6), Generation(1)));
    assert_eq!(refused(&refused_bo).map(|(code, _)| code), Some("full"));
    assert_eq!(refused_bo.due, []);
}

/// The plane's end of a hold that fell due before the act that meets it is recorded at the act's
/// time, applied as due at the hold's own end.
///
/// Scenario: on a walk of `agent` of one place, under a lease of 10 that work breaks and no
/// heartbeat keeps alive, ana takes `agent/a` at 0; at 25 bo takes the seat (§8.1, step 4; §8.2).
///
/// Expected behavior:
/// - bo's take is admitted after the plane's end of ana's hold, whose entry's time is 25 and which
///   is applied as due at 10;
/// - ana's hold is put as lapsed at 10.
#[test]
fn an_end_met_late_is_recorded_at_the_act_s_time_and_applied_as_due_at_its_own() {
    let mut walk = Walk::new(agent_with(|role| {
        role.eligible = munus_kernel::shape::seats::Eligible::Any;
        role.lease = Some(Lease {
            silence: Time(10),
            breaks: Breaks::Work,
        });
        role.keepalive = false;
    }));
    let taking_a = || {
        Stated::Take(Taking::Seat(Take {
            seat: seat("agent", "a"),
            incarnation: None,
        }))
    };

    walk.act("ana", None, taking_a()).unwrap();
    walk.wait(25);
    let taken = walk.act("bo", None, taking_a()).unwrap();

    let ends: Vec<(Time, Outcome)> = taken
        .due
        .iter()
        .map(|entry| (entry.time, entry.outcome))
        .collect();
    assert_eq!(ends, [(Time(25), Outcome::Applied { due: Time(10) })]);
    assert!(taken.act.is_ok());
    let lapsed = taken.facts.iter().find_map(|fact| match fact {
        Fact::Hold(Hold::Ended(ended)) => Some((ended.ended, ended.ending.clone())),
        Fact::Hold(Hold::Live(_))
        | Fact::Role(_)
        | Fact::Message(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    });
    assert_eq!(lapsed, Some((Time(10), Ending::Lapse(Lapse::Lease))));
}

/// Returns cy's take of the seat `role/point`.
fn seat_take(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// Returns a space where `desk` states a lease of 100 that work breaks and no heartbeat keeps
/// alive, cy registers `agent/cy` and binds `desk/x` as that seat at 70, and the clock is at 790;
/// with the id of cy's registration.
fn desk_bound() -> (crate::saying::world::World, Id) {
    let mut world = crate::saying::world::World::default();
    let mut desk = crate::talk::declaration();
    desk.keys = Some(false);
    desk.lease = Some(Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    });
    desk.keepalive = Some(false);
    for (named, declared) in [("agent", crate::talk::declaration()), ("desk", desk)] {
        let rule = munus_kernel::acts::rule::Rule::Role {
            name: name(named),
            declaration: declared,
        };
        world.must("owner", None, Stated::Rule(rule));
    }
    let registered = world.must("cy", None, seat_take("agent", "cy"));
    let registration = registered
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live.id.clone()),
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
        .unwrap();
    world.now = Time(70);
    world.must("cy", Some(seat("agent", "cy")), seat_take("desk", "x"));
    world.now = Time(790);
    (world, registration)
}

/// A take made as a seat its taker no longer attends is refused `not_holder` before anything is
/// brought up to date, though a hold that covers its place has run out; made by one who attends
/// the seat, it records that hold's end first.
///
/// Scenario: `desk` states a lease of 100 that work breaks and no heartbeat keeps alive; cy
/// registers `agent/cy` and binds `desk/x` as that seat at 70; at 790, when the binding's lease ran
/// out at 170, cy releases his registration and then takes `desk/x` as `agent/cy`; and, apart, he
/// takes it at 790 still registered (§8.1, step 3, `p` must attend `a`, before step 4, apply what
/// is due).
///
/// Expected behavior:
/// - the take by cy, released, is refused `not_holder`, records nothing, and the binding still
///   reads as live;
/// - the take by cy, registered, records first the plane's `end` of the binding, `lapsed`, due at
///   170, and is admitted.
#[test]
fn a_take_as_a_seat_its_taker_no_longer_attends_is_refused_before_anything_is_brought_up_to_date() {
    let (mut world, registration) = desk_bound();
    let mut released = world.clone();
    let release = munus_kernel::seats::end::Release { hold: registration };
    let release = Stated::Release(munus_kernel::acts::Releasing::Hold(release));
    released.must("cy", Some(seat("agent", "cy")), release);
    let before = (released.state.entries.len(), world.state.entries.len());

    let refused_take = released.act("cy", Some(seat("agent", "cy")), seat_take("desk", "x"));
    let taken = world.act("cy", Some(seat("agent", "cy")), seat_take("desk", "x"));

    let recorded = |entries: &[munus_kernel::shape::ledger::Entry], from: usize| {
        let after = entries.iter().skip(from);
        after
            .map(|entry| (entry.act, entry.outcome))
            .collect::<Vec<_>>()
    };
    let live = released.state.facts.values().any(|fact| match fact {
        Fact::Hold(Hold::Live(live)) => live.region == Region::Seat(seat("desk", "x")),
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
    assert_eq!(
        refused_take.map(|came| came.map(|_| ()).map_err(|refusal| refusal.code)),
        Ok(Err(name("not_holder")))
    );
    assert_eq!(recorded(&released.state.entries, before.0), Vec::new());
    assert!(live);
    assert!(matches!(taken, Ok(Ok(_))), "{taken:?}");
    assert_eq!(
        recorded(&world.state.entries, before.1),
        vec![
            (
                Act::Reaction(Reaction::End),
                Outcome::Applied { due: Time(170) }
            ),
            (Act::Take, Outcome::Admitted),
        ]
    );
}

/// A refused take keeps the end of its own hold at the revision after the space's last, though
/// another holder's end at its place fell due before it and is left to the plane: the ends a
/// refusal keeps are numbered on their own, from where the first end on its way would have been,
/// so that what it commits leaves no revision out (§1.1; §8.1, "Whose before what"; §9, clause 2).
///
/// Scenario: `lock`, of three places, with a term of 100 and a delay of 50; bo, cy and di
/// register `agent/bo`, `agent/cy` and `agent/di`, and bind `lock/x` as them at 0, at 10 and at
/// 60. At 120, when bo's binding ran out at 100 and cy's at 110, their delays keeping both places,
/// cy takes `lock/x` as `agent/cy` again.
///
/// Expected behavior:
/// - the take is refused `full`;
/// - it records one entry, the plane's end of cy's binding, `expired` and due at 110, at the
///   revision after the space's last, and nothing of bo's binding.
#[test]
fn a_refused_take_numbers_the_end_it_keeps_next_where_another_holders_end_fell_due_before_it() {
    use munus_kernel::shape::seats::Places;
    let mut world = crate::saying::world::World::default();
    let mut lock = crate::talk::declaration();
    lock.keys = Some(false);
    lock.places = Some(Places {
        lower: 1,
        upper: Some(3),
    });
    lock.term = Some(Time(100));
    lock.delay = Some(Time(50));
    for (named, declaration) in [("agent", crate::talk::declaration()), ("lock", lock)] {
        let rule = munus_kernel::acts::rule::Rule::Role {
            name: name(named),
            declaration,
        };
        world.must("owner", None, Stated::Rule(rule));
    }
    for who in ["bo", "cy", "di"] {
        world.must(who, None, seat_take("agent", who));
    }
    let mut bindings = Vec::new();
    for (who, at) in [("bo", 0), ("cy", 10), ("di", 60)] {
        world.now = Time(at);
        let bound = world.must(who, Some(seat("agent", who)), seat_take("lock", "x"));
        bindings.push(bound.facts.iter().find_map(live_hold).unwrap());
    }
    world.now = Time(120);
    let head = world
        .state
        .entries
        .last()
        .map(|entry| entry.revision)
        .unwrap();
    let before = world.state.entries.len();

    let came = world.act("cy", Some(seat("agent", "cy")), seat_take("lock", "x"));

    let code = came.map(|came| came.err().map(|refusal| refusal.code));
    let recorded: Vec<_> = world.state.entries[before..]
        .iter()
        .map(|entry| {
            (
                entry.revision,
                entry.act,
                entry.declared.said.clone(),
                entry.outcome,
                entry.effects.clone(),
            )
        })
        .collect();
    assert_eq!(
        (code, recorded),
        (
            Ok(Some(name("full"))),
            vec![(
                Revision(head.0 + 1),
                Act::Reaction(Reaction::End),
                vec![munus_kernel::shape::envelope::Said::Name(name("expired"))],
                Outcome::Applied { due: Time(110) },
                vec![Effect::from(bindings[1].clone())],
            )]
        )
    );
}
