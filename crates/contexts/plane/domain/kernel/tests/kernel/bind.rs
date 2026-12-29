// SPDX-License-Identifier: Apache-2.0
//! A `take` made as an agent's seat, decided by admission (§2, §3.1, §8.1): a binding of one
//! seat, its rounds, the hold it begins, its refusals, each check it meets that is not built, and
//! the token each principal acting under it shows.

use munus_kernel::acts::{Made, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Fact, Generation, Id, Revision, Signal, Time};
use munus_kernel::shape::parties::{Author, Chain, Credential};
use munus_kernel::shape::seats::{
    Breaks, Eligible, Ended, Ending, Hold, Holder, Lease, Live, Places, Region, Role, Seat, Token,
};
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{
    at, converse, declaration, kinds, made, name, principal, refusal, registration, scope, seat,
    world,
};

/// bo's take of `team/x`, made as `agent/bo`, under the id `t1`.
pub fn bind() -> Made {
    made(
        "bo",
        Some(seat("agent", "bo")),
        "t1",
        Stated::Take(Taking::Seat(Take {
            seat: seat("team", "x"),
            incarnation: None,
        })),
    )
}

/// The role `team`, whose seats are not keys, any principal eligible, of `upper` places.
pub fn team(upper: u32) -> Role {
    declare::role(
        name("team"),
        &Declaration {
            keys: Some(false),
            places: Some(Places {
                lower: 1,
                upper: Some(upper),
            }),
            ..declaration()
        },
        principal("owner"),
    )
    .unwrap()
}

/// The role `team` of one place with `change` made to it.
fn team_with(change: impl FnOnce(&mut Role)) -> Role {
    let mut role = team(1);
    change(&mut role);
    role
}

/// `agent/<who>`'s live binding of `team/x`, made at revision `revision`, of one place.
pub fn binding(who: &str, revision: u64) -> Live {
    Live {
        id: Id(format!("{who}'s binding")),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", "x")),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(revision)),
        },
        began: Time(0),
        taken: Revision(revision),
        renewed: Time(0),
        source: None,
    }
}

/// A world for bo's take of `team/x` as `agent/bo`, which bo attends by a registration taken at
/// revision 3: `team` declared as `role`, the seat held by `holders`, with `begun` holds begun
/// there, and the answers read at revision 6.
pub fn binding_world(role: Option<Role>, holders: Vec<Hold>, begun: u64) -> Answers {
    let (bo, x) = (seat("agent", "bo"), seat("team", "x"));
    let mut world = world(&["bo", "cy"], "t1", std::slice::from_ref(&bo));
    world.put::<kind::Chain>(
        (principal("bo"), bo.clone(), None),
        Some(Chain {
            registration: registration("bo", &bo, 3),
            binding: None,
        }),
    );
    world.put::<kind::Chain>((principal("cy"), bo.clone(), None), None);
    world.put::<kind::Holders>(bo.clone(), vec![Hold::Live(registration("bo", &bo, 3))]);
    world.put::<kind::Role>(name("team"), role);
    world.put::<kind::Role>(name("agent"), Some(crate::talk::agent()));
    world.put::<kind::Roles>((), vec![name("agent"), name("team")]);
    world.put::<kind::Holders>(x.clone(), holders.clone());
    let registered = Hold::Live(registration("bo", &seat("agent", "bo"), 3));
    for hold in holders.iter().chain(std::iter::once(&registered)) {
        world.put::<kind::Sourced>(crate::talk::held(hold).clone(), Vec::new());
        world.put::<kind::Worked>(crate::talk::held(hold).clone(), None);
    }
    world.put::<kind::Overlapping>(Region::Seat(x.clone()), holders);
    for who in ["bo", "cy"] {
        world.put::<kind::Revoked>((principal(who), scope()), false);
        world.put::<kind::Offered>((x.clone(), principal(who)), false);
    }
    world.put::<kind::Begun>(Region::Seat(x), begun);
    world.put::<kind::Revision>((), at(6));
    world.put::<kind::Made>((name("hold"), 1), Id("hold-5".to_owned()));
    world
}

/// A take made as an agent's seat its taker attends begins a binding of the seat, held by the
/// agent's seat, in four rounds.
///
/// Scenario: bo, attending `agent/bo`, takes `team/x` as that seat at time 0, where `team` is
/// declared with one place for any principal, its seats no keys, no hold covers `team/x` or has
/// begun there, and the answers are read at revision 6 (§2, §3.1).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Role`, `Chain`, the role of the seat
///   it is made as and its `Holders`, `Revoked`, `Revision` and `Made`, then `Overlapping` and
///   `Begun`;
/// - its entry is admitted at revision 7, by bo as `agent/bo` with no capacity, whose effect is
///   `hold-5`;
/// - it begins `hold-5`, a live binding of `team/x` held by `agent/bo`, of one unit, at
///   generation 1, whose token is the space's generation 1 with the revision 7.
#[test]
fn a_take_made_as_an_agent_s_seat_begins_a_binding_held_by_that_seat() {
    let (verdict, rounds) = converse::<Admit>(&bind(), &binding_world(Some(team(1)), vec![], 0));

    let verdict = verdict.unwrap();
    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Role Chain Role Holders Revoked Revision Made",
            "Overlapping Begun"
        ]
    );
    let entry = verdict.act.clone().unwrap();
    assert_eq!(
        (entry.revision, entry.author, entry.effects.len()),
        (
            Revision(7),
            Author::Principal {
                principal: principal("bo"),
                seat: seat("agent", "bo"),
                capacity: None,
                chain: Vec::new(),
            },
            1
        )
    );
    let mut begun = binding("bo", 7);
    begun.id = Id("hold-5".to_owned());
    assert_eq!(verdict.facts, [Fact::Hold(Hold::Live(begun))]);
}

/// A hold of the seat that has ended is no renewal: a take made as the seat that held it begins
/// a binding again.
///
/// Scenario: bo takes `team/x` as `agent/bo`, where `team` has one place, the binding that
/// `agent/bo` held of it has ended by its release, and one hold has begun at the seat (§3.3,
/// rules 1 and 4).
///
/// Expected behavior:
/// - it is admitted, and begins a live binding of `team/x` held by `agent/bo` at generation 2.
#[test]
fn a_hold_of_the_seat_that_has_ended_is_no_renewal() {
    let ended = Hold::Ended(Ended {
        id: Id("bo's binding".to_owned()),
        holder: Holder::Seat(seat("agent", "bo")),
        region: Region::Seat(seat("team", "x")),
        units: 1,
        generation: Generation(1),
        ended: Time(0),
        ending: Ending::Release,
    });

    let (verdict, _) = converse::<Admit>(&bind(), &binding_world(Some(team(1)), vec![ended], 1));

    let facts = verdict.unwrap().facts;
    let [Fact::Hold(Hold::Live(live))] = facts.as_slice() else {
        panic!("no hold begun");
    };
    assert_eq!(
        (&live.holder, live.generation),
        (&Holder::Seat(seat("agent", "bo")), Generation(2))
    );
}

/// A binding of a seat of more places where a hold has begun before is the next generation, and
/// its token orders nothing.
///
/// Scenario: bo takes `team/x` as `agent/bo`, where `team` has three places, cy's seat already
/// binds one and one hold has begun at the seat (§3.3, rule 3).
///
/// Expected behavior:
/// - the binding it begins is at generation 2;
/// - its token is the space's generation 1, with no revision.
#[test]
fn a_binding_of_more_places_is_the_next_generation_and_its_token_orders_nothing() {
    let cy = Hold::Live(binding("cy", 4));

    let (verdict, _) = converse::<Admit>(&bind(), &binding_world(Some(team(3)), vec![cy], 1));

    let facts = verdict.unwrap().facts;
    let [Fact::Hold(Hold::Live(live))] = facts.as_slice() else {
        panic!("no hold begun");
    };
    assert_eq!(
        (live.generation, live.token),
        (
            Generation(2),
            Token {
                generation: Generation(1),
                revision: None,
            }
        )
    );
}

/// A take made as a seat is refused `not_holder` where its taker does not attend the seat, even
/// when it is revoked, and `revoked` or `not_eligible` otherwise as a take of a registration is.
///
/// Scenario: a table of a take of `team/x` as `agent/bo`, each with one thing changed: cy makes
/// it, who does not attend `agent/bo`, and is revoked besides (§2, §10); bo is revoked; the seat
/// taken is `agent/ana`, an agent's seat, which no seat binds (§3.1); or `team` takes the default
/// of its declarer, the owner, and nothing is offered to bo (§3.2). What varies is that thing.
///
/// Expected behavior:
/// - they are refused `not_holder`, `revoked`, `not_eligible` and `not_eligible`, each with no
///   rule.
#[test]
fn a_take_made_as_a_seat_not_attended_is_refused_not_holder_and_otherwise_as_a_take_is() {
    let mut by_cy = bind();
    by_cy.credential = Credential("cy".to_owned());
    let mut cy_revoked = binding_world(Some(team(1)), vec![], 0);
    cy_revoked.put::<kind::Revoked>((principal("cy"), scope()), true);
    let mut bo_revoked = binding_world(Some(team(1)), vec![], 0);
    bo_revoked.put::<kind::Revoked>((principal("bo"), scope()), true);
    let mut of_agent = bind();
    of_agent.stated = Stated::Take(Taking::Seat(Take {
        seat: seat("agent", "ana"),
        incarnation: None,
    }));
    let mut agent_world = binding_world(None, vec![], 0);
    agent_world.put::<kind::Role>(name("agent"), Some(crate::talk::agent()));
    agent_world.put::<kind::Holders>(seat("agent", "ana"), Vec::new());
    agent_world.put::<kind::Overlapping>(Region::Seat(seat("agent", "ana")), Vec::new());
    agent_world.put::<kind::Begun>(Region::Seat(seat("agent", "ana")), 0);
    let declarer = team_with(|role| role.eligible = Eligible::Declarer);
    let cases = [
        (by_cy, cy_revoked, "not_holder"),
        (bind(), bo_revoked, "revoked"),
        (of_agent, agent_world, "not_eligible"),
        (
            bind(),
            binding_world(Some(declarer), vec![], 0),
            "not_eligible",
        ),
    ];

    for (act, world, code) in cases {
        let (verdict, _) = converse::<Admit>(&act, &world);
        assert_eq!(refusal(&verdict.unwrap()), Some((code, None)), "{code}");
    }
}

/// Each check that a binding meets is decided, and none stops its take as not built.
///
/// Scenario: a table of bo's take of `team/x` as `agent/bo`, each with one thing changed: `team`
/// names cy alone as eligible; it states a lease, a term, or a delay, with nothing yet due;
/// `agent/bo` already binds `team/x`; or cy's binding fills its one place (§3.2; §3.3, rules 1
/// and 2). What varies is that thing.
///
/// Expected behavior:
/// - the take where cy alone is eligible is refused `not_eligible`;
/// - with a lease, a term or a delay, it is admitted and begins `hold-5`;
/// - where `agent/bo` already binds `team/x`, it is admitted and renews that binding, at its own
///   id and generation;
/// - where cy's binding fills the place, it is refused `full`, naming `agent/cy` as the holder.
#[test]
fn each_check_a_binding_meets_is_decided_and_none_stops_its_take() {
    let named = team_with(|role| role.eligible = Eligible::Principals(vec![principal("cy")]));
    let leased = team_with(|role| {
        role.lease = Some(Lease {
            silence: Time(90),
            breaks: Breaks::Work,
        });
    });
    let termed = team_with(|role| role.term = Some(Time(60)));
    let delayed = team_with(|role| role.delay = Some(Time(60)));
    let mut leased = binding_world(Some(leased), vec![], 0);
    leased.put::<kind::Signal>((Signal::Heartbeat, Id("bo's hold".to_owned())), None);
    let outcome = |world: &Answers| {
        let (verdict, _) = converse::<Admit>(&bind(), world);
        let verdict = verdict.unwrap();
        match &verdict.act {
            Ok(_) => verdict.facts.iter().find_map(|fact| match fact {
                Fact::Hold(Hold::Live(live)) => {
                    Some(format!("{} {}", live.id.0, live.generation.0))
                }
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
            }),
            Err(refusal) => Some(format!("{} {:?}", refusal.code.0, refusal.values)),
        }
    };
    let cases = [
        (binding_world(Some(named), vec![], 0), "not_eligible None"),
        (leased, "hold-5 1"),
        (binding_world(Some(termed), vec![], 0), "hold-5 1"),
        (binding_world(Some(delayed), vec![], 0), "hold-5 1"),
        (
            binding_world(Some(team(3)), vec![Hold::Live(binding("bo", 4))], 1),
            "bo's binding 1",
        ),
        (
            binding_world(Some(team(1)), vec![Hold::Live(binding("cy", 4))], 1),
            "full Holders([Seat(Seat { space: Space(Name(\"work\")), role: Name(\"agent\"), point: Name(\"cy\") })])",
        ),
    ];

    for (world, expected) in cases {
        assert_eq!(outcome(&world).as_deref(), Some(expected));
    }
}

/// A binding of a seat whose `places` has no upper end crosses the hold it meets, served to each
/// holder as a `crossing`, and lands alone where it meets none.
///
/// Scenario: bo takes `team/x` as `agent/bo`, where `team`'s `places` is `any`, from 0 with no
/// upper end: once while cy's seat binds `team/x`, and once while no hold covers it (§3.1; §3.3,
/// rule 6; §4.6's table).
///
/// Expected behavior:
/// - beside cy's binding, it is admitted, and serves `agent/cy`'s head a `crossing` naming the
///   new hold `hold-5` and `agent/bo`'s head one naming cy's binding;
/// - beside none, it is admitted, serves nothing, and begins a live binding of `team/x` held by
///   `agent/bo`.
#[test]
fn a_binding_that_crosses_another_hold_serves_a_crossing_to_each_holder_and_one_alone_lands() {
    let any = team_with(|role| {
        role.places = Places {
            lower: 0,
            upper: None,
        };
    });
    let beside_cy = binding_world(Some(any.clone()), vec![Hold::Live(binding("cy", 4))], 1);

    let (crossing, _) = converse::<Admit>(&bind(), &beside_cy);
    let (alone, _) = converse::<Admit>(&bind(), &binding_world(Some(any), vec![], 0));

    let served = |seat: Seat, fact: &str| Served {
        seat,
        word: Item::Crossing,
        fact: Id(fact.to_owned()),
    };
    assert_eq!(
        crossing.map(|verdict| verdict.heads),
        Ok(vec![
            served(seat("agent", "cy"), "hold-5"),
            served(seat("agent", "bo"), "cy's binding"),
        ])
    );
    let alone = alone.unwrap();
    assert_eq!(alone.heads, []);
    let [Fact::Hold(Hold::Live(live))] = alone.facts.as_slice() else {
        panic!("no hold begun");
    };
    assert_eq!(
        (&live.holder, &live.region),
        (
            &Holder::Seat(seat("agent", "bo")),
            &Region::Seat(seat("team", "x"))
        )
    );
}

/// Each principal attending the seat that holds a binding shows the token of its chain: of one
/// place, the later of the two takes; of more places, none that orders.
///
/// Scenario: bo reads `bo's binding` as `agent/bo`, whose holders are his registration, taken at
/// revision 3; ana's registration of another seat; dan's registration of `agent/bo`, which has
/// ended; and a hold of `agent/bo` that cy's seat holds. The binding was taken at revision 7 of one
/// place, or at revision 2 of one place, or at revision 7 of more places (§3.3, rule 3; §2).
///
/// Expected behavior:
/// - each read sees the binding whole, with bo alone among its principals;
/// - his token is the space's generation 1 with the revision 7, then 3, then none.
#[test]
fn each_principal_under_a_binding_shows_its_chain_s_token() {
    let bo = seat("agent", "bo");
    let read = Read {
        reader: Reader {
            credential: Credential("bo".to_owned()),
            seat: bo.clone(),
            capacity: None,
        },
        of: Thing::Hold(Id("bo's binding".to_owned())),
    };
    let mut of_more = binding("bo", 7);
    of_more.token.revision = None;
    let cases = [
        (binding("bo", 7), Some(Revision(7))),
        (binding("bo", 2), Some(Revision(3))),
        (of_more, None),
    ];

    for (held, revision) in cases {
        let mut world = binding_world(Some(team(1)), vec![], 0);
        world.put::<kind::Hold>(
            Id("bo's binding".to_owned()),
            Some(Hold::Live(held.clone())),
        );
        world.put::<kind::Holders>(
            bo.clone(),
            vec![
                Hold::Live(registration("bo", &bo, 3)),
                Hold::Live(registration("ana", &seat("agent", "ana"), 1)),
                Hold::Ended(Ended {
                    id: Id("dan's hold".to_owned()),
                    holder: Holder::Principal(principal("dan")),
                    region: Region::Seat(bo.clone()),
                    units: 1,
                    generation: Generation(1),
                    ended: Time(0),
                    ending: Ending::Release,
                }),
                Hold::Live(Live {
                    holder: Holder::Seat(seat("agent", "cy")),
                    region: Region::Seat(bo.clone()),
                    ..binding("cy", 5)
                }),
            ],
        );
        let (seen, _) = converse::<Project>(&read, &world);
        assert_eq!(
            seen,
            Ok(Seen::Hold {
                hold: Hold::Live(held),
                tokens: vec![(
                    principal("bo"),
                    Token {
                        generation: Generation(1),
                        revision,
                    }
                )],
            })
        );
    }
}

/// A binding is read by the seat that holds it, and a reader as another seat stops as not built.
///
/// Scenario: cy, who attends `agent/cy`, reads `bo's binding` of `team/x`, which `agent/bo` holds
/// and cy's seat does not (§3.1, §8.3).
///
/// Expected behavior:
/// - the read stops as not built, a reader that does not hold the hold it reads.
#[test]
fn a_binding_read_as_a_seat_that_does_not_hold_it_stops_as_not_built() {
    let (bo, cy) = (seat("agent", "bo"), seat("agent", "cy"));
    let mut world = binding_world(Some(team(1)), vec![], 0);
    world.put::<kind::Chain>(
        (principal("cy"), cy.clone(), None),
        Some(Chain {
            registration: registration("cy", &cy, 2),
            binding: None,
        }),
    );
    world.put::<kind::Hold>(
        Id("bo's binding".to_owned()),
        Some(Hold::Live(binding("bo", 7))),
    );
    world.put::<kind::Holders>(bo.clone(), vec![Hold::Live(registration("bo", &bo, 3))]);
    let read = Read {
        reader: Reader {
            credential: Credential("cy".to_owned()),
            seat: cy,
            capacity: None,
        },
        of: Thing::Hold(Id("bo's binding".to_owned())),
    };

    let (seen, _) = converse::<Project>(&read, &world);

    assert_eq!(
        seen,
        Err(NotBuilt("a reader that does not hold the hold it reads"))
    );
}
