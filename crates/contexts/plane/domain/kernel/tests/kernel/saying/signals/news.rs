// SPDX-License-Identifier: Apache-2.0
//! A cursor for what came back (§4.6), heard through its decider: whose the seat is comes before
//! what its mark is; a mark that is none of the seat's now is refused; and one that is moves the
//! position shown at the seat forward alone.

use munus_kernel::acts::{Answering, Stated, Taking};
use munus_kernel::admit::cursor::News;
use munus_kernel::saying::turn::news::Through;
use munus_kernel::shape::ledger::{Generation, Signalled};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::turn::{Cursor, Head, Item};

use crate::saying::acts::{AGENTS, one, send, sent};
use crate::saying::world::World;
use crate::talk::seat;

/// What a cursor for what came back came to: the position it left, that it kept nothing, or the
/// code it was refused with.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Came {
    Kept(u64),
    Nothing,
    Refused(String),
}

/// A world where bo answered what ana asked him and then sent her something: her head holds the
/// message that joined, her task's ending, and a task.
fn answered() -> World {
    let mut world = sent(&seat("agent", "bo"));
    let bo = Some(seat("agent", "bo"));
    world.must("bo", bo.clone(), Stated::Take(Taking::Task(one())));
    world.must("bo", bo.clone(), Stated::Answer(Answering::Task(one())));
    world.must(
        "bo",
        bo,
        Stated::Send(send(&seat("agent", "ana"), Vec::new())),
    );
    let words: Vec<Item> = (world.state.heads[&seat("agent", "ana")].iter())
        .map(|served| served.word)
        .collect();
    assert_eq!(words, [Item::Joined, Item::Ending, Item::Task]);
    world
}

/// Has `who` report the news of `agent/ana` shown through the mark that holds `at`, a generation
/// and a position, or through a text that is no mark of hers.
fn shows(world: &mut World, who: &str, at: Option<(u64, u64)>) -> Came {
    let through = Through {
        credential: Credential(who.to_owned()),
        seat: seat("agent", "ana"),
        mark: at.map(|(generation, position)| Cursor {
            generation: Generation(generation),
            position: Head(position),
        }),
    };
    match world.signal::<News>(&through).unwrap().kept {
        Ok(Some(Signalled::News { place, .. })) => Came::Kept(place.0),
        Ok(None) => Came::Nothing,
        Ok(Some(other)) => panic!("a cursor for news kept {other:?}"),
        Err(refusal) => Came::Refused(refusal.code.0),
    }
}

/// A mark that no item of the seat's news carries is refused `malformed` and moves nothing.
///
/// Scenario: ana's head holds the message that joined her task, its ending, and a task bo sent her,
/// in the space's generation 1. She reports, in turn: no mark of hers; the second item's position
/// in another generation; the position of the task, which is work and no news; a position past her
/// head; and 0.
///
/// Expected behavior:
/// - each is refused `malformed`;
/// - no position is kept of her seat.
#[test]
fn a_mark_that_no_item_of_the_seat_s_news_carries_is_refused_and_keeps_nothing() {
    let mut world = answered();
    let generation = world.head().generation.0;

    let came: Vec<Came> = [
        None,
        Some((generation + 1, 2)),
        Some((generation, 3)),
        Some((generation, 4)),
        Some((generation, 0)),
    ]
    .map(|at| shows(&mut world, "ana", at))
    .into();

    assert_eq!(came, vec![Came::Refused("malformed".to_owned()); 5]);
    assert!(world.state.places.is_empty());
}

/// From one who does not attend the seat a cursor for its news is heard and keeps nothing, whatever
/// its mark, and is refused nothing.
///
/// Scenario: ana's head as above; cy, who attends his own seat alone, reports her news through the
/// mark of its second item, then through no mark of hers.
///
/// Expected behavior:
/// - each keeps nothing, and no position is kept of her seat.
#[test]
fn a_cursor_for_the_news_of_a_seat_its_author_does_not_attend_keeps_nothing_whatever_its_mark() {
    let mut world = answered();
    let generation = world.head().generation.0;

    let came = [Some((generation, 2)), None].map(|at| shows(&mut world, "cy", at));

    assert!(AGENTS.contains(&"cy"));
    assert_eq!(came, [Came::Nothing, Came::Nothing]);
    assert!(world.state.places.is_empty());
}

/// A mark of the seat's news moves the position shown there to just past its item, and one behind
/// that position leaves it and is answered it.
///
/// Scenario: ana's head as above; she reports her first item, her second, and her first again.
///
/// Expected behavior:
/// - the reports leave the positions 1, 2 and 2, and 2 is kept of her seat.
#[test]
fn a_mark_of_the_seat_s_news_moves_the_position_shown_there_forward_alone() {
    let mut world = answered();
    let generation = world.head().generation.0;

    let came = [1, 2, 1].map(|at| shows(&mut world, "ana", Some((generation, at))));

    assert_eq!(came, [Came::Kept(1), Came::Kept(2), Came::Kept(2)]);
    assert_eq!(world.state.places, [(seat("agent", "ana"), Head(2))].into());
}
