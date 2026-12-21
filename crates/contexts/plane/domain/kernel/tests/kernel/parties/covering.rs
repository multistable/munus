// SPDX-License-Identifier: Apache-2.0
//! An act made as a seat that two registrations of its principal cover, the region of a prefix
//! and the seat itself: it brings both up to date, in the order of their takes, and is made as
//! that seat while either survives (§2; §3.1; §8.1, step 4); and one that says a hold it is made
//! under, of the two, a send and an apply of a plan alike (§3.3, rule 3; §5).

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Made, Stated, Taking, Under};
use munus_kernel::saying::send::Addressed;
use munus_kernel::seats::declare::Declaration;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ledger::{Digest, Generation, Id, Time};
use munus_kernel::shape::machine::Referred;
use munus_kernel::shape::parties::{Author, Credential};
use munus_kernel::shape::seats::{Eligible, Match, Places};

use crate::saying::acts::send;
use crate::saying::world::World;
use crate::talk::{declaration, live_hold, name, principal, seat, space};

/// Returns a take of the seat `role/point`.
fn seat_take(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// Returns the owner's rule that declares `role` as `declared` states.
fn rule(role: &str, declared: Declaration) -> Stated {
    Stated::Rule(Rule::Role {
        name: name(role),
        declaration: declared,
    })
}

/// Returns a space where `desk`, a role whose seats are its keys, matched by prefix, of three
/// places and a term of 50, and `bench`, a role whose seats parties hold, of two places, are declared
/// beside `agent`; pi and um register `agent/pi` and `agent/um`; and um registers `first` at 0 and
/// `then` at 30, each a point of `desk`. With the ids of those two registrations.
fn registered(first: &str, then: &str) -> (World, Id, Id) {
    let mut world = World::new(&["pi", "um"], &[]);
    let two = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let desk = Declaration {
        places: Some(Places {
            lower: 1,
            upper: Some(3),
        }),
        term: Some(Time(50)),
        matching: Some(Match::Prefix),
        ..declaration()
    };
    let bench = Declaration {
        keys: Some(false),
        eligible: Some(Eligible::Any),
        places: two,
        ..Declaration::default()
    };
    world.must("owner", None, rule("desk", desk));
    world.must("owner", None, rule("bench", bench));
    let one = world.must("um", None, seat_take("desk", first));
    world.now = Time(30);
    let two = world.must("um", None, seat_take("desk", then));
    let held =
        |taken: &munus_kernel::shape::ask::Verdict| taken.facts.iter().find_map(live_hold).unwrap();
    (world, held(&one), held(&two))
}

/// Returns each act um makes as `desk/front/a`, by its name: a send of `x` to `agent/pi`, a take
/// of `bench/one` and a rule that declares `crew`.
fn acts() -> [(&'static str, Stated); 3] {
    [
        (
            "a send",
            Stated::Send(send(&seat("agent", "pi"), Vec::new())),
        ),
        ("a take of a seat", seat_take("bench", "one")),
        ("a rule", rule("crew", declaration())),
    ]
}

/// An act made as a seat that two registrations of its principal cover brings both up to date, in
/// the order of their takes, and is admitted as that seat while one survives, after the other's
/// end; once both have run out, it is refused `not_holder` after both ends.
///
/// Scenario: as `registered`, um registers the region `desk/front` and the seat `desk/front/a`, one
/// at 0 and the other at 30, in either order. At 60, the first run out at 50; or at 90, the second
/// at 80 too; um, as `desk/front/a`, sends `x` to `agent/pi`, takes `bench/one` or declares
/// `crew`, each on its own copy of the space (§2: a principal attends a seat by a registration of
/// it or of a region that covers it; §3.1; §8.1, step 4: its chain, in the order of the takes, then
/// the seat again).
///
/// Expected behavior:
/// - at 60 each is admitted, its entry written by um as `desk/front/a`, in no capacity, after the
///   plane's end of the first registration alone;
/// - at 90 each is refused `not_holder`, and both registrations have ended.
#[test]
fn an_act_brings_every_registration_that_covers_its_seat_and_is_made_while_one_survives() {
    let author = Author::Principal {
        principal: principal("um"),
        seat: seat("desk", "front/a"),
        capacity: None,
        chain: Vec::new(),
    };
    for (first, then) in [("front", "front/a"), ("front/a", "front")] {
        let (world, one, two) = registered(first, then);
        for (named, stated) in acts() {
            let mut at_sixty = world.clone();
            at_sixty.now = Time(60);
            let mut at_ninety = world.clone();
            at_ninety.now = Time(90);

            let admitted = at_sixty.act("um", Some(seat("desk", "front/a")), stated.clone());
            let refused = at_ninety.act("um", Some(seat("desk", "front/a")), stated);

            let (ended, written) = match admitted {
                Ok(Ok(verdict)) => (
                    (verdict.due.iter())
                        .flat_map(|entry| entry.effects.iter().map(|effect| effect.fact.clone()))
                        .collect(),
                    verdict.act.ok().map(|entry| entry.author),
                ),
                Ok(Err(_)) | Err(_) => (Vec::new(), None),
            };
            assert_eq!(ended, vec![one.clone()], "{named}, {first} first");
            assert_eq!(written, Some(author.clone()), "{named}, {first} first");
            let code = match refused {
                Ok(Err(refusal)) => Some(refusal.code.0),
                Ok(Ok(_)) | Err(_) => None,
            };
            assert_eq!(
                code.as_deref(),
                Some("not_holder"),
                "{named}, {first} first"
            );
            let live = |id: &Id| {
                at_ninety
                    .state
                    .facts
                    .get(id)
                    .is_some_and(|fact| live_hold(fact).is_some())
            };
            assert!(!live(&one) && !live(&two), "{named}, {first} first");
        }
    }
}

/// An act under a hold that ran out on its way is refused `not_holder`, though another of its
/// principal's registrations covers its seat and survives; and one under a hold at another
/// incarnation than it says, older or newer, as after a restore, `superseded`.
///
/// Scenario: as `registered`, um registers `desk/front` at 0 and `desk/front/a` at 30, each at
/// incarnation 1; at 60, the first run out at 50; um sends `x` to `agent/pi` as `desk/front/a`,
/// under the first at 1, and under the second at 0, at 2 and at 1, each on its own copy of the
/// space (§3.3, rule 3; §8.1, step 4).
///
/// Expected behavior:
/// - refused `not_holder`, `superseded` and `superseded`, then admitted.
#[test]
fn an_act_under_a_hold_that_ran_out_or_at_another_incarnation_is_refused() {
    let (world, one, two) = registered("front", "front/a");
    let sent = |hold: &Id, at: u64| {
        let mut later = world.clone();
        later.now = Time(60);
        let under = Under {
            hold: hold.clone(),
            incarnation: Some(Generation(at)),
        };
        let made = Made {
            credential: Credential("um".to_owned()),
            space: space(),
            seat: Some(seat("desk", "front/a")),
            capacity: None,
            under: Some(under),
            id: Id("u1".to_owned()),
            digest: Digest("u1's".to_owned()),
            stated: Stated::Send(send(&seat("agent", "pi"), Vec::new())),
        };
        match later.decided(&made) {
            Ok(Ok(_)) => "admitted".to_owned(),
            Ok(Err(refusal)) => refusal.code.0,
            Err(what) => format!("{what:?}"),
        }
    };

    let answers = [sent(&one, 1), sent(&two, 0), sent(&two, 2), sent(&two, 1)];

    assert_eq!(
        answers,
        ["not_holder", "superseded", "superseded", "admitted"]
    );
}

/// An apply of a plan under a hold that ran out on its way is refused `not_holder`, carrying that
/// hold's end, though another of its author's registrations covers its seat and survives; one under
/// a hold at another incarnation than it says, older or newer, `superseded`; each leaves the plan
/// waiting, so that the apply under the live hold then passes it; and one that says no hold passes
/// it as before.
///
/// Scenario: as `registered`, um registers `desk/front` at 0 and `desk/front/a` at 30, each at
/// incarnation 1, and at 30 plans `x` to `agent/pi` as `desk/front/a`; at 60, the first run out at
/// 50, on one copy of the space um applies the plan as `desk/front/a` under the first at 1, under
/// the second at 0, at 2 and at 1, in that order; on another, saying no hold (§3.3, rule 3; §5;
/// §8.1, step 4).
///
/// Expected behavior:
/// - refused `not_holder`, `superseded` and `superseded`, then admitted;
/// - the first registration has ended once the first apply is refused, and the second lives;
/// - the apply that says no hold is admitted.
#[test]
fn an_apply_under_a_hold_that_ran_out_or_at_another_incarnation_is_refused_and_its_plan_waits() {
    let (mut world, one, two) = registered("front", "front/a");
    let plan = munus_kernel::saying::send::Send {
        to: Addressed::Selection(vec![seat("agent", "pi")]),
        plan: true,
        ..send(&seat("agent", "pi"), Vec::new())
    };
    let planned = world.must("um", Some(seat("desk", "front/a")), Stated::Send(plan));
    let Some(Referred::Plan(planned)) = planned.receipt.map(|receipt| receipt.refers) else {
        panic!("no plan's answer");
    };
    world.now = Time(60);
    let (mut later, mut unsaid) = (world.clone(), world);
    let applied = |world: &mut World, nth: u32, under: Option<(&Id, u64)>| {
        let made = Made {
            credential: Credential("um".to_owned()),
            space: space(),
            seat: Some(seat("desk", "front/a")),
            capacity: None,
            under: under.map(|(hold, at)| Under {
                hold: hold.clone(),
                incarnation: Some(Generation(at)),
            }),
            id: Id(format!("y{nth}")),
            digest: Digest(format!("y{nth}'s")),
            stated: Stated::Apply(planned.digest.clone()),
        };
        match world.decided(&made) {
            Ok(Ok(_)) => "admitted".to_owned(),
            Ok(Err(refusal)) => refusal.code.0,
            Err(what) => format!("{what:?}"),
        }
    };

    let ran_out = applied(&mut later, 1, Some((&one, 1)));
    let live = |world: &World, id: &Id| {
        (world.state.facts.get(id)).is_some_and(|fact| live_hold(fact).is_some())
    };
    let lives = (live(&later, &one), live(&later, &two));
    let answers = [
        ran_out,
        applied(&mut later, 2, Some((&two, 0))),
        applied(&mut later, 3, Some((&two, 2))),
        applied(&mut later, 4, Some((&two, 1))),
        applied(&mut unsaid, 5, None),
    ];

    assert_eq!(
        answers,
        [
            "not_holder",
            "superseded",
            "superseded",
            "admitted",
            "admitted"
        ]
    );
    assert_eq!(lives, (false, true));
}

/// The digest of the plan `who` makes as `desk/front/a`, of `content` to `agent/pi` alone,
/// expiring at `expires` where it says.
fn plan_of(world: &mut World, who: &str, content: &str, expires: Option<Time>) -> Digest {
    let plan = munus_kernel::saying::send::Send {
        to: Addressed::Selection(vec![seat("agent", "pi")]),
        plan: true,
        content: Digest(content.to_owned()),
        expires,
        ..send(&seat("agent", "pi"), Vec::new())
    };
    let planned = world.must(who, Some(seat("desk", "front/a")), Stated::Send(plan));
    match planned.receipt.map(|receipt| receipt.refers) {
        Some(Referred::Plan(planned)) => planned.digest,
        other => panic!("no plan's answer: {other:?}"),
    }
}

/// What um's apply of `digest` as `desk/front/a`, under `hold` at `at`, comes to on a copy of
/// `world`: the code it is refused with, or `admitted`; and whether `ended` is still a live hold
/// in that copy after it.
fn judged(world: &World, digest: &Digest, (hold, at): (&Id, u64), ended: &Id) -> (String, bool) {
    let mut world = world.clone();
    let made = Made {
        credential: Credential("um".to_owned()),
        space: space(),
        seat: Some(seat("desk", "front/a")),
        capacity: None,
        under: Some(Under {
            hold: hold.clone(),
            incarnation: Some(Generation(at)),
        }),
        id: Id("y".to_owned()),
        digest: Digest("y's".to_owned()),
        stated: Stated::Apply(digest.clone()),
    };
    let code = match world.decided(&made) {
        Ok(Ok(_)) => "admitted".to_owned(),
        Ok(Err(refusal)) => refusal.code.0,
        Err(what) => format!("{what:?}"),
    };
    let live = (world.state.facts.get(ended)).is_some_and(|fact| live_hold(fact).is_some());
    (code, live)
}

/// The hold an apply says it is made under is judged before the plan it names is looked up, so
/// that an apply under a hold that ran out, or at another incarnation, is refused for its hold
/// whatever plan it names, carrying what fell due, and learns nothing of how that plan stands
/// (§8.1, "Which refusal": the seat before any lookup).
///
/// Scenario: as `registered`, um registers `desk/front` at 0 and `desk/front/a` at 30, and pi
/// `desk/front/a` at 30; as `desk/front/a`, um plans `x`, which waits, `y`, which he applies at 40
/// saying no hold, and `w`, expiring at 55, and pi plans `z`. At 60, the first of um's run out at
/// 50, on a copy of the space each, um applies under the first at 1, and under the second at 2,
/// each of: `x`'s digest, `y`'s, `w`'s, `z`'s, and a digest no plan has.
///
/// Expected behavior:
/// - under the first, each is refused `not_holder`; under the second, `superseded`;
/// - after each, the first registration has ended.
#[test]
fn an_apply_under_a_hold_that_ran_out_or_at_another_incarnation_is_refused_before_its_plan_is_found()
 {
    let (mut world, one, two) = registered("front", "front/a");
    world.must("pi", None, seat_take("desk", "front/a"));
    let waiting = plan_of(&mut world, "um", "x", None);
    let passed = plan_of(&mut world, "um", "y", None);
    let expired = plan_of(&mut world, "um", "w", Some(Time(55)));
    let others = plan_of(&mut world, "pi", "z", None);
    world.now = Time(40);
    world.must(
        "um",
        Some(seat("desk", "front/a")),
        Stated::Apply(passed.clone()),
    );
    world.now = Time(60);
    let digests = [
        waiting,
        passed,
        expired,
        others,
        Digest("plan:none".to_owned()),
    ];

    let ran_out = digests
        .each_ref()
        .map(|digest| judged(&world, digest, (&one, 1), &one));
    let replaced = digests
        .each_ref()
        .map(|digest| judged(&world, digest, (&two, 2), &one));

    assert_eq!(ran_out, [(); 5].map(|()| ("not_holder".to_owned(), false)));
    assert_eq!(replaced, [(); 5].map(|()| ("superseded".to_owned(), false)));
}
