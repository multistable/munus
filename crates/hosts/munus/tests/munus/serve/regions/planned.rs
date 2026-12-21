// SPDX-License-Identifier: Apache-2.0
//! A plan of a send to a hundred and twenty keys behind one door, through the built program (§4.7,
//! §5, §8.4): made, and read by its author, whose form hashes to its digest; applied by its author
//! alone, which hands each key its task once, its sender's wait on the message listing each task in
//! the plan's order; and a second apply refused, the plan having passed. Apart from it, a plan
//! whose expiry has passed ends, its author told, and a later apply of it is refused; and one whose
//! pass fails ends with the code of the check that failed, which its author reads. Both are the
//! embedded store's here, the journey behind a door, and Postgres's in `postgres/planned.rs`, with
//! none: each hand is an entry, and 120 of them take longer on Postgres than a test may
//! (TEST-027). An apply whose answer was lost across a kill is `restarted/planned.rs`'s.

use std::time::Duration;

use client::{Class, Client, Failure};
use serde_json::{Value, json};
use wire::{MadeAs, Open, Position, Read, Receipt, Seen, Signal, Text, Thing, Waited};

use super::super::drain::eventually;
use super::super::running::{RULE, Running, act, dev, registration};
use super::{Door, REVIEW};

/// How many keys the plan names.
pub const ADDRESSES: usize = 120;

/// Whether the keys' tasks are handed: by a door that takes each, or never, where none is opened.
#[derive(Clone, Copy)]
pub enum Handed {
    /// The runtime opens a door on `127.0.0.1` that answers each bell `taken`.
    ByDoor,
    /// The runtime opens no door, and each task waits.
    Never,
}

/// The owner's lines that let one plan name every key: its burst, and its rate, twice that.
const LIMIT: &str = r#"{"id":"o3","act":"rule","as":"owner","declared":[["limit",[["burst","120/1m"],["rate","240/1h"]]]]}"#;

/// The owner's line that lets a selection hold one seat at most.
const ONE: &str =
    r#"{"id":"o4","act":"rule","as":"owner","declared":[["limit",[["selections","1"]]]]}"#;

/// Returns the bodies of the next `count` bells `door` is rung, waiting at most [`WITHIN`] for
/// each; those rung by then where fewer came.
fn rung(door: &Door, count: usize) -> Vec<Value> {
    (0..count).map_while(|_| door.next()).collect()
}

/// Returns the body of the next bell `door` is rung within `within`; none where none came by then.
pub fn quiet(door: &Door, within: Duration) -> Option<Value> {
    door.bells.recv_timeout(within).ok()
}

/// Returns the keys the plan names, `review/cases/k000` first, in its order.
pub fn keys() -> Vec<String> {
    (0..ADDRESSES)
        .map(|key| format!("review/cases/k{key:03}"))
        .collect()
}

/// `who`'s plan under the id `id` of `status?` to the list `to`, stating `more` before `plan`, as
/// the wire writes it.
pub fn planned(id: &str, who: &str, to: &[String], more: &[Value]) -> Value {
    let mut declared = vec![json!(to)];
    declared.extend_from_slice(more);
    declared.push(json!(["plan", true]));
    json!({"id": id, "act": "send", "as": {"seat": format!("agent/{who}")},
        "declared": declared, "content": "status?"})
}

/// `who`'s apply under the id `id` of the plan of digest `digest`, as the wire writes it.
pub fn apply(id: &str, who: &str, digest: &str) -> Value {
    json!({"id": id, "act": "apply", "as": {"seat": format!("agent/{who}")},
        "declared": [["plan", digest]]})
}

/// What `client`'s act of the wire's `line` came to.
pub fn acted(client: &Client, line: &Value) -> Result<Receipt, Failure> {
    client.act(&dev(), &act(&line.to_string()))
}

/// The digest of the plan `who`'s act `line` makes, and the gated act it waits as, as its answer
/// names them.
pub fn made(client: &Client, line: &Value) -> (String, Text) {
    let receipt = acted(client, line).unwrap();
    let digest = receipt.plan.unwrap().digest.as_str().to_owned();
    (digest, receipt.opened[0].fact.clone())
}

/// What `who` reads of `of`, as `agent/<who>`.
pub fn read(client: &Client, who: &str, of: Thing) -> Seen {
    let made_as = MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap());
    client.read(&dev(), &Read::new(made_as, of)).unwrap()
}

/// How long a wait that lists the plan's 120 tasks may take to be answered, longer than a call of
/// one: on Postgres, under load, it may take past the 2 s a test's client allows a call.
const LISTING: Duration = Duration::from_secs(10);

/// What `who` sees, as `agent/<who>`, of the message of `task-1`, on a wait of no second answered
/// within [`LISTING`]: each task of its, in its order, with its address and its position.
pub fn listed(client: &Client, who: &str) -> Vec<(String, String)> {
    let Seen::Task(first) = read(client, who, Thing::Task(Text::new("task-1").unwrap())) else {
        panic!("{who} sees no task-1");
    };
    let made_as = MadeAs::Seat(Text::new(&format!("agent/{who}")).unwrap());
    let wait = Read::new(made_as, Thing::Message(first.message.unwrap()));
    let seen = match client
        .clone()
        .deadline(LISTING)
        .wait(&dev(), &wait, 0)
        .unwrap()
    {
        Waited::Ended(seen)
        | Waited::Asked(seen)
        | Waited::Waiting(seen)
        | Waited::Changed(seen)
        | Waited::NotEnded(seen)
        | Waited::Unknown(_, seen) => seen,
        Waited::Nothing | _ => Vec::new(),
    };
    let spelt = |position: &Open<Position>| {
        let spelt = serde_json::to_value(position).unwrap();
        spelt.as_str().unwrap_or_default().to_owned()
    };
    (seen.iter())
        .filter_map(|seen| {
            let Seen::Task(task) = seen else {
                return None;
            };
            let to = task.to.as_ref().map_or("", Text::as_str);
            Some((to.to_owned(), spelt(&task.position)))
        })
        .collect()
}

/// The reason a refusal gives, and the state it says the plan stopped at, where it says one.
fn refused(came: Result<Receipt, Failure>) -> Value {
    let failure = came.expect_err("the act was not refused");
    let Class::Refused(problem) = failure.class() else {
        panic!("the act failed and was not refused: {failure:?}");
    };
    let refusal = problem.refusal();
    json!([refusal.reason(), refusal.details().get("state")])
}

/// What `who` reads of the gated act `gated`, as the wire writes it.
fn gated(client: &Client, who: &str, gated: &Text) -> Value {
    serde_json::to_value(read(client, who, Thing::Gated(gated.clone()))).unwrap()["gated"].clone()
}

/// Starts the server `start` gives, where the owner declares `agent` and `review` and sets the
/// burst and the rate of [`LIMIT`], ana and bo register, and the runtime takes `review/cases` and
/// opens `door` there, where one is given; returns it, with ana's client and bo's.
pub fn served(start: &impl Fn() -> Running, door: Option<&Door>) -> (Running, Client, Client) {
    let running = start();
    assert!(running.ready().is_some(), "{}", running.err());
    let owner = running.client("owner");
    for line in [RULE, REVIEW, LIMIT] {
        owner.act(&dev(), &act(line)).unwrap();
    }
    for who in ["ana", "bo"] {
        running.client(who).act(&dev(), &registration(who)).unwrap();
    }
    let runtime = running.client("runtime");
    let take =
        r#"{"id":"r1","act":"take","as":{"seat":"review/cases"},"declared":["review/cases"]}"#;
    let receipt = runtime.act(&dev(), &act(take)).unwrap();
    if let Some(door) = door {
        let opening = json!({"door": {"registration": receipt.opened[0].fact, "url": door.url()}});
        let opening: Signal = serde_json::from_value(opening).unwrap();
        runtime.signal(&dev(), &opening).unwrap();
    }
    let (ana, bo) = (running.client("ana"), running.client("bo"));
    (running, ana, bo)
}

/// Plays the journey on the server `start` starts, the runtime's door opened where `handed` is
/// [`Handed::ByDoor`]: ana plans `status?` to the 120 keys and reads the plan; bo applies its
/// digest; ana applies it, and a door is rung; ana waits on the message and applies it again.
/// Returns what each came to.
pub fn planned_and_applied(start: impl Fn() -> Running, handed: Handed) -> Value {
    let door = matches!(handed, Handed::ByDoor).then(Door::open);
    let (_running, ana, bo) = served(&start, door.as_ref());
    let keys = keys();
    let (digest, plan) = made(&ana, &planned("p1", "ana", &keys, &[]));
    let read_plan = gated(&ana, "ana", &plan);
    let Seen::Gated(seen) = read(&ana, "ana", Thing::Gated(plan.clone())) else {
        panic!("ana sees no plan");
    };
    let form = seen.plan.and_then(|plan| plan.form).unwrap();
    let by_bo = refused(acted(&bo, &apply("b1", "bo", &digest)));
    acted(&ana, &apply("a1", "ana", &digest)).unwrap();
    let bells = door.as_ref().map(|door| {
        let bells = rung(door, ADDRESSES);
        let mut rung: Vec<&str> = (bells.iter())
            .filter_map(|bell| bell["address"].as_str())
            .collect();
        rung.sort_unstable();
        json!([bells.len(), rung == keys])
    });
    let waited = listed(&ana, "ana");
    let again = refused(acted(&ana, &apply("a2", "ana", &digest)));

    let tos: Vec<&str> = waited.iter().map(|(to, _)| to.as_str()).collect();
    json!({
        "plan": [read_plan["state"], read_plan["plan"]["count"], form.digest().unwrap().as_str() == digest,
            form.to.iter().map(Text::as_str).eq(keys.iter().map(String::as_str))],
        "by_bo": by_bo,
        "rung": bells,
        "waited": [waited.len(), tos == keys],
        "again": again,
    })
}

/// What the journey [`planned_and_applied`] comes to, handed as `handed` says: behind a door, each
/// key rung once.
pub fn as_planned(handed: Handed) -> Value {
    let rung = match handed {
        Handed::ByDoor => json!([ADDRESSES, true]),
        Handed::Never => Value::Null,
    };
    json!({
        "plan": ["waiting", "120", true, true],
        "by_bo": ["plan_digest", null],
        "rung": rung,
        "waited": [ADDRESSES, true],
        "again": ["plan_ended", "passed"],
    })
}

/// Plays the two ways a plan ends other than by its pass on the server `start` starts, where the
/// runtime opens no door: bo plans to ana with an expiry already past, reads his head until it is
/// told, and applies that plan; bo plans to two keys, the owner lets a selection hold one seat, bo
/// applies the plan and reads it. Returns what each came to.
pub fn ended_otherwise(start: impl Fn() -> Running) -> Value {
    let (running, _ana, bo) = served(&start, None);
    let past = [json!(["expires", "1"])];
    let (late, expiring) = made(&bo, &planned("q1", "bo", &["agent/ana".to_owned()], &past));
    let ending = json!({"word": "ending", "fact": expiring});
    let told = eventually(|| {
        let head =
            serde_json::to_value(read(&bo, "bo", Thing::Head(Text::new("agent/bo").unwrap())));
        head.unwrap()["head"]["items"]
            .as_array()
            .is_some_and(|items| items.contains(&ending))
    });
    let expired = refused(acted(&bo, &apply("b2", "bo", &late)));
    let (failing, ended) = made(&bo, &planned("q2", "bo", &keys()[..2], &[]));
    running.client("owner").act(&dev(), &act(ONE)).unwrap();
    acted(&bo, &apply("b3", "bo", &failing)).unwrap();
    let read_ended = gated(&bo, "bo", &ended);

    json!({
        "expired": [told, expired],
        "ended": [read_ended["state"], read_ended["ending"]],
    })
}

/// What [`ended_otherwise`] comes to: the plan whose expiry passed told and refused as expired, and
/// the plan whose pass failed read `ended` with the code of the check that failed.
pub fn as_ended() -> Value {
    json!({
        "expired": [true, ["plan_ended", "expired"]],
        "ended": ["ended", "selection_cap"],
    })
}

/// A plan of 120 keys behind one door is made, read and applied by its author alone, handing each
/// key its task once.
///
/// Scenario: the built program in memory, whose development settings let a bell reach `127.0.0.1`;
/// a door there that answers each bell `taken`. The owner declares `agent` and `review`, whose
/// seats match by prefix, and sets the burst at 120 a minute and the rate at 240 an hour; ana and
/// bo register; the runtime takes `review/cases` and opens its door, whose card says nothing of
/// arrivals. Then the journey [`planned_and_applied`] (§4.7, §5, §6.7, §8.4; §13, the read
/// `{gated}`).
///
/// Expected behavior:
/// - ana reads the plan waiting, its count 120, its form's digest the plan's and its seats the
///   keys in their order;
/// - bo's apply of its digest is refused `plan_digest`, as no plan of his;
/// - ana's apply hands each of the 120 keys its task once, and her wait on the message lists 120
///   tasks, each at its key in the plan's order; her second apply is refused `plan_ended`,
///   `passed`.
#[test]
fn a_plan_of_120_keys_is_applied_by_its_author_alone_and_each_key_is_handed_once() {
    let came = planned_and_applied(|| Running::start(&["--port", "0"]), Handed::ByDoor);

    assert_eq!(came, as_planned(Handed::ByDoor));
}

/// A plan whose expiry passed, and one whose pass fails, each end, and their author reads how.
///
/// Scenario: the built program in memory, set up as for the plan of 120 keys, but that the runtime
/// opens no door; then [`ended_otherwise`]: bo's plan to `agent/ana` whose expiry is already past,
/// and bo's plan to two keys, applied once the owner lets a selection hold one seat at most (§5,
/// §6.7; §13, the read `{gated}`).
///
/// Expected behavior:
/// - bo's plan whose expiry passed ends, his head told `ending`, and his apply of it is refused
///   `plan_ended`, `expired`;
/// - bo's plan of two keys, applied once a selection holds one seat at most, reads `ended`, with
///   the ending `selection_cap`.
#[test]
fn a_plan_ends_when_its_expiry_passes_or_its_pass_fails_and_its_author_reads_how() {
    let came = ended_otherwise(|| Running::start(&["--port", "0"]));

    assert_eq!(came, as_ended());
}
