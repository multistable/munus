// SPDX-License-Identifier: Apache-2.0
//! A wake owed whatever becomes of its task, through the machine (§8.2, step 11; §8.4, rule 7):
//! a wake granted is called at least once, then within its fold, though its task is canceled
//! before the courier's first pass, taken before any door serves its address, or closed before
//! one does; a door opened over its address brings it due at once. The card a wake is decided by:
//! the receiver's, the card of the registration that serves the address, a prefix that covers it
//! included; several principals there are a pool, whose wake is not built; and the wake is called
//! at that registration's door alone. A wake's call made at its door through the door's port, a
//! door the test scripts, and the door's `ok` taken; and the default lines on wakes, which a space
//! served under none meets once served again.

use std::time::Duration;

use door::{Rang, Unrung};
use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Stated};
use kernel::doors::open::{Describe, Open};
use kernel::project::{Seen, Thing};
use kernel::seats::declare::Declaration;
use kernel::seats::door::{Carding, Opening};
use kernel::shape::act::Act;
use kernel::shape::hand::{Call, Carries};
use kernel::shape::ledger::{Id, Time};
use kernel::shape::machine::{Decision, Reaction, Referred};
use kernel::shape::parties::Credential;
use kernel::shape::rules::{Bound, Line, Share};
use kernel::shape::seats::{Card, Places, Seat, Waking};
use kernel::shape::task::Deferral;
use munus_machine::{Admission, Called, Failed, Pass, Standing, Unreplied};

use super::doors::{at, declared, register as by_prefix, registered};
use super::rung::Scripted;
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

/// The card a wake is decided by is the receiver's, the card of the registration that serves the
/// address: a registration by prefix gives its card at its own point and at every seat its prefix
/// covers.
///
/// Scenario: the role `agent` matched by prefix; the runtime registered at `agent/run` with a card
/// saying what runs at its door is woken when asked; ana sends `agent/run` a task asking for a
/// wake, then `agent/run/k0` (§2; §3.4; §8.4, rule 7: "where the card says that the receiver may
/// be woken").
///
/// Expected behavior:
/// - the wake asked at `agent/run` is granted;
/// - the one asked at `agent/run/k0` is granted too.
#[test]
fn a_prefix_registration_s_card_counts_at_every_seat_it_serves() {
    let mut world = World::new("wakes-prefix", waking());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);

    let own = asked(&mut world, at("run"), "own point").1;
    let under = asked(&mut world, at("run/k0"), "under it").1;

    assert_eq!(own, Some(Decision::Granted));
    assert_eq!(under, Some(Decision::Granted));
}

/// A card by prefix that says arrivals wake what runs at its door, and so that it may be woken,
/// makes a send that asks for nothing owe a wake at a key its prefix covers.
///
/// Scenario: the role `agent` matched by prefix; the runtime registered at `agent/run` with a card
/// saying arrivals wake what runs at its door; ana sends `agent/run/k0` a task asking for no wake
/// (§8.4, rule 7: "or where the receiver's card declares that arrivals wake it").
///
/// Expected behavior:
/// - the send's receipt says a wake was granted.
#[test]
fn a_prefix_card_saying_arrivals_wake_owes_a_wake_at_a_key_it_covers() {
    let mut world = World::new("wakes-prefix-arrivals", waking());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded_as(&world, "runtime", &run, Waking::OnArrival);

    let landed = world.act("ana", Some(at("ana")), send(at("run/k0"), "arrives"));

    let wake = match landed {
        Ok(Admission::Landed { verdict, .. }) => verdict.receipt.and_then(|got| got.wake),
        other => panic!("the send did not land: {other:?}"),
    };
    assert_eq!(wake, Some(Decision::Granted));
}

/// The owner's declaration of the role `agent`, matched by prefix, of two places, so that two
/// registrations may cover one seat.
fn shared() -> Stated {
    let Stated::Rule(Rule::Role { name, declaration }) = declared() else {
        panic!("a role's declaration");
    };
    let places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    let declaration = Declaration {
        places,
        ..declaration
    };
    Stated::Rule(Rule::Role { name, declaration })
}

/// The registrations of two principals that serve one address are a pool, whatever their cards
/// say: a wake owed there is not built, and no door is called.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying arrivals wake what runs at its door, and opens no door; another principal
/// registers `agent/run/k0`, gives no card, and opens its door; ana sends `agent/run/k0` a task
/// asking no wake, and the courier passes at 0 (§3.4: "several runtimes run at one address, which
/// is a pool"; §8.4, rule 7).
///
/// Expected behavior:
/// - the send stops as not built, a wake at a pool;
/// - the pass at 0 calls no wake and rings no door.
#[test]
fn a_pool_of_two_principals_with_one_card_owes_no_wake_and_calls_no_door() {
    let mut world = World::new("wakes-pool-one-card", waking());
    world.act("owner", None, shared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded_as(&world, "runtime", &run, Waking::OnArrival);
    let key = registered(world.act("other", None, by_prefix("run/k0")));
    opened(&world, "other", &key);

    let came = world.act("ana", Some(at("ana")), send(at("run/k0"), "to a pool"));
    world.at(0);
    let pass = world.react().unwrap();

    let pool = "a wake owed at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert!(
        matches!(&came, Err(Failed::NotBuilt(what)) if what == pool),
        "{came:?}"
    );
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert!(pass.bells().is_empty(), "{:?}", pass.bells());
}

/// A wake granted while one principal served its address is held as a pool's once a registration
/// of another principal serves it too, and called at no door: which principal's card decided it is
/// no longer one.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door; ana asks a wake at `agent/run/k0`;
/// another principal then registers `agent/run/k0`, giving no card and opening no door; the
/// courier passes at 0 (§3.4: "several runtimes run at one address, which is a pool"; §8.4, rule
/// 7).
///
/// Expected behavior:
/// - the wake is granted;
/// - the pass at 0 calls nothing, and holds the task as a pool's.
#[test]
fn a_wake_whose_address_a_second_principal_comes_to_serve_is_held_as_a_pool_s() {
    let mut world = World::new("wakes-pool-later", waking());
    world.act("owner", None, shared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, decision) = asked(&mut world, at("run/k0"), "wake me");
    registered(world.act("other", None, by_prefix("run/k0")));

    world.at(0);
    let pass = world.react().unwrap();

    let held: Vec<(Id, &str)> = (pass.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let pool = "a wake called at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert_eq!(decision, Some(Decision::Granted));
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert_eq!(held, [(task, pool)]);
}

/// A wake called once is held as a pool's at its next call once a registration of a second
/// principal serves its address: the hold applies to every call, not the first alone.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door, a wait of 30 seconds; ana asks a
/// wake at `agent/run/k0`, and the courier passes at 0, no door answering; another principal then
/// registers `agent/run/k0`, giving no card and opening no door; the courier passes at 90, when the
/// wake is due again (§3.4; §8.4, rules 7 and 9).
///
/// Expected behavior:
/// - call 1 is recorded at 0;
/// - the pass at 90 calls nothing, and holds the task as a pool's.
#[test]
fn a_wake_called_once_is_held_as_a_pool_s_at_its_next_call_once_a_second_principal_serves() {
    let mut world = World::new("wakes-pool-again", waking());
    world.act("owner", None, shared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, _) = asked(&mut world, at("run/k0"), "wake me");
    let first = calls(&world, &[0]);
    registered(world.act("other", None, by_prefix("run/k0")));

    world.at(90);
    let again = world.react().unwrap();

    let held: Vec<(Id, &str)> = (again.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let pool = "a wake called at an address that the registrations of several principals serve, a \
                pool (§3.4; §8.4, rule 7)";
    assert_eq!(first, [Some(1)]);
    assert!(again.calls().is_empty(), "{:?}", again.calls());
    assert_eq!(held, [(task, pool)]);
}

/// A wake is called at the door of the registration that serves its address at the call only where
/// that registration's own card says it may be woken: where one whose card says it may not be
/// woken comes to serve the address after the grant, the wake is held, and its door is not called.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`,
/// its card saying it is woken when asked, and opens its door; ana asks a wake at `agent/run/k0`,
/// which `agent/run` serves; the runtime then registers `agent/run/k0`, its card saying it may not
/// be woken, and opens that door, which now serves the address; the courier passes at 0 (§3.1;
/// §8.4, rule 7: "and then only where the card says that the receiver may be woken").
///
/// Expected behavior:
/// - the wake is granted;
/// - the pass at 0 calls nothing, and holds the task: the card at the door that serves its address
///   says it may not be woken.
#[test]
fn a_wake_is_never_called_at_a_door_whose_own_card_says_it_may_not_be_woken() {
    let mut world = World::new("wakes-not-at-the-call", waking());
    world.act("owner", None, shared()).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, decision) = asked(&mut world, at("run/k0"), "wake me");
    let key = registered(world.act("runtime", None, by_prefix("run/k0")));
    carded_as(&world, "runtime", &key, Waking::Not);
    opened(&world, "runtime", &key);

    world.at(0);
    let pass = world.react().unwrap();

    let held: Vec<(Id, &str)> = (pass.held().iter())
        .map(|held| (held.fact.clone(), held.words))
        .collect();
    let unwakeable = "a wake called at a door whose registration's card says what runs there may \
                      not be woken (§8.4, rule 7)";
    assert_eq!(decision, Some(Decision::Granted));
    assert!(pass.calls().is_empty(), "{:?}", pass.calls());
    assert!(held.contains(&(task, unwakeable)), "{held:?}");
}

/// The words of a wake held because its serving registration opens no door where another does.
const ELSEWHERE: &str = "a wake called at an address whose serving registration opens no door, \
                         where another registration that covers it opens one (§3.1; §8.4, rule 7)";

/// A wake is called only at the door of the registration whose card it was decided by, the one
/// that serves its address: where that one opens no door and another registration over the
/// address does, the wake is held as not built and never called at the other's door, and it is
/// called once its own door opens.
///
/// Scenario: the role `agent` matched by prefix, of two places; in two worlds the runtime
/// registers `agent/run`, then `agent/run/k0`. In one, `agent/run`'s card says it is woken when
/// asked and `agent/run/k0`'s that it may not be woken, and ana asks a wake at `agent/run/k0/x`,
/// which `agent/run`, begun first, serves; in the other, the cards the other way round, ana asks a
/// wake at `agent/run/k0`, which it serves. In each, only the door of the registration that does
/// not serve the address is open; the courier passes at 0; the serving registration's door opens at
/// 10, and the courier passes (§3.1; §3.4: "the door of the principal"; §8.4, rule 7).
///
/// Expected behavior:
/// - in each, the wake is granted; the pass at 0 calls nothing and holds the task, its serving
///   registration opening no door where another does;
/// - the pass at 10 calls it once, at the serving registration's door.
#[test]
fn a_wake_is_called_only_at_the_door_of_the_registration_whose_card_decided_it() {
    let made = [("run/k0/x", true), ("run/k0", false)].map(|(to, nested)| {
        let mut world = World::new(&format!("wakes-elsewhere-{nested}"), waking());
        world.act("owner", None, shared()).unwrap();
        world.act("ana", None, by_prefix("ana")).unwrap();
        let (wide, narrow) = if nested {
            (Waking::WhenAsked, Waking::Not)
        } else {
            (Waking::Not, Waking::WhenAsked)
        };
        let run = registered(world.act("runtime", None, by_prefix("run")));
        carded_as(&world, "runtime", &run, wide);
        let key = registered(world.act("runtime", None, by_prefix("run/k0")));
        carded_as(&world, "runtime", &key, narrow);
        let (serving, elsewhere) = if nested { (run, key) } else { (key, run) };
        opened(&world, "runtime", &elsewhere);
        let (task, decision) = asked(&mut world, at(to), "wake me");
        let named = |id: &Id| match id {
            id if *id == serving => "serving",
            id if *id == task => "the task",
            _ => "another",
        };

        world.at(0);
        let first = world.react().unwrap();
        world.at(10);
        opened(&world, "runtime", &serving);
        let then = world.react().unwrap();

        let doors = |pass: &Pass| -> Vec<&str> {
            (pass.calls().iter())
                .map(|call| named(&call.door.registration))
                .collect()
        };
        let held: Vec<(&str, &str)> = (first.held().iter())
            .map(|held| (named(&held.fact), held.words))
            .collect();
        (decision, doors(&first), held, doors(&then))
    });

    let one = (
        Some(Decision::Granted),
        Vec::new(),
        vec![("the task", ELSEWHERE)],
        vec!["serving"],
    );
    assert_eq!(made, [one.clone(), one]);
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
        (&call.task, &call.key, call.attempt, call.counts_until),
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
/// (`Setting::new`), serves it, and each send asks bo for a wake: ana's at 0 and at 10, then every
/// 900 seconds until her seventh; carl's every 900 seconds from 5400, six of them; and dan's at
/// 10800 (§6.7, the row `wakes`: "12 a day; a fold of 15 minutes", and "Each principal has a share
/// of one half").
///
/// Expected behavior:
/// - ana's first is granted, and the one at 10 folded into it;
/// - her next five are granted, and her seventh, past her half of 12, deferred by the share;
/// - carl's six are granted, the address's twelfth among them;
/// - dan's, the thirteenth of the day, is deferred by the guard.
#[test]
fn a_space_served_under_no_wake_lines_meets_their_defaults_once_served_again() {
    let mut world = World::new("wakes-defaults", lines());
    world.act("owner", None, declare()).unwrap();
    for who in ["ana", "carl", "dan"] {
        world.act(who, None, register(who)).unwrap();
    }
    let bo = registered(world.act("bo", None, register("bo")));
    carded(&world, "bo", &bo);
    let restarted = world.restarted();
    let mut ask = |who: &str, now: u64| {
        world.at(now);
        let Stated::Send(mut stated) = send(agent("bo"), &format!("{who} at {now}")) else {
            panic!("a send");
        };
        stated.wake = true;
        match world.act_in(
            &restarted,
            "work",
            who,
            Some(agent(who)),
            Stated::Send(stated),
        ) {
            Ok(Admission::Landed { verdict, .. }) => {
                verdict.receipt.and_then(|receipt| receipt.wake)
            }
            other => panic!("the send did not land: {other:?}"),
        }
    };

    let first = [ask("ana", 0), ask("ana", 10)];
    let ana: Vec<_> = (1..=6).map(|n| ask("ana", 900 * n)).collect();
    let carl: Vec<_> = (6..=11).map(|n| ask("carl", 900 * n)).collect();
    let dan = ask("dan", 10_800);

    let granted = Some(Decision::Granted);
    assert_eq!(first, [granted, Some(Decision::Folded)]);
    assert_eq!(ana[..5], [granted; 5]);
    assert_eq!(ana[5], Some(Decision::Deferred(Deferral::Share)));
    assert_eq!(carl, [granted; 6]);
    assert_eq!(dan, Some(Decision::Deferred(Deferral::Guard)));
}
