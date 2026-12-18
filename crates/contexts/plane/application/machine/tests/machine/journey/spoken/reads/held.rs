// SPDX-License-Identifier: Apache-2.0
//! What a read of a seat says is held there (§3.3): the open tasks in the custody of the
//! registration it is made as, in the order of the seat's head, still held after a new start at the
//! seat, and gone from it once each is released or ends; and none to another who attends the seat,
//! nor one another holds there.

use kernel::acts::Stated;
use kernel::acts::rule::Rule;
use kernel::shape::seats::Places;

use super::{read, viewed};
use crate::journey::spoken::spoken;
use crate::showing::landed;
use crate::space::{World, agent, declare_for, lines, register, send, take};

/// Returns the space of `name`, whose owner lets two hold a seat of `agent`, where bo and ana each
/// hold theirs, and ana sent bo `count` tasks, `task-1` the first.
fn sent(name: &str, count: usize) -> World {
    let mut world = World::new(name, lines());
    let mut declared = declare_for(None);
    if let Stated::Rule(Rule::Role { declaration, .. }) = &mut declared {
        declaration.places = Some(Places {
            lower: 1,
            upper: Some(2),
        });
    }
    landed(world.act("owner", None, declared));
    for who in ["bo", "ana"] {
        landed(world.act(who, None, register(who)));
    }
    for nth in 1..=count {
        let text = format!("the task {nth}");
        landed(world.act("ana", Some(agent("ana")), send(agent("bo"), &text)));
    }
    world
}

/// Makes the act `act` of `declared` by `who` as `agent/bo`, under the id `id`, which must land.
fn made(world: &World, who: &str, id: &str, act: &str, declared: &str) {
    let line = format!(
        r#"{{"id":"{id}","act":"{act}","as":{{"seat":"agent/bo"}},"declared":[{declared}]}}"#
    );
    assert!(spoken(world, who, &line).is_ok(), "{line}");
}

/// Returns what `who` reads waiting and held at `agent/bo`, as that seat, as the wire writes it.
fn at_bo(world: &World, who: &str) -> String {
    let line = viewed(world, who, &read("bo", r#"{"seat":"agent/bo"}"#));
    let line = line.unwrap().unwrap();
    let (_, open) = line.split_once(r#""waiting":"#).unwrap();
    open.trim_end_matches('}').to_owned()
}

/// A seat read names what its reader's registration holds there, in the order of the seat's head,
/// beside what waits; a new start at the seat holds it still; and what is released waits again, and
/// what is answered is in neither.
///
/// Scenario: ana sent bo three tasks; bo takes `task-3`, then `task-1`, and says a word about
/// `task-1`, which takes it on; he registers again, as a new start does, and reads his seat before
/// and after it; then he releases `task-3` and reads, and answers `task-1` and reads (§3.3, "The
/// same principal supersedes itself").
///
/// Expected behavior:
/// - before and after the new start, `task-2` waits, and `task-1`, then `task-3`, are held;
/// - after the release, `task-2` and `task-3` wait, and `task-1` is held;
/// - after the answer, the two wait, and nothing is held.
#[test]
fn a_seat_read_names_what_its_reader_s_registration_holds_there_across_a_new_start() {
    let world = sent("held-across-starts", 3);
    made(&world, "bo", "b1", "take", r#"["task","task-3"]"#);
    made(&world, "bo", "b2", "take", r#"["task","task-1"]"#);
    made(&world, "bo", "b3", "report", r#"["task","task-1"]"#);

    let before = at_bo(&world, "bo");
    made(&world, "bo", "b4", "take", r#""agent/bo""#);
    let after = at_bo(&world, "bo");
    made(&world, "bo", "b5", "release", r#"["task","task-3"]"#);
    let released = at_bo(&world, "bo");
    made(&world, "bo", "b6", "answer", r#"["task","task-1"]"#);
    let answered = at_bo(&world, "bo");

    let held = r#"["task-2"],"held":["task-1","task-3"]"#;
    assert_eq!([before.as_str(), &after], [held, held]);
    assert_eq!(released, r#"["task-2","task-3"],"held":["task-1"]"#);
    assert_eq!(answered, r#"["task-2","task-3"],"held":[]"#);
}

/// One who holds another place at a seat is named what its own registration holds there, and
/// nothing the first holds; and a read by one that does not attend the seat sees nothing of it.
///
/// Scenario: each seat of `agent` has two places; bo and cy each hold one at `agent/bo`, where ana
/// sent three tasks; bo takes `task-1` and cy `task-2`; each reads the seat, and then ana does, as
/// her own seat.
///
/// Expected behavior:
/// - `task-3` waits for both; `task-1` is held to bo, and `task-2` to cy;
/// - ana sees nothing.
#[test]
fn a_seat_read_names_nothing_held_to_one_whose_registration_holds_none_of_it() {
    let mut world = sent("held-by-each", 3);
    landed(world.act("cy", None, register("bo")));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let before = at_bo(&world, "cy");
    landed(world.act("cy", Some(agent("bo")), take("task-2")));

    let [bo, cy] = ["bo", "cy"].map(|who| at_bo(&world, who));
    let ana = viewed(&world, "ana", &read("ana", r#"{"seat":"agent/bo"}"#));

    assert_eq!(before, r#"["task-2","task-3"],"held":[]"#);
    assert_eq!(bo, r#"["task-3"],"held":["task-1"]"#);
    assert_eq!(cy, r#"["task-3"],"held":["task-2"]"#);
    assert_eq!(ana, Ok(None));
}

/// What is held is named in the order the seat's head was served it, not in the order it was taken
/// in, nor in that of its ids.
///
/// Scenario: ana sent bo ten tasks; bo takes `task-10`, then `task-2`, then `task-9`, and reads his
/// seat.
///
/// Expected behavior:
/// - the held are `task-2`, `task-9` and `task-10`, where the ids' order puts `task-10` first.
#[test]
fn what_a_seat_read_names_as_held_is_in_the_order_of_the_seat_s_head() {
    let world = sent("held-in-order", 10);
    for (id, task) in [("b1", "task-10"), ("b2", "task-2"), ("b3", "task-9")] {
        made(&world, "bo", id, "take", &format!(r#"["task","{task}"]"#));
    }

    let seen = at_bo(&world, "bo");

    let (_, held) = seen.split_once(r#""held":"#).unwrap();
    assert_eq!(held, r#"["task-2","task-9","task-10"]"#);
}
