// SPDX-License-Identifier: Apache-2.0
//! Who acts (§2): the seat an act is made as, attended by its principal; the capacity it names,
//! looked up in the one answer of the chain of holds, or refused with the nearest valid values;
//! and a reader in a capacity, which [`reader`] holds. [`author`] holds the author an act's entry
//! records, named by the kernel whether or not the act is admitted, [`amended`] an act made as
//! a seat whose role's seats are no longer its keys, and [`retry`] an act made again under its id.

mod amended;
mod author;
mod covering;
mod reader;
mod retry;

use munus_kernel::admit::Admit;
use munus_kernel::parties::{acting, capacity};
use munus_kernel::saying::send::Addressed;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Answers, Fault, NotBuilt, Stop, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{
    Digest, Effect, Fact, Generation, Grouped, Id, Measure, Name, Revision, Signal, Time,
};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::parties::{Author, Capacity, Chain, Credential, Party};
use munus_kernel::shape::seats::{
    Breaks, Ended, Ending, Hold, Holder, Lease, Live, Region, Role, Token,
};

use crate::talk::{
    converse, declaration, kinds, line, made, name, principal, registration, seat, sending, space,
};

/// The role `team`, whose seats are not keys, any principal eligible, of one place.
fn team() -> Role {
    declare::role(
        name("team"),
        &Declaration {
            keys: Some(false),
            ..declaration()
        },
        principal("owner"),
    )
    .unwrap()
}

/// The live binding `id` of `team/<point>`, held by `agent/<who>`.
fn binding(id: &str, who: &str, point: &str) -> Live {
    Live {
        id: Id(id.to_owned()),
        holder: Holder::Seat(seat("agent", who)),
        region: Region::Seat(seat("team", point)),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(4)),
        },
        began: Time(0),
        taken: Revision(4),
        renewed: Time(0),
        source: None,
    }
}

/// ana's registration of `agent/ana`, as the chain at that seat holds it, with `binding`.
fn chain(binding: Option<Live>) -> Chain {
    Chain {
        registration: registration("ana", &seat("agent", "ana"), 2),
        binding,
    }
}

/// ana's send of `x` to bo, as `agent/ana`, in the capacity `capacity`.
pub fn send_in(capacity: Capacity) -> munus_kernel::acts::Made {
    let mut act = made(
        "ana",
        Some(seat("agent", "ana")),
        "s1",
        munus_kernel::acts::Stated::Send(munus_kernel::saying::send::Send {
            to: Addressed::Seat(seat("agent", "bo")),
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
            set: None,
            wake: false,
            plan: false,
        }),
    );
    act.capacity = Some(capacity);
    act
}

/// The world of a send with the repeats guard in force, where `agent/ana` binds `team/x` by
/// `hold-7` and `team/y` by `hold-9`, bo's seat binds `team/x` by `hold-3`, and an ended hold of
/// ana's seat is `hold-1`; the chain at `agent/ana` in the capacity of `hold-7`, or of `team/x`,
/// is ana's registration with `hold-7`, and in any other capacity it is her registration alone.
pub fn lending() -> Answers {
    let ana = seat("agent", "ana");
    let mut world = sending(vec![line("repeats")], 0);
    let seven = binding("hold-7", "ana", "x");
    for (capacity, binding) in [
        (Capacity::Hold(Id("hold-7".to_owned())), Some(seven.clone())),
        (Capacity::Seat(seat("team", "x")), Some(seven.clone())),
        (Capacity::Hold(Id("hold-8".to_owned())), None),
        (Capacity::Hold(Id("hold-3".to_owned())), None),
        (Capacity::Seat(seat("team", "z")), None),
        (Capacity::Grant(Id("grant-1".to_owned())), None),
    ] {
        world.put::<kind::Chain>(
            (principal("ana"), ana.clone(), Some(capacity)),
            Some(chain(binding)),
        );
    }
    world.put::<kind::Role>(name("team"), Some(team()));
    world.put::<kind::Worked>(Id("hold-7".to_owned()), None);
    world.put::<kind::Held>(
        ana,
        vec![
            Hold::Live(seven),
            Hold::Live(binding("hold-9", "ana", "y")),
            Hold::Live(binding("hold-3", "bo", "x")),
            Hold::Ended(Ended {
                id: Id("hold-1".to_owned()),
                holder: Holder::Seat(seat("agent", "ana")),
                region: Region::Seat(seat("team", "w")),
                units: 1,
                generation: Generation(1),
                ended: Time(0),
                ending: Ending::Release,
            }),
        ],
    );
    world
}

/// A send in the capacity of a hold its seat holds is admitted, and its entry names that
/// capacity.
///
/// Scenario: ana, attending `agent/ana`, sends `x` to bo in the capacity of `hold-7`, the live
/// binding of `team/x` that `agent/ana` holds, whose role states no lease (§2; §8.1, step 5).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, then `Entry`, then `Chain`, `Role`, `Holders`, `Rules`,
///   `Measure`, `Holders`, `Revision`, `Made` and `Made`, then `OpenTurn`, `Role` and `Door`;
/// - its entry is admitted, by ana as `agent/ana` in the capacity of `hold-7`, with no chain of
///   generations, which awaits the model.
#[test]
fn a_send_in_the_capacity_of_a_hold_its_seat_holds_is_admitted_naming_it() {
    let (verdict, rounds) = converse::<Admit>(
        &send_in(Capacity::Hold(Id("hold-7".to_owned()))),
        &lending(),
    );

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Chain Role Holders Rules Measure Holders Revision Made Made",
            "OpenTurn Role Door Card Keyed"
        ]
    );
    assert_eq!(
        verdict.unwrap().act.map(|entry| entry.author),
        Ok(Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: Some(Capacity::Hold(Id("hold-7".to_owned()))),
            chain: Vec::new(),
        })
    );
}

/// A send in a capacity that is no live hold of its seat is refused `capacity_ended`, with the
/// nearest of the holds its seat does hold, read only for the refusal.
///
/// Scenario: ana sends `x` to bo as `agent/ana`, in the world above, naming as its capacity:
/// `hold-8`, which nothing holds; `hold-3`, which bo's seat holds; and the seat `team/z`, which
/// her seat does not bind. Her seat holds `hold-7` of `team/x` and `hold-9` of `team/y`, and
/// held `hold-1`, which has ended (§2; §8.1).
///
/// Expected behavior:
/// - each is refused `capacity_ended`, with no rule;
/// - for `hold-8`, the nearest are `hold-9` and `hold-7`, equally similar, in the model's order;
/// - for `hold-3`, the nearest are the same two, in the same order;
/// - for `team/z`, the nearest are the addresses `work/team/y` and `work/team/x`;
/// - the refusal for `hold-8` is decided in four rounds, the holds its seat holds read in the
///   last beside the turn and the door.
#[test]
fn a_capacity_not_held_is_refused_capacity_ended_with_the_nearest_held() {
    let world = lending();
    let refused = |capacity: Capacity| {
        let (verdict, rounds) = converse::<Admit>(&send_in(capacity), &world);
        (verdict.unwrap().act.err(), kinds(&rounds))
    };
    let ended = |nearest: &[&str]| {
        Some(Refusal {
            code: name("capacity_ended"),
            rule: None,
            values: Values::Nearest(nearest.iter().map(|value| name(value)).collect()),
        })
    };

    let (eight, rounds) = refused(Capacity::Hold(Id("hold-8".to_owned())));
    assert_eq!(eight, ended(&["hold-9", "hold-7"]));
    assert_eq!(
        refused(Capacity::Hold(Id("hold-3".to_owned()))).0,
        ended(&["hold-9", "hold-7"])
    );
    assert_eq!(
        refused(Capacity::Seat(seat("team", "z"))).0,
        ended(&["work/team/y", "work/team/x"])
    );
    assert_eq!(
        rounds.last().map(String::as_str),
        Some("OpenTurn Held Door Card Keyed")
    );
    assert_eq!(rounds.len(), 4);
}

/// The address an act needs is looked up before its capacity, and a seat not attended comes
/// before both.
///
/// Scenario: in the world above, ana sends `x` in the capacity of `hold-8`, which her seat does
/// not hold, to `nobody/bo`, a seat of a role not declared; and cy sends the same as `agent/ana`,
/// which cy does not attend (§8.1, "Which refusal").
///
/// Expected behavior:
/// - ana's send is refused `undeclared` at the address's lookup, naming `nobody/bo`, with no
///   role's name near `nobody`, and is not refused for its capacity;
/// - cy's is refused `not_holder`.
#[test]
fn the_address_is_looked_up_before_the_capacity_and_the_seat_before_both() {
    let mut world = lending();
    let to = seat("nobody", "bo");
    world.put::<kind::Role>(name("nobody"), None);
    world.put::<kind::Roles>((), vec![name("agent"), name("team")]);
    world.put::<kind::Holders>(to.clone(), Vec::new());
    world.put::<kind::Measure>(
        (
            Measure {
                name: name("repeats"),
            },
            vec![
                Grouped::Party(Party::Seat(seat("agent", "ana"))),
                Grouped::Party(Party::Seat(to.clone())),
                Grouped::Digest(Digest("x".to_owned())),
                Grouped::About(None),
            ],
            Time(0),
        ),
        0,
    );
    let mut to_nobody = send_in(Capacity::Hold(Id("hold-8".to_owned())));
    to_nobody.stated = munus_kernel::acts::Stated::Send(munus_kernel::saying::send::Send {
        to: Addressed::Seat(to),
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
        set: None,
        wake: false,
        plan: false,
    });
    let mut by_cy = send_in(Capacity::Hold(Id("hold-8".to_owned())));
    by_cy.credential = Credential("cy".to_owned());
    world.put::<kind::Chain>(
        (
            principal("cy"),
            seat("agent", "ana"),
            Some(Capacity::Hold(Id("hold-8".to_owned()))),
        ),
        None,
    );

    let (address, _) = converse::<Admit>(&to_nobody, &world);
    let (unattended, _) = converse::<Admit>(&by_cy, &world);

    assert_eq!(
        address.unwrap().act.err(),
        Some(Refusal {
            code: name("undeclared"),
            rule: None,
            values: Values::Missed {
                address: Box::new(seat("nobody", "bo")),
                nearest: Vec::new(),
            },
        })
    );
    assert_eq!(
        unattended.unwrap().act.err().map(|refusal| refusal.code),
        Some(name("not_holder"))
    );
}

/// A capacity that is a grant stops the send as not built, and one whose lease has run out is
/// ended on the send's way and is no live hold.
///
/// Scenario: ana sends `x` to bo as `agent/ana` at time 0, in the world above with one thing
/// changed: it names the grant `grant-1` as its capacity; or it names `hold-7`, taken at time 0,
/// and `team` states a lease whose silence is nought, so that it has run out by the send, and
/// nothing is held under it (§2; §3.3, rule 5; §8.1, steps 4 and 5).
///
/// Expected behavior:
/// - the grant stops as not built, in words that name the check;
/// - the send in the capacity of `hold-7` is refused `capacity_ended`, with the nearest of the
///   holds `agent/ana` still holds, `hold-9`, and its verdict carries first the plane's `end` of
///   `hold-7`, `lapsed`, and the hold ended.
#[test]
fn a_capacity_of_a_grant_is_not_built_and_one_past_its_lease_ends_on_the_way() {
    let mut leased = lending();
    let mut role = team();
    role.lease = Some(Lease {
        silence: Time(0),
        breaks: Breaks::Work,
    });
    leased.put::<kind::Signal>((Signal::Heartbeat, Id("hold-7".to_owned())), None);
    leased.put::<kind::Role>(name("team"), Some(role));
    leased.put::<kind::Sourced>(Id("hold-7".to_owned()), Vec::new());

    let (granted, _) = converse::<Admit>(
        &send_in(Capacity::Grant(Id("grant-1".to_owned()))),
        &lending(),
    );
    let (lapsed, _) = converse::<Admit>(&send_in(Capacity::Hold(Id("hold-7".to_owned()))), &leased);

    assert_eq!(
        granted.map(|_| ()),
        Err(NotBuilt("an act in the capacity of a grant"))
    );
    let lapsed = lapsed.unwrap();
    assert_eq!(
        lapsed.act.err(),
        Some(Refusal {
            code: name("capacity_ended"),
            rule: None,
            values: Values::Nearest(vec![name("hold-9")]),
        })
    );
    assert_eq!(
        lapsed
            .due
            .iter()
            .map(|entry| (
                entry.act,
                entry.declared.said.clone(),
                entry.effects.clone()
            ))
            .collect::<Vec<_>>(),
        vec![(
            Act::Reaction(Reaction::End),
            vec![Said::Name(name("lapsed"))],
            vec![Effect::from(Id("hold-7".to_owned()))]
        )]
    );
    assert!(matches!(
        lapsed.facts.as_slice(),
        [Fact::Hold(Hold::Ended(ended))] if ended.id == Id("hold-7".to_owned())
    ));
}

/// A chain that does not fit what was asked is a fault, and a registration of a region attends
/// each seat it covers.
///
/// Scenario: ana's chain at `agent/ana`, answered as: bo's registration of it; her registration
/// of `agent/bo`; her registration of every seat of `team`; her registration of every seat of
/// `agent`; and, in the capacity of `hold-7`, a binding `hold-3` that bo's seat holds (§2, §3.1).
///
/// Expected behavior:
/// - the first three are faults of whoever answered, the third for a region that covers no
///   seat of `agent`;
/// - by the fourth, ana attends `agent/ana`;
/// - the fifth, looked up as the capacity, is a fault.
#[test]
fn a_chain_that_does_not_fit_is_a_fault_and_a_registration_of_a_region_attends_what_it_covers() {
    let (ana, at) = (principal("ana"), seat("agent", "ana"));
    let registered = |holder: Holder, region: Region| Chain {
        registration: Live {
            holder,
            region,
            ..registration("ana", &at, 2)
        },
        binding: None,
    };
    let others = registered(Holder::Principal(principal("bo")), Region::Seat(at.clone()));
    let elsewhere = registered(
        Holder::Principal(ana.clone()),
        Region::Seat(seat("agent", "bo")),
    );
    let every = |role: &str| {
        registered(
            Holder::Principal(ana.clone()),
            Region::All {
                space: space(),
                role: name(role),
            },
        )
    };
    let (other_role, region) = (every("team"), every("agent"));
    let wrong = chain(Some(binding("hold-3", "bo", "x")));
    let named = Capacity::Hold(Id("hold-7".to_owned()));

    let fault = |what| Stop::Fault(Fault(what));
    assert_eq!(
        acting::attending(&ana, &at, Some(&others)),
        Err(fault("a chain whose registration is another principal's"))
    );
    assert_eq!(
        acting::attending(&ana, &at, Some(&elsewhere)),
        Err(fault("a chain whose registration covers another seat"))
    );
    assert_eq!(
        acting::attending(&ana, &at, Some(&other_role)),
        Err(fault("a chain whose registration covers another seat"))
    );
    let attends =
        acting::attending(&ana, &at, Some(&region)).map(|found| found.map(|a| a.seat().clone()));
    assert_eq!(attends, Ok(Some(at.clone())));
    let attending = acting::attending(&ana, &at, Some(&wrong)).unwrap().unwrap();
    assert_eq!(
        capacity::held(&attending, Some(&named)),
        Err(fault(
            "a binding found that is not the capacity its seat names"
        ))
    );
}

/// A binding found that is not the capacity named is a fault, each way it can differ, and a
/// binding of a region is held as the seat named in it, and not built where it is named by id.
///
/// Scenario: a table of ana's chain at `agent/ana`, attended, each with the binding the chain's
/// answer gives for the capacity named. Each fault case differs from a fitting one in one thing:
/// the binding `hold-7` of `team/x`, named as `hold-7`, held by bo's seat; the binding `hold-9`,
/// held by ana's seat, named as `hold-7`; the binding `hold-7` of `team/x`, held by ana's seat,
/// named as the seat `team/z`; and the binding `hold-7`, held by ana's seat, of every seat of
/// `team`, named as `hold-7` and as the seat `agent/x`. The three that fit are `hold-7` of
/// `team/x`, held by ana's seat, named as `hold-7` and as the seat `team/x`, and `hold-7` of every
/// seat of `team`, named as the seat `team/x` (§2; §3.1; §8.1, step 5). What varies is the
/// binding and the name.
///
/// Expected behavior:
/// - the three that fit are held, as named, under `hold-7`, standing for `team/x`;
/// - another seat's binding, another hold's id, another seat and a seat of another role are
///   each the fault that the binding found is not the capacity its seat names;
/// - the binding of a region named by its id stops as not built.
#[test]
fn a_binding_that_is_not_the_capacity_named_is_a_fault_each_way_it_differs() {
    let (ana, at) = (principal("ana"), seat("agent", "ana"));
    let hold = |id: &str| Capacity::Hold(Id(id.to_owned()));
    let mut of_region = binding("hold-7", "ana", "x");
    of_region.region = Region::All {
        space: space(),
        role: name("team"),
    };
    let not_named = || {
        Err(Stop::Fault(Fault(
            "a binding found that is not the capacity its seat names",
        )))
    };
    let cases = [
        (binding("hold-7", "ana", "x"), hold("hold-7"), Ok(true)),
        (
            binding("hold-7", "ana", "x"),
            Capacity::Seat(seat("team", "x")),
            Ok(true),
        ),
        (binding("hold-7", "bo", "x"), hold("hold-7"), not_named()),
        (binding("hold-9", "ana", "y"), hold("hold-7"), not_named()),
        (
            binding("hold-7", "ana", "x"),
            Capacity::Seat(seat("team", "z")),
            not_named(),
        ),
        (
            of_region.clone(),
            Capacity::Seat(seat("team", "x")),
            Ok(true),
        ),
        (
            of_region.clone(),
            Capacity::Seat(seat("agent", "x")),
            not_named(),
        ),
        (
            of_region,
            hold("hold-7"),
            Err(Stop::NotBuilt(NotBuilt(
                "a capacity that is a binding of a region, named by its id",
            ))),
        ),
    ];

    for (found, named, expected) in cases {
        let chain = chain(Some(found.clone()));
        let attending = acting::attending(&ana, &at, Some(&chain)).unwrap().unwrap();
        let fits = capacity::held(&attending, Some(&named)).map(|lent| {
            lent == Some(capacity::InCapacity::Held {
                named: &named,
                binding: &found,
                seat: &seat("team", "x"),
            })
        });
        assert_eq!(fits, expected, "{named:?}");
    }
}

/// The valid values of a capacity are the live holds its seat holds, in the form it was named.
///
/// Scenario: `agent/ana` holds `hold-7` of `team/x` and `hold-9` of `team/y`; bo's seat holds
/// `hold-3`; `hold-1` of ana's seat has ended. The capacity named is a hold, a seat, or a grant;
/// and as the act wrote it, `hold-8`, `team/z` in the space `work`, or `grant-1` (§2; §8.1).
///
/// Expected behavior:
/// - for a hold, the values are `hold-7` and `hold-9`;
/// - for a seat, they are `work/team/x` and `work/team/y`;
/// - for a grant, there are none;
/// - as written, the three are `hold-8`, `work/team/z` and `grant-1`.
#[test]
fn the_valid_values_of_a_capacity_are_its_seat_s_live_holds_in_the_form_named() {
    let world = lending();
    let held = world.get::<kind::Held>(&seat("agent", "ana")).unwrap();
    let ana = seat("agent", "ana");
    let named = [
        Capacity::Hold(Id("hold-8".to_owned())),
        Capacity::Seat(seat("team", "z")),
        Capacity::Grant(Id("grant-1".to_owned())),
    ];
    let values =
        |values: &[&str]| -> Vec<Name> { values.iter().map(|value| name(value)).collect() };

    let valid: Vec<Vec<Name>> = named
        .iter()
        .map(|named| capacity::valid(named, &ana, held))
        .collect();
    let written: Vec<Name> = named.iter().map(capacity::missed).collect();

    assert_eq!(
        valid,
        [
            values(&["hold-7", "hold-9"]),
            values(&["work/team/x", "work/team/y"]),
            values(&[])
        ]
    );
    assert_eq!(written, values(&["hold-8", "work/team/z", "grant-1"]));
}
