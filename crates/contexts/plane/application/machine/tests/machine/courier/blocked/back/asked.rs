// SPDX-License-Identifier: Apache-2.0
//! A task given back with its holder's question open (§4.3, §5; §8.4): no bell while the question is
//! open, whether or not a door had handed the task; once the sender replied, or the time to reply ran
//! out, it is rung. The same holds of one set aside with its question open and then sent again. The
//! question delays no ending: a door's no to an earlier bell ends the task as it comes.

use kernel::project::{Seen, Thing};
use kernel::saying::send::Topic;
use kernel::saying::task::Position;
use kernel::shape::ledger::Time;
use kernel::shape::seats::{Breaks, Lease};

use super::*;
use crate::heartbeat::beat;

/// When a question here is to be replied to by.
const BY: u64 = 5_000;

/// `who`'s send of `content` to `to` about `task`, which lands, with `by` its time to reply by.
pub(super) fn about(world: &mut World, (who, to): (&str, &str), task: &Id, by: Option<u64>) {
    let seat = at(if who == "ana" { "ana" } else { KEY });
    let Stated::Send(sending) = send(at(to), &format!("{who} on {}", task.0)) else {
        panic!("a send");
    };
    let stated = Stated::Send(Send {
        about: Some(Topic::Task(task.clone())),
        reply_by: by.map(Time),
        ..sending
    });
    let came = world.act(who, Some(seat), stated);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// The act `stated` by `who` as [`KEY`], which lands.
fn lands(world: &mut World, who: &str, stated: Stated) {
    let came = world.act(who, Some(key()), stated);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// Where `task` stands, as ana, its sender, reads it.
fn position(world: &World, task: &Id) -> Position {
    match world.read("ana", at("ana"), Thing::Task(task.clone())) {
        Ok(Seen::Task { task, .. }) => kernel::saying::task::position(&task),
        other => panic!("the task did not read: {other:?}"),
    }
}

/// Whether a door had handed a task before it was set aside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Door {
    /// Its door was open from the start, and rang it.
    Rang,
    /// Its door opened only once it was set aside.
    OpenedAfter,
}

/// The space `name` with the runtime's door open and a task of ana's set aside in it with its
/// question open, to be replied to by [`BY`]: the runtime took it and gave it back twelve times, and
/// asked her at the last. The door had rung it before or not, as `door` says.
/// The space's owner then sends the task again, at 10.
fn redriven(name: &str, door: Door) -> (World, Id, Id) {
    let (mut world, registration) = registered_world(name);
    if door == Door::Rang {
        opened(&world, "runtime", &registration);
    }
    let task = sent(&mut world, key(), "work");
    let before = rung(&world, 0);
    for give in 1..=12 {
        taken(&mut world, &task);
        if give == 12 {
            about(&mut world, ("runtime", "ana"), &task, Some(BY));
        }
        given_back(&mut world, &task);
    }
    if door == Door::OpenedAfter {
        opened(&world, "runtime", &registration);
    }
    let aside = rung(&world, 5);
    world.at(10);
    let again = world.act("owner", None, Stated::Assign(Assigned::Task(task.clone())));

    assert!(matches!(again, Ok(Admission::Landed { .. })), "{again:?}");
    assert_eq!(
        (before.len(), aside),
        (usize::from(door == Door::Rang), vec![])
    );
    (world, registration, task)
}

/// How many bells `task` has at `now`, the door saying `taken` and the runtime completing the task,
/// and how many follow in the day after.
fn rung_once(world: &mut World, registration: &Id, task: &Id, now: u64) -> (usize, usize) {
    let bells = bells(world, now);
    for bell in &bells {
        assert_eq!(bell.task, *task);
        reply(world, registration, bell, Reply::Taken);
        let report = Report {
            task: task.clone(),
            completion: true,
        };
        acts(world, KEY, Stated::Report(report));
    }
    let after = [now + 1, now + 3_600, now + 86_400].map(|later| rung(world, later).len());
    (bells.len(), after.iter().sum())
}

/// A task taken before its door opened, given back with its question open, is rung at its sender's
/// reply and not before.
///
/// Scenario: the runtime takes ana's task with no door open and asks her a question about it, to be
/// replied to by 5,000; it opens its door and gives the task back; the courier passes at once, an
/// hour on, and once ana replied at 4,000.
///
/// Expected behavior:
/// - no bell while the question is open, one at the reply.
#[test]
fn a_task_given_back_with_a_question_open_is_rung_at_the_reply() {
    let (mut world, registration) = registered_world("asked-back");
    let task = sent(&mut world, key(), "work");
    taken(&mut world, &task);
    about(&mut world, ("runtime", "ana"), &task, Some(BY));
    opened(&world, "runtime", &registration);
    given_back(&mut world, &task);
    let open = [10, 3_600].map(|now| rung(&world, now));
    world.at(4_000);
    about(&mut world, ("ana", "run/k"), &task, None);

    assert_eq!(open, [vec![], vec![]]);
    assert_eq!(rung(&world, 4_000), [task]);
}

/// A task whose holder's registration ended with a question open is rung at the next registration's
/// door, at its sender's reply or at the time to reply by.
///
/// Scenario: the runtime takes ana's task with no door open, asks her a question about it, to be
/// replied to by 5,000, and ends its registration; it registers again and opens a door; the courier
/// passes at once and an hour on. In one space ana replies at 4,000; in another she never does, and
/// the courier passes at 4,999 and at 5,000.
///
/// Expected behavior:
/// - no bell while the question is open;
/// - one at the reply, and in the other space one at 5,000.
#[test]
fn a_question_open_across_a_new_registration_is_rung_at_the_reply_or_its_time() {
    let came = [true, false].map(|replied| {
        let (mut world, first) = registered_world(&format!("asked-across-{replied}"));
        let task = sent(&mut world, key(), "work");
        taken(&mut world, &task);
        about(&mut world, ("runtime", "ana"), &task, Some(BY));
        released(&mut world, first);
        let registration = registered(world.act("runtime", None, register("run")));
        opened(&world, "runtime", &registration);
        let open = [10, 3_600].map(|now| rung(&world, now));
        let then = if replied {
            world.at(4_000);
            about(&mut world, ("ana", "run/k"), &task, None);
            4_000
        } else {
            assert_eq!(rung(&world, BY - 1), []);
            BY
        };

        assert_eq!(open, [vec![], vec![]]);
        rung(&world, then) == [task]
    });

    assert_eq!(came, [true, true]);
}

/// The same where the registration's lease lapsed.
///
/// Scenario: a role whose registrations lapse after 90 seconds of silence, which work breaks; the
/// runtime takes ana's task, asks her a question about it, opens its door and falls silent, while
/// ana's heartbeats keep her own; the courier passes at 95; the runtime registers again, opens its
/// door, the courier passes, ana replies at 100, and the courier passes.
///
/// Expected behavior:
/// - no bell while the question is open, one at the reply.
#[test]
fn a_question_open_across_a_lapse_is_rung_at_the_reply() {
    let mut leased = declared();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut leased {
        declaration.lease = Some(Lease {
            silence: Time(90),
            breaks: Breaks::Work,
        });
    }
    let mut world = World::new("asked-lapsed", lines());
    world.act("owner", None, leased).unwrap();
    let ana = registered(world.act("ana", None, register("ana")));
    let first = registered(world.act("runtime", None, register("run")));
    let task = sent(&mut world, key(), "work");
    taken(&mut world, &task);
    about(&mut world, ("runtime", "ana"), &task, Some(BY));
    opened(&world, "runtime", &first);
    world.at(80);
    beat(&world, "ana", &ana).unwrap();
    let lapsed = rung(&world, 95);
    let registration = registered(world.act("runtime", None, register("run")));
    opened(&world, "runtime", &registration);
    let open = rung(&world, 96);
    world.at(100);
    about(&mut world, ("ana", "run/k"), &task, None);

    assert_ne!(registration, first);
    assert_eq!((lapsed, open), (vec![], vec![]));
    assert_eq!(rung(&world, 100), [task]);
}

/// A task a door had handed, given back with its question open, is not rung while it is open either.
///
/// Scenario: the runtime's door is open; ana's task is rung, the runtime takes it, asks her a
/// question about it and gives it back; the courier passes at once and an hour on, and once ana
/// replied at 4,000.
///
/// Expected behavior:
/// - no bell while the question is open, one at the reply.
#[test]
fn a_task_a_door_had_rung_is_not_rung_while_its_question_is_open() {
    let (mut world, registration) = registered_world("asked-rung");
    opened(&world, "runtime", &registration);
    let task = sent(&mut world, key(), "work");
    let first = rung(&world, 0);
    taken(&mut world, &task);
    about(&mut world, ("runtime", "ana"), &task, Some(BY));
    given_back(&mut world, &task);
    let open = [10, 3_600].map(|now| rung(&world, now));
    world.at(4_000);
    about(&mut world, ("ana", "run/k"), &task, None);

    assert_eq!(first, std::slice::from_ref(&task));
    assert_eq!(open, [vec![], vec![]]);
    assert_eq!(rung(&world, 4_000), [task]);
}

/// A question open on a task delays no ending: the task ends as its one live door says no to a bell
/// rung before the question.
///
/// Scenario: each seat of `agent` takes two places; the runtime's door is rung for ana's task and has
/// not answered when `relief` registers the same key, takes the task, asks her a question about it,
/// gives it back and ends its registration; the runtime's door then says `refused` to its bell, and
/// the courier passes there, and at the time to reply by.
///
/// Expected behavior:
/// - the task waits on ana's reply until the door's no, and is closed by it; no bell follows.
#[test]
fn a_question_open_on_a_task_delays_no_ending_by_its_door_s_no() {
    let (mut world, registration) = pooled_world("asked-refused");
    opened(&world, "runtime", &registration);
    let task = sent(&mut world, key(), "work");
    let rang = bells(&world, 0);
    let relief = registered(world.act("relief", None, register(KEY)));
    lands(&mut world, "relief", take(&task.0));
    about(&mut world, ("relief", "ana"), &task, Some(BY));
    lands(&mut world, "relief", release(&task));
    let ends = Releasing::Hold(Release { hold: relief });
    lands(&mut world, "relief", Stated::Release(ends));
    let asked = position(&world, &task);
    for bell in &rang {
        reply(&world, &registration, bell, Reply::Refused);
    }

    assert_eq!((rang.len(), asked), (1, Position::InputRequired));
    assert_eq!(position(&world, &task), Position::Closed);
    assert_eq!([0, BY].map(|now| rung(&world, now)), [vec![], vec![]]);
}

/// A task set aside with its question open and then sent again is not rung while the question is
/// open, and is rung once at its sender's reply, whether or not a door had handed it.
///
/// Scenario: a task is set aside with its question open and sent again at 10, in one space rung
/// before and in another not; the courier passes at 10 and an hour on, and once ana replied at
/// 4,000, where the door says `taken` and the runtime completes the task.
///
/// Expected behavior:
/// - no bell while the question is open; one at the reply, and none in the day after.
#[test]
fn a_task_sent_again_with_its_question_open_is_rung_once_at_the_reply() {
    let came = [Door::OpenedAfter, Door::Rang].map(|door| {
        let (mut world, registration, task) = redriven(&format!("again-replied-{door:?}"), door);
        let open = [10, 3_600].map(|now| rung(&world, now).len());
        world.at(4_000);
        about(&mut world, ("ana", "run/k"), &task, None);
        (open, rung_once(&mut world, &registration, &task, 4_000))
    });

    assert_eq!(came, [([0, 0], (1, 0)); 2]);
}

/// The same where no reply comes: the task is rung once as the time to reply runs out.
///
/// Scenario: as above, and ana never replies; the courier passes at 10, an hour on, at 4,999 and at
/// 5,000, where the door says `taken` and the runtime completes the task.
///
/// Expected behavior:
/// - no bell before 5,000; one at it, and none in the day after.
#[test]
fn a_task_sent_again_with_its_question_open_is_rung_once_as_its_time_runs_out() {
    let came = [Door::OpenedAfter, Door::Rang].map(|door| {
        let (mut world, registration, task) = redriven(&format!("again-unreplied-{door:?}"), door);
        let open = [10, 3_600, BY - 1].map(|now| rung(&world, now).len());
        (open, rung_once(&mut world, &registration, &task, BY))
    });

    assert_eq!(came, [([0, 0, 0], (1, 0)); 2]);
}
