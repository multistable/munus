// SPDX-License-Identifier: Apache-2.0
//! What lands, told for a host's log: each entry once, in the ledger's order, with the task it is
//! on and each task it ended, from the place the telling begins at; an act on a task that had
//! ended ends nothing; a failure leaves no entry out and tells none twice; a place too old begins
//! at the head; and each of two machines on one store tells what lands through either. The loop is polled by hand, over
//! the courier's bell of the tests' seam, which no courier takes.

use std::cell::RefCell;
use std::pin::pin;
use std::task::Poll;

use kernel::acts::{Canceling, Stated};
use kernel::saying::on::Refuse;
use kernel::saying::send::Topic;
use kernel::shape::ledger::{Name, Time};
use munus_machine::follow::{self, Nudge, Through};
use munus_machine::{Failed, Landed, Machine, TaskEnded};
use serde_json::json;
use store::{Anchor, Beside, Error, Followers, Ledger};
use wire::{ActName, Content, Detail, Ending};

use super::wait::{Nudged, act, poll, sent};

mod several;
mod tasks;
use crate::showing::{id, landed};
use crate::space::{World, agent, answer, answered, send, take};

/// Returns the entry at `revision` of the space's ledger as the log is told it, where it is of the
/// act `act`, made as a seat of `made_as`, by its id's digest, or with no id where it is the
/// plane's, on no task, and opened and ended nothing.
fn said(world: &World, revision: usize, act: ActName, made_as: Option<&str>) -> Landed {
    let entry = &world.ledger()[revision - 1];
    assert_eq!(entry.revision.0, u64::try_from(revision).unwrap());
    Landed {
        act,
        id: made_as.map(|_| Content::new(json!(entry.id.0)).digest().unwrap()),
        revision: entry.revision.0,
        made_as: made_as.map(str::to_owned),
        task: None,
        to: Vec::new(),
        opened: Vec::new(),
        ended: Vec::new(),
    }
}

/// `task` ended as `ending` after `seconds`, with the detail `detail`.
fn ended(task: &str, ending: Ending, detail: Option<Detail>, seconds: u64) -> Vec<TaskEnded> {
    vec![TaskEnded {
        task: task.to_owned(),
        ending,
        detail,
        seconds,
    }]
}

/// Returns what `machine` tells of what landed after `through`.
fn told<S: Ledger + Beside + Followers, A: Anchor>(
    machine: &Machine<S, A>,
    through: &Through,
) -> Result<Vec<Landed>, Failed> {
    let mut each = Vec::new();
    answered(machine.tell_on(through, &mut |landed| each.push(landed))).map(|()| each)
}

/// Returns the revision of each of `each`, and of the entry that ended each task among them.
fn places(each: &[Landed]) -> (Vec<u64>, Vec<(u64, String)>) {
    let ended = each.iter().flat_map(|landed| {
        (landed.ended.iter()).map(|ended| (landed.revision, ended.task.clone()))
    });
    (
        each.iter().map(|landed| landed.revision).collect(),
        ended.collect(),
    )
}

/// A send of `content` from `who` to `to`, about `task-1`.
fn word(to: &str, content: &str) -> Stated {
    let mut stated = send(agent(to), content);
    if let Stated::Send(send) = &mut stated {
        send.about = Some(Topic::Fact(id("task-1")));
    }
    stated
}

/// Makes an act by `who` as its own seat, under the id `name`, which lands.
fn lands(machine: &Nudged, who: &str, name: &str, stated: Stated) {
    landed(act(machine, who, Some(agent(who)), name, stated));
}

/// Each entry that lands is told once, in the ledger's order, with its words, its roles, the task
/// it is on, the ids of what it opened and the task it ended, and nothing a caller chose; what
/// landed before the telling began never is.
///
/// Scenario: `ana` has sent `status?` to `agent/bo`, opening `task-1`, the fourth entry of the
/// space's ledger, at 0; then the telling begins. At 40 `bo` takes the task, ana says a word about
/// it and bo a word back, and ana sends `ping?` to `agent/bo`; at 90 bo answers `task-1`, which the
/// plane's `end` follows; and what landed is told, then told again.
///
/// Expected behavior:
/// - the six entries from the fifth on are told, asserted whole: the take holds `task-1`, each word
///   opened the message by which it joined, ana's send opened `task-4`, each send is to the role
///   `agent`, and the `end`, of no seat and with no id, ended `task-1` by its answer after 90
///   seconds; each is on the one task it names, ana's send on `task-4` and every other on
///   `task-1`;
/// - told again, there is nothing.
#[test]
fn each_entry_is_told_once_in_order_from_where_the_telling_began() {
    let (world, machine, _bells) = sent("told once", None);
    let through = answered(machine.present()).unwrap();
    world.at(40);
    lands(&machine, "bo", "take", take("task-1"));
    lands(&machine, "ana", "word", word("bo", "a word"));
    lands(&machine, "bo", "back", word("ana", "a word back"));
    lands(&machine, "ana", "ping?", send(agent("bo"), "ping?"));
    world.at(90);
    lands(&machine, "bo", "answer", answer("task-1"));

    let each = told(&machine, &through);
    let again = told(&machine, &through);

    let to = |revision, opened: &str, task: &str| Landed {
        task: Some(task.to_owned()),
        to: vec!["agent".to_owned()],
        opened: vec![opened.to_owned()],
        ..said(&world, revision, ActName::Send, Some("agent"))
    };
    let taken = Landed {
        task: Some("task-1".to_owned()),
        opened: vec!["task-1".to_owned()],
        ..said(&world, 5, ActName::Take, Some("agent"))
    };
    let answer = Landed {
        task: Some("task-1".to_owned()),
        ..said(&world, 9, ActName::Answer, Some("agent"))
    };
    let end = Landed {
        task: Some("task-1".to_owned()),
        ended: ended("task-1", Ending::Completed, Some(Detail::Answer), 90),
        ..said(&world, 10, ActName::End, None)
    };
    assert_eq!(
        each,
        Ok(vec![
            taken,
            to(6, "message-2", "task-1"),
            to(7, "message-3", "task-1"),
            to(8, "task-4", "task-4"),
            answer,
            end,
        ])
    );
    assert_eq!(again, Ok(Vec::new()));
}

/// A word whose message is no longer the last to join its task is told with its own message, and
/// a task that ended while its entry waited to be told is ended by the entry that ended it alone.
///
/// Scenario: `bo` took `task-1`; the telling begins, then ana says two words about the task, bo
/// refuses it as `failed` 30 seconds after it opened, and only then is it all told.
///
/// Expected behavior:
/// - each of ana's words names its own message, the first the one that joined first;
/// - the refusal, which no `end` of the plane's follows, is on the task and ended it, and neither
///   word did.
#[test]
fn an_entry_told_late_names_what_was_its_own() {
    let (world, machine, _bells) = sent("told late", None);
    lands(&machine, "bo", "take", take("task-1"));
    let through = answered(machine.present()).unwrap();
    lands(&machine, "ana", "first", word("bo", "first"));
    lands(&machine, "ana", "second", word("bo", "second"));
    world.at(30);
    let refuse = Stated::Refuse(Refuse {
        task: id("task-1"),
        reason: Some(Name("failed".to_owned())),
    });
    lands(&machine, "bo", "refuse", refuse);

    let each = told(&machine, &through).unwrap();

    let opened: Vec<&[String]> = each.iter().map(|landed| landed.opened.as_slice()).collect();
    assert_eq!(
        opened,
        [
            &["message-2".to_owned()][..],
            &["message-3".to_owned()],
            &[]
        ]
    );
    let refused = Landed {
        task: Some("task-1".to_owned()),
        ended: ended("task-1", Ending::Refused, Some(Detail::Failed), 30),
        ..said(&world, 8, ActName::Refuse, Some("agent"))
    };
    assert_eq!(each.last(), Some(&refused));
    assert_eq!(places(&each).1, [(8, "task-1".to_owned())]);
}

/// A task is ended once, by its cancel, and the answer that comes after ends nothing.
///
/// Scenario: `bo` took `task-1`; the telling begins; ana cancels the task at 20, which no `end` of
/// the plane's follows, and bo, who held it, answers it at 25, which lands as late.
///
/// Expected behavior:
/// - the two entries are told, asserted whole, each on `task-1`: the cancel ended it, with no
///   detail, after 20 seconds, and the late answer ended nothing.
#[test]
fn an_answer_after_a_cancel_ends_no_task_again() {
    let (world, machine, _bells) = sent("ended once", None);
    lands(&machine, "bo", "take", take("task-1"));
    let through = answered(machine.present()).unwrap();
    world.at(20);
    let cancel = Stated::Cancel(Canceling::Task(id("task-1")));
    lands(&machine, "ana", "cancel", cancel);
    world.at(25);
    lands(&machine, "bo", "late", answer("task-1"));

    let each = told(&machine, &through);

    let canceled = Landed {
        task: Some("task-1".to_owned()),
        ended: ended("task-1", Ending::Canceled, None, 20),
        ..said(&world, 6, ActName::Cancel, Some("agent"))
    };
    let late = Landed {
        task: Some("task-1".to_owned()),
        ..said(&world, 7, ActName::Answer, Some("agent"))
    };
    assert_eq!(each, Ok(vec![canceled, late]));
}

/// The loop tells what landed at each nudge, and a failure of the store leaves no entry out and
/// tells none twice: the call again goes on from the last entry told.
///
/// Scenario: the telling begins after `ana`'s send, `task-1`'s deadline at 600, and its loop is
/// polled; bo takes the task and the loop is polled; then the store fails the read of its time
/// after the next entries are told: ana says a word about the task, and the loop is polled. While no
/// loop runs, bo says a word back. The loop is started again over the same place and polled; the
/// clock moves to 601, the courier passes, and it is polled once more.
///
/// Expected behavior:
/// - before anything lands, nothing is told and the loop waits;
/// - the failed loop ends with the store's `unavailable`, having told the take and ana's word;
/// - the loop started again tells bo's word, then the expiry, whose `end` ended `task-1` after 600
///   seconds, and each entry from the fifth to the eighth is told once.
#[test]
fn a_failure_of_the_store_leaves_no_entry_out_and_tells_none_twice() {
    let (world, machine, bells) = sent("told on", Some(600));
    let through = answered(machine.present()).unwrap();
    let each = RefCell::new(Vec::new());
    let telling = || {
        let landed = |by: Time| bells.nudged_any(by);
        follow::tell(&machine, landed, &through, |landed| {
            each.borrow_mut().push(landed);
        })
    };

    let failed = {
        let mut first = pin!(telling());
        let waits = poll(first.as_mut()).is_pending();
        let before = each.borrow().len();
        assert_eq!((waits, before), (true, 0));
        lands(&machine, "bo", "take", take("task-1"));
        assert!(poll(first.as_mut()).is_pending());
        assert_eq!(places(&each.borrow()).0, [5]);
        lands(&machine, "ana", "word", word("bo", "a word"));
        machine.store().fail_times(1);
        poll(first.as_mut())
    };
    lands(&machine, "bo", "back", word("ana", "a word back"));
    let mut second = pin!(telling());
    let goes_on = poll(second.as_mut()).is_pending();
    world.at(601);
    answered(machine.react()).unwrap();
    let still = poll(second.as_mut()).is_pending();

    assert_eq!(failed, Poll::Ready(Failed::Store(Error::Unavailable)));
    assert!(goes_on && still);
    let each = each.borrow();
    assert_eq!(
        places(&each),
        (vec![5, 6, 7, 8], vec![(8, "task-1".to_owned())])
    );
    assert_eq!(
        each.last().map(|last| last.ended.clone()),
        Some(ended("task-1", Ending::Expired, None, 600))
    );
}

/// A feed that fails halfway leaves what it had not given to the next telling, which begins where
/// the one that failed stopped, however far the ledger has gone.
///
/// Scenario: the telling begins after `ana`'s send; bo takes `task-1` and answers it; the store's
/// pages are one entry long, and the second it is asked for fails. The loop is polled, then started
/// again over the same place and polled.
///
/// Expected behavior:
/// - the first loop ends with the store's `unavailable`, having told the take alone;
/// - the second tells the answer and its `end`, and waits.
#[test]
fn a_feed_that_fails_halfway_is_told_on_from_where_it_stopped() {
    let (_world, machine, bells) = sent("told halfway", None);
    let through = answered(machine.present()).unwrap();
    lands(&machine, "bo", "take", take("task-1"));
    lands(&machine, "bo", "answer", answer("task-1"));
    machine.store().short_pages(1);
    machine.store().fail_feed(2);
    let mut each = Vec::new();
    let mut telling = || {
        let landed = |by: Time| bells.nudged_any(by);
        let telling = follow::tell(&machine, landed, &through, |one| each.push(one));
        let came = poll(pin!(telling).as_mut());
        (came, places(&std::mem::take(&mut each)))
    };

    let failed = telling();
    let on = telling();

    let unavailable = Poll::Ready(Failed::Store(Error::Unavailable));
    assert_eq!(failed, (unavailable, (vec![5], Vec::new())));
    let ended = vec![(7, "task-1".to_owned())];
    assert_eq!(on, (Poll::Pending, (vec![6, 7], ended)));
}

/// A place too old for the feed, as after a restore, is moved to the head, from which the telling
/// goes on; and pages shorter than it asked for, as the port allows, leave no entry out.
///
/// Scenario: the telling begins after `ana`'s send; bo takes `task-1`, and the store says once that
/// the place is too old; then, the store's pages one entry long, bo answers the task.
///
/// Expected behavior:
/// - the first telling tells nothing;
/// - the next tells the answer and its `end`, the sixth and the seventh entries, and no take.
#[test]
fn a_place_too_old_begins_at_the_head_and_short_pages_leave_nothing_out() {
    let (_world, machine, _bells) = sent("too old to tell", None);
    let through = answered(machine.present()).unwrap();
    lands(&machine, "bo", "take", take("task-1"));
    machine.store().too_old(1);

    let too_old = told(&machine, &through);
    machine.store().short_pages(1);
    lands(&machine, "bo", "answer", answer("task-1"));
    let after = told(&machine, &through).unwrap();

    assert_eq!(too_old, Ok(Vec::new()));
    assert_eq!(places(&after), (vec![6, 7], vec![(7, "task-1".to_owned())]));
}

/// Two machines on one store each tell every entry that lands while they tell, whichever of them
/// it landed through: the feed names none.
///
/// Scenario: the telling of two machines of the space begins after `ana`'s send; bo takes `task-1`
/// through the first and answers it through the second.
///
/// Expected behavior:
/// - each tells the take, the answer and its `end`, and the same.
#[test]
fn each_of_two_machines_on_one_store_tells_what_lands_through_either() {
    let (world, machine, _bells) = sent("told by two", None);
    let other = world.restarted();
    let both = [&machine, &other].map(|one| answered(one.present()).unwrap());
    lands(&machine, "bo", "take", take("task-1"));
    lands(&other, "bo", "answer", answer("task-1"));

    let first = told(&machine, &both[0]).unwrap();
    let second = told(&other, &both[1]).unwrap();

    assert_eq!(places(&first).0, [5, 6, 7]);
    assert_eq!(first, second);
}
