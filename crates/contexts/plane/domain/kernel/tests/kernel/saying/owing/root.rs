// SPDX-License-Identifier: Apache-2.0
//! A cancel of the root (§4.7): a message with several copies, which a cancel names to act on
//! every copy, decided by admission over a space that answers from its own state.

use munus_kernel::acts::{Canceling, Stated, Taking};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::on::Report;
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::NotBuilt;
use munus_kernel::shape::ledger::{Digest, Effect, Id, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::seats::{Breaks, Lease, Seat};
use munus_kernel::shape::task::{By, Canceled, Ending, Task};
use munus_kernel::shape::turn::{Item, Served};

use crate::saying::acts::{AGENTS, bare, by, refusal, words};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// The id `text`.
fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// A send of `content` to `to` in `copies` copies, with `deadline` where it states one.
fn sending(to: &Seat, content: &str, copies: u32, deadline: Option<u64>) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to.clone()),
        content: Digest(content.to_owned()),
        deadline: deadline.map(Time),
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: None,
        context: None,
        reply_by: None,
        copies,
        set: None,
        wake: false,
        plan: false,
    })
}

/// A cancel of the message `message`, the root of its copies.
fn root(message: &str) -> Stated {
    Stated::Cancel(Canceling::Message(id(message)))
}

/// The ending a task closed with, where it has closed.
fn ending(world: &World, task: &str) -> Option<Ending> {
    match world.task(&id(task)) {
        Some(Task::Closed(closed)) => Some(closed.ending),
        Some(Task::Gated(_) | Task::Waiting(_) | Task::Taken(_) | Task::Working(_)) | None => None,
    }
}

/// A cancel of the root, by its sender, ends every copy still open in one entry, and tells the
/// sender each ending.
///
/// Scenario: in a space where ana and bo bind `review/space`, a seat of two places, cy sends `x`
/// there in two copies, `message-1` opening `task-1` and `task-2`; bo cancels `message-1`; ana
/// takes `task-1` and completes it by a report; cy cancels `message-1`, and cancels it again; cy
/// sends `y` to bo, and says `z` to bo about that task, a joined message, `message-3`, which opens
/// no task, and cancels `message-3`; and cy cancels `message-9`, which is no message (§1.1, §4.1,
/// §4.3, §4.7, §7).
///
/// Expected behavior:
/// - bo's cancel is refused `not_owed`;
/// - cy's first cancel records one entry, `cancel` stating `canceled`, whose effects name `task-2`
///   alone; `task-2` ends `canceled`, and `task-1` stays completed by its report;
/// - cy's head is served each copy's ending, `task-1`'s and then `task-2`'s;
/// - cy's second cancel is refused `closed`;
/// - the cancel of a message that opened no task is refused `not_owed`;
/// - the cancel of a message that does not exist stops as not built.
#[test]
fn a_cancel_of_the_root_ends_every_open_copy_in_one_entry() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let review = seat("review", "space");
    let cy = seat("agent", "cy");
    world.must("cy", Some(cy.clone()), sending(&review, "x", 2, None));

    let other = by(&mut world, "bo", root("message-1"));
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    let report = Stated::Report(Report {
        task: id("task-1"),
        completion: true,
    });
    world.must("ana", Some(seat("agent", "ana")), report);
    let canceled = by(&mut world, "cy", root("message-1"));
    let again = by(&mut world, "cy", root("message-1"));
    let bo = seat("agent", "bo");
    world.must("cy", Some(cy.clone()), sending(&bo, "y", 1, None));
    let mut joined = sending(&bo, "z", 1, None);
    if let Stated::Send(send) = &mut joined {
        send.about = Some(Topic::Fact(id("task-3")));
    }
    world.must("cy", Some(cy.clone()), joined);
    let unowed = by(&mut world, "cy", root("message-3"));
    let missing = by(&mut world, "cy", root("message-9"));

    assert_eq!(other, Ok(Err(refusal("not_owed"))));
    assert_eq!(words(&canceled), [(Act::Cancel, vec![bare("canceled")])]);
    let effects = canceled.map(|came| came.map(|verdict| verdict.act.map(|entry| entry.effects)));
    assert_eq!(effects, Ok(Ok(Ok(vec![Effect::from(id("task-2"))]))));
    assert_eq!(
        ending(&world, "task-2"),
        Some(Ending::Canceled(Canceled::Party))
    );
    assert_eq!(
        ending(&world, "task-1"),
        Some(Ending::Completed(By::Report))
    );
    let told = |task: &str| Served {
        seat: cy.clone(),
        word: Item::Ending,
        fact: id(task),
    };
    assert_eq!(
        world.state.heads.get(&cy).cloned().unwrap_or_default(),
        [told("task-1"), told("task-2")]
    );
    assert_eq!(again, Ok(Err(refusal("closed"))));
    assert_eq!(unowed, Ok(Err(refusal("not_owed"))));
    assert_eq!(
        missing,
        Err(NotBuilt("an act on a message that does not exist"))
    );
}

/// A cancel of the root whose author's registration has lapsed by its time is refused after the
/// lapse.
///
/// Scenario: `agent` states a lease of 3 that work breaks; cy sends `x` to `review/space`, a seat
/// of two places that ana and bo bind, in two copies; at 6 cy cancels the root, `message-1`
/// (§8.1, steps 3 and 4).
///
/// Expected behavior:
/// - the cancel is refused `not_holder`;
/// - the plane's `end` of cy's registration, `lapsed`, is the last entry recorded, and both copies
///   stay waiting.
#[test]
fn a_cancel_of_the_root_whose_author_s_registration_lapsed_is_refused_after_the_lapse() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let review = seat("review", "space");
    world.must(
        "cy",
        Some(seat("agent", "cy")),
        sending(&review, "x", 2, None),
    );
    if let Some(role) = world.state.roles.get_mut(&name("agent")) {
        role.lease = Some(Lease {
            silence: Time(3),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(6);

    let canceled = by(&mut world, "cy", root("message-1"));

    assert_eq!(canceled, Ok(Err(refusal("not_holder"))));
    let last = world
        .state
        .entries
        .last()
        .map(|entry| (entry.act, entry.declared.said.clone()));
    assert_eq!(
        last,
        Some((Act::Reaction(Reaction::End), vec![bare("lapsed")]))
    );
    for copy in ["task-1", "task-2"] {
        assert!(
            matches!(world.task(&id(copy)), Some(Task::Waiting(_))),
            "{copy}"
        );
    }
}

/// A cancel of the root ends first each copy whose deadline has come, and cancels the rest.
///
/// Scenario: cy sends `x` to `review/space`, a seat of two places that ana and bo bind, in two
/// copies whose deadline is 100; cy amends `task-1`'s deadline to 1,000; at 200 cy cancels the
/// root, `message-1`, and cancels it again (§4.7; §8.1, step 4).
///
/// Expected behavior:
/// - the cancel's step records first the plane's `end` of `task-2`, `expired`, and then its own
///   entry, `cancel` stating `canceled`, naming `task-1` alone;
/// - `task-2` ends `expired` and `task-1` `canceled`;
/// - the second cancel is refused `closed`.
#[test]
fn a_cancel_of_the_root_ends_first_each_copy_whose_deadline_has_come() {
    let mut world = World::new(&AGENTS, &AGENTS[..2]);
    let review = seat("review", "space");
    let cy = Some(seat("agent", "cy"));
    world.must("cy", cy.clone(), sending(&review, "x", 2, Some(100)));
    let later = Stated::Amend(Amend {
        task: id("task-1"),
        deadline: Time(1_000),
    });
    world.must("cy", cy, later);
    world.now = Time(200);

    let canceled = by(&mut world, "cy", root("message-1"));
    let again = by(&mut world, "cy", root("message-1"));

    assert_eq!(
        words(&canceled),
        [
            (Act::Reaction(Reaction::End), vec![bare("expired")]),
            (Act::Cancel, vec![bare("canceled")]),
        ]
    );
    let named: Vec<Vec<Effect>> = match &canceled {
        Ok(Ok(verdict)) => verdict
            .entries()
            .map(|entry| entry.effects.clone())
            .collect(),
        Ok(Err(_)) | Err(_) => Vec::new(),
    };
    assert_eq!(
        named,
        [
            vec![Effect::from(id("task-2"))],
            vec![Effect::from(id("task-1"))]
        ]
    );
    assert_eq!(ending(&world, "task-2"), Some(Ending::Expired));
    assert_eq!(
        ending(&world, "task-1"),
        Some(Ending::Canceled(Canceled::Party))
    );
    assert_eq!(again, Ok(Err(refusal("closed"))));
}
