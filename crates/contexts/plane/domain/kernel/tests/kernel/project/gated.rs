// SPDX-License-Identifier: Apache-2.0
//! Who sees a gated act and the draw it holds (§5, §8.3; §8.1, whose before what): its author, as
//! the seat it acted as, sees it whole; one whose record would let it pass stops, its sight not
//! built; and any other reader sees of it, in every position, what it sees of an id that names no
//! gated act, so that it cannot tell that one exists.

use munus_kernel::acts::{Stated, Taking};
use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::saying::send::{Addressed, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::{Ending, Gated, Waiting, Waits};
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Fact, Id, Meter, Time};
use munus_kernel::shape::parties::{Attributes, Chain, Credential};
use munus_kernel::time::gated::{ended, passed};

use crate::saying::acts::send;
use crate::saying::world::World;
use crate::send::selection::seats;
use crate::talk::{converse, name, principal, registration, seat};
use crate::time::seen::{held, world as holding};
use crate::time::waits::{gating, waiting};

/// Who reads, as the principal and the point of the agent's seat it reads as: bo, an address of
/// the acts below; the space's owner; and ana, their author, as another seat she attends.
const OTHERS: [(&str, &str); 3] = [("bo", "bo"), ("owner", "owner"), ("ana", "x")];

/// The id of the first gated act a space makes.
const FIRST: &str = "gated act-1";

/// An id that names no gated act.
const NONE: &str = "gated act-9";

/// The stop of a read by one whose record would let a gated act pass.
const WITNESS: NotBuilt = NotBuilt("a read of a gated act by one whose record would let it pass");

/// A space in which ana, bo, cy and the space's owner each attend their agent's seat, and ana
/// attends `agent/x` too.
fn space() -> World {
    let mut world = World::new(&["ana", "bo", "cy", "owner"], &[]);
    let take = Take {
        seat: seat("agent", "x"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    world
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
/// state holds it there: as it waits; passed at 1; and ended, expired at 1.
fn positions(world: &World, id: &str) -> Vec<(Gated, World)> {
    let held = match world.state.facts.get(&Id(id.to_owned())) {
        Some(Fact::Gated(Gated::Waiting(found))) => found.clone(),
        other => panic!("no gated act waits as {id}: {other:?}"),
    };
    [
        Gated::Waiting(held.clone()),
        Gated::Passed(passed(held.clone(), Time(1))),
        Gated::Ended(ended(held, Time(1), Ending::Expired)),
    ]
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
/// passed, then has ended, expired. In each position ana reads it as `agent/ana`; and bo as
/// `agent/bo`, the space's owner as `agent/owner` and ana as `agent/x` each read it and `gated
/// act-9`, which names nothing (§5: until it passes, only its author and its witnesses can see a
/// gated act, and a plan waits on its author's own `apply`, which no witness's record passes;
/// §8.1, whose before what).
///
/// Expected behavior:
/// - ana, as `agent/ana`, sees the plan whole, in its position;
/// - each other reader's read of the plan equals its read of `gated act-9`, which is nothing.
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

/// `holding`'s world, where `gated-1` is `gated`, the space's owner attends `agent/owner` and ana
/// attends `agent/x` too.
fn attended(gated: Gated) -> Answers {
    let mut world = holding(gated);
    world.put::<kind::Principal>(
        Credential("owner".to_owned()),
        (principal("owner"), Attributes::new()),
    );
    for (who, point, revision) in [("owner", "owner", 4), ("ana", "x", 5)] {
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

/// What `who`, reading as the agent's seat at `point`, sees of the draw `id` holds on `money` in
/// `world`.
fn draw(world: &Answers, (who, point): (&str, &str), id: &str) -> Result<Seen, NotBuilt> {
    let reader = Reader {
        credential: Credential(who.to_owned()),
        seat: seat("agent", point),
        capacity: None,
    };
    let of = Thing::Budget(Id(id.to_owned()), Meter(name("money")));
    converse::<Project>(&Read { reader, of }, world).0
}

/// Every reader but its author sees of the draw an act that waits on its author's `apply` holds
/// what it sees of the draw of an id that names no gated act, in every position.
///
/// Scenario: `gated-1`, ana's send to bo as `agent/ana`, waits on her own `apply`, as a plan does,
/// and holds 4 on `money`; it waits, has passed at 0, and has ended, expired at 0. In each, ana
/// reads its budget on `money` as `agent/ana`; and bo as `agent/bo`, the space's owner as
/// `agent/owner` and ana as `agent/x` read it and that of `gated-9`, which names nothing (§1.5;
/// §5; §8.3).
///
/// Expected behavior:
/// - ana sees the draw while it waits and once it ended, and nothing once it passed;
/// - each other reader's read of its draw equals its read of that of `gated-9`, which is nothing.
#[test]
fn the_draw_of_an_act_that_waits_on_apply_is_seen_by_its_author_alone() {
    let act = Waiting {
        waits: Waits::Apply,
        ..waiting()
    };
    let positions = [
        (Gated::Waiting(act.clone()), Seen::Budget(held())),
        (Gated::Passed(passed(act.clone(), Time(0))), Seen::Nothing),
        (
            Gated::Ended(ended(act, Time(0), Ending::Expired)),
            Seen::Budget(held()),
        ),
    ];

    for (gated, seen) in positions {
        let world = attended(gated);
        assert_eq!(draw(&world, ("ana", "ana"), "gated-1"), Ok(seen));
        for reader in OTHERS {
            let none = draw(&world, reader, "gated-9");
            assert_eq!(draw(&world, reader, "gated-1"), none, "{reader:?}");
            assert_eq!(none, Ok(Seen::Nothing));
        }
    }
}

/// A witness the gate names stops at an act that waits on its approval, its sight not built, and
/// a party the gate does not name sees of it what it sees of an id that names no gated act, in
/// every position.
///
/// Scenario: the charter gates a send on cy's approval; ana sends `x` to bo as `agent/ana`, which
/// waits as `gated act-1`; it waits, has passed, and has ended, expired. In each, cy reads it as
/// `agent/cy`; and bo as `agent/bo`, the space's owner as `agent/owner`, who stands in only where
/// the gate names nobody, and ana as `agent/x` each read it and `gated act-9` (§5, §6.1, §6.3).
///
/// Expected behavior:
/// - cy's read stops as not built, as one whose record would let it pass;
/// - each other reader's read of it equals its read of `gated act-9`.
#[test]
fn a_named_witness_stops_and_a_party_the_gate_does_not_name_sees_nothing() {
    let mut world = space();
    world.charter = vec![gating(&["cy"])];
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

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
/// `agent/ana`, which waits as `gated act-1`; it waits, has passed, and has ended, expired. In
/// each, the space's owner reads it as `agent/owner`; and bo as `agent/bo`, cy as `agent/cy` and
/// ana as `agent/x` each read it and `gated act-9` (§5; §6.1: the owner stands in; §6.3: never
/// the act's author's principal).
///
/// Expected behavior:
/// - the owner's read stops as not built, as one whose record would let it pass;
/// - each other reader's read of it equals its read of `gated act-9`.
#[test]
fn where_the_gate_names_nobody_the_owner_stops_and_another_party_sees_nothing() {
    let mut world = space();
    world.charter = vec![gating(&[])];
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    for (_, at) in positions(&world, FIRST) {
        assert_eq!(sight(&at, ("owner", "owner"), FIRST), Err(WITNESS));
        for reader in [("bo", "bo"), ("cy", "cy"), ("ana", "x")] {
            unseen(&at, reader, FIRST);
        }
    }
}
