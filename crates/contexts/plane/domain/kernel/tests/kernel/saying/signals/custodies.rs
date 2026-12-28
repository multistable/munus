// SPDX-License-Identifier: Apache-2.0
//! Each custody a task has had, and which of them a pull of it is under (§4.5, §4.6): a turn that
//! pulls a task again under another custody keeps both pulls and is one showing of it, a send under
//! it finds the one task, and a pull made before the task was last offered again counts for nothing
//! since.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::custody::had::{self, Pull as Pulled, Seen};
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::task;
use munus_kernel::saying::turn::{self, Pull};
use munus_kernel::shape::ledger::{Id, Revision, Time};
use munus_kernel::shape::parties::Credential;
use munus_kernel::shape::task::Changed;
use munus_kernel::shape::turn::{Fetched, Turn};

use crate::saying::acts::{one, send, sent};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// Bo takes `task-1` at `at`.
fn takes(world: &mut World, at: u64) {
    world.now = Time(at);
    let take = Stated::Take(Taking::Task(one()));
    world.must("bo", Some(seat("agent", "bo")), take);
}

/// Bo gives `task-1` back at `at`.
fn releases(world: &mut World, at: u64) {
    world.now = Time(at);
    let release = Stated::Release(Releasing::Task(one()));
    world.must("bo", Some(seat("agent", "bo")), release);
}

/// Bo pulls `task-1` in the turn `u` at `at`: the revision the pull saw.
fn pulls(world: &mut World, at: u64) -> Revision {
    world.now = Time(at);
    let saw = world.head().revision;
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: seat("agent", "bo"),
        at: seat("agent", "bo"),
        turn: name("u"),
        fetch: vec![one()],
    };
    let heard = world.signal::<Fetch>(&pull).unwrap();
    assert!(heard.kept.is_ok(), "{heard:?}");
    saw
}

/// The turns the space holds, bo's one.
fn turns(world: &World) -> Vec<Turn> {
    world.state.turns.values().cloned().collect()
}

/// A space where bo took `task-1` at 1, pulled it in `u` at 2, gave it back at 3, took it again at
/// 5 and pulled it in `u` twice more, at 6 and 7; and the revisions the first two pulls saw.
fn twice() -> (World, [Revision; 2]) {
    let mut world = sent(&seat("agent", "bo"));
    takes(&mut world, 1);
    let first = pulls(&mut world, 2);
    releases(&mut world, 3);
    takes(&mut world, 5);
    let second = pulls(&mut world, 6);
    pulls(&mut world, 7);
    (world, [first, second])
}

/// A turn that pulls a task again under another custody keeps that pull too, and not one more under
/// the same custody; the turn names the task once, and a send under it that names no parent has
/// that task as its parent.
///
/// Scenario: bo takes `task-1`, pulls it in the turn `u`, gives it back, takes it again, and pulls
/// it in `u` twice more (§4.6); then he sends ana `x` under `u`, naming no parent (§10).
///
/// Expected behavior:
/// - `u` keeps two pulls of `task-1`, at the revisions its first and its second pull saw;
/// - `u` fetched one task, and the task the send opens is under it.
#[test]
fn a_turn_keeps_a_pull_under_each_custody_and_fetched_the_one_task() {
    let (mut world, saw) = twice();

    let mut asking = send(&seat("agent", "ana"), Vec::new());
    asking.turn = Some(Said::Turn(name("u")));
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(asking));

    let kept = turns(&world);
    let of = |revision| Fetched {
        task: one(),
        revision,
    };
    assert_eq!(turn::fetched(&kept[0]), saw.map(of));
    assert_eq!(turn::tasks(turn::fetched(&kept[0])), [&one()]);
    let opened = world.task(&Id("task-2".to_owned())).unwrap();
    assert_eq!(task::envelope(opened).source.parent, Some(one()));
}

/// Each custody reads shown at the first pull that saw the task under it: the later of when the
/// pull's turn opened and when the entry it saw was made.
///
/// Scenario: the space of the test before, where the turn `u` opened at 2: its first pull saw the
/// entry made at 1, bo's first take, and its second the entry made at 5, his second (§4.5, §13).
///
/// Expected behavior:
/// - the first custody was taken at 1, shown at 2 and released at 3; the second was taken at 5 and
///   shown at 5, and lasts;
/// - the first pull does not settle what was shown, and the second does.
#[test]
fn each_custody_reads_shown_at_the_first_pull_under_it() {
    let (world, saw) = twice();
    let found = world.task(&one()).unwrap();

    let pulled = had::pulls(found, &turns(&world));
    let made = [1, 5].map(|at| Seen {
        made: Time(at),
        later: 0,
    });
    let seen: Vec<(Pulled, Seen)> = pulled.iter().copied().zip(made).collect();
    let kept = had::custodies(found, &had::shown(found, &seen));

    let of = |revision| Pulled {
        opened: Time(2),
        revision,
    };
    assert_eq!(pulled, saw.map(of));
    assert_eq!(made.map(|seen| had::settled(found, seen)), [false, true]);
    let read: Vec<_> = (kept.iter())
        .map(|kept| (kept.handed, kept.taken, kept.shown, kept.ended))
        .collect();
    let at = |at| Some(Time(at));
    assert_eq!(
        read,
        [
            (None, at(1), at(2), Some((Changed::Released, Time(3)))),
            (None, at(5), at(5), None),
        ]
    );
}

/// Where a task was taken more than once in one second, an entry made in it is placed by how many
/// takes of the task the ledger holds after it.
///
/// Scenario: bo takes `task-1` at 4, gives it back and takes it again, all in one second; a pull
/// that saw an entry of that second with one take after it, and one with none (§4.5). What varies
/// is the takes after.
///
/// Expected behavior:
/// - the second at 4 is shared, and the one at 5 is not;
/// - with one take after it the first custody reads shown, and with none the second.
#[test]
fn an_entry_of_a_second_with_two_takes_is_placed_by_the_takes_after_it() {
    let mut world = sent(&seat("agent", "bo"));
    takes(&mut world, 4);
    releases(&mut world, 4);
    takes(&mut world, 4);
    let found = world.task(&one()).unwrap();

    let shown = |later| {
        let pull = Pulled {
            opened: Time(4),
            revision: Revision(9),
        };
        let seen = Seen {
            made: Time(4),
            later,
        };
        had::shown(found, &[(pull, seen)])
    };

    assert_eq!([4, 5].map(|at| had::shared(found, Time(at))), [true, false]);
    assert_eq!(shown(1), [Some(Time(4)), None]);
    assert_eq!(shown(0), [None, Some(Time(4))]);
}

/// A turn is a showing of a task by its first pull of it since the task was last offered again, and
/// one that pulled it only before that place is none.
///
/// Scenario: the turn `u`, which pulled `task-1` twice, read since four places: never offered again,
/// just before its second pull, at that pull, and past both (§4.5). What varies is the place.
///
/// Expected behavior:
/// - the showing is made at the first pull, then at the second, and in the last two there is none.
#[test]
fn a_turn_is_a_showing_by_its_first_pull_since_the_task_was_offered_again() {
    let (world, [first, second]) = twice();
    let kept = turns(&world).remove(0);
    let before = Revision(second.0 - 1);
    let past = Revision(second.0 + 1);

    let made = [None, Some(before), Some(second), Some(past)]
        .map(|place| turn::since(kept.clone(), &one(), place).map(|(revision, _)| revision));

    assert_eq!(made, [Some(first), Some(second), None, None]);
}
