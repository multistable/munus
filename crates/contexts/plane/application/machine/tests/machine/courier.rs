// SPDX-License-Identifier: Apache-2.0
//! The courier's loop through the machines of two spaces on one store (§8.2): one pass over each
//! space the due list names, safe to make twice, and once a call though its items stand on two
//! pages; a space whose pass holds what is not built and lands the rest, never ahead of the others
//! under a limit; a call
//! read on from where the last stopped; a store whose list does not read on, which ends the call
//! as a fault; and a pass whose commit's answer is lost, or whose head another writer moved,
//! which records nothing twice. The clock is the test's own. The loop run on the seam, and what
//! starts its passes, is in `courier/woken.rs`; a bell rung through the door's port, in
//! `courier/rung.rs`; a wake owed whatever becomes of its task, and the card it is decided by, in
//! `courier/wakes.rs`; a question whose time to reply ran out, in `courier/unanswered.rs`.

use kernel::acts::rule::Rule;
use kernel::acts::{Canceling, Stated, Taking};
use kernel::doors::open::{Describe, Open};
use kernel::seats::declare::Declaration;
use kernel::seats::door::{Carding, Opening};
use kernel::seats::take::Take;
use kernel::shape::hand::Carries;
use kernel::shape::ledger::{Id, Name, Space, Time};
use kernel::shape::parties::Credential;
use kernel::shape::seats::{Card, Eligible, Match, Places, Seat, Waking};
use munus_machine::courier::{Passed, Passes};
use munus_machine::{Admission, Failed, Machine, Pass};
use store::Due;
use store_suite::Point as Lost;

use crate::moving::{Point, Shared};
use crate::space::{Store, World, agent, answered, declare, lines, principal, send};

mod answered;
mod blocked;
mod capped;
pub(crate) mod doors;
mod left;
mod many;
mod prefixed;
mod queued;
mod reported;
mod retried;
mod rung;
mod served;
mod unanswered;
mod wakes;
mod woken;

/// The second space's name.
const PLAY: &str = "play";

/// The seat of the role `agent` at `point` in the space `play`.
fn played(point: &str) -> Seat {
    in_play("agent", point)
}

/// The seat of the role `role` at `point` in the space `play`.
fn in_play(role: &str, point: &str) -> Seat {
    Seat {
        space: Space(Name(PLAY.to_owned())),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    }
}

/// The owner's declaration of the role `edit`, whose seats are paths each hold covers by a prefix,
/// any principal eligible, of two places, so that two principals may serve one address.
fn claim() -> Stated {
    Stated::Rule(Rule::Role {
        name: Name("edit".to_owned()),
        declaration: Declaration {
            keys: Some(true),
            eligible: Some(Eligible::Any),
            places: Some(Places {
                lower: 1,
                upper: Some(2),
            }),
            carries: Vec::new(),
            lease: None,
            term: None,
            delay: None,
            matching: Some(Match::Prefix),
            keepalive: None,
        },
    })
}

/// Opens `who`'s door on `registration` in `play`, whose card says that what runs there is woken when
/// asked.
fn wakeable(play: &Machine<Store, Shared>, who: &str, registration: &str) {
    let opening = Opening {
        credential: Credential(who.to_owned()),
        registration: Id(registration.to_owned()),
        address: Name("http://127.0.0.1/door".to_owned()),
        carries: Carries::Bell,
        wait: None,
        at_once: None,
    };
    let carding = Carding {
        credential: Credential(who.to_owned()),
        registration: Id(registration.to_owned()),
        card: Card {
            repeat_safe: false,
            shared_state: false,
            wait: None,
            waking: Waking::WhenAsked,
        },
    };
    let carded = answered(play.signal::<Describe>(&principal(who), &carding));
    let opened = answered(play.signal::<Open>(&principal(who), &opening));
    assert!(matches!(carded.map(|heard| heard.kept), Ok(Ok(Some(_)))));
    assert!(matches!(opened.map(|heard| heard.kept), Ok(Ok(Some(_)))));
}

/// `send` asking for a wake.
fn waking(mut stated: Stated) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.wake = true;
    }
    stated
}

/// `send` with a deadline of `deadline`.
fn by(mut stated: Stated, deadline: u64) -> Stated {
    if let Stated::Send(send) = &mut stated {
        send.deadline = Some(Time(deadline));
    }
    stated
}

/// What `play` holds beside its task.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Play {
    /// Nothing more.
    Plain,
    /// The owner's [`claim`], the prefix `a` of it that cy took, his door open and woken when asked,
    /// and two wakes that ana asked for at 3, at `edit/a/1` and `edit/a/2`, each owed from then
    /// though she canceled its task; then di took the prefix too, so that each is owed at a pool,
    /// whose wake is not built (§8.4, rule 7).
    Stuck,
}

/// Two spaces on one store, `work` and `play`, in each of which the owner declared `agent`, bo and
/// ana each took its seat, and ana sent bo `status?`: in `work` with a deadline of 5, and in
/// `play` with a deadline of 8, `play` holding what `stuck` says beside; all at 0.
fn two(name: &str, stuck: Play) -> (World, Machine<Store, Shared>) {
    two_at(name, stuck, 5, 8)
}

/// The two spaces of [`two`], `work`'s task due at `work_by` and `play`'s at `play_by`.
fn two_at(name: &str, stuck: Play, work_by: u64, play_by: u64) -> (World, Machine<Store, Shared>) {
    let mut world = World::new(name, lines());
    let play = world.serving(PLAY);
    for (who, seat, stated) in [
        ("owner", None, declare()),
        ("bo", None, take(agent("bo"))),
        ("ana", None, take(agent("ana"))),
        (
            "ana",
            Some(agent("ana")),
            by(send(agent("bo"), "status?"), work_by),
        ),
    ] {
        assert!(matches!(
            world.act(who, seat, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    let acts = [
        ("owner", None, declare()),
        ("bo", None, take(played("bo"))),
        ("ana", None, take(played("ana"))),
        (
            "ana",
            Some(played("ana")),
            by(send(played("bo"), "status?"), play_by),
        ),
    ];
    for (who, seat, stated) in acts {
        acted(&mut world, &play, who, seat, stated);
    }
    if stuck == Play::Stuck {
        world.at(3);
        let edited = take(in_play("edit", "a"));
        acted(&mut world, &play, "owner", None, claim());
        acted(&mut world, &play, "cy", None, edited.clone());
        wakeable(&play, "cy", "hold-3");
        for (point, task) in [("a/1", "task-2"), ("a/2", "task-3")] {
            let wake = waking(send(in_play("edit", point), task));
            let cancel = Stated::Cancel(Canceling::Task(Id(task.to_owned())));
            acted(&mut world, &play, "ana", Some(played("ana")), wake);
            acted(&mut world, &play, "ana", Some(played("ana")), cancel);
        }
        acted(&mut world, &play, "di", None, edited);
        world.at(0);
    }
    (world, play)
}

/// Makes `stated` as `who`, as `seat` where one is given, through `play`, which lands it.
fn acted(
    world: &mut World,
    play: &Machine<Store, Shared>,
    who: &str,
    seat: Option<Seat>,
    stated: Stated,
) {
    let came = world.act_in(play, PLAY, who, seat, stated);
    assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
}

/// A take of `seat` in its taker's own name.
fn take(seat: Seat) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat,
        incarnation: None,
    }))
}

/// Each space's name and whether its pass landed, was quiet, held what it met, or what it stopped
/// or failed at.
fn told(passes: &Passes) -> Vec<(String, String)> {
    (passes.spaces.iter())
        .map(|Passed { space, pass }| {
            let came = match pass {
                Ok(pass @ Pass::Landed { .. }) if !pass.held().is_empty() => {
                    format!("landed, held {}", pass.held().len())
                }
                Ok(Pass::Landed { .. }) => "landed".to_owned(),
                Ok(Pass::Quiet) => "quiet".to_owned(),
                Ok(Pass::Held(held)) => format!("held {}", held.len()),
                Err(failed) => format!("{failed:?}"),
            };
            (space.0.0.clone(), came)
        })
        .collect()
}

/// Where a call stopped short of the list's end: the space and the due time of its last item.
fn stopped(passes: &Passes) -> Option<(String, u64)> {
    (passes.more.as_ref()).map(|item| (item.space.0.0.clone(), item.at.0))
}

/// How a pass told of `play`'s two wakes owed at a pool, which are not built: it holds the task of
/// each, and records nothing else.
const HELD: &str = "held 2";

/// How a pass told of the same two wakes, held, beside what else it landed.
const LANDED_HELD: &str = "landed, held 2";

/// The pair of `space` and `came`, owned.
fn pair(space: &str, came: &str) -> (String, String) {
    (space.to_owned(), came.to_owned())
}

/// One pass over the spaces lands what is due in each, in the order the due list names them, and a
/// pass after it finds nothing due and writes nothing.
///
/// Scenario: in `work` ana sent bo a task due at 5, and in `play` one due at 8, both on one store;
/// the courier's loop passes at 10 over the two machines, and again at once (§8.2).
///
/// Expected behavior:
/// - the first pass lands `work` and then `play`, the list read short of its limit, and says it
///   passed at 10;
/// - each space's ledger gains one entry, the plane's `end` of its task;
/// - the second pass names no space, says it passed at 10, and neither ledger changes.
#[test]
fn one_pass_lands_what_is_due_in_each_space_and_one_after_it_finds_nothing() {
    let (world, play) = two("passes", Play::Plain);
    let (work_before, play_before) = (world.ledger(), world.ledger_in(PLAY));
    world.at(10);

    let first = world.courier(&[&world.machine, &play], None, 100).unwrap();
    let (work_after, play_after) = (world.ledger(), world.ledger_in(PLAY));
    let second = world.courier(&[&world.machine, &play], None, 100).unwrap();

    assert_eq!(told(&first), [pair("work", "landed"), pair(PLAY, "landed")]);
    assert_eq!((first.at, first.more), (Time(10), None));
    assert_eq!(
        (work_after.len(), play_after.len()),
        (work_before.len() + 1, play_before.len() + 1)
    );
    assert_eq!(
        second,
        Passes {
            at: Time(10),
            ..Passes::default()
        }
    );
    assert_eq!(
        (world.ledger(), world.ledger_in(PLAY)),
        (work_after, play_after)
    );
}

/// A space whose pass meets what the machine has not built holds what met it, and lands the rest:
/// the other space's pass lands too, and what was held is never written, now or at the next pass,
/// and stays due.
///
/// Scenario: as above, but two wakes are owed in `play` from 3, at addresses that the registrations
/// of two principals serve, a pool, whose wake is not built; the loop passes at 10, and again at
/// once (§8.2; §8.4, rule 7).
///
/// Expected behavior:
/// - the first pass holds `play`'s two wakes and lands its task's end at 8, `play` named first as the
///   two fell due first, and lands `work`;
/// - the second holds the two again and names nothing else;
/// - `play`'s ledger gains the one end, and nothing of the two.
#[test]
fn a_space_whose_pass_meets_what_is_not_built_holds_it_and_lands_the_rest() {
    let (world, play) = two("loop-stopped", Play::Stuck);
    let play_before = world.ledger_in(PLAY);
    world.at(10);

    let first = world.courier(&[&world.machine, &play], None, 100).unwrap();
    let second = world.courier(&[&world.machine, &play], None, 100).unwrap();

    assert_eq!(
        told(&first),
        [pair(PLAY, LANDED_HELD), pair("work", "landed")]
    );
    assert_eq!(told(&second), [pair(PLAY, HELD)]);
    assert_eq!(world.ledger_in(PLAY).len(), play_before.len() + 1);
}

/// A call that stops at its limit of spaces says where it stopped, and the calls read on from it
/// reach the rest.
///
/// Scenario: as in the first test; the loop is called at 10 three times, at most one space each,
/// each call read on from where the one before stopped (§8.2).
///
/// Expected behavior:
/// - the first call lands `work` alone, and stops at `work`'s task, due at 5;
/// - the second lands `play`, and stops at `play`'s task, due at 8, its limit met again;
/// - the third names no space, and says it read the list to its end.
#[test]
fn a_call_stopped_at_its_limit_says_where_and_the_next_calls_read_on_from_it() {
    let (world, play) = two("loop-limited", Play::Plain);
    world.at(10);

    let mut from: Option<Due> = None;
    let mut seen = Vec::new();
    for _ in 0..3 {
        let passes = (world.courier(&[&world.machine, &play], from.as_ref(), 1)).unwrap();
        from.clone_from(&passes.more);
        seen.push((told(&passes), stopped(&passes)));
    }

    assert_eq!(
        seen,
        [
            (vec![pair("work", "landed")], Some(("work".to_owned(), 5))),
            (vec![pair(PLAY, "landed")], Some((PLAY.to_owned(), 8))),
            (Vec::new(), None),
        ]
    );
}

/// A space stuck at what is not built, its items first on the due list and enough to fill a
/// page, never holds back the space after it: one call passes it once, reads on past it, and
/// passes the other.
///
/// Scenario: as in the last test but one, so that the list holds `play`'s two wakes at 3,
/// `work`'s task at 5 and `play`'s at 8; the loop is called at 10 at most two spaces (§8.2).
///
/// Expected behavior:
/// - `play` holds the two and lands its task's end, and `work` lands, in the one call;
/// - the call reads the list to its end: `play`'s task, the one item after `work`'s, ended in
///   `play`'s own pass.
#[test]
fn a_stuck_space_filling_a_page_never_holds_back_the_space_after_it() {
    let (world, play) = two("crowded", Play::Stuck);
    world.at(10);

    let passes = (world.courier(&[&world.machine, &play], None, 2)).unwrap();

    assert_eq!(
        told(&passes),
        [pair(PLAY, LANDED_HELD), pair("work", "landed")]
    );
    assert_eq!(stopped(&passes), None);
}

/// Calls of one space each, read on from where the last stopped, pass the space after a stuck
/// one: the stuck space holds the list's first place, and never the others' turn, since a call
/// reads past the items of the space the last one stopped at.
///
/// Scenario: as in the last test; the loop is called at 10 three times, at most one space each,
/// each call read on from where the one before stopped (§8.2).
///
/// Expected behavior:
/// - the first call holds `play`'s two wakes and lands its task's end, and stops at the first of
///   the two;
/// - the second reads past the other, lands `work`, and stops at `work`'s task;
/// - the third, read on from there, finds nothing after it, `play`'s task having ended, and says
///   it read the list to its end.
#[test]
fn calls_read_on_from_where_the_last_stopped_pass_the_space_after_a_stuck_one() {
    let (world, play) = two("turns", Play::Stuck);
    world.at(10);

    let mut from: Option<Due> = None;
    let mut seen = Vec::new();
    for _ in 0..3 {
        let came = world.courier(&[&world.machine, &play], from.as_ref(), 1);
        from = (came.as_ref().ok()).and_then(|passes| passes.more.clone());
        seen.push(came.map(|passes| (told(&passes), stopped(&passes))));
    }

    assert_eq!(
        seen,
        [
            Ok((vec![pair(PLAY, LANDED_HELD)], Some((PLAY.to_owned(), 3)))),
            Ok((vec![pair("work", "landed")], Some(("work".to_owned(), 5)))),
            Ok((Vec::new(), None)),
        ]
    );
}

/// A space whose items stand on two pages of one call is passed once in it: the call reads past
/// its items on the later page too.
///
/// Scenario: as in the stuck-space test, but `play`'s task is due at 8 and `work`'s at 9, so that
/// the list holds `play`'s two wakes at 3, which fill the first page of two, and then `play`'s task
/// and `work`'s on the second; the loop is called at 10 at most two spaces (§8.2).
///
/// Expected behavior:
/// - `play` is passed once, holding the two and landing its task's end, and `work` lands, in the
///   one call; `play` is not passed again at its task on the second page.
#[test]
fn a_space_on_two_pages_of_a_call_is_passed_once_in_it() {
    let (world, play) = two_at("pages", Play::Stuck, 9, 8);
    world.at(10);

    let came = world.courier(&[&world.machine, &play], None, 2);

    assert_eq!(
        came.map(|passes| told(&passes)),
        Ok(vec![pair(PLAY, LANDED_HELD), pair("work", "landed")])
    );
}

/// A store whose due list does not read on ends the call as a fault naming both items, and never
/// holds the loop: each item the loop reads must come after the one before it.
///
/// Scenario: as in the stuck-space test, `play`'s two wakes at 3 filling a page of two; the store
/// the loop reads gives the list from its start whatever item it is asked after, and answers at
/// most a fixed number of pages; the loop is called at 10 at most two spaces (§8.2).
///
/// Expected behavior:
/// - the call ends as a fault: the store gave the first of `play`'s two after the second, which is not
///   after it in the list's order; so it ends at the second page, long before the store stops
///   answering.
#[test]
fn a_store_whose_due_list_does_not_read_on_ends_the_call_as_a_fault() {
    let (world, play) = two("unmoved", Play::Stuck);
    world.at(10);
    world.machine.store().reads_from_the_start();

    let came = world.courier(&[&world.machine, &play], None, 2);

    assert_eq!(
        came,
        Err(Failed::Fault(
            "the store's due list gave `task-2` of `play` at 3 after `task-3` of `play` at 3, \
             which is not after it in the list's order"
                .to_owned()
        ))
    );
}

/// A call that meets its limit of spaces at the list's last item says it read the list to its end,
/// so that its caller begins again from the start.
///
/// Scenario: as in the last test, but the loop is called at 7, before `play`'s task falls due, so
/// that the list holds `play`'s two wakes at 3 and `work`'s task at 5; at most two spaces, a page
/// of two items (§8.2).
///
/// Expected behavior:
/// - `play` holds the two and records nothing, and `work` lands, its second space at the list's
///   last item;
/// - the call says it read the list to its end.
#[test]
fn a_call_that_meets_its_limit_at_the_list_s_last_item_says_it_read_to_the_end() {
    let (world, play) = two("ended", Play::Stuck);
    world.at(7);

    let passes = (world.courier(&[&world.machine, &play], None, 2)).unwrap();

    assert_eq!(
        (told(&passes), stopped(&passes)),
        (vec![pair(PLAY, HELD), pair("work", "landed")], None)
    );
}

/// A pass whose commit's answer is lost is unsure, and the pass after it finds its step landed:
/// the end is recorded once.
///
/// Scenario: as in the first test; the answer to `work`'s next commit is lost; the loop passes at
/// 10, and again at once (§8.2; §9, clause 3).
///
/// Expected behavior:
/// - the first pass is unsure for `work` and lands `play`;
/// - the second names no space, and says it passed at 10;
/// - `work`'s ledger holds the `end` of `task-1` once.
#[test]
fn a_pass_whose_commit_s_answer_is_lost_records_its_end_once() {
    let (world, play) = two("the answer to a pass lost", Play::Plain);
    world.machine.store().inner().arm(Lost::BeforeTheAnswer);
    world.at(10);

    let first = world.courier(&[&world.machine, &play], None, 100).unwrap();
    let second = world.courier(&[&world.machine, &play], None, 100).unwrap();

    assert_eq!(
        told(&first),
        [pair("work", "Unsure(Unavailable)"), pair(PLAY, "landed")]
    );
    assert_eq!(
        second,
        Passes {
            at: Time(10),
            ..Passes::default()
        }
    );
    let ends = (world.ledger().iter())
        .filter(|entry| entry.id.0.starts_with("end:task-1"))
        .count();
    assert_eq!(ends, 1);
}

/// A pass whose head another writer moved before its commit decides again from the store, finds
/// what the other recorded, and records nothing twice.
///
/// Scenario: as in the first test; just before `work`'s commit, another machine serving `work` on
/// the same store passes over it; the loop passes at 10 (§8.2).
///
/// Expected behavior:
/// - the loop's pass of `work` is quiet, and `play` lands;
/// - `work`'s ledger holds the `end` of `task-1` once, the other writer's.
#[test]
fn a_pass_another_writer_beat_decides_again_and_records_nothing_twice() {
    let (world, play) = two("raced", Play::Plain);
    let other = world.another();
    world.machine.store().arm(Point::Commit, move || {
        assert!(matches!(answered(other.react()), Ok(Pass::Landed { .. })));
    });
    world.at(10);

    let passes = world.courier(&[&world.machine, &play], None, 100).unwrap();

    assert_eq!(told(&passes), [pair("work", "quiet"), pair(PLAY, "landed")]);
    let ends = (world.ledger().iter())
        .filter(|entry| entry.id.0.starts_with("end:task-1"))
        .count();
    assert_eq!(ends, 1);
}

/// A space the due list names that no machine given serves is a fault of its own, and the other
/// spaces pass.
///
/// Scenario: as in the first test; the loop passes at 10 with `work`'s machine alone (§8.2).
///
/// Expected behavior:
/// - `work` lands, and `play` is told as a fault that names it, its ledger unchanged.
#[test]
fn a_space_no_machine_given_serves_is_a_fault_of_its_own() {
    let (world, _) = two("unserved", Play::Plain);
    let play_before = world.ledger_in(PLAY);
    world.at(10);

    let passes = world.courier(&[&world.machine], None, 100).unwrap();

    let unserved = Failed::Fault(
        "the space `play` has something due, and no machine given serves it".to_owned(),
    );
    assert_eq!(told(&passes)[0], pair("work", "landed"));
    assert_eq!(passes.spaces[1].pass, Err(unserved));
    assert_eq!(world.ledger_in(PLAY), play_before);
}

/// A pass whose head an act moved before its commit decides again from the store, and lands what
/// is still due.
///
/// Scenario: as in the first test; just before `work`'s commit, cy takes his agent's seat in
/// `work` through another machine on the same store; the loop passes at 10 (§8.2).
///
/// Expected behavior:
/// - the loop lands `work` and `play`;
/// - `work`'s ledger holds cy's take and then the `end` of `task-1`.
#[test]
fn a_pass_whose_head_an_act_moved_decides_again_and_lands() {
    let (world, play) = two("loop-moved", Play::Plain);
    let other = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let made = crate::space::made("cy", None, "act-cy", take(agent("cy")));
        let came = answered(other.admit(&crate::space::principal("cy"), &made, b"content"));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    });
    world.at(10);

    let passes = world.courier(&[&world.machine, &play], None, 100).unwrap();

    assert_eq!(
        told(&passes),
        [pair("work", "landed"), pair(PLAY, "landed")]
    );
    let last: Vec<String> = (world.ledger().iter().rev().take(2))
        .map(|entry| entry.id.0.clone())
        .collect();
    assert_eq!(last, ["end:task-1/expired:1:1", "act-cy"]);
}
