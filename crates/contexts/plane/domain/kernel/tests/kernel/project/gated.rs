// SPDX-License-Identifier: Apache-2.0
//! Who sees a gated act and the draw it holds (§5, §8.3; §8.1, whose before what): its author, as
//! the seat it acted as, sees it whole; one whose record would let it pass stops, its sight not
//! built, and so does every reader but its author of an act that waits on a judged clause; and any
//! other reader sees of it, in every position, what it sees of an id that names no gated act, and
//! is asked what it is asked of that id, round by round, so that it cannot tell that one exists.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::{Ending, Gated, Waiting, Waits};
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Fact, Id, Meter, Time};
use munus_kernel::shape::machine::{Refusal, Values};
use munus_kernel::shape::parties::{Attributes, Chain, Credential};
use munus_kernel::shape::seats::{Hold, Live};
use munus_kernel::time::gated::{ended, passed};

use crate::saying::acts::send;
use crate::saying::world::World;
use crate::send::selection::seats;
use crate::talk::{converse, kinds, name, principal, registration, seat};
use crate::time::seen::{held, world as holding};
use crate::time::waits::{gating, waiting};

/// Who reads, as the principal and the point of the agent's seat it reads as: bo, an address of
/// the acts below; the space's owner; ana, their author, as another seat she attends; and dd, who
/// attends their author's seat, `agent/ana`, too.
const OTHERS: [(&str, &str); 4] = [
    ("bo", "bo"),
    ("owner", "owner"),
    ("ana", "x"),
    ("dd", "ana"),
];

/// Who reads where the gate names nobody, so that the space's owner stands in: bo, cy, ana as
/// `agent/x`, and dd as `agent/ana`.
const NOT_OWNER: [(&str, &str); 4] = [("bo", "bo"), ("cy", "cy"), ("ana", "x"), ("dd", "ana")];

/// The id of the first gated act a space makes.
const FIRST: &str = "gated-act-1";

/// An id that names no gated act.
const NONE: &str = "gated-act-9";

/// The stop of a read by one whose record would let a gated act pass.
const WITNESS: NotBuilt = NotBuilt("a read of a gated act by one whose record would let it pass");

/// The stop of a read by any reader but its author of a gated act that waits on a judged clause.
const JUDGED: NotBuilt =
    NotBuilt("a read of a gated act that waits on a judged clause, by any reader but its author");

/// A space in which ana, bo, cy, dd and the space's owner each attend their agent's seat, ana
/// attends `agent/x` too, and dd attends `agent/ana` too, by a registration put in the state as a
/// seat of two places would hold it, since an agent's seat here has one.
fn space() -> World {
    let mut world = World::new(&["ana", "bo", "cy", "dd", "owner"], &[]);
    let take = Take {
        seat: seat("agent", "x"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    let second = Live {
        id: Id("dd's hold of agent/ana".to_owned()),
        ..registration("dd", &seat("agent", "ana"), 9)
    };
    let fact = Fact::Hold(Hold::Live(second.clone()));
    world.state.facts.insert(second.id, fact);
    world
}

/// Ana's send of `x` to `agent/bo`, which the charter in force may gate.
fn sent() -> Stated {
    Stated::Send(send(&seat("agent", "bo"), Vec::new()))
}

/// `act` in each position the kernel has: as it waits; passed at 1; ended at 1, refused
/// `past_cap`; and ended, expired at 1.
fn each(act: Waiting) -> [Gated; 4] {
    let refused = Ending::Refused(Refusal {
        code: name("past_cap"),
        rule: None,
        values: Values::None,
    });
    [
        Gated::Waiting(act.clone()),
        Gated::Passed(passed(act.clone(), Time(1))),
        Gated::Ended(ended(act.clone(), Time(1), refused)),
        Gated::Ended(ended(act, Time(1), Ending::Expired)),
    ]
}

/// Ana's plan of `x` to the selection of `agent/bo` and `agent/cy`, as `agent/ana`.
fn plan() -> Stated {
    Stated::Send(Send {
        to: Addressed::Selection(seats(&["bo", "cy"])),
        plan: true,
        ..send(&seat("agent", "bo"), Vec::new())
    })
}

/// `world`, with the gated act `id` that waits in it put in each position the kernel has, as the
/// state holds it there ([`each`]).
fn positions(world: &World, id: &str) -> Vec<(Gated, World)> {
    let held = match world.state.facts.get(&Id(id.to_owned())) {
        Some(Fact::Gated(Gated::Waiting(found))) => found.clone(),
        other => panic!("no gated act waits as {id}: {other:?}"),
    };
    each(held)
        .into_iter()
        .map(|gated| {
            let mut at = world.clone();
            at.state
                .facts
                .insert(Id(id.to_owned()), Fact::Gated(gated.clone()));
            (gated, at)
        })
        .collect()
}

/// What `who`, reading as the agent's seat at `point`, sees of the gated act `id` in `world`.
fn sight(world: &World, (who, point): (&str, &str), id: &str) -> Result<Seen, NotBuilt> {
    world.reading(who, &seat("agent", point), Thing::Gated(Id(id.to_owned())))
}

/// Holds that `reader` sees of the gated act `id` in `world` what it sees of an id that names
/// none.
fn unseen(world: &World, reader: (&str, &str), id: &str) {
    assert_eq!(
        sight(world, reader, id),
        sight(world, reader, NONE),
        "{reader:?} reading {id}"
    );
}

/// A plan's author sees it whole in every position, and every other reader sees of it what it
/// sees of an id that names no gated act.
///
/// Scenario: ana plans `x` to `agent/bo` and `agent/cy` as `agent/ana`; the plan waits, then has
/// passed, then has ended, refused, then has ended, expired. In each position ana reads it as
/// `agent/ana`; and bo as `agent/bo`, the space's owner as `agent/owner`, ana as `agent/x` and dd,
/// who attends `agent/ana` too, as `agent/ana` each read it and `gated-act-9`, which names nothing
/// (§5: until it passes, only its author and its witnesses can see a gated act, and a plan waits
/// on its author's own `apply`, which no witness's record passes; §8.1, whose before what).
///
/// Expected behavior:
/// - ana, as `agent/ana`, sees the plan whole, in its position;
/// - each other reader's read of the plan equals its read of `gated-act-9`, which is nothing.
#[test]
fn a_plan_s_other_readers_see_of_it_what_they_see_of_no_gated_act() {
    let mut world = space();
    world.must("ana", Some(seat("agent", "ana")), plan());

    for (gated, at) in positions(&world, FIRST) {
        assert_eq!(sight(&at, ("ana", "ana"), FIRST), Ok(Seen::Gated(gated)));
        for reader in OTHERS {
            unseen(&at, reader, FIRST);
            assert_eq!(sight(&at, reader, NONE), Ok(Seen::Nothing));
        }
    }
}

/// `holding`'s world, where `gated-1` is `gated`, the space's owner attends `agent/owner`, ana
/// attends `agent/x` too, and dd attends `agent/ana`.
fn attended(gated: Gated) -> Answers {
    let mut world = holding(gated);
    for who in ["owner", "dd"] {
        world.put::<kind::Principal>(
            Credential(who.to_owned()),
            (principal(who), Attributes::new()),
        );
    }
    for (who, point, revision) in [("owner", "owner", 4), ("ana", "x", 5), ("dd", "ana", 6)] {
        let attended = seat("agent", point);
        world.put::<kind::Chain>(
            (principal(who), attended.clone(), None),
            Some(Chain {
                registration: registration(who, &attended, revision),
                binding: None,
            }),
        );
    }
    world
}

/// What `who`, reading as the agent's seat at `point`, sees of `of` in `world`.
fn read(world: &Answers, (who, point): (&str, &str), of: Thing) -> Result<Seen, NotBuilt> {
    let reader = Reader {
        credential: Credential(who.to_owned()),
        seat: seat("agent", point),
        capacity: None,
    };
    converse::<Project>(&Read { reader, of }, world).0
}

/// The gated act `id`.
fn act(id: &str) -> Thing {
    Thing::Gated(Id(id.to_owned()))
}

/// The draw the gated act `id` holds on `money`.
fn money(id: &str) -> Thing {
    Thing::Budget(Id(id.to_owned()), Meter(name("money")))
}

/// Every reader but its author sees of the draw an act that waits on its author's `apply` holds
/// what it sees of the draw of an id that names no gated act, in every position.
///
/// Scenario: `gated-1`, ana's send to bo as `agent/ana`, waits on her own `apply`, as a plan does,
/// and holds 4 on `money`; it waits, has passed at 1, has ended at 1, refused, and has ended,
/// expired at 1. In each, ana reads its budget on `money` as `agent/ana`; and bo as `agent/bo`,
/// the space's owner as `agent/owner`, ana as `agent/x` and dd as `agent/ana` read it and that of
/// `gated-9`, which names nothing (§1.5; §5; §8.3).
///
/// Expected behavior:
/// - ana sees the draw while it waits and once it ended, and nothing once it passed;
/// - each other reader's read of its draw equals its read of that of `gated-9`, which is nothing.
#[test]
fn the_draw_of_an_act_that_waits_on_apply_is_seen_by_its_author_alone() {
    let applied = Waiting {
        waits: Waits::Apply,
        ..waiting()
    };

    for gated in each(applied) {
        let seen = match gated {
            Gated::Passed(_) => Seen::Nothing,
            Gated::Waiting(_) | Gated::Ended(_) => Seen::Budget(held()),
        };
        let world = attended(gated);
        assert_eq!(read(&world, ("ana", "ana"), money("gated-1")), Ok(seen));
        for reader in OTHERS {
            let none = read(&world, reader, money("gated-9"));
            assert_eq!(read(&world, reader, money("gated-1")), none, "{reader:?}");
            assert_eq!(none, Ok(Seen::Nothing));
        }
    }
}

/// A witness the gate names stops at an act that waits on its approval, its sight not built, and
/// a party the gate does not name sees of it what it sees of an id that names no gated act, in
/// every position.
///
/// Scenario: the charter gates a send on cy's approval; ana sends `x` to bo as `agent/ana`, which
/// waits as `gated-act-1`; it waits, has passed, has ended, refused, and has ended, expired. In
/// each, cy reads it as `agent/cy`; and bo as `agent/bo`, the space's owner as `agent/owner`, who
/// stands in only where the gate names nobody, ana as `agent/x` and dd as `agent/ana` each read
/// it and `gated-act-9` (§5, §6.1, §6.3).
///
/// Expected behavior:
/// - cy's read stops as not built, as one whose record would let it pass;
/// - each other reader's read of it equals its read of `gated-act-9`.
#[test]
fn a_named_witness_stops_and_a_party_the_gate_does_not_name_sees_nothing() {
    let mut world = space();
    world.charter = vec![gating(&["cy"])];
    world.must("ana", Some(seat("agent", "ana")), sent());

    for (_, at) in positions(&world, FIRST) {
        assert_eq!(sight(&at, ("cy", "cy"), FIRST), Err(WITNESS));
        for reader in OTHERS {
            unseen(&at, reader, FIRST);
        }
    }
}

/// Where the gate names no witness, the space's owner stands in, and stops at the act, its sight
/// not built; every other party sees of it what it sees of an id that names no gated act.
///
/// Scenario: the charter gates a send on an approval that names nobody; ana sends `x` to bo as
/// `agent/ana`, which waits as `gated-act-1`; it waits, has passed, has ended, refused, and has
/// ended, expired. In each, the space's owner reads it as `agent/owner`; and bo as `agent/bo`, cy
/// as `agent/cy`, ana as `agent/x` and dd as `agent/ana` each read it and `gated-act-9` (§5; §6.1:
/// the owner stands in; §6.3: never the act's author's principal).
///
/// Expected behavior:
/// - the owner's read stops as not built, as one whose record would let it pass;
/// - each other reader's read of it equals its read of `gated-act-9`.
#[test]
fn where_the_gate_names_nobody_the_owner_stops_and_another_party_sees_nothing() {
    let mut world = space();
    world.charter = vec![gating(&[])];
    world.must("ana", Some(seat("agent", "ana")), sent());

    for (_, at) in positions(&world, FIRST) {
        assert_eq!(sight(&at, ("owner", "owner"), FIRST), Err(WITNESS));
        for reader in NOT_OWNER {
            unseen(&at, reader, FIRST);
        }
    }
}

/// What `who`, reading as the agent's seat at `point`, is asked of `world` by its read of `of`, by
/// kind, round by round.
fn asked(world: &World, (who, point): (&str, &str), of: Thing) -> Vec<String> {
    kinds(&world.read_rounds(who, &seat("agent", point), of).1)
}

/// A reader that may not let a gated act pass is asked, round by round, the same kinds of
/// question by its read of the act, and by its read of the draw the act holds, as by the same
/// read of an id that names no gated act, in every position.
///
/// Scenario: in three spaces, ana makes as `agent/ana` a plan of `x` to `agent/bo` and
/// `agent/cy`; a send of `x` to bo that the charter gates on cy's approval; and one it gates on an
/// approval that names nobody. Each act waits, has passed, has ended, refused, and has ended,
/// expired. In each, every reader above but the act's witness reads it and `gated-act-9`, and
/// reads the draw on `money` of each (§5; §8.1, whose before what: a reader that may not see a
/// fact is answered as for one that does not exist).
///
/// Expected behavior:
/// - each reader's read of the act asks, round by round, the kinds its read of `gated-act-9`
///   asks, and so does its read of the act's draw against that of `gated-act-9`.
#[test]
fn a_reader_that_may_not_let_a_gated_act_pass_is_asked_what_it_is_asked_of_no_gated_act() {
    let spaces = [
        (Vec::new(), plan(), OTHERS),
        (vec![gating(&["cy"])], sent(), OTHERS),
        (vec![gating(&[])], sent(), NOT_OWNER),
    ];

    for (charter, made, readers) in spaces {
        let mut world = space();
        world.charter = charter;
        world.must("ana", Some(seat("agent", "ana")), made);
        for (_, at) in positions(&world, FIRST) {
            for reader in readers {
                for of in [act, money] {
                    assert_eq!(
                        asked(&at, reader, of(FIRST)),
                        asked(&at, reader, of(NONE)),
                        "{reader:?} reading {:?}",
                        of(FIRST)
                    );
                }
            }
        }
    }
}

/// Every reader but its author stops at an act that waits on a judged clause, and at the draw it
/// holds, its sight not built: the holders of its judging role see it, which nothing builds.
///
/// Scenario: `gated-1`, ana's send to bo as `agent/ana`, waits on the judged clause `checked`, and
/// holds 4 on `money`; it waits, has passed at 1, has ended at 1, refused, and has ended, expired
/// at 1. In each, ana reads it as `agent/ana`; and bo as `agent/bo`, the space's owner as
/// `agent/owner`, ana as `agent/x` and dd as `agent/ana` each read it and its draw (§5: for a
/// judged clause, the holders of its judging role; §6.4).
///
/// Expected behavior:
/// - ana sees the act whole, in its position;
/// - each other reader's read of it, and of its draw, stops as not built.
#[test]
fn every_reader_but_its_author_stops_at_an_act_that_waits_on_a_judged_clause() {
    let judged = Waiting {
        waits: Waits::Judged(name("checked")),
        ..waiting()
    };

    for gated in each(judged) {
        let world = attended(gated.clone());
        assert_eq!(
            read(&world, ("ana", "ana"), act("gated-1")),
            Ok(Seen::Gated(gated))
        );
        for reader in OTHERS {
            assert_eq!(
                read(&world, reader, act("gated-1")),
                Err(JUDGED),
                "{reader:?}"
            );
            assert_eq!(
                read(&world, reader, money("gated-1")),
                Err(JUDGED),
                "{reader:?}"
            );
        }
    }
}
