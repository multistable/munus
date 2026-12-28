// SPDX-License-Identifier: Apache-2.0
//! Each custody a task has had, and which of them a pull of it is under (§4.5, §4.6): a turn that
//! pulls a task again under another custody keeps both pulls and is one showing of it, a send under
//! it finds the one task, and a pull made before the task was last offered again counts for nothing
//! since.

use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::admit::pull::Fetch;
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::custody::had::{self, Pull as Pulled, Seen};
use munus_kernel::saying::parent::Said;
use munus_kernel::saying::task;
use munus_kernel::saying::turn::{self, Pull};
use munus_kernel::shape::ledger::{Digest, Id, Revision, Time};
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
    pulls_in(world, "u", "task-1", at)
}

/// Bo pulls `task` in the turn `turn` at `at`: the revision the pull saw.
fn pulls_in(world: &mut World, turn: &str, task: &str, at: u64) -> Revision {
    world.now = Time(at);
    let saw = world.head().revision;
    let pull = Pull {
        credential: Credential("bo".to_owned()),
        seat: seat("agent", "bo"),
        at: seat("agent", "bo"),
        turn: name(turn),
        fetch: vec![Id(task.to_owned())],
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
/// - `u` keeps two pulls of `task-1`, at the revisions its first and its second pull saw, made at 2
///   and at 6;
/// - `u` fetched one task, and the task the send opens is under it.
#[test]
fn a_turn_keeps_a_pull_under_each_custody_and_fetched_the_one_task() {
    let (mut world, saw) = twice();

    let mut asking = send(&seat("agent", "ana"), Vec::new());
    asking.turn = Some(Said::Turn(name("u")));
    world.must("bo", Some(seat("agent", "bo")), Stated::Send(asking));

    let kept = turns(&world);
    let of = |revision, at| Fetched {
        task: one(),
        revision,
        time: Some(Time(at)),
    };
    assert_eq!(turn::fetched(&kept[0]), [of(saw[0], 2), of(saw[1], 6)]);
    assert_eq!(turn::tasks(turn::fetched(&kept[0])), [&one()]);
    let opened = world.task(&Id("task-2".to_owned())).unwrap();
    assert_eq!(task::envelope(opened).source.parent, Some(one()));
}

/// Each custody reads shown when the first pull that saw the task under it was made, whenever that
/// pull's turn opened.
///
/// Scenario: the space of the test before, where the turn `u` opened at 2, by its first pull, which
/// saw the entry made at 1, bo's first take; its second, at 6, saw the entry made at 5, his second
/// (§4.5, §13).
///
/// Expected behavior:
/// - the first custody was taken at 1, shown at 2 and released at 3; the second was taken at 5 and
///   shown at 6, and lasts;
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

    let of = |revision, at| Pulled {
        time: Time(at),
        revision,
    };
    assert_eq!(pulled, [of(saw[0], 2), of(saw[1], 6)]);
    assert_eq!(made.map(|seen| had::settled(found, seen)), [false, true]);
    let read: Vec<_> = (kept.iter())
        .map(|kept| (kept.handed, kept.taken, kept.shown, kept.ended))
        .collect();
    let at = |at| Some(Time(at));
    assert_eq!(
        read,
        [
            (None, at(1), at(2), Some((Changed::Released, Time(3)))),
            (None, at(5), at(6), None),
        ]
    );
}

/// The first of the pulls that saw one revision is the first made, whichever turn opened first, so a
/// later pull does not move when the task was shown.
///
/// Scenario: bo takes `task-1` and `task-2` at 1; he pulls `task-2` in the turn `older` at 2 and
/// `task-1` in the turn `newer` at 20, and then `task-1` in `older` at 30, with no entry made since
/// the takes (§4.5).
///
/// Expected behavior:
/// - the custody reads shown at 20, before that last pull and after it.
#[test]
fn a_later_pull_in_a_turn_that_opened_earlier_does_not_move_when_a_task_was_shown() {
    let mut world = sent(&seat("agent", "bo"));
    let mut second = send(&seat("agent", "bo"), Vec::new());
    second.content = Digest("y".to_owned());
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(second));
    takes(&mut world, 1);
    let take = Stated::Take(Taking::Task(Id("task-2".to_owned())));
    world.must("bo", Some(seat("agent", "bo")), take);
    pulls_in(&mut world, "older", "task-2", 2);
    pulls_in(&mut world, "newer", "task-1", 20);

    let shown = |world: &World| {
        let found = world.task(&one()).unwrap();
        let (made, later) = (Time(1), 0);
        let pulled = had::pulls(found, &turns(world));
        let seen: Vec<(Pulled, Seen)> = (pulled.into_iter())
            .map(|pull| (pull, Seen { made, later }))
            .collect();
        had::shown(found, &seen)
    };
    let before = shown(&world);
    pulls_in(&mut world, "older", "task-1", 30);

    assert_eq!(
        (before, shown(&world)),
        (vec![Some(Time(20))], vec![Some(Time(20))])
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
            time: Time(4),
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

/// Where a task was taken once in a second, an entry made in it before that take is still placed by
/// the take after it: the second is shared by the custody that lasted into it and the one begun in it.
///
/// Scenario: bo takes `task-1` at 4, gives it back at 9 and takes it again at 9; a pull that saw an
/// entry made at 9 with that take after it, and one with none (§4.5). What varies is the takes after.
///
/// Expected behavior:
/// - the seconds 4 and 9, in each of which it was taken once, are shared, and the one at 5 is not;
/// - with the take after it the first custody reads shown, and with none the second.
#[test]
fn an_entry_of_a_second_with_one_take_is_placed_by_whether_the_take_is_after_it() {
    let mut world = sent(&seat("agent", "bo"));
    takes(&mut world, 4);
    releases(&mut world, 9);
    takes(&mut world, 9);
    let found = world.task(&one()).unwrap();
    let pull = Pulled {
        time: Time(9),
        revision: Revision(9),
    };

    let shown = [1, 0].map(|later| {
        let made = Time(9);
        had::shown(found, &[(pull, Seen { made, later })])
    });

    let shared = [4, 5, 9].map(|at| had::shared(found, Time(at)));
    assert_eq!(shared, [true, false, true]);
    assert_eq!(shown, [[Some(Time(9)), None], [None, Some(Time(9))]]);
}

/// A pull timed before the entry it saw is shown when that entry was made, so never before the take.
///
/// Scenario: bo takes `task-1` at 5; a pull that saw that entry has the time 2, when its turn opened,
/// as one that an earlier release kept (§4.5).
///
/// Expected behavior:
/// - the custody reads shown at 5.
#[test]
fn a_pull_timed_before_the_entry_it_saw_is_shown_when_that_entry_was_made() {
    let mut world = sent(&seat("agent", "bo"));
    takes(&mut world, 5);
    let (time, revision) = (Time(2), Revision(9));
    let seen = Seen {
        made: Time(5),
        later: 0,
    };
    let found = world.task(&one()).unwrap();
    assert_eq!(
        had::shown(found, &[(Pulled { time, revision }, seen)]),
        [Some(Time(5))]
    );
}

/// A take of a task began a custody of it, whatever its taker is called, and a take of the amendment
/// offered of it began none.
///
/// Scenario: `amend`, a principal of that name, and bo each take a task of ana's at 4; ana offers bo
/// an earlier deadline of his, and he takes that amendment (§4.4, §7).
///
/// Expected behavior:
/// - the take by `amend` began a custody of its task, and none of bo's;
/// - bo's take of his task began a custody of it, and his take of the amendment none.
#[test]
fn a_take_of_an_amendment_began_no_custody_whatever_a_taker_is_called() {
    let mut world = World::new(&["ana", "bo", "amend"], &[]);
    world.now = Time(4);
    let mut took = Vec::new();
    for (who, task) in [("amend", "task-1"), ("bo", "task-2")] {
        let mut to = send(&seat("agent", who), Vec::new());
        to.deadline = Some(Time(100));
        world.must("ana", Some(seat("agent", "ana")), Stated::Send(to));
        let take = Stated::Take(Taking::Task(Id(task.to_owned())));
        took.push(world.must(who, Some(seat("agent", who)), take));
    }
    let bos = || Id("task-2".to_owned());
    let amend = Stated::Amend(Amend {
        task: bos(),
        deadline: Time(50),
    });
    world.must("ana", Some(seat("agent", "ana")), amend);
    let taken = Stated::Take(Taking::Amendment(bos()));
    took.push(world.must("bo", Some(seat("agent", "bo")), taken));

    let began = |of: &str| {
        let found = world.task(&Id(of.to_owned())).unwrap();
        let entries = took.iter().map(|came| came.act.as_ref().unwrap());
        entries.map(|entry| had::began(found, entry)).collect()
    };
    let (first, second): (Vec<bool>, Vec<bool>) = (began("task-1"), began("task-2"));
    assert_eq!(first, [true, false, false]);
    assert_eq!(second, [false, true, false]);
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
