// SPDX-License-Identifier: Apache-2.0
//! P2, P4, P11, P12 and P16 held on walks drawn from a seed, each step an act through admission
//! over a space that answers from its own state (§11).

use munus_kernel::acts::{Answering, Canceling, Stated, Taking, Witnessed};
use munus_kernel::saying::amend::Amend;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::send::{Addressed, Send, Topic};
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Amount, Digest, Id, Meter, Time};
use munus_kernel::shape::parties::Party;
use munus_kernel::shape::seats::Seat;

use crate::ledger::seeded::Seeded;
use crate::saying::properties::{p2, p4, p11, p12, p16};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// A message of `content` to `to` about `task`, with a time to reply by or none.
fn about(to: Seat, content: u64, task: Id, reply_by: Option<Time>) -> Stated {
    Stated::Send(Send {
        to: Addressed::Seat(to),
        content: Digest(format!("{content}")),
        deadline: None,
        expires: None,
        budget: Vec::new(),
        turn: None,
        parent: None,
        about: Some(Topic::Fact(task)),
        context: None,
        reply_by,
        copies: 1,
        set: None,
        wake: false,
        plan: false,
    })
}

/// The seat a message about `task` is drawn to: its sender, its address, or an agent.
fn party(world: &World, seeded: &mut Seeded, task: &Id) -> Seat {
    let found = world.task(task);
    let sender = found.and_then(|found| match task::sender(task::envelope(found)) {
        Some(Party::Seat(seat)) => Some(seat.clone()),
        Some(Party::Selection(_) | Party::Scope(_) | Party::Plane(_)) | None => None,
    });
    let address = found.map(|found| task::to(found).clone());
    let drawn = seeded.below(3);
    let other = seat("agent", seeded.pick(&AGENTS).unwrap_or(&"cy"));
    match drawn {
        0 => sender.unwrap_or(other),
        1 => address.unwrap_or(other),
        _ => other,
    }
}

/// How many walks, and how many acts each makes.
const WALKS: u64 = 120;
const STEPS: usize = 40;

/// The agents of a walk; the first two also hold `review/space`.
pub const AGENTS: [&str; 3] = ["ana", "bo", "cy"];

/// Makes one act drawn from `seeded` in `world`: a send, with a budget or none, to an agent's
/// seat or to `review/space`; a take of a task; a report on it or a completion; an answer; a
/// refusal, with a reason of a class or of none; a cancel; an amendment of its deadline; a cost;
/// a turn pulled, shown and attended; or a message about a task to its sender, its address or an
/// agent, with a time to reply by or none. Who makes it, and on which task, are drawn too.
pub fn step(world: &mut World, seeded: &mut Seeded) {
    let who = *seeded.pick(&AGENTS).unwrap_or(&"ana");
    let me = seat("agent", who);
    let ids: Vec<Id> = world
        .tasks()
        .iter()
        .map(|found| task::id(found).clone())
        .collect();
    let task = seeded
        .pick(&ids)
        .cloned()
        .unwrap_or_else(|| Id("task-0".to_owned()));
    let to = match seeded.below(4) {
        0 => seat("review", "space"),
        _ => seat("agent", seeded.pick(&AGENTS).unwrap_or(&"bo")),
    };
    let stated = match seeded.below(12) {
        10 | 11 => {
            let to = party(world, seeded, &task);
            let reply_by = seeded.one_in(2).then(|| Time(seeded.below(1_000)));
            about(to, seeded.below(3), task, reply_by)
        }
        0 | 1 => Stated::Send(Send {
            to: Addressed::Seat(to),
            content: Digest(format!("{}", seeded.below(3))),
            deadline: None,
            expires: None,
            budget: if seeded.one_in(2) {
                vec![(Meter(name("money")), Amount(seeded.amount(20)))]
            } else {
                Vec::new()
            },
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        }),
        2 => Stated::Take(Taking::Task(task)),
        3 => Stated::Report(Report {
            task,
            completion: seeded.one_in(2),
        }),
        4 => Stated::Answer(Answering::Task(task)),
        5 => Stated::Refuse(Refuse {
            task,
            reason: seeded.one_in(4).then(|| name("busy")),
        }),
        6 => Stated::Cancel(Canceling::Task(task)),
        7 => Stated::Amend(Amend {
            task,
            deadline: Time(seeded.below(3) * 1_000_000),
        }),
        8 => Stated::Witness(Witnessed::Cost(Cost {
            task,
            meter: Meter(name("money")),
            amount: Amount(seeded.amount(8) - 1),
        })),
        _ => {
            let held: Vec<&Id> = ids
                .iter()
                .filter(|id| world.task(id).is_some_and(|found| task::to(found) == &me))
                .collect();
            let turn = format!("turn-{}", world.acts);
            world.pull(who, &me, &turn, &held);
            world.shown_through(who, &me);
            Stated::Attend(name(&turn))
        }
    };
    let _ = world.act(who, Some(me), stated);
}

/// On walks of acts through admission drawn from a seed, P2, P4, P11, P12 and P16 hold after every
/// step.
///
/// Scenario: 120 walks, each from its own seed, of 40 acts each in a space of three agents, two
/// of which hold `review/space` (§4.3 to §4.6, §11): sends with a budget or none, takes, reports
/// and completions, answers, refusals with a reason of a class or of none, cancels, amendments,
/// costs, turns pulled, shown and attended, and messages about a task to its sender, its address
/// or an agent, with a time to reply by or none, each by an agent and on a task drawn from the
/// seed; each act is admitted, refused or stops as not built, and is folded by the kernel's
/// `apply`.
///
/// Expected behavior:
/// - after each step, every open task is with the plane or one custodian under a hold, has no
///   ending, and every closed task has exactly one (P2);
/// - no closed task changes, and no task ends twice (P4);
/// - no task is `working` without an agent's act on it that takes it on (P11);
/// - every task names a message, no message is owed twice at one address, no joined message is
///   owed, and no message has an end (P12);
/// - every message joined to an open task is to one of its two parties and was served to that
///   party's head as `joined` (P16);
/// - the walks reach more than 100 closed tasks, more than 20 at work, more than 80 messages
///   joined to open tasks and more than 10 questions open.
#[test]
fn on_a_walk_through_admission_p2_p4_p11_p12_and_p16_hold_after_every_step() {
    let mut reached = (0, 0, 0, 0);
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        for at in 0..STEPS {
            let before = world.state.clone();
            step(&mut world, &mut seeded);
            let broke = p2(&world.state)
                .and_then(|()| p4(&before, &world.state))
                .and_then(|()| p11(&world.state))
                .and_then(|()| p12(&world.state))
                .and_then(|()| p16(&world.state));
            assert_eq!(broke, Ok(()), "seed {seed}, step {at}");
        }
        for found in world.tasks() {
            match task::position(found) {
                task::Position::Closed => reached.0 += 1,
                task::Position::Working => reached.1 += 1,
                task::Position::InputRequired => reached.3 += 1,
                task::Position::Gated
                | task::Position::Waiting
                | task::Position::Taken
                | task::Position::SetAside => {}
            }
            if task::open(found) {
                reached.2 += task::history(found).joined.len();
            }
        }
    }
    assert!(
        reached.0 > 100 && reached.1 > 20 && reached.2 > 80 && reached.3 > 10,
        "the walks reached {reached:?}"
    );
}
