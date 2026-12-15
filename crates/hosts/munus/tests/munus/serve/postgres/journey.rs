// SPDX-License-Identifier: Apache-2.0
//! A runtime's path through the built program on Postgres, end to end over HTTP: its registration
//! of a prefix whose holds have no lease, a task sent to a key under it, the courier's hand at its
//! door, whose reply takes the task, a pull of it into a turn, its answer, and the turn attended;
//! and its sender's reads of the task and of what the answer says.

use client::Client;
use serde_json::{Value, json};
use wire::{Content, Ending, MadeAs, Open, Position, Read, Seen, Signal, Signalled, Text, Thing};

use super::super::drain::eventually;
use super::super::regions::Door;
use super::super::running::{RULE, Running, act, dev, registration};
use super::sql::Database;
use super::{emptied, folders, migrated, named, settings};

/// The owner's rule of `orders`: any principal eligible, no lease, matched by prefix, a key's.
const ORDERS: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["orders",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// The seat the runtime registers, whose keys it covers.
const ITEMS: &str = "orders/items";

/// Returns the act the wire's JSON `line` carries, made by the runtime, and the one fact its
/// receipt opened or holds.
fn landed(runtime: &Client, line: &Value) -> String {
    let receipt = runtime.act(&dev(), &act(&line.to_string())).unwrap();
    receipt.opened[0].fact.as_str().to_owned()
}

/// Returns the task `task` as the scope's owner reads it.
fn seen(owner: &Client, task: &str) -> Seen {
    let read = Read::new(MadeAs::Owner, Thing::Task(Text::new(task).unwrap()));
    owner.read(&dev(), &read).unwrap()
}

/// Returns the message that the task `task` names as its answer, both read by `sender` as its seat
/// `seat`.
fn said(sender: &Client, seat: &str, task: &str) -> Seen {
    let read = |of| {
        let made_as = MadeAs::Seat(Text::new(seat).unwrap());
        sender.read(&dev(), &Read::new(made_as, of)).unwrap()
    };
    let Seen::Task(task) = read(Thing::Task(Text::new(task).unwrap())) else {
        panic!("the sender sees no task");
    };
    read(Thing::Message(task.answer.unwrap()))
}

/// Returns whether `seen` is a task at `position`.
fn at(seen: &Seen, position: Position) -> bool {
    matches!(seen, Seen::Task(task) if task.position == Open::Known(position))
}

/// Returns what a signal the wire's JSON `line` carries came to, made by the runtime.
fn signalled(runtime: &Client, line: &Value) -> Signalled {
    let signal: Signal = serde_json::from_value(line.clone()).unwrap();
    runtime.signal(&dev(), &signal).unwrap()
}

/// A runtime registered on a prefix whose holds have no lease is handed a task sent under it, and
/// pulls, answers and attends it, all on Postgres.
///
/// Scenario: an empty schema, migrated; a server in development keeping its store there; a door on
/// `127.0.0.1` that answers each bell `taken`. The owner declares `agent`, and `orders`, whose
/// seats match by prefix and whose holds have no lease; ana registers; the runtime takes
/// `orders/items` and opens its door; ana sends a task to `orders/items/i-1`; once the bell comes
/// and the owner reads the task taken, the runtime, as the task's key, pulls it into the turn
/// `work`, answers it and attends `work`; the owner reads the task; ana reads it, and the message
/// it names as its answer; and the server is stopped (§3.1, §3.4, §4.6, §8.3, §8.4).
///
/// Expected behavior:
/// - the door is rung the task, and its reply takes it, as the owner reads;
/// - the pull shows the task, its content `i-1`;
/// - the answer and the attend land;
/// - the owner reads the task completed;
/// - ana reads the answer, said by the task's key, its text `done`;
/// - the server stops, exiting 0.
#[test]
fn a_runtime_registered_on_a_prefix_takes_pulls_answers_and_attends_on_postgres() {
    let database = Database::tests();
    let schema = named("journey");
    emptied(&database, &schema);
    let (folder, data) = folders("journey");
    let direct = database.address(&database.user, "");
    settings(&folder, &data, (&direct, &schema, None), "");
    assert_eq!(migrated(&folder, &[]).0, Some(0));
    let mut door = Door::open();
    let mut running = Running::start_in(&folder, &["--config", "munus.toml"]);
    assert!(running.ready().is_some(), "{}", running.err());
    let owner = running.client("owner");
    owner.act(&dev(), &act(RULE)).unwrap();
    owner.act(&dev(), &act(ORDERS)).unwrap();
    let ana = running.client("ana");
    ana.act(&dev(), &registration("ana")).unwrap();
    let runtime = running.client("runtime");
    let items = json!({ "seat": ITEMS });

    let take = json!({"id": "r1", "act": "take", "as": items, "declared": [ITEMS]});
    let hold = landed(&runtime, &take);
    let opening = json!({"door": {"registration": hold, "url": door.url()}});
    signalled(&runtime, &opening);
    let send = json!({"id": "a1", "act": "send", "as": {"seat": "agent/ana"},
        "declared": ["orders/items/i-1"], "content": "i-1"});
    let receipt = ana.act(&dev(), &act(&send.to_string())).unwrap();
    let task = receipt.opened[0].fact.as_str().to_owned();
    let rung = door.rung(1);
    let taken = eventually(|| at(&seen(&owner, &task), Position::Taken));
    let key = json!({ "seat": "orders/items/i-1" });
    let pull = json!({"pull": {"as": key, "turn": "work", "tasks": [task]}});
    let pulled = signalled(&runtime, &pull);
    let answer = json!({"id": "r2", "act": "answer", "as": key,
        "declared": [["task", task]], "content": "done"});
    let answered = runtime.act(&dev(), &act(&answer.to_string()));
    let attend = json!({"id": "r3", "act": "attend", "as": key, "declared": ["work"]});
    let attended = runtime.act(&dev(), &act(&attend.to_string()));
    let ended = seen(&owner, &task);
    let said = said(&ana, "agent/ana", &task);
    let stopped = running.signalled("TERM");

    assert_eq!(rung, std::slice::from_ref(&task));
    assert!(taken, "the task was never read taken");
    let Signalled::Pull(kept) = &pulled else {
        panic!("a pull answered {pulled:?}");
    };
    let shown: Vec<(&str, Option<&Value>)> = (kept.shown.iter())
        .map(|shown| {
            let text = shown.message.text.as_ref().map(Content::value);
            (shown.task.as_str(), text)
        })
        .collect();
    assert_eq!(shown, [(task.as_str(), Some(&json!("i-1")))]);
    assert!(answered.is_ok(), "{answered:?}");
    assert!(attended.is_ok(), "{attended:?}");
    let Seen::Task(ended) = ended else {
        panic!("the task read as {ended:?}");
    };
    assert_eq!(
        ended.ending,
        Some(Open::Known(Ending::Completed)),
        "{ended:?}"
    );
    let Seen::Message(said) = said else {
        panic!("the answer read as {said:?}");
    };
    assert_eq!(
        (said.author.as_str(), said.text.as_ref().map(Content::value)),
        ("orders/items/i-1", Some(&json!("done")))
    );
    assert_eq!(stopped.and_then(|status| status.code()), Some(0));
}
