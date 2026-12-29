// SPDX-License-Identifier: Apache-2.0
//! A wake owed until it is met, answered or a day old, through the machine (§8.2, step 11; §8.4, rule
//! 7): one whose task is taken before any door serves its address is called once one opens, which
//! brings it due at once, and one whose task was canceled is called for no more. A wake's call made at its door
//! through the door's port, a door the test scripts, and the door's `ok` taken; and the default
//! lines on wakes, which a space served under none meets once served again. In `serving`, the
//! registration a wake is decided and called by.

mod brought;
mod joined;
mod older;
mod outstanding;
mod raced;
mod serving;
mod started;

use std::time::Duration;

use door::{Rang, Unrung};
use kernel::acts::{Canceling, Releasing, Stated};
use kernel::doors::open::{Describe, Open};
use kernel::project::{Seen, Thing};
use kernel::seats::door::{Carding, Opening};
use kernel::seats::end::Release;
use kernel::shape::act::Act;
use kernel::shape::hand::{Call, Carries};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::{Decision, Reaction, Referred};
use kernel::shape::parties::Credential;
use kernel::shape::rules::{Bound, Line, Share};
use kernel::shape::seats::{Card, Seat, Waking};
use kernel::shape::task::Deferral;
use munus_machine::{Admission, Called, Machine, Pass, Standing, Unreplied};

use super::doors::registered;
use super::rung::Scripted;
use crate::moving::Shared;
use crate::space::{
    Store, World, agent, answered, declare, lines, name, principal, register, send, take,
};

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
    carded_as(world, who, registration, Waking::WhenAsked);
}

/// Gives `registration` of `who` a card saying what runs at its door is woken as `waking` says.
fn carded_as(world: &World, who: &str, registration: &Id, waking: Waking) {
    let carding = Carding {
        credential: Credential(who.to_owned()),
        registration: registration.clone(),
        card: Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking,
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
                other @ (Referred::Message(_) | Referred::Plan(_)) => {
                    panic!("the send opened {other:?}")
                }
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

/// Passes over `machine`'s space once, and has the door of each wake's call that the pass records answer
/// `ok` at once: how many it recorded.
pub fn passed(machine: &Machine<Store, Shared>) -> usize {
    let pass = answered(machine.react()).unwrap();
    for call in pass.calls() {
        let door = Scripted::answering(r#"{"reply":"ok"}"#);
        let came = answered(machine.call(&door, call)).unwrap();
        assert!(matches!(came, Called::Woke(_)), "{came:?}");
    }
    pass.calls().len()
}

/// A wake owed to a task canceled before the courier's first pass is called for no more, and read as
/// owed no more.
///
/// Scenario: bo's door, a wait of 30 seconds, is open; ana sends bo a task asking for a wake at 0, and
/// cancels it at once; the courier passes at 0 and at 90 (§8.4, rule 7: "A request at the task's own
/// seat is met once the task has ended").
///
/// Expected behavior:
/// - the wake is granted, and bo reads none owed once the task is canceled;
/// - neither pass records a call.
#[test]
fn a_wake_owed_to_a_task_canceled_before_the_first_pass_is_called_for_no_more() {
    let (mut world, bo) = bo_world("wakes-canceled");
    opened(&world, "bo", &bo);
    let (task, decision) = asked(&mut world, agent("bo"), "canceled");
    let cancel = Stated::Cancel(Canceling::Task(task));
    world.act("ana", Some(agent("ana")), cancel).unwrap();

    let owed = read(&world);
    let made = calls(&world, &[0, 90]);

    assert_eq!(decision, Some(Decision::Granted));
    assert_eq!(owed, Seen::Wakes(Vec::new()));
    assert_eq!(made, [None, None]);
}

/// A wake a day old is owed no more, though no act and no pass has written anything of it since: the
/// read says so by its own time, and the pass that meets it records nothing.
///
/// Scenario: bo has no door; ana sends bo a task asking for a wake at 0; bo reads the wakes at its seat
/// at 86399 and at 86400, and the courier passes then (§8.4, rule 7: "until 24 hours have passed since it
/// was asked").
///
/// Expected behavior:
/// - bo reads the task as owed a wake at 86399, and none at 86400;
/// - the pass at 86400 is quiet, and bo reads none after it.
#[test]
fn a_wake_a_day_old_is_read_as_owed_no_more_before_any_pass_lands() {
    let (mut world, _) = bo_world("wakes-day-old");
    let (task, _) = asked(&mut world, agent("bo"), "never called");

    world.at(86_399);
    let owed = read(&world);
    world.at(86_400);
    let over = read(&world);
    let pass = world.react().unwrap();
    let after = read(&world);

    assert_eq!(owed, Seen::Wakes(vec![task]));
    assert_eq!(over, Seen::Wakes(Vec::new()));
    assert_eq!(pass, Pass::Quiet);
    assert_eq!(after, Seen::Wakes(Vec::new()));
}

/// A wake owed where no door serves the address is called at the first pass after a door opens
/// over it where its task still waits, or was taken by its seat's holder and not fetched; and is called
/// for no more where the task was canceled.
///
/// Scenario: in three worlds, bo has no door; ana sends bo a task asking for a wake at 0, and the
/// courier passes at 0; then the task is left waiting, bo takes it, or ana cancels it; the courier
/// passes at 50; bo opens its door at 100, and the courier passes at 100 (§8.4, rules 2 and 7: "met
/// once the task has ended, or once a turn has fetched the task").
///
/// Expected behavior:
/// - in each, nothing is called at 0 or 50;
/// - call 1 is recorded at 100 where the task waits or was taken, and none where it was canceled.
#[test]
fn a_wake_that_waits_for_a_door_is_called_once_one_opens_unless_its_task_has_ended() {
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

    let called = [None, None, Some(1)];
    assert_eq!(made, [called, called, [None; 3]]);
}

/// What bo's world comes to once its door, a wait of 30 seconds, is open and ana's send asking a
/// wake was granted at 0: the world, the task, and the one call the pass at 0 recorded.
fn called_world(name_of: &str) -> (World, Id, Call) {
    let (mut world, bo) = bo_world(name_of);
    opened(&world, "bo", &bo);
    let (task, _) = asked(&mut world, agent("bo"), "call me");
    world.at(0);
    let pass = world.react().unwrap();
    let [call] = pass.calls() else {
        panic!("the pass recorded the calls {:?}", pass.calls());
    };
    (world, task, call.clone())
}

/// A wake's call is made at its door as the wire spells it, naming the wake, its address, the
/// attempt and when an answer counts, and carrying nothing that was said; the door's `ok` ends
/// the wake owed.
///
/// Scenario: bo's door, a wait of 30 seconds, is open, and its card says what runs there is woken
/// when asked; ana's send to bo asks for a wake, granted at 0, and the courier passes at 0,
/// recording one call; the machine makes it through a door that answers `{"reply":"ok"}` (§8.4,
/// rule 7: "The call names the wake, the address, the attempt and the time by which a reply
/// counts, and carries nothing that was said. The door answers `ok`").
///
/// Expected behavior:
/// - the pass's call names the task, at bo's seat and door, attempt 1, counting until 30;
/// - the door is called once, at its URL, within the 30 seconds left, with the call's four fields;
/// - the `ok` is taken: bo reads no wake owed.
#[test]
fn a_wake_s_call_names_its_wake_and_the_door_s_ok_ends_it() {
    let (world, task, call) = called_world("wakes-called-ok");
    let door = Scripted::answering(r#"{"reply":"ok"}"#);

    let came = answered(world.machine.call(&door, &call)).unwrap();

    assert_eq!(
        (&call.of, &call.key, call.attempt, call.counts_until),
        (&task, &agent("bo"), 1, Time(30))
    );
    let body = format!(
        r#"{{"wake":"{}","address":"agent/bo","attempt":"1","counts_until":"30"}}"#,
        task.0
    );
    assert_eq!(
        door.rung(),
        [(
            "http://127.0.0.1/door".to_owned(),
            body,
            Duration::from_secs(30)
        )]
    );
    assert!(matches!(came, Called::Woke(_)), "{came:?}");
    assert_eq!(read(&world), Seen::Wakes(Vec::new()));
}

/// The `ok` of a door whose registration has ended holds back no bell at the next one's: it ends the
/// wake, and the task, which waits since the new door opened over it, is rung there.
///
/// Scenario: bo's door is rung ana's task and called for its wake at 0, and says nothing yet; bo
/// ends his registration at 5, registers again and opens a door at 10; before the courier passes
/// the first door answers `ok` to the wake's call.
///
/// Expected behavior:
/// - the `ok` is taken, and the pass at 10 rings the task at the new door.
#[test]
fn a_late_ok_to_a_wake_leaves_its_task_rung_at_the_door_opened_since() {
    let (mut world, task, call) = called_world("wakes-late-ok");
    world.at(5);
    let release = Release {
        hold: call.door.registration.clone(),
    };
    let ended = Stated::Release(Releasing::Hold(release));
    world.act("bo", Some(agent("bo")), ended).unwrap();
    let next = registered(world.act("bo", None, register("bo")));
    world.at(10);
    opened(&world, "bo", &next);
    let door = Scripted::answering(r#"{"reply":"ok"}"#);
    let came = answered(world.machine.call(&door, &call)).unwrap();
    let bells = world.react().unwrap().bells();

    assert!(matches!(came, Called::Woke(_)), "{came:?}");
    let rung: Vec<_> = (bells.into_iter())
        .map(|bell| (bell.task, bell.door.registration))
        .collect();
    assert_eq!(rung, [(task, next)]);
}

/// A door that gives no answer, or another than `ok`, leaves the wake owed, and a call whose
/// answer would no longer count is not made.
///
/// Scenario: as above, the call recorded at 0; the machine makes it through a door that fails
/// with status 500, then one that answers `{"reply":"taken"}`, a bell's reply; and, in a second
/// world, at 30, through a door that would answer `ok`.
///
/// Expected behavior:
/// - the failing door's call is unanswered at the door, and the other's garbled;
/// - bo still reads the wake owed;
/// - the late call is not made, its door never called, and its wake is still owed.
#[test]
fn a_call_with_no_ok_leaves_its_wake_owed_and_a_late_call_is_not_made() {
    let (world, task, call) = called_world("wakes-called-none");
    let failing = Scripted::saying(Rang::Unanswered(Unrung::Status(500)));
    let garbled = Scripted::answering(r#"{"reply":"taken"}"#);
    let (late_world, late_task, late_call) = called_world("wakes-called-late");
    let late = Scripted::answering(r#"{"reply":"ok"}"#);
    late_world.at(30);

    let came = [
        answered(world.machine.call(&failing, &call)).unwrap(),
        answered(world.machine.call(&garbled, &call)).unwrap(),
    ];
    let too_late = answered(late_world.machine.call(&late, &late_call)).unwrap();

    assert_eq!(
        came,
        [
            Called::Unanswered(Unreplied::Door(Unrung::Status(500))),
            Called::Unanswered(Unreplied::Garbled),
        ]
    );
    assert_eq!(read(&world), Seen::Wakes(vec![task]));
    assert_eq!(too_late, Called::Unanswered(Unreplied::Late));
    assert_eq!(late.rung(), Vec::new());
    assert_eq!(read(&late_world), Seen::Wakes(vec![late_task]));
}

/// A space served under no wake lines, as an earlier release served one, meets the default lines
/// on wakes once a machine started as a server starts serves it again: 12 wakes at an address in
/// a day, a fold of 900 seconds, and a principal's share of one half.
///
/// Scenario: a space served under `repeats` alone, in which the owner declared `agent`; ana, bo,
/// carl and dan registered; and bo's card says what runs there is woken when asked. Then a machine
/// over the same store and anchor, its setting made as a server's start makes it
/// (`Setting::new`), serves it, and each send asks bo for a wake, the courier passing after each and
/// bo's door answering each call `ok` at once: ana's at 0, then every 900 seconds until her seventh;
/// carl's every 900 seconds from 5400, six of them; and dan's at 9910 and at 10800 (§6.7, the row
/// `wakes`: "12 a day; a fold of 15 minutes", and "Each principal has a share of one half").
///
/// Expected behavior:
/// - ana's first six are granted, and her seventh, past her half of 12, deferred by the share;
/// - carl's six are granted, the address's twelfth among them;
/// - dan's at 9910, inside the fold, is folded; the one at 10800, the thirteenth of the day, is deferred
///   by the guard.
#[test]
fn a_space_served_under_no_wake_lines_meets_their_defaults_once_served_again() {
    let mut world = World::new("wakes-defaults", lines());
    world.act("owner", None, declare()).unwrap();
    for who in ["ana", "carl", "dan"] {
        world.act(who, None, register(who)).unwrap();
    }
    let bo = registered(world.act("bo", None, register("bo")));
    carded(&world, "bo", &bo);
    opened(&world, "bo", &bo);
    let restarted = world.restarted();
    let mut ask = |who: &str, now: u64| {
        world.at(now);
        let Stated::Send(mut stated) = send(agent("bo"), &format!("{who} at {now}")) else {
            panic!("a send");
        };
        stated.wake = true;
        let landed = world.act_in(
            &restarted,
            "work",
            who,
            Some(agent(who)),
            Stated::Send(stated),
        );
        let Ok(Admission::Landed { verdict, .. }) = landed else {
            panic!("the send did not land: {landed:?}");
        };
        passed(&restarted);
        verdict.receipt.and_then(|receipt| receipt.wake)
    };

    let ana: Vec<_> = (0..=6).map(|n| ask("ana", 900 * n)).collect();
    let carl: Vec<_> = (6..=11).map(|n| ask("carl", 900 * n)).collect();
    let dan = [ask("dan", 9_910), ask("dan", 10_800)];

    let granted = Some(Decision::Granted);
    let deferred = |why| Some(Decision::Deferred(why));
    assert_eq!(ana[..6], [granted; 6]);
    assert_eq!(ana[6], deferred(Deferral::Share));
    assert_eq!(carl, [granted; 6]);
    assert_eq!(dan, [Some(Decision::Folded), deferred(Deferral::Guard)]);
}
