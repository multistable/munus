// SPDX-License-Identifier: Apache-2.0
//! The machine speaks the wire for reads: each read the first fleet's journeys make, of a task, a
//! seat and a seat's head, answers in the wire's words what the kernel's read of it shows, and an
//! id that names nothing answers nothing, as does what its reader may not see; what a read is made
//! as, the owner's read of its own seat's head among them, and what stops as not built.

mod cards;
pub(super) mod changes;
mod costs;
mod doors;
mod health;
pub(super) mod held;
mod metrics;
mod own_sent;
pub(super) mod paged;
mod sent;
mod unheld;
mod with_messages;

use kernel::acts::Stated;
use kernel::project::owner::{OwnerRead, UNSEEN};
use kernel::project::{Seen, Thing};
use kernel::saying::send::Topic;
use kernel::saying::task::Position;
use kernel::shape::ledger::{Id, Name};
use kernel::shape::parties::Credential;
use kernel::shape::seats::Seat;
use kernel::shape::turn::Item;
use munus_machine::{Case, Failed, Refuses, Worded};
use wire::Read;

use super::moved::lands;
use super::signals::taken;
use super::spoken;
use crate::showing::landed;
use crate::space::{World, agent, answered, lines, principal, register, send, space};

/// Ana's send to `agent/bo`, which opens `task-1`.
const FIRST: &str = r#"{"id":"a1","act":"send","as":{"seat":"agent/ana"},"declared":["agent/bo"],"content":"status?"}"#;
/// Bo's take of `task-1`.
const TAKE: &str =
    r#"{"id":"b2","act":"take","as":{"seat":"agent/bo"},"declared":[["task","task-1"]]}"#;
/// Bo's answer of `task-1`.
const ANSWER: &str = r#"{"id":"b3","act":"answer","as":{"seat":"agent/bo"},"declared":[["task","task-1"]],"content":"ready"}"#;

/// What the machine answers the read `line` carries, made by `by`, through `world`'s machine, as
/// the line the wire writes; none where it sees nothing. The read is written back byte for byte,
/// and what is seen reads back as itself.
pub fn viewed(world: &World, by: &str, line: &str) -> Result<Option<String>, Failed> {
    let read: Read = serde_json::from_str(line).unwrap();
    assert_eq!(serde_json::to_string(&read).unwrap(), line);
    let seen = answered(world.machine.viewed(&super::who(by), &read))?;
    Ok(seen.map(|seen| {
        let line = serde_json::to_string(&seen).unwrap();
        assert_eq!(serde_json::from_str::<wire::Seen>(&line).unwrap(), seen);
        line
    }))
}

/// A read by `who` of `thing`, as `agent/<who>`, as the wire writes it.
fn read(who: &str, thing: &str) -> String {
    format!(r#"{{"as":{{"seat":"agent/{who}"}},"of":{thing}}}"#)
}

/// Each item of a head the kernel's read shows, as the wire writes it, by hand.
fn items(seen: &Seen) -> String {
    let Seen::Head(served) = seen else {
        panic!("a head read as {seen:?}");
    };
    let words: Vec<String> = (served.iter())
        .map(|served| {
            let word = match served.word {
                Item::Task => "task",
                Item::Joined => "joined",
                Item::Ending => "ending",
                other @ (Item::Crossing
                | Item::Aside
                | Item::Unreached
                | Item::Ask
                | Item::JudgedGate
                | Item::Unanswered
                | Item::RecordBelowFloor
                | Item::Notice) => panic!("the journey serves no {other:?}"),
            };
            format!(r#"{{"word":"{word}","fact":"{}"}}"#, served.fact.0)
        })
        .collect();
    format!(r#"{{"head":{{"items":[{}]}}}}"#, words.join(","))
}

/// A space where, each act made through the wire, the owner declared `agent`, bo and ana
/// registered, and ana sent bo `status?`, opening `task-1`.
fn sent(place: &str) -> World {
    let world = World::new(place, lines());
    for (by, line) in [
        ("owner", super::signals::RULE),
        ("bo", super::signals::BO),
        ("ana", super::signals::ANA),
        ("ana", FIRST),
    ] {
        assert!(spoken(&world, by, line).is_ok(), "{line}");
    }
    world
}

/// Before its take, a seat and a task read in the wire's words as the kernel's reads of them show
/// them.
///
/// Scenario: through the wire, the owner declared `agent`, bo and ana registered, and ana sent bo
/// `status?`, opening `task-1`. Bo reads his seat, and ana `task-1`, each as the agent's own seat,
/// through the wire and as the kernel's read.
///
/// Expected behavior:
/// - bo's seat reads one task unattended and none gated, as the kernel counts them, and
///   `task-1` waiting for a holder, and nothing sent;
/// - `task-1` reads `waiting` and unattended, as the kernel's read shows it: the copy of
///   `message-1`, from ana's seat to bo's, opened at 0 with 14 days to its deadline.
#[test]
fn before_its_take_a_seat_and_a_task_read_in_the_wire_s_words_as_the_kernel_s_reads_show() {
    let world = sent("reads-before");

    let bo_seat = viewed(&world, "bo", &read("bo", r#"{"seat":"agent/bo"}"#));
    let waiting = viewed(&world, "ana", &read("ana", r#"{"task":"task-1"}"#));
    let kernel_seat = world.read("bo", agent("bo"), Thing::Seat(agent("bo")));
    let kernel_task = world.read("ana", agent("ana"), Thing::Task(Id("task-1".to_owned())));

    let line = |line: &str| Ok(Some(line.to_owned()));
    assert_eq!(
        bo_seat,
        line(r#"{"seat":{"unattended":"1","gated":"0","waiting":["task-1"],"held":[],"sent":[]}}"#)
    );
    assert_eq!(
        waiting,
        line(
            r#"{"task":{"position":"waiting","unattended":true,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"0","deadline":"1209600"}}"#
        )
    );
    assert!(
        matches!(
            &kernel_seat,
            Ok(Seen::Seat {
                unattended: 1,
                gated: 0,
                ..
            })
        ),
        "{kernel_seat:?}"
    );
    assert!(
        matches!(
            &kernel_task,
            Ok(Seen::Task {
                position: Position::Waiting,
                unattended: true,
                ..
            })
        ),
        "{kernel_task:?}"
    );
}

/// A task says when its seat took it on for as long as it is open after that, and not before its
/// seat took it on, nor once it has ended.
///
/// Scenario: ana sent bo `task-1` at 0 and bo took it; at 40 bo says a word about it to ana, which
/// takes it on (§4.4); at 70 he answers it. Through the wire, ana reads `task-1` before the word,
/// after it and after the answer.
///
/// Expected behavior:
/// - first it reads `taken`, with no `taken_on_at`;
/// - then `working`, taken on at 40;
/// - last `closed`, ended at 70, with no `taken_on_at`.
#[test]
fn a_task_says_when_its_seat_took_it_on_while_it_is_open() {
    let mut world = sent("reads-taken-on");
    let read = read("ana", r#"{"task":"task-1"}"#);
    let seen = |world: &World| {
        let line = viewed(world, "ana", &read).unwrap().unwrap();
        let seen: serde_json::Value = serde_json::from_str(&line).unwrap();
        ["position", "taken_on_at", "ended_at"].map(|field| seen["task"][field].clone())
    };
    lands(&world, "bo", TAKE);

    let taken = seen(&world);
    world.at(40);
    let mut said = send(agent("ana"), "on it");
    if let Stated::Send(stated) = &mut said {
        stated.about = Some(Topic::Fact(Id("task-1".to_owned())));
    }
    landed(world.act("bo", Some(agent("bo")), said));
    let working = seen(&world);
    world.at(70);
    lands(&world, "bo", ANSWER);
    let closed = seen(&world);

    let none = serde_json::Value::Null;
    assert_eq!(taken, ["taken".into(), none.clone(), none.clone()]);
    assert_eq!(working, ["working".into(), "40".into(), none.clone()]);
    assert_eq!(closed, ["closed".into(), none, "70".into()]);
}

/// After its answer, each read the journeys make answers in the wire's words what the kernel's
/// read of the same thing shows, and an id that names nothing answers nothing.
///
/// Scenario: through the wire, ana sent bo `status?`, opening `task-1`, and bo took it and
/// answered it. Ana reads `task-1`, her seat's head and her seat, bo his seat, and ana `task-9`,
/// which names nothing, each as the agent's own seat, through the wire and as the kernel's read.
///
/// Expected behavior:
/// - `task-1` reads `closed`, ended `completed` by `answer`, not unattended, its answer
///   `message-2`, the one message that joined it, and bo's custody of it, ended with it;
/// - ana's head reads, in order, what the kernel's read of it serves: the answer's message
///   `joined`, then `task-1`'s `ending`;
/// - ana's seat and bo's each read no task unattended, none gated and none waiting;
/// - `task-9` answers nothing, as the kernel's read sees nothing of it.
#[test]
fn after_its_answer_each_read_of_the_journeys_answers_what_the_kernel_s_read_shows() {
    let world = sent("reads-after");
    for (by, line) in [("bo", TAKE), ("bo", ANSWER)] {
        assert!(spoken(&world, by, line).is_ok(), "{line}");
    }

    let closed = viewed(&world, "ana", &read("ana", r#"{"task":"task-1"}"#));
    let head = viewed(&world, "ana", &read("ana", r#"{"head":"agent/ana"}"#));
    let seats = [
        viewed(&world, "ana", &read("ana", r#"{"seat":"agent/ana"}"#)),
        viewed(&world, "bo", &read("bo", r#"{"seat":"agent/bo"}"#)),
    ];
    let nothing = viewed(&world, "ana", &read("ana", r#"{"task":"task-9"}"#));
    let kernel_head = items(
        &world
            .read("ana", agent("ana"), Thing::Head(agent("ana")))
            .unwrap(),
    );
    let kernel_nothing = world.read("ana", agent("ana"), Thing::Task(Id("task-9".to_owned())));

    let line = |line: &str| Ok(Some(line.to_owned()));
    assert_eq!(
        closed,
        line(
            r#"{"task":{"position":"closed","ending":"completed","detail":"answer","unattended":false,"message":"message-1","joined_messages":["message-2"],"answer":"message-2","from":"agent/ana","to":"agent/bo","opened_at":"0","ended_at":"0","deadline":"1209600","custodies":[{"seat":"agent/bo","taken_at":"0","ended":"ended","ended_at":"0"}]}}"#
        )
    );
    assert_eq!(head, Ok(Some(kernel_head.clone())));
    assert!(
        kernel_head.starts_with(r#"{"head":{"items":[{"word":"joined","fact":""#),
        "{kernel_head}"
    );
    assert!(
        kernel_head.ends_with(r#"{"word":"ending","fact":"task-1"}]}}"#),
        "{kernel_head}"
    );
    let none = r#"{"seat":{"unattended":"0","gated":"0","waiting":[],"held":[],"sent":[]}}"#;
    assert_eq!(seats, [line(none), line(none)]);
    assert_eq!(nothing, Ok(None));
    assert_eq!(kernel_nothing, Ok(Seen::Nothing));
}

/// A read is made as a seat, or as the owner; one made as the owner by a principal that is not the
/// space's owner answers nothing, and one in a capacity, of a set or a thing this version does not
/// know stops as not built.
///
/// Scenario: a space where bo took `task-1` and `task-2`, sent by ana. Through the wire: ana reads
/// `task-1` made as `"owner"`; as `{"seat":"owner"}`; as her seat in the capacity of `agent/bo`;
/// and as her seat, the set `set-1` and a budget.
///
/// Expected behavior:
/// - made as `"owner"`, it answers nothing, as an id that names nothing does: ana is not the
///   space's owner;
/// - made as `{"seat":"owner"}`, it is read as a seat, and stops as a refusal worded
///   `malformed`, in the case of a form, saying how one is written in `as`;
/// - in a capacity, it stops as not built, naming the capacity;
/// - of a set it stops as not built, before anything is read, naming what the wire's `Seen` names;
///   of a budget, naming what the machine reads.
#[test]
fn a_read_is_made_as_a_seat_and_what_the_wire_s_seen_names_no_word_for_stops() {
    let world = taken("reads-as");

    let owner = viewed(&world, "ana", r#"{"as":"owner","of":{"task":"task-1"}}"#);
    let a_seat_named_owner = viewed(
        &world,
        "ana",
        r#"{"as":{"seat":"owner"},"of":{"task":"task-1"}}"#,
    );
    let in_a_capacity = viewed(
        &world,
        "ana",
        r#"{"as":{"seat":"agent/ana"},"capacity":{"seat":"agent/bo"},"of":{"task":"task-1"}}"#,
    );
    let set = viewed(&world, "ana", &read("ana", r#"{"set":"set-1"}"#));
    let budget = viewed(
        &world,
        "ana",
        &read("ana", r#"{"budget":{"task":"task-1","meter":"money"}}"#),
    );

    let not_built = |what: &str| Err(Failed::NotBuilt(what.to_owned()));
    assert_eq!(owner, Ok(None));
    assert_eq!(
        a_seat_named_owner,
        Err(Failed::Refuses(Refuses {
            case: Case::Form,
            words: "a seat in `as` is written `<role>/<key>`, which `owner` is not".to_owned(),
            worded: Worded::Malformed
        }))
    );
    assert_eq!(
        in_a_capacity,
        not_built("the machine reads no read from the wire that names a capacity")
    );
    let no_word = "the wire's `Seen` names a task, a message, a seat, a seat's head, a seat's news, a hold, a gated act, a registration's door or an address's card; a set is a later version's";
    assert_eq!(set, not_built(no_word));
    assert!(
        matches!(&budget, Err(Failed::NotBuilt(what)) if what.starts_with("the machine reads a task, a message, a set, a seat, a seat's head, a seat's news, a hold, a gated act, a registration's door or an address's card from the wire, and no other thing")),
        "{budget:?}"
    );
}

/// The owner reads every task of its scope at the grade of the envelope, and the `owner` seat's
/// head, as no seat, in the wire's words as the kernel's owner read shows them; it sees no message,
/// and another seat's head it does not read.
///
/// Scenario: a space where bo took `task-1` and `task-2`, sent by ana, and nothing was set aside.
/// Through the wire, the space's owner reads, made as `"owner"`, `task-1`, the head of
/// `owner/work`, ana's head and `message-1`; ana reads `task-1` as her seat. The owner also reads
/// `task-1`, the head and `message-1` as the machine's own read made as the owner (§4.6, §8.3).
///
/// Expected behavior:
/// - the owner reads `task-1` in the very words its sender does, `taken`, and the kernel's read
///   shows it taken, though no party of its envelope names the owner;
/// - the owner seat's head reads as a head that holds nothing, and the kernel's read shows it so;
/// - the kernel's read of `message-1` stops as a thing the owner does not see, so that through the
///   wire it reads nothing, though it reads the id on the task;
/// - ana's head stops as not built, as a read made as the owner that this version does not build.
#[test]
fn the_owner_reads_every_task_of_its_scope_and_the_owner_seat_s_head_as_no_seat() {
    let world = taken("reads-as-owner");
    let as_owner = |of: &str| format!(r#"{{"as":"owner","of":{of}}}"#);
    let kernel = |of: Thing| {
        let read = OwnerRead {
            credential: Credential("owner".to_owned()),
            space: space(),
            of,
        };
        answered(world.machine.read_as_owner(&principal("owner"), &read))
    };
    let owner_seat = Seat {
        space: space(),
        role: Name("owner".to_owned()),
        point: space().0,
    };

    let task = viewed(&world, "owner", &as_owner(r#"{"task":"task-1"}"#));
    let by_its_sender = viewed(&world, "ana", &read("ana", r#"{"task":"task-1"}"#));
    let head = viewed(&world, "owner", &as_owner(r#"{"head":"owner/work"}"#));
    let another = viewed(&world, "owner", &as_owner(r#"{"head":"agent/ana"}"#));
    let message = viewed(&world, "owner", &as_owner(r#"{"message":"message-1"}"#));
    let kernel_task = kernel(Thing::Task(Id("task-1".to_owned())));
    let kernel_head = kernel(Thing::Head(owner_seat));
    let kernel_message = kernel(Thing::Message(Id("message-1".to_owned())));

    assert_eq!(task, by_its_sender);
    assert_eq!(
        task,
        Ok(Some(
            r#"{"task":{"position":"taken","unattended":true,"message":"message-1","from":"agent/ana","to":"agent/bo","opened_at":"0","deadline":"1209600","custodies":[{"seat":"agent/bo","taken_at":"0"}]}}"#.to_owned()
        ))
    );
    assert!(
        matches!(
            &kernel_task,
            Ok(Seen::Task {
                position: Position::Taken,
                ..
            })
        ),
        "{kernel_task:?}"
    );
    assert_eq!(head, Ok(Some(r#"{"head":{"items":[]}}"#.to_owned())));
    assert_eq!(kernel_head, Ok(Seen::Head(Vec::new())));
    assert_eq!(kernel_message, Err(Failed::NotBuilt(UNSEEN.to_owned())));
    assert_eq!(message, Ok(None));
    assert!(
        matches!(&another, Err(Failed::NotBuilt(what)) if what.starts_with("a read made as the owner of a seat")),
        "{another:?}"
    );
}

/// A read of what its reader may not see answers what an id that names nothing does, and a read
/// that stops for another reason still says so.
///
/// Scenario: a space where bo took `task-1` and `task-2`, sent by ana, and `cy` holds the seat
/// `agent/cy`. Through the wire, each beside the same read of what does not exist, `task-9`,
/// `message-9` or the seat `agent/zed`, which nobody holds: cy, as `agent/cy`, reads `task-1`,
/// `message-1`, which says `status?`, bo's seat and bo's head; ana, as `agent/ana`, bo's seat and
/// bo's head; and bo, as `agent/ana`, a seat he does not attend, `task-1` and `message-1`. Each of
/// the eight is also made as the kernel's read. Then the store is restored at an era the anchor does
/// not hold, and ana reads `task-1`.
///
/// Expected behavior:
/// - the kernel stops each of the eight, so that the machine tells the stop from a thing seen;
/// - through the wire each is answered nothing, exactly as the read beside it is: of the message,
///   neither what it says, nor who said it, nor whom it is to;
/// - ana's read of the restored store stops as a store put back, naming the eras.
#[test]
fn a_read_of_what_its_reader_may_not_see_answers_as_an_id_that_names_nothing() {
    let mut world = taken("reads-stranger");
    assert!(world.act("cy", None, register("cy")).is_ok());
    let task = || Thing::Task(Id("task-1".to_owned()));
    let (seat, head) = (|| Thing::Seat(agent("bo")), || Thing::Head(agent("bo")));
    let (task_1, task_9) = (r#"{"task":"task-1"}"#, r#"{"task":"task-9"}"#);
    let message = || Thing::Message(Id("message-1".to_owned()));
    let (message_1, message_9) = (r#"{"message":"message-1"}"#, r#"{"message":"message-9"}"#);
    let (bo_seat, no_seat) = (r#"{"seat":"agent/bo"}"#, r#"{"seat":"agent/zed"}"#);
    let (bo_head, no_head) = (r#"{"head":"agent/bo"}"#, r#"{"head":"agent/zed"}"#);
    let cases = [
        ("cy", "cy", task(), task_1, task_9),
        ("cy", "cy", message(), message_1, message_9),
        ("cy", "cy", seat(), bo_seat, no_seat),
        ("cy", "cy", head(), bo_head, no_head),
        ("ana", "ana", seat(), bo_seat, no_seat),
        ("ana", "ana", head(), bo_head, no_head),
        ("bo", "ana", task(), task_1, task_9),
        ("bo", "ana", message(), message_1, message_9),
    ];

    for (who, reads_as, thing, unseen, nothing) in cases {
        let stopped = world.read(who, agent(reads_as), thing);
        let of_what_is = viewed(&world, who, &read(reads_as, unseen));
        let of_nothing = viewed(&world, who, &read(reads_as, nothing));

        assert!(matches!(stopped, Err(Failed::NotBuilt(_))), "{stopped:?}");
        assert_eq!(of_what_is, Ok(None), "{who} as {reads_as} of {unseen}");
        assert_eq!(of_what_is, of_nothing, "{who} as {reads_as} of {unseen}");
    }
    world.restored(7);
    let restored = viewed(&world, "ana", &read("ana", task_1));
    assert!(
        matches!(&restored, Err(Failed::PutBack(what)) if what.contains("the store reads at the era 7")),
        "{restored:?}"
    );
}
