// SPDX-License-Identifier: Apache-2.0
//! P2, P4 and P6 held on walks of copies under a line, drawn from a seed, each step an act through
//! admission over a space that answers from its own state (§4.7, §11).

use munus_kernel::acts::{Answering, Canceling, Releasing, Stated, Taking};
use munus_kernel::saying::on::{Refuse, Report};
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Ending, Rest, Set};

use super::{id, lined, review};
use crate::ledger::seeded::Seeded;
use crate::saying::acts::AGENTS;
use crate::saying::properties::{p2, p4, p6};
use crate::saying::world::World;
use crate::talk::seat;

/// How many walks, and how many acts each makes.
const WALKS: u64 = 120;
const STEPS: usize = 30;

/// The lines a send is drawn under.
const LINES: [ClosingRule; 6] = [
    ClosingRule::One,
    ClosingRule::KOfN(1),
    ClosingRule::KOfN(2),
    ClosingRule::Majority,
    ClosingRule::All,
    ClosingRule::None,
];

/// Makes one act drawn from `seeded` in `world`, after the clock moves on by up to 150: a send of
/// two copies to `review/space` under a line with `rest` `cancel` or `detach`, by cy or di; a take
/// of a task; a completion report; an answer; a refusal; a release; a cancel of a task; or a cancel
/// of a set. Which task or set it names is drawn too, and who makes it: a holder of `review/space`,
/// ana or bo, for an act on a task, and any agent for a cancel.
fn step(world: &mut World, seeded: &mut Seeded) {
    world.now = Time(world.now.0 + seeded.below(150));
    let who = *seeded.pick(&AGENTS).unwrap_or(&"ana");
    let tasks: Vec<Id> = world
        .tasks()
        .iter()
        .map(|found| task::id(found).clone())
        .collect();
    let sets: Vec<Id> = world
        .state
        .facts
        .iter()
        .filter(|(_, fact)| matches!(fact, Fact::Set(_)))
        .map(|(id, _)| id.clone())
        .collect();
    let task = seeded.pick(&tasks).cloned().unwrap_or_else(|| id("task-0"));
    let stated = match seeded.below(12) {
        0 | 1 => {
            let line = *seeded.pick(&LINES).unwrap_or(&ClosingRule::One);
            let rest = if seeded.one_in(3) {
                Rest::Detach
            } else {
                Rest::Cancel
            };
            let mut sent = lined(&review(), 2, line, rest);
            if let Stated::Send(send) = &mut sent {
                send.deadline = Some(Time(world.now.0 + 600));
            }
            let sender = if seeded.one_in(2) { "cy" } else { "di" };
            let _ = world.act(sender, Some(seat("agent", sender)), sent);
            return;
        }
        2..=4 => Stated::Take(Taking::Task(task)),
        5 => Stated::Report(Report {
            task,
            completion: true,
        }),
        6 => Stated::Answer(Answering::Task(task)),
        7 | 8 => Stated::Refuse(Refuse { task, reason: None }),
        9 => Stated::Release(Releasing::Task(task)),
        10 => Stated::Cancel(Canceling::Task(task)),
        _ => Stated::Cancel(Canceling::Set(
            seeded.pick(&sets).cloned().unwrap_or_else(|| id("set-0")),
        )),
    };
    // An act on a copy is drawn of a holder of its seat, a cancel of any agent.
    let holder = *seeded.pick(&AGENTS[..2]).unwrap_or(&"ana");
    let by = match stated {
        Stated::Cancel(_) => who,
        Stated::Rule(_)
        | Stated::Take(_)
        | Stated::Send(_)
        | Stated::Ask(_)
        | Stated::Report(_)
        | Stated::Answer(_)
        | Stated::Refuse(_)
        | Stated::Amend(_)
        | Stated::Attend(_)
        | Stated::Witness(_)
        | Stated::Assign(_)
        | Stated::Release(_)
        | Stated::Revoke(_)
        | Stated::Apply(_) => holder,
    };
    let _ = world.act(by, Some(seat("agent", by)), stated);
}

/// On walks of copies under a line through admission, drawn from a seed, P2, P4 and P6 hold after
/// every step.
///
/// Scenario: 120 walks, each from its own seed, of 30 acts each in a space of four agents, two of
/// which, ana and bo, hold `review/space`, a seat of two places (§4.7, §11): sends of two copies
/// there by cy or di under a line of `one`, `k_of_n` of 1 or 2, `majority`, `all` or `none`, with
/// `rest` `cancel` or `detach` and a deadline 600 on; takes, completion reports, answers, refusals,
/// releases, each by ana or bo, and cancels of a task and of a set, by any agent, on a task or a set
/// drawn from the seed, the clock moving on by up to 150 before each; each act is admitted, refused
/// or stops as not built, and is folded by the kernel's `apply`.
///
/// Expected behavior:
/// - after each step, every open task is with the plane or one custodian, and every closed task has
///   exactly one ending (P2);
/// - no closed task changes, and no task ends twice (P4);
/// - no closed set changes what it closed with, none counts a principal twice, each is closed by
///   one entry at most and its sender told one ending where it closed and none of a copy (P6);
/// - the walks close sets `completed`, `refused`, `expired` and `canceled`, more than 20 of each
///   but `refused`, which needs every copy ended with the line unmet, and of that at least one.
#[test]
fn on_walks_of_copies_under_a_line_p2_p4_and_p6_hold_after_every_step() {
    let mut reached = [0_u32; 4];
    for seed in 0..WALKS {
        let mut seeded = Seeded::new(seed);
        let mut world = World::new(&AGENTS, &AGENTS[..2]);
        for at in 0..STEPS {
            let before = world.state.clone();
            step(&mut world, &mut seeded);
            let broke = p2(&world.state)
                .and_then(|()| p4(&before, &world.state))
                .and_then(|()| p6(&before, &world.state));
            assert_eq!(broke, Ok(()), "seed {seed}, step {at}");
        }
        for fact in world.state.facts.values() {
            if let Fact::Set(Set::Closed(closed)) = fact {
                let at = match closed.ending {
                    Ending::Completed => 0,
                    Ending::Refused(_) => 1,
                    Ending::Expired(_) => 2,
                    Ending::Canceled => 3,
                };
                reached[at] += 1;
            }
        }
    }
    assert!(
        reached[0] > 20 && reached[1] > 0 && reached[2] > 20 && reached[3] > 20,
        "the walks closed {reached:?}"
    );
}
