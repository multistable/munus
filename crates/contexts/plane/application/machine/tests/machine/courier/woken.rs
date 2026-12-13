// SPDX-License-Identifier: Apache-2.0
//! The courier's loop run on the seam (§8.2): a step in either space has it pass again at once,
//! and then at the time the step made due; a due time it knew has it pass at that time, before the
//! interval; a lost nudge is made good by its read at the interval; the follower and the loop each
//! take the one nudge of a step; each time round it passes each space once, read on from where
//! each call stopped; and a space whose pass holds what is not built, even an item due at the time
//! its round began, is passed once each time round, the loop waiting for what falls due after it
//! and never going round again for what it holds. The
//! seam is the tests' own, over the store's clock, which the test moves; the loop is polled by
//! hand, and each poll runs it until it waits.

use std::cell::RefCell;
use std::pin::{Pin, pin};
use std::rc::Rc;
use std::task::Poll;

use kernel::saying::task::Position;
use kernel::shape::ledger::{Name, Space};
use kernel::shape::seats::Seat;
use kernel::shape::task::{By, Ending};
use munus_machine::courier::{self, Passes, SPACES};
use munus_machine::{Failed, Machine, follow};

use super::{HELD, LANDED_HELD, PLAY, Play, by, pair, played, take, told, two_at};
use crate::journey::wait::bells::Bells;
use crate::journey::wait::{self, Told, act, follows, held, message, poll, reading, sent, task_1};
use crate::moving::Shared;
use crate::showing::landed;
use crate::space::{Store, World, agent, answer, answered, declare_for, made, principal, send};

/// The most calls the loop may report in one test: past it the loop never waits, and the test
/// fails rather than holds.
const BOUND: usize = 64;

/// What the loop reported, each call's passes in order.
#[derive(Clone, Default)]
struct Reports(Rc<RefCell<Vec<Passes>>>);

impl Reports {
    /// What the loop reports each call to; it fails the test past [`BOUND`] calls.
    fn report(&self) -> impl FnMut(Passes) + use<> {
        let reports = self.clone();
        move |passes| {
            let mut calls = reports.0.borrow_mut();
            assert!(
                calls.len() < BOUND,
                "the loop reported {BOUND} calls and never waited"
            );
            calls.push(passes);
        }
    }

    /// Each call reported since the last look, whole.
    fn taken(&self) -> Vec<Passes> {
        self.0.borrow_mut().drain(..).collect()
    }

    /// Each call reported since the last look, each space's name and what its pass came to.
    fn since(&self) -> Vec<Vec<(String, String)>> {
        (self.taken().iter()).map(told).collect()
    }
}

/// Polls the loop once, which runs until it waits; one that ends names what it came to.
fn waits(courier: Pin<&mut impl Future<Output = Failed>>) {
    if let Poll::Ready(failed) = poll(courier) {
        panic!("the loop ended: {failed:?}");
    }
}

/// Has ana send bo `ping?` in `play` through `machine`, due at `deadline`; the act lands.
fn ping(machine: &Machine<Store, Shared>, deadline: u64) {
    let stated = by(send(played("bo"), "ping?"), deadline);
    let mut made = made("ana", Some(played("ana")), "ping?", stated);
    made.space = Space(Name(PLAY.to_owned()));
    landed(answered(machine.admit(
        &principal("ana"),
        &made,
        b"content",
    )));
}

/// A space named `name` on the world's store, in which the owner declared `agent` with a term of
/// 3 and bo took his agent's seat, at 0: his hold falls due at 3. Its machine.
fn registered(world: &mut World, name: &str) -> Machine<Store, Shared> {
    let machine = world.serving(name);
    let seat = Seat {
        space: Space(Name(name.to_owned())),
        role: Name("agent".to_owned()),
        point: Name("bo".to_owned()),
    };
    landed(world.act_in(&machine, name, "owner", None, declare_for(Some(3))));
    landed(world.act_in(&machine, name, "bo", None, take(seat)));
    machine
}

/// A step in either space has the loop pass again at once, and then at the time the step made
/// due, before the interval.
///
/// Scenario: in `work` ana sent bo a task due at 5, and in `play` one due at 8, both on one store;
/// the loop runs over the two spaces' machines on the tests' seam from 0; at 0 ana sends bo
/// `ping?` in `play`, due at 2, through a machine of `play` that nudges the seam; the clock moves
/// to 1, then to 2 (§8.2).
///
/// Expected behavior:
/// - the loop passes at its start, one call that finds nothing due;
/// - the step's nudge has it pass again at once, the clock still at 0, and nothing is due;
/// - at 1 it waits;
/// - at 2 it lands `play`, before `work`'s task falls due at 5 and before the interval.
#[test]
fn a_step_in_either_space_has_the_loop_pass_at_once_and_at_the_time_it_made_due() {
    let (world, play) = two_at("a step", Play::Plain, 5, 8);
    let bells = Bells::new(world.clock());
    let nudging = world.serving(PLAY).nudging(bells.clone());
    let reports = Reports::default();
    let machines = [&world.machine, &play];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let at_its_start = reports.since();
    ping(&nudging, 2);
    waits(loop_.as_mut());
    let at_the_step = reports.since();
    world.at(1);
    waits(loop_.as_mut());
    let at_1 = reports.since();
    world.at(2);
    waits(loop_.as_mut());
    let at_2 = reports.since();

    assert_eq!(at_its_start, [Vec::new()]);
    assert_eq!(at_the_step, [Vec::new()]);
    assert_eq!(at_1, Vec::<Vec<_>>::new());
    assert_eq!(at_2, [vec![pair(PLAY, "landed")]]);
}

/// A due time the loop knew has it pass at that time, before the interval, each space at its own.
///
/// Scenario: in `work` ana sent bo a task due at 5, and in `play` one due at 8, both on one store,
/// before the loop runs; the loop runs over the two from 0 on the tests' seam, which no step
/// nudges; the clock moves to 4, 5 and 8 (§8.2).
///
/// Expected behavior:
/// - the loop passes at its start, one call that finds nothing due;
/// - at 4 it waits;
/// - at 5 it lands `work`, and at 8 `play`, each at its due time.
#[test]
fn a_due_time_the_loop_knew_has_it_pass_at_that_time() {
    let (world, play) = two_at("a due time", Play::Plain, 5, 8);
    let bells = Bells::new(world.clock());
    let reports = Reports::default();
    let machines = [&world.machine, &play];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let at_its_start = reports.since();
    let mut seen = Vec::new();
    for at in [4, 5, 8] {
        world.at(at);
        waits(loop_.as_mut());
        seen.push(reports.since());
    }

    assert_eq!(at_its_start, [Vec::new()]);
    assert_eq!(
        seen,
        [
            Vec::new(),
            vec![vec![pair("work", "landed")]],
            vec![vec![pair(PLAY, "landed")]],
        ]
    );
}

/// A step whose nudge is lost is passed at the loop's read at the interval.
///
/// Scenario: in `work` ana sent bo a task due at 30, and in `play` one due at 40; the loop runs
/// over the two from 0 on the tests' seam; the seam loses the next nudge, and ana sends bo
/// `ping?` in `play`, due at 3, through a machine of `play` that nudges it; the clock moves to 3,
/// to 9, and to the interval (§8.2).
///
/// Expected behavior:
/// - the loop passes at its start, one call that finds nothing due;
/// - it waits at the step, at 3 and at 9, since no nudge told it of `ping?`;
/// - at the interval it passes, and lands `play`.
#[test]
fn a_step_whose_nudge_is_lost_is_passed_at_the_interval() {
    let (world, play) = two_at("a nudge to the courier lost", Play::Plain, 30, 40);
    let bells = Bells::new(world.clock());
    let nudging = world.serving(PLAY).nudging(bells.clone());
    let reports = Reports::default();
    let machines = [&world.machine, &play];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let at_its_start = reports.since();
    bells.lose(1);
    ping(&nudging, 3);
    waits(loop_.as_mut());
    let mut seen = vec![reports.since()];
    for at in [3, 9, follow::EVERY.0] {
        world.at(at);
        waits(loop_.as_mut());
        seen.push(reports.since());
    }

    assert_eq!(at_its_start, [Vec::new()]);
    assert_eq!(
        seen,
        [
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![vec![pair(PLAY, "landed")]],
        ]
    );
}

/// One step's nudge reaches both the space's follower and the courier's loop: neither takes it
/// from the other.
///
/// Scenario: `ana` has sent `status?` to `agent/bo` and `bo` has taken `task-1`, through a machine
/// that nudges the tests' seam; the space's follower runs, `ana` waits on `message-1`, and the
/// courier's loop runs over the space; then `bo` answers `task-1`, one step and one nudge, and the
/// loop is polled before the follower; the clock stays at 0.
///
/// Expected behavior:
/// - the loop passes again at the step, one call that finds nothing due;
/// - the follower then reads the answer, and the wait ends: `task-1` closed by `answer`;
/// - the follower never read at the interval.
#[test]
fn one_step_s_nudge_reaches_both_the_follower_and_the_loop() {
    let (world, machine, bells) = sent("both take it", None);
    let take_1 = crate::space::take("task-1");
    landed(act(&machine, "bo", Some(agent("bo")), "take", take_1));
    let mut follower = pin!(follow::follow(&machine, &bells));
    follows(follower.as_mut());
    let (ana, read) = (principal("ana"), reading("ana", message()));
    let mut waiting = pin!(machine.wait(&ana, &read, None));
    held(waiting.as_mut());
    let reports = Reports::default();
    let machines = [&world.machine];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));
    waits(loop_.as_mut());
    reports.taken();

    landed(act(
        &machine,
        "bo",
        Some(agent("bo")),
        "answer",
        answer("task-1"),
    ));
    waits(loop_.as_mut());
    let at_the_step = reports.since();
    follows(follower.as_mut());
    let ended = wait::told(poll(waiting.as_mut()));

    assert_eq!(at_the_step, [Vec::new()]);
    assert_eq!(
        ended,
        Told::Ended(vec![task_1(
            Position::Closed,
            Some(Ending::Completed(By::Answer))
        )])
    );
    assert_eq!(bells.reached(), 0);
}

/// Each time round, the loop passes each space once, its calls read on from where each stopped,
/// though the items a space's pass holds stand both before and after where the first call stopped.
///
/// Scenario: `play` holds two holds of a prefix ending at 3, whose ends the machine does not
/// commit, and its task
/// is due at 8; `work`'s task is due at 5; and as many spaces as fill a call of the loop with
/// `play` (`courier::SPACES` less one) each hold one registration whose term ends it at 3; the
/// loop runs over every space's machine, from 10, on the tests' seam (§8.2).
///
/// Expected behavior:
/// - the loop reports two calls, and then waits;
/// - the first passes as many spaces as a call holds, `play` first, holding its holds and landing
///   the rest, and stops short of the list's end;
/// - the second lands `work` alone, and reads past `play`'s task;
/// - each space is passed once.
#[test]
fn each_time_round_the_loop_passes_each_space_once() {
    let (mut world, play) = two_at("each once", Play::Stuck, 5, 8);
    let others: Vec<Machine<Store, Shared>> = (1..SPACES)
        .map(|n| registered(&mut world, &format!("s{n:02}")))
        .collect();
    world.at(10);
    let bells = Bells::new(world.clock());
    let reports = Reports::default();
    let mut machines = vec![&world.machine, &play];
    machines.extend(others.iter());
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let calls = reports.taken();

    let mut named: Vec<String> = (calls.iter())
        .flat_map(|passes| passes.spaces.iter().map(|one| one.space.0.0.clone()))
        .collect();
    named.sort();
    let mut every: Vec<String> = (1..SPACES)
        .map(|n| format!("s{n:02}"))
        .chain([PLAY.to_owned(), "work".to_owned()])
        .collect();
    every.sort();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0].spaces.len(), SPACES);
    assert_eq!(told(&calls[0])[0], pair(PLAY, LANDED_HELD));
    assert!(calls[0].more.is_some());
    assert_eq!(told(&calls[1]), [pair("work", "landed")]);
    assert_eq!(named, every);
}

/// A space whose pass holds what is not built is passed once each time round, and the loop waits
/// for what falls due after the time it began, not for what the space's pass still holds: a held
/// fact is never passed again in a loop of its own.
///
/// Scenario: `play` holds two holds of a prefix ending at 3, whose ends the machine does not
/// commit, and its task is due at 8; `work`'s task is due at 5; the loop runs over the two from 4
/// on the tests' seam; then the clock moves to 5 (§8.2).
///
/// Expected behavior:
/// - at 4 the loop passes `play` once, holding its holds, and waits, though they stay due;
/// - at 5 it lands `work` and passes `play` once more, holding them again.
#[test]
fn a_stuck_space_is_passed_once_each_time_round_and_the_loop_waits_for_what_comes_after() {
    let (world, play) = two_at("stuck", Play::Stuck, 5, 8);
    world.at(4);
    let bells = Bells::new(world.clock());
    let reports = Reports::default();
    let machines = [&world.machine, &play];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let at_4 = reports.since();
    world.at(5);
    waits(loop_.as_mut());
    let at_5 = reports.since();

    assert_eq!(at_4, [vec![pair(PLAY, HELD)]]);
    assert_eq!(at_5, [vec![pair(PLAY, HELD), pair("work", "landed")]]);
}

/// A space whose pass holds an item due exactly at the time a round began is passed once, and the
/// loop waits for what falls due after that time rather than going round again at once.
///
/// Scenario: `play` holds two holds of a prefix ending at 3, whose ends the machine does not
/// commit, and its task is due at 8; `work`'s task is due at 5; the loop runs over the two from 3,
/// the time `play`'s holds fall due, on the tests' seam; then the clock moves to 4, and to 5
/// (§8.2).
///
/// Expected behavior:
/// - at 3 the loop passes `play` once, holding its holds, and waits, though they are due at the
///   time the round began;
/// - at 4 it waits, passing nothing;
/// - at 5 it lands `work` and passes `play` once more, holding them again.
#[test]
fn a_space_stuck_at_an_item_due_at_the_round_s_time_is_passed_once_and_the_loop_waits() {
    let (world, play) = two_at("stuck at its time", Play::Stuck, 5, 8);
    world.at(3);
    let bells = Bells::new(world.clock());
    let reports = Reports::default();
    let machines = [&world.machine, &play];
    let mut loop_ = pin!(courier::run(
        world.machine.store(),
        &machines,
        &bells,
        reports.report()
    ));

    waits(loop_.as_mut());
    let at_3 = reports.since();
    world.at(4);
    waits(loop_.as_mut());
    let at_4 = reports.since();
    world.at(5);
    waits(loop_.as_mut());
    let at_5 = reports.since();

    assert_eq!(at_3, [vec![pair(PLAY, HELD)]]);
    assert_eq!(at_4, Vec::<Vec<_>>::new());
    assert_eq!(at_5, [vec![pair(PLAY, HELD), pair("work", "landed")]]);
}
