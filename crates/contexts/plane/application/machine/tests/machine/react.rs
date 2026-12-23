// SPDX-License-Identifier: Apache-2.0
//! The courier's pass through the machine (§8.2): what the kernel's `React` records of what has
//! fallen due, committed as one step; nothing, where nothing has; the ends of holds before the
//! ends of tasks; a pass whose head moved before its commit, decided again; and a hold whose role
//! an amendment changed, due by the role as amended; and a start's reaction to a restore through
//! the store's port (`restored`).

mod restored;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::shape::ledger::{Id, Outcome, Time};
use kernel::shape::seats::{Breaks, Lease};
use munus_machine::{Admission, Failed, Pass};

use crate::moving::Point;
use crate::space::{
    World, agent, answered, declare, declare_for, lines, made, principal, register, send,
};

/// A space where the owner declared `agent` as `declared` and `bo` and `ana` each took a seat of
/// it, and ana sent bo `status?` at 0, with a deadline of 5.
fn sent(name: &str, declared: Stated) -> World {
    let mut world = World::new(name, lines());
    let mut status = send(agent("bo"), "status?");
    if let Stated::Send(send) = &mut status {
        send.deadline = Some(Time(5));
    }
    for (who, seat, stated) in [
        ("owner", None, declared),
        ("bo", None, register("bo")),
        ("ana", None, register("ana")),
        ("ana", Some(agent("ana")), status),
    ] {
        assert!(matches!(
            world.act(who, seat, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world
}

/// A pass commits what the kernel records of what has fallen due as one step, and a pass after
/// it finds nothing due and writes nothing.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 6, and again
/// at once (§5; §8.2, step 4).
///
/// Expected behavior:
/// - the first pass lands, and the ledger holds what it was and then the pass's one entry, the
///   plane's `end` of `task-1` under the id `end:task-1/expired:1:1`, due at 5;
/// - the second is quiet, and the ledger reads as after the first.
#[test]
fn a_pass_commits_what_fell_due_as_one_step_and_one_after_it_writes_nothing() {
    let world = sent("pass-lands", declare());
    let before = world.ledger();
    world.at(6);

    let first = world.react();
    let after = world.ledger();
    let second = world.react();

    let Ok(Pass::Landed { reacted, .. }) = first else {
        panic!("not landed: {first:?}");
    };
    assert_eq!(after, [before, reacted.due.clone()].concat());
    let ended: Vec<_> = (reacted.due.iter())
        .map(|entry| (entry.id.clone(), entry.outcome))
        .collect();
    assert_eq!(
        ended,
        [(
            Id("end:task-1/expired:1:1".to_owned()),
            Outcome::Applied { due: Time(5) }
        )]
    );
    assert_eq!(second, Ok(Pass::Quiet));
    assert_eq!(world.ledger(), after);
}

/// A pass with nothing due is quiet, and writes nothing.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 4 (§8.2).
///
/// Expected behavior:
/// - the pass is quiet, and the ledger reads as before it.
#[test]
fn a_pass_with_nothing_due_is_quiet_and_writes_nothing() {
    let world = sent("quiet", declare());
    let before = world.ledger();
    world.at(4);

    let came = world.react();

    assert_eq!(came, Ok(Pass::Quiet));
    assert_eq!(world.ledger(), before);
}

/// Each entry's id and what it applied, for the plane's entries of a pass.
fn applied(due: &[kernel::shape::ledger::Entry]) -> Vec<(String, Outcome)> {
    (due.iter())
        .map(|entry| (entry.id.0.clone(), entry.outcome))
        .collect()
}

/// A pass ends the holds whose term has come before the task whose deadline has, as one step, each
/// at its own due time.
///
/// Scenario: the owner declared `agent` with a term of 3; bo and ana each took a seat, and ana
/// sent bo `status?` with a deadline of 5, all at 0; the courier passes at 6, when both holds and
/// the task have fallen due; no task was in hand under either hold (§3.2; §8.2, steps 1 and 4).
///
/// Expected behavior:
/// - the pass lands, and the ledger holds what it was and then the pass's three entries: the
///   plane's `end` of bo's hold and of ana's, each due at 3, in the order of their takes, and then
///   of `task-1`, due at 5.
#[test]
fn a_pass_ends_the_holds_whose_term_has_come_before_the_task_whose_deadline_has() {
    let world = sent("termed", declare_for(Some(3)));
    let before = world.ledger();
    world.at(6);

    let came = world.react();

    let Ok(Pass::Landed { reacted, .. }) = came else {
        panic!("not landed: {came:?}");
    };
    assert_eq!(world.ledger(), [before, reacted.due.clone()].concat());
    let at = |due| Outcome::Applied { due: Time(due) };
    assert_eq!(
        applied(&reacted.due),
        [
            ("end:hold-1:1".to_owned(), at(3)),
            ("end:hold-2:1".to_owned(), at(3)),
            ("end:task-1/expired:1:1".to_owned(), at(5)),
        ]
    );
}

/// The owner's declaration of the role `agent`, each hold of which lapses after `silence` seconds
/// that no work breaks.
fn leased(silence: u64) -> Stated {
    let mut stated = declare();
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut stated {
        declaration.lease = Some(Lease {
            silence: Time(silence),
            breaks: Breaks::Work,
        });
    }
    stated
}

/// A hold whose role's lease an amendment shortened falls due by the lease as amended: the pass
/// meets its end, and not the end of the lease it was taken under.
///
/// Scenario: the owner declared `agent` with a lease of 20 and bo took a seat of it at 0; at 1
/// the owner amended `agent` to a lease of 5; the courier passes at 10, when bo's registration
/// has lapsed by the amended lease and not by the lease it was taken under (§3.3; §8.2, step 1).
///
/// Expected behavior:
/// - the amendment lands;
/// - the pass lands the registration's end, the plane's one entry, due at 5 by the amended lease,
///   where a pass that read the old due time would be quiet;
/// - the ledger reads as before the pass, and then that entry.
#[test]
fn a_hold_whose_role_s_lease_an_amendment_shortened_falls_due_by_the_amended_lease() {
    let mut world = World::new("amended", lines());
    for (who, stated) in [("owner", leased(20)), ("bo", register("bo"))] {
        assert!(matches!(
            world.act(who, None, stated),
            Ok(Admission::Landed { .. })
        ));
    }
    world.at(1);
    let amended = world.act("owner", None, leased(5));
    let before = world.ledger();
    world.at(10);

    let came = world.react();

    assert!(
        matches!(amended, Ok(Admission::Landed { .. })),
        "{amended:?}"
    );
    let Ok(Pass::Landed { reacted, .. }) = came else {
        panic!("not landed: {came:?}");
    };
    assert_eq!(
        applied(&reacted.due),
        [("end:hold-1:1".to_owned(), Outcome::Applied { due: Time(5) })]
    );
    assert_eq!(world.ledger(), [before, reacted.due].concat());
}

/// A pass whose head an act moved between its reads and its commit decides again at the head the
/// act left, and lands what is still due there, after the act.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; just before the pass's commit at 6,
/// cy takes his agent's seat through another machine on the same store (§8.2; §9, clause 3).
///
/// Expected behavior:
/// - the pass lands;
/// - the ledger ends with cy's take and then the plane's `end` of `task-1`, each once.
#[test]
fn a_pass_whose_head_an_act_moved_before_its_commit_decides_again_and_lands_after_it() {
    let world = sent("pass-moved", declare());
    let other = world.another();
    world.machine.store().arm(Point::Commit, move || {
        let taking = made("cy", None, "act-cy", register("cy"));
        let came = answered(other.admit(&principal("cy"), &taking, b"content"));
        assert!(matches!(came, Ok(Admission::Landed { .. })), "{came:?}");
    });
    world.at(6);

    let came = world.react();

    assert!(matches!(came, Ok(Pass::Landed { .. })), "{came:?}");
    let last: Vec<String> = (world.ledger().iter().rev().take(2))
        .map(|entry| entry.id.0.clone())
        .collect();
    assert_eq!(last, ["end:task-1/expired:1:1", "act-cy"]);
    let ends = (world.ledger().iter())
        .filter(|entry| entry.id.0.starts_with("end:task-1"))
        .count();
    assert_eq!(ends, 1);
}

/// A pass whose head another writer's pass moved after its first read commits against the head
/// it read at, not the one the other left: it decides again, finds what the other recorded, and
/// records nothing twice.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; at 6, just after the pass's first
/// read, which fixes the head its reads are made at, another machine on the same store passes
/// over the space (§8.2; §9, clause 3).
///
/// Expected behavior:
/// - the pass is quiet;
/// - the ledger holds the `end` of `task-1` once, the other's.
#[test]
fn a_pass_another_writer_s_pass_beat_decides_again_and_records_nothing_twice() {
    let world = sent("pass-beaten", declare());
    let other = world.another();
    world.machine.store().arm(Point::Read(1), move || {
        assert!(matches!(answered(other.react()), Ok(Pass::Landed { .. })));
    });
    world.at(6);

    let came = world.react();

    assert_eq!(came, Ok(Pass::Quiet));
    let ends = (world.ledger().iter())
        .filter(|entry| entry.id.0.starts_with("end:task-1"))
        .count();
    assert_eq!(ends, 1);
}

/// A pass whose head another writer's pass moved before any one of its reads, those its decision
/// rests on and those its step's keys make alike, commits against no head but the one its first
/// read pinned: it decides again, finds what the other recorded, and records nothing twice.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 6, in one
/// space for each of the four reads the pass makes, with another machine's pass on the same store
/// armed to come in before that read, the first included (§8.2; §9, clause 3).
///
/// Expected behavior:
/// - in each, the pass is quiet;
/// - in each, the ledger holds the `end` of `task-1` once, the other's.
#[test]
fn a_pass_another_writer_s_pass_beat_before_any_of_its_reads_records_nothing_twice() {
    let came: Vec<(Result<Pass, Failed>, usize)> = (0..4)
        .map(|read| {
            let world = sent(&format!("pass-beaten-at-{read}"), declare());
            let other = world.another();
            world.machine.store().arm(Point::Read(read), move || {
                assert!(matches!(answered(other.react()), Ok(Pass::Landed { .. })));
            });
            world.at(6);
            let came = world.react();
            let ends = (world.ledger().iter())
                .filter(|entry| entry.id.0.starts_with("end:task-1"))
                .count();
            (came, ends)
        })
        .collect();

    assert!(
        (came.iter()).all(|(came, ends)| *came == Ok(Pass::Quiet) && *ends == 1),
        "{came:?}"
    );
}

/// A pass reads nothing between the reads its decision rests on and its commit, so its commit
/// holds the head those reads were made at, and a writer that comes in after them moves it.
///
/// Scenario: ana sent bo `status?` at 0 with a deadline of 5; the courier passes at 6, with another
/// machine's pass on the same store armed to come in before the pass's sixth read; the pass makes
/// five, for its decision, the count of tasks gated at bo's seat, where the deadline frees a place,
/// among them, and for its step's keys (§6.7; §8.2; §9, clause 3).
///
/// Expected behavior:
/// - the pass lands, and the other writer never comes in;
/// - the ledger holds the `end` of `task-1` once.
#[test]
fn a_pass_reads_nothing_between_its_decision_and_its_commit() {
    let world = sent("pass-read-once", declare());
    let other = world.another();
    let came_in = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&came_in);
    world.machine.store().arm(Point::Read(5), move || {
        flag.store(true, Ordering::SeqCst);
        assert!(matches!(answered(other.react()), Ok(Pass::Landed { .. })));
    });
    world.at(6);

    let came = world.react();

    assert!(matches!(came, Ok(Pass::Landed { .. })), "{came:?}");
    assert!(!came_in.load(Ordering::SeqCst));
    let ends = (world.ledger().iter())
        .filter(|entry| entry.id.0.starts_with("end:task-1"))
        .count();
    assert_eq!(ends, 1);
}
