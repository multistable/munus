// SPDX-License-Identifier: Apache-2.0
//! Many doors due in one pass (§8.2, step 10; §8.4): every task waiting at each is rung over the
//! courier's successive passes, however many doors a pass touches; and all that is due beside a
//! first bell, however many doors, keys, tasks and holds it is due at (`stalled`).

use std::collections::BTreeSet;

use kernel::shape::ledger::Id;
use munus_machine::Pass;

use super::blocked::{opened, sent};
use super::doors::{at, declared, register, registered};
use crate::space::{World, lines};

mod stalled;

/// A world with the role `agent` matched by prefix and `doors` registrations, each its own
/// principal's at `agent/r<i>` with its door open, ana at `agent/ana`, and a task ana sent under
/// each; and the tasks.
fn doors_world(name: &str, doors: usize) -> (World, Vec<Id>) {
    let mut world = World::new(name, lines());
    world.act("owner", None, declared()).unwrap();
    world.act("ana", None, register("ana")).unwrap();
    let mut tasks = Vec::new();
    for door in 0..doors {
        let who = format!("run{door}");
        let registration = registered(world.act(&who, None, register(&format!("r{door}"))));
        opened(&world, &who, &registration);
        tasks.push(sent(&mut world, at(&format!("r{door}/k")), "work"));
    }
    (world, tasks)
}

/// Returns each task the courier's passes at 0 ring, pass after pass, until one rings nothing or
/// fails, with how many passes rang any, and the failure where one came.
fn rung_over_passes(world: &World) -> (BTreeSet<Id>, usize, Option<String>) {
    world.at(0);
    let mut rung = BTreeSet::new();
    let mut passes = 0;
    for _ in 0..64 {
        match world.react() {
            Ok(Pass::Quiet) => return (rung, passes, None),
            Ok(pass) => {
                let bells = pass.bells();
                if bells.is_empty() {
                    return (rung, passes, None);
                }
                passes += 1;
                rung.extend(bells.into_iter().map(|hand| hand.task));
            }
            Err(failed) => return (rung, passes, Some(format!("{failed:?}"))),
        }
    }
    (rung, passes, Some("no end in 64 passes".to_owned()))
}

/// Every task waiting at each of 80 doors due in one pass is rung over the courier's successive
/// passes, each pass taking at most its share, and no pass fails.
///
/// Scenario: 80 registrations by prefix, each its own principal's with its door open, one hand at
/// once; ana sends a task under each; the courier passes at 0 until a pass rings nothing (§8.2,
/// step 10; §8.4, rule 4).
///
/// Expected behavior:
/// - no pass fails;
/// - every one of the 80 tasks is rung, each once;
/// - over three passes, as each takes at most the kernel's 32 hands.
#[test]
fn every_task_at_eighty_doors_due_in_one_pass_is_rung_over_the_passes() {
    let (world, tasks) = doors_world("many-doors", 80);

    let (rung, passes, failed) = rung_over_passes(&world);

    assert_eq!(failed, None);
    assert_eq!(rung, tasks.into_iter().collect::<BTreeSet<_>>());
    assert_eq!(passes, 80_usize.div_ceil(kernel::react::HANDS));
    assert_eq!(passes, 3);
}
