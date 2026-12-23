// SPDX-License-Identifier: Apache-2.0
//! What the operator, the owner of the installation, is shown of its space's health (§8.2, §8.3,
//! §8.4, §12): the task that has waited longest, the tasks set aside, the doors that read
//! `unreached`, by their registrations, and the earliest time what waits for the courier fell due;
//! a reader that is not the owner sees nothing; no message, no door's address.

use munus_kernel::project::health::{EVER, Health, HealthProject, HealthRead, Listed};
use munus_kernel::project::owner::NOT_THE_OWNER;
use munus_kernel::project::{Seen, unseen};
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::envelope::End;
use munus_kernel::shape::hand::{Carries, Hands};
use munus_kernel::shape::ledger::{Digest, Fact, Id, Name, Space, Time};
use munus_kernel::shape::parties::{Attributes, Credential};
use munus_kernel::shape::rules::Scope;
use munus_kernel::shape::seats::{Door, Hold};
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
    let open = [
        task("task-0", 7, None, scope(), 100),
        task("task-1", 0, None, scope(), 100),
        task("late", 0, Some(0), scope(), 0),
        task("aside-b", 3, Some(5), scope(), 100),
        task("aside-a", 3, Some(5), scope(), 100),
        task("aside-c", 1, Some(5), scope(), 100),
        task("task-2", 0, None, elsewhere, 0),
    ];
    for each in &open {
        let id = munus_kernel::saying::task::id(each).clone();
        world.put::<kind::Shown>(id, Vec::new());
    }
    let due: Vec<Fact> = (open.iter())
        .filter(|each| munus_kernel::ledger::keys::due(each) == Some(Time(0)))
        .map(|each| Fact::Task(each.clone()))
        .collect();
    world.put::<kind::Due>(EVER, open.into_iter().map(Fact::Task).collect());
    world.put::<kind::Due>(Time(0), due);
    let doors = ["door-a", "door-b", "door-c", "door-d"];
    let hands_of = doors.map(|door| {
        (
            Id(door.to_owned()),
            Hands {
                unreached: door != "door-b",
                ..Hands::default()
            },
        )
    });
    world.put::<kind::Doors>((), hands_of.to_vec());
    for door in doors {
        let at = seat("agent", door);
        let mut live = registration("ana", &at, 2);
        live.id = Id(door.to_owned());
        world.put::<kind::Hold>(Id(door.to_owned()), Some(Hold::Live(live)));
        world.put::<kind::Door>(
            Id(door.to_owned()),
            Some(Door {
                registration: Id(door.to_owned()),
                address: Name(format!("https://{MARK}.example/{door}")),
                carries: Carries::Bell,
                wait: Time(30),
                at_once: 1,
            }),
        );
    }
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
/// - the rounds are, by kind, the owner's check; both reads by due time and the doors; then the
///   turns that showed each task it shows and the holds of the doors it shows;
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
            "Due Due Doors",
            "Shown Shown Shown Hold Hold"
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

    let aside: Vec<&str> = (shown.set_aside.shown.iter())
        .filter_map(|each| {
            if let Seen::Task { task, .. } = each {
                Some(munus_kernel::saying::task::id(task).0.as_str())
            } else {
                None
            }
        })
        .collect();
    let doors: Vec<&str> = (shown.unreached.shown.iter())
        .map(|(id, _)| id.0.as_str())
        .collect();
    assert_eq!(
        (aside, shown.set_aside.more),
        (vec!["late", "aside-c", "aside-a", "aside-b"], 0)
    );
    assert_eq!(
        (doors, shown.unreached.more),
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
    world.put::<kind::Due>(EVER, Vec::new());
    world.put::<kind::Due>(Time(0), Vec::new());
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
