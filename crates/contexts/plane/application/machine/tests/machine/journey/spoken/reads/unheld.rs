// SPDX-License-Identifier: Apache-2.0
//! The addresses a send's receipt names in `unheld`: each that nobody holds when the send is
//! answered and at which a task it opened is still open, in the order the send names them; worked
//! out again for a retry and for an apply, and left out where there is none.

use std::sync::atomic::{AtomicUsize, Ordering};

use munus_machine::{Acted, Admission, Failed};
use serde_json::{Value, json};

use super::super::spoken;
use super::held;
use crate::space::{World, agent, answered, made, principal, send};

/// The act `word` of `declared` as `agent/<by>` under the id `id`, as the wire writes it; a send
/// says its own id.
fn line(by: &str, id: &str, word: &str, declared: &str) -> String {
    let content = match word {
        "send" => format!(r#","content":"{id}""#),
        _ => String::new(),
    };
    format!(
        r#"{{"id":"{id}","act":"{word}","as":{{"seat":"agent/{by}"}},"declared":[{declared}]{content}}}"#
    )
}

/// The receipt that `by`'s act of `line` is answered, as the wire writes it.
fn receipt(world: &World, by: &str, line: &str) -> Value {
    match spoken(world, by, line) {
        Ok(Acted::Receipt(receipt)) => serde_json::to_value(&receipt).unwrap(),
        other => panic!("{line}: {other:?}"),
    }
}

/// What the receipt of `by`'s act of `line` names in `unheld`; none where it has no such field.
fn unheld(world: &World, by: &str, line: &str) -> Option<Value> {
    receipt(world, by, line).get("unheld").cloned()
}

/// Registers `who` at `agent/<who>` under the id `id`, and returns the id of the hold it begins.
fn registers(world: &World, who: &str, id: &str) -> String {
    let taken = receipt(
        world,
        who,
        &line(who, id, "take", &format!(r#""agent/{who}""#)),
    );
    assert_eq!(taken.get("unheld"), None, "{taken}");
    taken["opened"][0]["fact"].as_str().unwrap().to_owned()
}

/// Ends the registration `hold` of `who`, by their own release under the id `id`.
fn leaves(world: &World, who: &str, id: &str, hold: &str) {
    let left = line(who, id, "release", &format!(r#"["hold","{hold}"]"#));
    assert_eq!(unheld(world, who, &left), None);
}

/// A send's receipt names each of its addresses that nobody holds, in the order the send names
/// them, and no address that somebody holds.
///
/// Scenario: bo and ana hold their seats, and nobody holds `agent/zed` or `agent/cy`. Ana sends to
/// the list of zed, bo and cy; to bo alone; and to cy alone.
///
/// Expected behavior:
/// - the first names zed, then cy;
/// - the second has no `unheld`, not an empty one;
/// - the third names cy.
#[test]
fn a_send_names_each_of_its_addresses_that_nobody_holds_in_its_own_order() {
    let world = held::sent("unheld-first", 0);
    let to = |id, to| line("ana", id, "send", to);

    let listed = unheld(
        &world,
        "ana",
        &to("s1", r#"["agent/zed","agent/bo","agent/cy"]"#),
    );
    let held = unheld(&world, "ana", &to("s2", r#""agent/bo""#));
    let alone = unheld(&world, "ana", &to("s3", r#""agent/cy""#));

    assert_eq!(listed, Some(json!(["agent/zed", "agent/cy"])));
    assert_eq!(held, None);
    assert_eq!(alone, Some(json!(["agent/cy"])));
}

/// A send made again under its id names the addresses as they stand then: one that somebody holds
/// now is left out, one whose holder left is named, and one whose task has ended is not.
///
/// Scenario: ana sends to the list of zed, bo and cy, `task-1` to `task-3`. She makes the send again
/// after each of these: cy registers; bo ends his registration; she cancels zed's task; bo registers
/// again, takes his task, answers it and leaves.
///
/// Expected behavior:
/// - the retries name zed; then zed and bo; then bo; then nothing, though nobody holds zed or bo.
#[test]
fn a_send_made_again_names_who_is_missing_then_and_no_address_whose_task_ended() {
    let world = held::sent("unheld-again", 0);
    let send = line(
        "ana",
        "s1",
        "send",
        r#"["agent/zed","agent/bo","agent/cy"]"#,
    );
    let task = |id: &str| format!(r#"["task","{id}"]"#);
    receipt(&world, "ana", &send);

    let mut named = Vec::new();
    registers(&world, "cy", "c1");
    named.push(unheld(&world, "ana", &send));
    leaves(&world, "bo", "b1", "hold-1");
    named.push(unheld(&world, "ana", &send));
    receipt(&world, "ana", &line("ana", "n1", "cancel", &task("task-1")));
    named.push(unheld(&world, "ana", &send));
    let hold = registers(&world, "bo", "b2");
    receipt(&world, "bo", &line("bo", "b3", "take", &task("task-2")));
    receipt(&world, "bo", &line("bo", "b4", "answer", &task("task-2")));
    leaves(&world, "bo", "b5", &hold);
    named.push(unheld(&world, "ana", &send));

    assert_eq!(
        named,
        [
            Some(json!(["agent/zed"])),
            Some(json!(["agent/zed", "agent/bo"])),
            Some(json!(["agent/bo"])),
            None,
        ]
    );
}

/// A plan's receipt names no address, since it opened no task; its apply's names those that nobody
/// holds at the apply.
///
/// Scenario: ana plans a send to zed and bo, whom nobody and bo hold; then zed registers and bo
/// leaves; then ana applies the plan, and applies it again under the same id once bo is back.
///
/// Expected behavior:
/// - the plan's receipt has no `unheld`;
/// - the apply's names bo alone;
/// - the retry's has none.
#[test]
fn an_apply_names_who_is_missing_when_it_is_answered_and_its_plan_names_nobody() {
    let world = held::sent("unheld-planned", 0);
    let plan = r#"["agent/zed","agent/bo"],["expires","600"],["plan",true]"#;

    let planned = receipt(&world, "ana", &line("ana", "p1", "send", plan));
    registers(&world, "zed", "z1");
    leaves(&world, "bo", "b1", "hold-1");
    let digest = planned["plan"]["digest"].as_str().unwrap();
    let apply = line("ana", "y1", "apply", &format!(r#"["plan","{digest}"]"#));
    let applied = unheld(&world, "ana", &apply);
    registers(&world, "bo", "b2");
    let again = unheld(&world, "ana", &apply);

    assert_eq!(planned.get("unheld"), None, "{planned}");
    assert_eq!(applied, Some(json!(["agent/bo"])));
    assert_eq!(again, None);
}

/// A message that joins a task names no address, since it opened no task, though nobody holds the
/// seat it is sent to.
///
/// Scenario: ana sends to cy, whom nobody holds, then a message about that task to the same seat,
/// which joins it.
///
/// Expected behavior:
/// - the first names cy;
/// - the second is a receipt of its message, with no `unheld`.
#[test]
fn a_message_that_joins_a_task_names_no_address_nobody_holds() {
    let world = held::sent("unheld-joined", 0);
    let about = r#""agent/cy",["about",["task","task-1"]]"#;

    let first = unheld(&world, "ana", &line("ana", "s1", "send", r#""agent/cy""#));
    let joined = receipt(&world, "ana", &line("ana", "s2", "send", about));

    assert_eq!(first, Some(json!(["agent/cy"])));
    assert_eq!(joined["opened"][0]["kind"], "message", "{joined}");
    assert_eq!(joined.get("unheld"), None, "{joined}");
}

/// A send that landed and whose addresses then could not be read is answered unsure, never refused
/// or answered as though somebody held them; the same send made again names them.
///
/// Scenario: ana sends to cy, whom nobody holds; as the send commits, the store's next read of its time
/// is made to fail, unavailable. She makes the send again under its id.
///
/// Expected behavior:
/// - the first is answered unsure;
/// - the ledger holds the send;
/// - the retry names cy.
#[test]
fn a_send_whose_addresses_cannot_be_read_once_it_landed_is_unsure() {
    let world = held::sent("unheld-unsure", 0);
    let send = line("ana", "s1", "send", r#""agent/cy""#);
    let before = world.ledger().len();
    world.machine.store().fail_time_once_committed();

    let first = spoken(&world, "ana", &send);
    let landed = world.ledger().len() - before;
    let again = unheld(&world, "ana", &send);

    assert_eq!(first, Err(Failed::Unsure(store::Error::Unavailable)));
    assert_eq!(landed, 1);
    assert_eq!(again, Some(json!(["agent/cy"])));
}

/// A send to 250 addresses is answered with each that nobody holds while the space is written to
/// elsewhere: a write makes one piece of its addresses again, where in one conversation every try
/// of the whole would meet one, and the send, landed, would be answered as one that may not have.
///
/// Scenario: ana sends to `agent/k0` to `agent/k249`, held by nobody. She makes the send again while
/// another machine lands a send of ana's to bo each time the store has given 150 rows.
///
/// Expected behavior:
/// - the retry names the 250, in the send's order;
/// - the space was written to while they were read.
#[test]
fn a_send_to_250_addresses_names_them_while_the_space_is_written_to() {
    let world = held::sent("unheld-written", 0);
    let to: Vec<String> = (0..250).map(|n| format!("agent/k{n}")).collect();
    let listed = line("ana", "s1", "send", &json!(to).to_string());
    receipt(&world, "ana", &listed);
    let head = world.ledger().len();
    let another = world.another();
    let count = AtomicUsize::new(0);
    world.machine.store().arm_every(150, move || {
        let n = count.fetch_add(1, Ordering::SeqCst);
        let act = made(
            "ana",
            Some(agent("ana")),
            &format!("elsewhere-{n}"),
            send(agent("bo"), &format!("elsewhere {n}")),
        );
        let landed = answered(another.admit(&principal("ana"), &act, b"\"elsewhere\""));
        assert!(matches!(landed, Ok(Admission::Landed { .. })), "{landed:?}");
    });

    let named = unheld(&world, "ana", &listed);
    world.machine.store().disarm_every();

    assert_eq!(named, Some(json!(to)));
    assert!(world.ledger().len() > head);
}
