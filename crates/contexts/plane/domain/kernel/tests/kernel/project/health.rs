// SPDX-License-Identifier: Apache-2.0
//! What the operator, the owner of the installation, is shown of its space's health (§8.2, §8.3,
//! §8.4, §12): the task that has waited longest, the tasks set aside, the live registrations'
//! doors that read `unreached`, by their registrations, and the earliest time what waits for the
//! courier fell due; a reader that is not the owner sees nothing; no message, no door's address.

use munus_kernel::project::health::{EVER, Health, HealthProject, HealthRead, Listed};
use munus_kernel::project::owner::NOT_THE_OWNER;
use munus_kernel::project::{Seen, unseen};
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::envelope::End;
use munus_kernel::shape::hand::{Carries, Hands, Queued};
use munus_kernel::shape::ledger::{
    Bookmark, Digest, Fact, Generation, Id, Name, Revision, Space, Time,
};
use munus_kernel::shape::parties::{Attributes, Credential};
use munus_kernel::shape::rules::Scope;
use munus_kernel::shape::seats::{Door, Ended, Ending, Hold};
use munus_kernel::shape::task::Task;

use super::{opened, reading};
use crate::talk::{converse, kinds, name, principal, registration, scope, seat};

/// The text planted where the operator must never see it: a message's content and a door's
/// address.
const MARK: &str = "planted-7f3a";

/// `task-1` as ana's send opened it, renamed `id`, opened at `started`, set aside at `aside` where
/// given, of the scope `scope`, its deadline `deadline`.
fn task(id: &str, started: u64, aside: Option<u64>, scope: Scope, deadline: u64) -> Task {
    let mut task = opened().task;
    if let Task::Waiting(waiting) = &mut task {
        waiting.id = Id(id.to_owned());
        waiting.envelope.scope = scope;
        waiting.envelope.lifetime.started = Time(started);
        waiting.envelope.lifetime.ends = vec![End::Deadline(Time(deadline))];
        waiting.aside = aside.map(Time);
    }
    task
}

/// The open tasks of `world` become `open`, each shown by no turn.
fn holding(world: &mut Answers, open: Vec<Task>) {
    for each in &open {
        let id = munus_kernel::saying::task::id(each).clone();
        world.put::<kind::Shown>(id, Vec::new());
    }
    world.put::<kind::Due>(EVER, open.into_iter().map(Fact::Task).collect());
}

/// The doors of `world` become those of the registrations `doors`, each with the hands `hands`
/// and a live registration of the seat of its own name, reached at an address that holds [`MARK`].
fn doors(world: &mut Answers, doors: &[&str], hands: impl Fn(&str) -> Hands) {
    let hands_of = doors
        .iter()
        .map(|door| (Id((*door).to_owned()), hands(door)))
        .collect();
    world.put::<kind::Doors>((), hands_of);
    for door in doors {
        let at = seat("agent", door);
        let mut live = registration("ana", &at, 2);
        live.id = Id((*door).to_owned());
        world.put::<kind::Hold>(Id((*door).to_owned()), Some(Hold::Live(live)));
        world.put::<kind::Door>(
            Id((*door).to_owned()),
            Some(Door {
                registration: Id((*door).to_owned()),
                address: Name(format!("https://{MARK}.example/{door}")),
                carries: Carries::Bell,
                wait: Time(30),
                at_once: 1,
            }),
        );
    }
}

/// The hands of a door that reads `unreached`.
fn unreached(_: &str) -> Hands {
    Hands {
        unreached: true,
        ..Hands::default()
    }
}

/// The hands of a door with room for another, `task-1` queued for it since `since`.
fn queued_since(since: u64) -> Hands {
    Hands {
        queue: vec![Queued {
            task: Id("task-1".to_owned()),
            key: seat("agent", "door-a"),
            made: Bookmark {
                generation: Generation(1),
                revision: Revision(1),
            },
            effect: 0,
            since: Time(since),
        }],
        ..Hands::default()
    }
}

/// The ids of the doors `shown`, in the order shown.
fn ids(shown: &Listed<(Id, Option<munus_kernel::shape::seats::Seat>)>) -> Vec<&str> {
    (shown.shown.iter()).map(|(id, _)| id.0.as_str()).collect()
}

/// The id of the task `shown` shows.
fn task_id(shown: &Seen) -> Option<&str> {
    if let Seen::Task { task, .. } = shown {
        Some(munus_kernel::saying::task::id(task).0.as_str())
    } else {
        None
    }
}

/// A space in which `task-0`, opened at 7, and `task-1`, opened at 0, wait unattended; `late`,
/// opened at 0 and due at 0, waits set aside, as `aside-b` and `aside-a`, opened at 3, and
/// `aside-c`, opened at 1, do; `task-2`, opened at 0, waits in another space; and of the doors of
/// `door-a` to `door-d`, all but `door-b` read `unreached`. `message-1`'s content and each door's
/// address are [`MARK`].
fn world() -> Answers {
    let mut world = reading();
    world.put::<kind::Principal>(
        Credential("owner".to_owned()),
        (principal("owner"), Attributes::new()),
    );
    let elsewhere = Scope::Space(Space(name("elsewhere")));
    holding(
        &mut world,
        vec![
            task("task-0", 7, None, scope(), 100),
            task("task-1", 0, None, scope(), 100),
            task("late", 0, Some(0), scope(), 0),
            task("aside-b", 3, Some(5), scope(), 100),
            task("aside-a", 3, Some(5), scope(), 100),
            task("aside-c", 1, Some(5), scope(), 100),
            task("task-2", 0, None, elsewhere, 0),
        ],
    );
    doors(
        &mut world,
        &["door-a", "door-b", "door-c", "door-d"],
        |door| Hands {
            unreached: door != "door-b",
            ..Hands::default()
        },
    );
    if let Some(Some(mut message)) = world
        .get::<kind::Message>(&Id("message-1".to_owned()))
        .cloned()
    {
        message.content = Digest(MARK.to_owned());
        world.put::<kind::Message>(Id("message-1".to_owned()), Some(message));
    }
    world
}

/// A read of the space's health by `who`, showing `shown` of each list.
fn health(who: &str, shown: usize) -> HealthRead {
    HealthRead {
        credential: Credential(who.to_owned()),
        space: crate::talk::space(),
        shown,
    }
}

/// What a read of the owner shows of the task `id` of [`world`].
fn seen(id: &str, world: &Answers, position: Position) -> Seen {
    let found = world
        .get::<kind::Due>(&EVER)
        .into_iter()
        .flatten()
        .filter_map(munus_kernel::saying::task::of)
        .find(|found| munus_kernel::saying::task::id(found).0 == id)
        .cloned();
    Seen::Task {
        task: found.unwrap_or_else(|| panic!("no task `{id}`")),
        position,
        unattended: true,
        showings: 0,
    }
}

/// The owner is shown the task that has waited longest, the tasks set aside and the unreached
/// doors, each list in its order and cut at its length, and when what waits for the courier fell
/// due, in two rounds.
///
/// Scenario: the space's owner reads its health, two of each list, at time 0, in the world of
/// [`world`] (§8.2: what falls due; §8.4, rule 8: a door's status; §12: the operator is the owner).
///
/// Expected behavior:
/// - the rounds are, by kind, the owner's check; the read of every open task and the doors; then
///   the turns that showed each task it shows and the holds of every door that reads `unreached`;
/// - the task that has waited longest is `task-1`, opened at 0, not `task-0`, opened later, nor
///   `task-2`, of another space, nor any set aside;
/// - the tasks set aside are `late`, opened at 0, and `aside-c`, at 1, by when each was opened,
///   with two more, `aside-a` and `aside-b`, opened together at 3 and ordered by id;
/// - the doors are `door-a` and `door-c`, by their registrations, each with the seat it is a
///   registration of, with one more, `door-d`; `door-b` answers;
/// - what waits for the courier fell due at 0.
#[test]
fn the_owner_is_shown_the_longest_wait_the_tasks_set_aside_and_the_unreached_doors() {
    let world = world();

    let (shown, rounds) = converse::<HealthProject>(&health("owner", 2), &world);

    assert_eq!(
        kinds(&rounds),
        [
            "Principal Owner",
            "Due Doors",
            "Shown Shown Shown Hold Hold Hold"
        ]
    );
    assert_eq!(
        shown,
        Ok(Health {
            waiting: Some(seen("task-1", &world, Position::Waiting)),
            unreached: Listed {
                shown: ["door-a", "door-c"]
                    .map(|door| (Id(door.to_owned()), Some(seat("agent", door))))
                    .to_vec(),
                more: 1,
            },
            oldest_due: Some(Time(0)),
            set_aside: Listed {
                shown: vec![
                    seen("late", &world, Position::SetAside),
                    seen("aside-c", &world, Position::SetAside),
                ],
                more: 2,
            },
        })
    );
}

/// The tasks set aside past those shown are ordered by id where they were opened together.
///
/// Scenario: the space's owner reads its health, four of each list, in the world of [`world`].
///
/// Expected behavior:
/// - the tasks set aside are `late`, `aside-c`, `aside-a` and `aside-b`, with none more;
/// - the doors are `door-a`, `door-c` and `door-d`, with none more.
#[test]
fn tasks_opened_together_are_shown_by_id_and_a_short_list_has_none_more() {
    let world = world();

    let shown = converse::<HealthProject>(&health("owner", 4), &world)
        .0
        .unwrap();

    let aside: Vec<&str> = (shown.set_aside.shown.iter()).filter_map(task_id).collect();
    assert_eq!(
        (aside, shown.set_aside.more),
        (vec!["late", "aside-c", "aside-a", "aside-b"], 0)
    );
    assert_eq!(
        (ids(&shown.unreached), shown.unreached.more),
        (vec!["door-a", "door-c", "door-d"], 0)
    );
}

/// A principal that is not the space's owner is shown nothing of its health.
///
/// Scenario: ana, who attends a seat of the space and is not its owner, reads its health (§8.3,
/// §12).
///
/// Expected behavior:
/// - it stops as a reader as the owner that is not the scope's owner, after one round that asks
///   the owner's check alone, and nothing the space holds;
/// - that stop is one the projection answers as nothing.
#[test]
fn a_principal_that_is_not_the_owner_is_shown_nothing_of_the_space_s_health() {
    let (shown, rounds) = converse::<HealthProject>(&health("ana", 10), &world());

    assert_eq!(shown, Err(NotBuilt(NOT_THE_OWNER)));
    assert_eq!(kinds(&rounds), ["Principal Owner"]);
    assert!(unseen(NOT_THE_OWNER));
}

/// What a message says and where a door is reached are never among what the operator is shown.
///
/// Scenario: the space's owner reads its health in the world of [`world`], whose `message-1`, the
/// message of every task in it, says [`MARK`], and each of whose doors is reached at an address
/// that holds it (§8.3; §12: the audit seam receives entries with their content left out).
///
/// Expected behavior:
/// - nothing it is shown, written out whole, holds the planted text.
#[test]
fn a_message_s_content_and_a_door_s_address_are_never_shown() {
    let shown = converse::<HealthProject>(&health("owner", 10), &world()).0;

    let written = format!("{shown:?}");
    assert!(shown.is_ok(), "{written}");
    assert!(!written.contains(MARK), "{written}");
}

/// A space where nothing waits and nothing has fallen due shows no task, no door and no time.
///
/// Scenario: the space's owner reads its health where no task is open and no door is registered.
///
/// Expected behavior:
/// - it is shown no waiting task, no task set aside, no door and no time anything fell due at.
#[test]
fn a_quiet_space_shows_nothing_waiting_and_nothing_due() {
    let mut world = world();
    holding(&mut world, Vec::new());
    world.put::<kind::Doors>((), Vec::new());

    let shown = converse::<HealthProject>(&health("owner", 10), &world).0;

    assert_eq!(
        shown,
        Ok(Health {
            waiting: None,
            unreached: Listed {
                shown: Vec::new(),
                more: 0,
            },
            oldest_due: None,
            set_aside: Listed {
                shown: Vec::new(),
                more: 0,
            },
        })
    );
}

/// A door whose registration has ended is attended by no one, and is neither shown nor counted.
///
/// Scenario: in the world of [`world`], `door-c`'s registration was released at 20, after its
/// door came to read `unreached`; the owner reads its health, one door and then ten (§3.2: a hold
/// ends by its holder's `release`; §8.4, rule 8).
///
/// Expected behavior:
/// - one door shown is `door-a`, with one more, `door-d`, and not two;
/// - ten shown are `door-a` and `door-d`, the live registrations' doors, with none more.
#[test]
fn a_registration_that_has_ended_is_neither_shown_nor_counted_and_a_live_one_beside_it_is() {
    let mut world = world();
    let live = registration("ana", &seat("agent", "door-c"), 2);
    world.put::<kind::Hold>(
        Id("door-c".to_owned()),
        Some(Hold::Ended(Ended {
            id: Id("door-c".to_owned()),
            holder: live.holder,
            region: live.region,
            units: live.units,
            generation: live.generation,
            ended: Time(20),
            ending: Ending::Release,
        })),
    );

    let one = converse::<HealthProject>(&health("owner", 1), &world)
        .0
        .unwrap();
    let ten = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(
        (ids(&one.unreached), one.unreached.more),
        (vec!["door-a"], 1)
    );
    assert_eq!(
        (ids(&ten.unreached), ten.unreached.more),
        (vec!["door-a", "door-d"], 0)
    );
}

/// The doors are ordered by their registrations' ids as text, whatever order they are read in.
///
/// Scenario: the doors of `hold-9` and `hold-10`, both `unreached`, are read in that order, which
/// is the order of the numbers they end in and not of their ids as text; the owner reads its
/// health.
///
/// Expected behavior:
/// - the doors shown are `hold-10`, then `hold-9`.
#[test]
fn the_doors_are_ordered_by_their_registrations_ids_as_text() {
    let mut world = world();
    doors(&mut world, &["hold-9", "hold-10"], unreached);

    let shown = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(ids(&shown.unreached), ["hold-10", "hold-9"]);
}

/// The tasks of another space are none of this space's health, even where they waited longest.
///
/// Scenario: `other`, of another space, was opened at 0, set aside, as `other-aside` was, and due
/// at 0; `task-1` and `aside` of the space were opened later, each due at 100; the owner reads
/// the space's health at 0.
///
/// Expected behavior:
/// - the task that has waited longest is `task-1`;
/// - the one task set aside is `aside`;
/// - nothing has fallen due.
#[test]
fn a_task_of_another_space_opened_first_is_not_shown() {
    let mut world = world();
    let elsewhere = || Scope::Space(Space(name("elsewhere")));
    holding(
        &mut world,
        vec![
            task("other", 0, None, elsewhere(), 0),
            task("other-aside", 0, Some(0), elsewhere(), 0),
            task("task-1", 5, None, scope(), 100),
            task("aside", 5, Some(6), scope(), 100),
        ],
    );
    world.put::<kind::Doors>((), Vec::new());

    let shown = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(shown.waiting.as_ref().and_then(task_id), Some("task-1"));
    let aside: Vec<&str> = (shown.set_aside.shown.iter()).filter_map(task_id).collect();
    assert_eq!(aside, ["aside"]);
    assert_eq!(shown.oldest_due, None);
}

/// A task its seat has taken on is attended, and the longest wait shown is the oldest task no one
/// has.
///
/// Scenario: `task-1`, the oldest task waiting, was taken on at 0 and returned to its seat;
/// `task-0`, opened at 7, was never taken on; the owner reads the space's health (§4.2).
///
/// Expected behavior:
/// - the task that has waited longest is `task-0`.
#[test]
fn a_task_already_taken_on_is_not_the_longest_wait() {
    let mut world = world();
    let mut taken = task("task-1", 0, None, scope(), 100);
    if let Task::Waiting(waiting) = &mut taken {
        waiting.taken_on = Some(Time(0));
    }
    holding(
        &mut world,
        vec![task("task-0", 7, None, scope(), 100), taken],
    );

    let shown = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(shown.waiting.as_ref().and_then(task_id), Some("task-0"));
}

/// What falls due after the read has not fallen due yet, and is not the oldest due.
///
/// Scenario: the one task of the space is due at 100; the one door, `door-a`, has a task queued
/// for it since 50, and room for it; the owner reads the space's health at 0 (§8.2).
///
/// Expected behavior:
/// - nothing has fallen due.
#[test]
fn what_falls_due_after_the_read_is_not_shown_as_due() {
    let mut world = world();
    holding(&mut world, vec![task("task-1", 0, None, scope(), 100)]);
    doors(&mut world, &["door-a"], |_| queued_since(50));

    let shown = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(shown.oldest_due, None);
}

/// Where no task has fallen due, a door's queue is what fell due earliest.
///
/// Scenario: the one task of the space is due at 100; the one door, `door-a`, has a task queued
/// for it since 0, and room for it; the owner reads the space's health at 0 (§8.2, step 10).
///
/// Expected behavior:
/// - what waits for the courier fell due at 0, when the door's queue did.
#[test]
fn where_no_task_has_fallen_due_a_door_s_queue_is_the_oldest_due() {
    let mut world = world();
    holding(&mut world, vec![task("task-1", 0, None, scope(), 100)]);
    doors(&mut world, &["door-a"], |_| queued_since(0));

    let shown = converse::<HealthProject>(&health("owner", 10), &world)
        .0
        .unwrap();

    assert_eq!(shown.oldest_due, Some(Time(0)));
}
