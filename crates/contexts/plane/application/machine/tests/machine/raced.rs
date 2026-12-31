// SPDX-License-Identifier: Apache-2.0
//! A turn's own calls at once, through the machine: an `attend` and a pull of the same turn in
//! either order, an `attend` and a cursor, and two cursors of one kind, for a task and for the
//! news. Each comes to what one of its serial orders gives, as the reference model gives it, and
//! loses no write: a step and a keep each rest on what they read beside the ledger. Each journey's
//! test names the invariants it holds, in the kit's words.

use kernel::admit::cursor::{News, Sight};
use kernel::admit::pull::Fetch;
use kernel::project::{Seen, Thing};
use kernel::saying::task::Position;
use kernel::saying::turn::news::Through;
use kernel::saying::turn::{Pull, Show};
use kernel::shape::ledger::{Generation, Id, Name, Signal, Signalled};
use kernel::shape::parties::Credential;
use kernel::shape::task::{By, Ending, Task};
use kernel::shape::turn::{Cursor, Head, Turn};
use munus_machine::{Admission, spell};
use store::Beside;

use crate::moving::Point;
use crate::showing::{id, landed, pulled, read_turn, sent};
use crate::space::{World, agent, answer, answered, attend, made, principal, send, space, take};

/// Where a task stands as `ana`, its sender, reads it: its position, and how it ended.
fn standing(world: &World, task: &str) -> (Position, Option<Ending>) {
    match world.read("ana", agent("ana"), Thing::Task(id(task))) {
        Ok(Seen::Task { task, position, .. }) => {
            let ending = match task {
                Task::Closed(closed) => Some(closed.ending),
                Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_) => None,
            };
            (position, ending)
        }
        other => panic!("the task did not read: {other:?}"),
    }
}

/// What a turn fetched, by each task's id.
fn fetched(turn: &Turn) -> Vec<String> {
    (kernel::saying::turn::fetched(turn).iter())
        .map(|fetched| fetched.task.0.clone())
        .collect()
}

/// The space where `ana` has sent two tasks to `agent/bo`, which `bo` has taken.
fn two(name: &str) -> (World, Id) {
    let (mut world, registration) = sent(name);
    landed(world.act("ana", Some(agent("ana")), send(agent("bo"), "and this?")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    (world, registration)
}

/// `bo`'s pull into `work` of the tasks `fetch`.
fn pull_of(fetch: &[&str]) -> Pull {
    Pull {
        credential: Credential("bo".to_owned()),
        seat: agent("bo"),
        at: agent("bo"),
        turn: Name("work".to_owned()),
        fetch: fetch.iter().map(|task| id(task)).collect(),
    }
}

/// `bo`'s cursor for `task`.
fn show_of(task: &str) -> Show {
    Show {
        credential: Credential("bo".to_owned()),
        task: id(task),
    }
}

/// `ana`'s cursor for what came back to `agent/ana`, through the item at `position` on its head.
fn through(position: u64) -> Through {
    Through {
        credential: Credential("ana".to_owned()),
        seat: agent("ana"),
        mark: Some(Cursor {
            generation: Generation(1),
            position: Head(position),
        }),
    }
}

/// The position shown at `agent/ana`, as the store holds it.
fn kept_position(world: &World) -> Option<Head> {
    let about = spell::shown::seat(&agent("ana"));
    let kept = answered(
        world
            .machine
            .store()
            .signal(&space(), Signal::Cursor, &about),
    )
    .unwrap();
    kept.map(|kept| spell::shown::read_place(&kept.value).unwrap().1)
}

/// A pull of a turn that lands between an `attend`'s reads of that turn and its commit moves the
/// attend, which is decided again over the turn the pull kept: as the pull first and then the
/// attend, the order the text sets, the attend completes both tasks.
///
/// Holds `shown-before-done`, `tells-are-free` and `nothing-lost`.
///
/// Scenario: `ana` sends two tasks to `agent/bo`, who takes both, pulls the first into the turn
/// `work`, and reports each as shown; `bo` attends `work`, and before the attend's commit another
/// machine on the same store pulls the second task into `work` (§4.6, §7).
///
/// Expected behavior:
/// - the other pull is kept, its turn having fetched both tasks;
/// - the attend lands, decided again: the turn reads ended, still having fetched both, and one
///   turn fetched the second task;
/// - `ana` reads both tasks closed, `completed` by `attention`.
#[test]
fn a_pull_between_an_attend_s_reads_and_its_commit_moves_the_attend_which_completes_both() {
    let (mut world, registration) = two("an attend raced by a pull");
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    world.show("bo", "task-1").unwrap();
    world.show("bo", "task-2").unwrap();
    let another = world.another();
    let (told, heard) = std::sync::mpsc::channel();
    world.machine.store().arm(Point::Commit, move || {
        let kept = answered(another.signal::<Fetch>(&principal("bo"), &pull_of(&["task-2"])));
        told.send(kept).unwrap();
    });

    landed(world.act("bo", Some(agent("bo")), attend("work")));
    let between = pulled(heard.recv().unwrap());
    let (turn_read, open) = read_turn(&world, &registration);

    let both = ["task-1", "task-2"];
    assert_eq!(
        (fetched(&between), fetched(&turn_read)),
        (
            both.map(str::to_owned).to_vec(),
            both.map(str::to_owned).to_vec()
        )
    );
    assert!(
        matches!(turn_read, Turn::Ended(_)) && !open,
        "{turn_read:?}"
    );
    assert_eq!(world.shown("task-2").len(), 1);
    let attended = (Position::Closed, Some(Ending::Completed(By::Attention)));
    assert_eq!(
        (standing(&world, "task-1"), standing(&world, "task-2")),
        (attended, attended)
    );
}

/// An `attend` that lands between a pull's reads of the same turn and its keep moves the pull,
/// which is decided again and refused: as the attend first and then the pull, the turn has ended.
///
/// Holds `shown-before-done` and `nothing-lost`.
///
/// Scenario: as in the race above, `bo` holds two tasks, has pulled the first into `work`, and has
/// reported each as shown; `bo` pulls the second into `work`, and before the pull's
/// keep another machine on the same store attends `work` (§4.6).
///
/// Expected behavior:
/// - the attend lands; the pull is refused `turn_ended`;
/// - the turn reads ended, having fetched the first task alone, and no turn fetched the second;
/// - `ana` reads the first task `completed` by `attention`, and the second still taken: no turn
///   showed it.
#[test]
fn an_attend_between_a_pull_s_reads_and_its_keep_moves_the_pull_which_is_refused() {
    let (world, registration) = two("a pull raced by an attend");
    pulled(world.pull("bo", agent("bo"), "work", &["task-1"]));
    world.show("bo", "task-1").unwrap();
    world.show("bo", "task-2").unwrap();
    let another = world.another();
    let (told, heard) = std::sync::mpsc::channel();
    world.machine.store().arm(Point::Keep, move || {
        let ending = made("bo", Some(agent("bo")), "another's attend", attend("work"));
        let came = answered(another.admit(&principal("bo"), &ending, b""));
        told.send(matches!(came, Ok(Admission::Landed { .. })))
            .unwrap();
    });

    let refused = world.pull("bo", agent("bo"), "work", &["task-2"]);
    let (turn_read, open) = read_turn(&world, &registration);

    let code = refused.map(|heard| heard.kept.map(|_| ()).map_err(|refusal| refusal.code.0));
    assert!(heard.recv().unwrap());
    assert_eq!(code, Ok(Err("turn_ended".to_owned())));
    assert_eq!(
        (fetched(&turn_read), open),
        (vec!["task-1".to_owned()], false)
    );
    assert_eq!(world.shown("task-2"), Vec::new());
    assert_eq!(
        (standing(&world, "task-1"), standing(&world, "task-2")),
        (
            (Position::Closed, Some(Ending::Completed(By::Attention))),
            (Position::Taken, None)
        )
    );
}

/// A cursor kept between an `attend`'s reads and its commit moves the attend, which is decided
/// again over that cursor and completes the task it names too.
///
/// Holds `tells-are-free` and `shown-before-done`.
///
/// Scenario: `bo` holds two tasks and has pulled both into `work`, and reported the first as shown;
/// `bo` attends `work`, and before the attend's commit another machine reports the second as shown
/// (§4.6, §7).
///
/// Expected behavior:
/// - the attend lands, decided again over the second's cursor;
/// - `ana` reads both tasks `completed` by `attention`.
#[test]
fn a_cursor_between_an_attend_s_reads_and_its_commit_moves_the_attend_which_completes_both() {
    let (mut world, _) = two("an attend raced by a cursor");
    pulled(world.pull("bo", agent("bo"), "work", &["task-1", "task-2"]));
    world.show("bo", "task-1").unwrap();
    let another = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let kept = answered(another.signal::<Sight>(&principal("bo"), &show_of("task-2")));
        assert!(kept.is_ok(), "{kept:?}");
    });

    landed(world.act("bo", Some(agent("bo")), attend("work")));

    let attended = (Position::Closed, Some(Ending::Completed(By::Attention)));
    assert_eq!(
        (standing(&world, "task-1"), standing(&world, "task-2")),
        (attended, attended)
    );
}

/// Two cursors for what came back, at once, never move the position shown back: one decided over a
/// position that another further on has since moved is decided again, and is answered the one
/// further on.
///
/// Holds `shown-before-done`.
///
/// Scenario: `bo` answers the task `ana` sent him, so that the message is the first item of the
/// head of `agent/ana` and the task's ending the second; `ana` reports her news as shown through
/// the first, and before its keep another machine reports it shown through the second (§4.6).
///
/// Expected behavior:
/// - the first is decided again, behind the one kept, and is heard at that one's position;
/// - the position kept is the second's: through the head's second item.
#[test]
fn two_cursors_for_what_came_back_at_once_never_move_the_position_shown_back() {
    let (mut world, _) = sent("two cursors at once");
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), answer("task-1")));
    let another = world.another();
    world.machine.store().arm(Point::Keep, move || {
        let kept = answered(another.signal::<News>(&principal("ana"), &through(2)));
        assert!(kept.is_ok(), "{kept:?}");
    });

    let behind = answered(world.machine.signal::<News>(&principal("ana"), &through(1)));

    let Ok(Some(Signalled::News { place, .. })) = behind.unwrap().kept else {
        panic!("the cursor behind kept no position");
    };
    assert_eq!(place, Head(2));
    assert_eq!(kept_position(&world), Some(Head(2)));
}
