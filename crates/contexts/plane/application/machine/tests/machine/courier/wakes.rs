// SPDX-License-Identifier: Apache-2.0
//! A wake owed whatever becomes of its task, through the machine (§8.2, step 11; §8.4, rule 7):
//! a wake granted is called at least once, then within its fold, though its task is canceled
//! before the courier's first pass, taken before any door serves its address, or closed before
//! one does; a door opened over its address brings it due at once. And the card a wake is decided
//! by: a registration's at its own point, a prefix's included, and none from a prefix that only
//! covers the address.

use kernel::acts::{Canceling, Stated};
use kernel::doors::open::{Describe, Open};
use kernel::project::{Seen, Thing};
use kernel::seats::door::{Carding, Opening};
use kernel::shape::act::Act;
use kernel::shape::hand::Carries;
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::{Decision, Reaction, Referred};
use kernel::shape::parties::Credential;
use kernel::shape::rules::{Bound, Line, Share};
use kernel::shape::seats::{Card, Seat, Waking};
use kernel::shape::task::Deferral;
use munus_machine::{Admission, Pass, Standing};

use super::doors::{at, declared, register as by_prefix, registered};
use crate::space::{World, agent, answered, declare, lines, name, principal, register, send, take};

/// The lines of a world: `repeats`, then 12 wakes a day, a fold of 900 seconds and a share of
/// one half (§6.7, the row `wakes`).
fn waking() -> Vec<Standing> {
    let line = |guard: &str, bound| Standing {
        guard: name(guard),
        line: Line { bound },
    };
    lines()
        .into_iter()
        .chain([
            line("wakes", Bound::Count(12)),
            line("fold", Bound::Length(Time(900))),
            line("wakes share", Bound::Share(Share::new(1, 2).unwrap())),
        ])
        .collect()
}

/// A world of the role `agent`, its seats its keys, in which ana and bo each registered their
/// own seat, bo's registration saying what runs at its door is woken when asked, with no door yet;
/// and bo's registration.
fn bo_world(name_of: &str) -> (World, Id) {
    let mut world = World::new(name_of, waking());
    world.act("owner", None, declare()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let bo = registered(world.act("bo", None, register("bo")));
    carded(&world, "bo", &bo);
    (world, bo)
}

/// Gives `registration` of `who` a card saying what runs at its door is woken when asked.
fn carded(world: &World, who: &str, registration: &Id) {
    let carding = Carding {
        credential: Credential(who.to_owned()),
        registration: registration.clone(),
        card: Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking: Waking::WhenAsked,
        },
    };
    let heard = answered(world.machine.signal::<Describe>(&principal(who), &carding));
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// Opens `who`'s door on `registration`, one hand at once, with a wait of 30 seconds.
fn opened(world: &World, who: &str, registration: &Id) {
    let opening = Opening {
        credential: Credential(who.to_owned()),
        registration: registration.clone(),
        address: name("http://127.0.0.1/door"),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    let heard = answered(world.machine.signal::<Open>(&principal(who), &opening));
    assert!(matches!(heard.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// What ana's send of `content` to `to` asking for a wake came to: the task it opened, and the
/// decision its receipt says.
fn asked(world: &mut World, to: Seat, content: &str) -> (Id, Option<Decision>) {
    let Stated::Send(mut stated) = send(to, content) else {
        panic!("a send");
    };
    stated.wake = true;
    match world.act("ana", Some(agent("ana")), Stated::Send(stated)) {
        Ok(Admission::Landed { verdict, .. }) => match verdict.receipt {
            Some(receipt) => match receipt.refers {
                Referred::One(task) => (task, receipt.wake),
                Referred::Several(tasks) => panic!("the send opened {tasks:?}"),
            },
            None => panic!("the send has no receipt"),
        },
        other => panic!("the send did not land: {other:?}"),
    }
}

/// The call of the wake each pass at `times` records, by the number it states; none for a pass
/// that records none.
fn calls(world: &World, times: &[u64]) -> Vec<Option<i64>> {
    times
        .iter()
        .map(|now| {
            world.at(*now);
            let Pass::Landed { reacted, .. } = world.react().unwrap() else {
                return None;
            };
            let woke: Vec<i64> = (reacted.due.iter())
                .filter(|entry| entry.act == Act::Reaction(Reaction::Wake))
                .filter_map(|entry| match entry.declared.said.as_slice() {
                    [_, kernel::shape::envelope::Said::Number(n)] => Some(*n),
                    _ => None,
                })
                .collect();
            assert!(woke.len() <= 1, "{woke:?}");
            woke.first().copied()
        })
        .collect()
}

/// The wakes bo's party reads at bo's seat.
fn read(world: &World) -> Seen {
    world
        .read("bo", agent("bo"), Thing::Wakes(agent("bo")))
        .unwrap()
}

/// Has ana send bo a quiet task at `now`, asking no wake, which bo's door is rung for at the next
/// pass: an entry that the pass records beside any wake.
fn quiet(world: &mut World, now: u64, content: &str) {
    world.at(now);
    let landed = world.act("ana", Some(agent("ana")), send(agent("bo"), content));
    assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
}

/// What ana's send of a task asking for a wake comes to in a world in which bo's door is open:
/// the task, canceled at once, and the decision its receipt says.
fn canceled(world: &mut World, bo: &Id) -> (Id, Option<Decision>) {
    opened(world, "bo", bo);
    let (task, decision) = asked(world, agent("bo"), "canceled");
    let cancel = Stated::Cancel(Canceling::Task(task.clone()));
    world.act("ana", Some(agent("ana")), cancel).unwrap();
    (task, decision)
}

/// A wake owed to a task canceled before the courier's first pass is called all the same, again
/// within its fold, and read as owed until the pass that ends its fold.
///
/// Scenario: bo's door, a wait of 30 seconds, is open; ana sends bo a task asking for a wake at
/// 0, and cancels it at once; the courier passes at 0, 89, 90, 240 and 510, and no door answers
/// (§8.4, rule 7: "called at least once, however late the courier is"); at 1020 ana sends bo a
/// quiet task, and the courier passes, ringing bo's door for it.
///
/// Expected behavior:
/// - the wake is granted; calls 1 at 0, 2 at 90, 3 at 240 and 4 at 510 are recorded, none at 89
///   or at 1020;
/// - bo reads the task as owed a wake before 1020, and nothing after the pass at 1020 lands.
#[test]
fn a_wake_owed_to_a_task_canceled_before_the_first_pass_is_called_in_its_fold() {
    let (mut world, bo) = bo_world("wakes-canceled");
    let (task, decision) = canceled(&mut world, &bo);

    let made = calls(&world, &[0, 89, 90, 240, 510]);
    let owed = read(&world);
    quiet(&mut world, 1020, "after the fold");
    let ended = calls(&world, &[1020]);
    let after = read(&world);

    assert_eq!(decision, Some(Decision::Granted));
    assert_eq!(made, [Some(1), None, Some(2), Some(3), Some(4)]);
    assert_eq!(owed, Seen::Wakes(vec![task]));
    assert_eq!(ended, [None]);
    assert_eq!(after, Seen::Wakes(Vec::new()));
}

/// A fold that ends at a pass recording nothing else stays in the machine's read until a pass in
/// the space lands: the kernel drops the wake and records nothing, as the model's courier does,
/// and the store writes no step without an entry (row 237, "a pass that only moves facts records
/// no entry"). When that row lands, the read after the quiet pass is empty, and this test flips.
///
/// Scenario: as above, bo's door open and the task canceled, called at 0, 90, 240 and 510; the
/// courier passes at 1020 with nothing else to record, and bo reads; then ana sends bo a quiet
/// task at 1030, the courier passes, and bo reads.
///
/// Expected behavior:
/// - the pass at 1020 is quiet, and bo still reads the task as owed a wake;
/// - the pass at 1030 lands, and bo reads nothing owed.
#[test]
fn a_fold_that_ends_at_a_pass_recording_nothing_else_is_read_until_a_pass_lands() {
    let (mut world, bo) = bo_world("wakes-quiet-fold");
    let (task, _) = canceled(&mut world, &bo);
    calls(&world, &[0, 90, 240, 510]);

    world.at(1020);
    let ending = world.react().unwrap();
    let stale = read(&world);
    quiet(&mut world, 1030, "after the fold");
    let landing = world.react().unwrap();
    let after = read(&world);

    assert_eq!(ending, Pass::Quiet);
    assert_eq!(stale, Seen::Wakes(vec![task]));
    assert!(matches!(landing, Pass::Landed { .. }), "{landing:?}");
    assert_eq!(after, Seen::Wakes(Vec::new()));
}

/// A wake owed where no door serves the address is called at the first pass after a door opens
/// over it, whatever became of its task meanwhile: still waiting, taken by its seat's holder, or
/// canceled.
///
/// Scenario: in three worlds, bo has no door; ana sends bo a task asking for a wake at 0, and the
/// courier passes at 0; then the task is left waiting, bo takes it, or ana cancels it; the courier
/// passes at 50; bo opens its door at 100, and the courier passes at 100 (§8.4, rules 2 and 7).
///
/// Expected behavior:
/// - in each, nothing is called at 0 or 50, and call 1 is recorded at 100.
#[test]
fn a_wake_that_waits_for_a_door_is_called_once_one_opens_whatever_became_of_its_task() {
    let made = ["waiting", "taken", "canceled"].map(|became| {
        let (mut world, bo) = bo_world(&format!("wakes-door-{became}"));
        let (task, _) = asked(&mut world, agent("bo"), became);
        let before = calls(&world, &[0]);
        match became {
            "taken" => {
                world.act("bo", Some(agent("bo")), take(&task.0)).unwrap();
            }
            "canceled" => {
                let cancel = Stated::Cancel(Canceling::Task(task));
                world.act("ana", Some(agent("ana")), cancel).unwrap();
            }
            _ => {}
        }
        let between = calls(&world, &[50]);
        world.at(100);
        opened(&world, "bo", &bo);
        [before, between, calls(&world, &[100])].concat()
    });

    assert_eq!(made, [[None, None, Some(1)]; 3]);
}

/// The card a wake is decided by is a registration's at the address itself: a registration by
/// prefix gives its card at its own point, and none at a seat its prefix only covers.
///
/// Scenario: the role `agent` matched by prefix; the runtime registered at `agent/run` with a card
/// saying what runs at its door is woken when asked; ana sends `agent/run` a task asking for a
/// wake, then `agent/run/k0` (§8.4, rule 7; the reference model's `card_of`).
///
/// Expected behavior:
/// - the wake asked at `agent/run` is granted;
/// - the one asked at `agent/run/k0` is deferred by the card.
#[test]
fn a_prefix_registration_s_card_counts_at_its_own_point_alone() {
    let mut world = World::new("wakes-prefix", waking());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);

    let own = asked(&mut world, at("run"), "own point").1;
    let under = asked(&mut world, at("run/k0"), "under it").1;

    assert_eq!(own, Some(Decision::Granted));
    assert_eq!(under, Some(Decision::Deferred(Deferral::Card)));
}
