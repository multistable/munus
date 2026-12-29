// SPDX-License-Identifier: Apache-2.0
//! A wake that an earlier release kept on its task (§8.4, rule 7), through the machine: a pass that puts
//! it off wakes the courier's loop for nothing that is due already. Each journey's test names the
//! invariants it holds, in the kit's words.

use kernel::ledger::keys::{self, With};
use kernel::saying::task;
use kernel::seats::door;
use kernel::shape::ledger::{Bookmark, Fact, Id, Revision, Time};
use kernel::shape::parties::{Author, Plane};
use kernel::shape::seats::Seat;
use kernel::shape::seats::wakes::Wakes;
use kernel::shape::task::{Granted, Owed, Wake};
use munus_machine::{Pass, spell};
use store::{By, Commit, Ledger, Recorded, Step};

use super::serving::shared;
use super::{asked, calls, carded, opened, waking};
use crate::courier::doors::{at, register as by_prefix, registered};
use crate::journey::wait::bells::Bells;
use crate::space::{World, answered, space};

/// Has the wake that `task`'s send owed at `to`, granted at 0 and called once, kept on its task, to be
/// called again at `next`, and nothing owed at the address: as an earlier release left them.
fn older(world: &World, task: &Id, to: &Seat, next: u64) {
    let store = world.store();
    let read = answered(store.read(&space(), By::Facts(vec![task.clone()]))).unwrap();
    let Fact::Task(mut found) = spell::read_fact(&read.rows[0].written).unwrap() else {
        panic!("{task:?} is no task");
    };
    task::parts_mut(&mut found).1.wakes[0].wake = Wake::Granted(Granted {
        at: Time(0),
        ends: Time(900),
        owed: Owed {
            to: to.clone(),
            calls: 1,
            next: Some(Time(next)),
        },
    });
    let nothing = Wakes {
        id: kernel::rules::wakes::key(to),
        to: to.clone(),
        requests: Vec::new(),
        called: None,
        next: door::AWAITED,
        moved: Revision(0),
    };
    let head = Bookmark {
        generation: read.head.generation,
        revision: Revision(read.head.revision.0 + 1),
    };
    let step = Step {
        space: space(),
        era: read.era,
        expected: read.head,
        signals: Vec::new(),
        values: Vec::new(),
        entries: vec![Recorded {
            at: head,
            time: answered(store.time()).unwrap(),
            author: Author::Plane(Plane),
            id: Id("an earlier release".to_owned()),
            written: Vec::new(),
            content: Vec::new(),
        }],
        facts: [Fact::Task(found), Fact::Wakes(nothing)]
            .map(|fact| spell::fact(&fact, keys::of(&fact, &With::default())).unwrap())
            .into(),
        measures: Vec::new(),
        heads: Vec::new(),
        worked: None,
        turns: Vec::new(),
    };
    let landed = answered(store.commit(step));
    assert_eq!(landed, Ok(Commit::Landed(head)));
}

/// A pass that holds a task due already, and puts off the wake kept on it, leaves the courier's loop
/// asleep: the task stays due, and nothing new is.
///
/// Holds `nothing-stuck`.
///
/// Scenario: the role `agent` matched by prefix, of two places; the runtime registers `agent/run`, its card
/// saying it is woken when asked, and opens its door; ana sends `agent/run/k0` a task that asks for a wake,
/// and the courier rings and calls at 0; another principal registers `agent/run/k0` at 40 and opens a door
/// there, and the courier passes, the next hand at 90; the store then holds the wake on its task, as an
/// earlier release kept it, called once and called again at 90. The courier passes twice at 100 through a
/// machine that nudges the tests' seam (§8.2; §8.4, rules 2 and 7).
///
/// Expected behavior:
/// - each pass at 100 holds the task, whose address two principals serve;
/// - neither nudges the courier's loop.
#[test]
fn a_pass_that_holds_a_task_due_already_leaves_the_loop_asleep() {
    let mut world = World::new("wakes-older-held", waking());
    world.act("owner", None, shared(None)).unwrap();
    world.act("ana", None, by_prefix("ana")).unwrap();
    let run = registered(world.act("runtime", None, by_prefix("run")));
    carded(&world, "runtime", &run);
    opened(&world, "runtime", &run);
    let (task, _) = asked(&mut world, at("run/k0"), "wake me");
    let first = calls(&world, &[0]);
    world.at(40);
    let key = registered(world.act("other", None, by_prefix("run/k0")));
    opened(&world, "other", &key);
    world.react().unwrap();
    older(&world, &task, &at("run/k0"), 90);
    let bells = Bells::new(world.clock());
    let machine = world.nudged(bells.clone());

    world.at(100);
    let passes = [(); 2].map(|()| answered(machine.react()).unwrap());

    assert_eq!(first, [Some(1)]);
    for pass in &passes {
        let Pass::Held(held) = pass else {
            panic!("{pass:?}");
        };
        assert!(held.iter().all(|held| held.fact == task), "{held:?}");
    }
    assert_eq!(bells.named(), []);
}
