// SPDX-License-Identifier: Apache-2.0
//! What a message says reaches its reader through the machine: its receiver and its sender read
//! it, a pull shows each task with its message and what it says, and a reader the projection shows
//! nothing reads nothing of it (§4.2, §8.3; §8.1, step 3; §8.4, rule 1).

use kernel::acts::{Releasing, Stated};
use kernel::project::{Read, Reader, Seen, Thing};
use kernel::saying::send::Send;
use kernel::seats::end::Release;
use kernel::shape::ask::Verdict;
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::machine::Referred;
use kernel::shape::parties::Credential;
use kernel::shape::saying::Message;
use kernel::shape::seats::Seat;
use munus_machine::{Failed, Shown, Told};

use super::{id, landed, pulled};
use crate::moving::Point;
use crate::space::{
    World, agent, answer, answered, declare, lines, made, name, principal, register, send, take,
};

/// What the machine is told an act's content is, for a message whose act says `what`.
fn said(what: &str) -> Vec<u8> {
    format!("{what}, said").into_bytes()
}

/// What a message whose act says `what` tells its reader, in the conversation `context`.
fn told(what: &str, context: Option<&str>) -> Told {
    Told {
        content: said(what),
        context: context.map(name),
    }
}

/// The space where the owner declared `agent`, and `bo`, `ana` and `cy` each took a seat of it.
fn seated(name: &str) -> World {
    let mut world = World::new(name, lines());
    landed(world.act("owner", None, declare()));
    for who in ["bo", "ana", "cy"] {
        landed(world.act(who, None, register(who)));
    }
    world
}

/// Sends, as `who` at its own seat, under the act id `act`, to `agent/<to>`, the content
/// [`said`] of `<act> by <who>`; returns the verdict.
fn send_as(world: &World, who: &str, act: &str, to: &str) -> Verdict {
    let made = made(who, Some(agent(who)), act, send(agent(to), act));
    let content = said(&format!("{act} by {who}"));
    landed(answered(world.machine.admit(
        &principal(who),
        &made,
        &content,
    )))
}

/// The message a verdict made.
fn message_of(verdict: &Verdict) -> Message {
    let made = verdict.facts.iter().find_map(|fact| match fact {
        Fact::Message(message) => Some(message.clone()),
        Fact::Role(_)
        | Fact::Hold(_)
        | Fact::Task(_)
        | Fact::Gated(_)
        | Fact::Offer(_)
        | Fact::Set(_)
        | Fact::Clause(_)
        | Fact::PlanIndex(_)
        | Fact::Wakes(_) => None,
    });
    made.unwrap_or_else(|| panic!("the act made no message: {verdict:?}"))
}

/// The reader `who`, reading as `seat`.
fn reader(who: &str, seat: Seat) -> Reader {
    Reader {
        credential: Credential(who.to_owned()),
        seat,
        capacity: None,
    }
}

/// What `who`, reading as its own seat, reads the message `message` says, through the machine.
fn content(world: &World, who: &str, message: &Id) -> Result<Option<Vec<u8>>, Failed> {
    content_at(world, who, agent(who), message)
}

/// What `who`, reading as `seat`, reads the message `message` says, through the machine.
fn content_at(
    world: &World,
    who: &str,
    seat: Seat,
    message: &Id,
) -> Result<Option<Vec<u8>>, Failed> {
    let read = Read {
        reader: reader(who, seat),
        of: Thing::Message(message.clone()),
    };
    answered(world.machine.content(&principal(who), &read))
}

/// The hold a registration made, as its receipt names it.
fn hold_of(verdict: &Verdict) -> Id {
    match verdict.receipt.as_ref().map(|receipt| &receipt.refers) {
        Some(Referred::One(hold)) => hold.clone(),
        other => panic!("the take made no hold: {other:?}"),
    }
}

/// What a pull by `who` of the tasks `tasks` shows, read through the machine as its own seat.
fn shown(world: &World, who: &str, tasks: &[&str]) -> Result<Vec<Shown>, Failed> {
    let tasks: Vec<Id> = tasks.iter().map(|task| id(task)).collect();
    answered((world.machine).read_shown(&principal(who), &reader(who, agent(who)), &tasks))
}

/// A message's receiver reads what it says, and so does its sender.
///
/// Scenario: on the embedded store in memory, `ana` sends to `agent/bo`, the act carrying its
/// content; `bo`, reading as the seat the message is to, and `ana`, reading as the seat it was
/// said as, each read the message, its stakeholders, whom its send's default audience gives the
/// grade of content (§4.2, §8.3; §8.1, step 3).
///
/// Expected behavior:
/// - `bo` reads what it says, as the act carried it;
/// - `ana` reads the same;
/// - each still reads the message itself as before, whole.
#[test]
fn a_receiver_reads_what_a_message_says_and_its_sender_reads_its_own() {
    let world = seated("receiver reads");
    let message = message_of(&send_as(&world, "ana", "ask", "bo"));

    let by_bo = content(&world, "bo", &message.id);
    let by_ana = content(&world, "ana", &message.id);
    let seen = world.read("bo", agent("bo"), Thing::Message(message.id.clone()));

    assert_eq!(by_bo, Ok(Some(said("ask by ana"))));
    assert_eq!(by_ana, Ok(Some(said("ask by ana"))));
    assert_eq!(seen, Ok(Seen::Message(message)));
}

/// A reader outside a message's audience reads nothing of what it says, by a read or by a pull's
/// showing.
///
/// Scenario: `ana` sends to `agent/bo`, and `bo` takes the task; `cy`, who holds a seat of the same
/// role but is neither the message's sender nor its addressee, reads the message, and reads the
/// task as a pull's showing would; and `bo` reads, through the same call, a task, which holds no
/// content (§4.2), and a message id that names nothing (§8.3).
///
/// Expected behavior:
/// - `cy`'s read stops as not built, as the projection stops a reader that is no stakeholder, so
///   that neither content nor envelope reaches it;
/// - so does its showing of the task;
/// - `bo` reads no content of the task, and none of an id that names nothing.
#[test]
fn a_reader_outside_the_audience_reads_nothing_of_what_a_message_says() {
    let mut world = seated("outside");
    let message = message_of(&send_as(&world, "ana", "ask", "bo"));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    let none = Failed::NotBuilt("a reader that is no stakeholder of what it reads".to_owned());

    let by_cy = content(&world, "cy", &message.id);
    let shown_to_cy = shown(&world, "cy", &["task-1"]);
    let task = Read {
        reader: reader("bo", agent("bo")),
        of: Thing::Task(id("task-1")),
    };
    let of_a_task = answered(world.machine.content(&principal("bo"), &task));
    let of_nothing = content(&world, "bo", &id("message-9"));

    assert_eq!(by_cy, Err(none.clone()));
    assert_eq!(shown_to_cy, Err(none));
    assert_eq!(of_a_task, Ok(None));
    assert_eq!(of_nothing, Ok(None));
}

/// Each message reads what its own act carried, where two authors' acts share an id and an act
/// lands a take on its way.
///
/// Scenario: `ana` and `cy` each send to `agent/bo` under the same act id, `ask`, each with its own
/// content; then `bo` answers `ana`'s task without taking it first, so the answer lands the take on
/// its way: two entries under `bo`'s id, the take with no content and the answer with its own
/// (§9, clause 3; §8.4, rule 3). `bo` reads both messages, and `ana` the answer's.
///
/// Expected behavior:
/// - `bo` reads each message's own content, though the two acts share their id;
/// - `ana` reads the answer's content, not the take's.
#[test]
fn each_message_reads_what_its_own_act_carried() {
    let world = seated("its own entry");
    let from_ana = message_of(&send_as(&world, "ana", "ask", "bo"));
    let from_cy = message_of(&send_as(&world, "cy", "ask", "bo"));
    let made = made("bo", Some(agent("bo")), "reply", answer("task-1"));
    let reply = answered(world.machine.admit(&principal("bo"), &made, &said("reply")));
    let reply = message_of(&landed(reply));

    let read = [
        content(&world, "bo", &from_ana.id),
        content(&world, "bo", &from_cy.id),
        content(&world, "ana", &reply.id),
    ];

    assert_eq!(
        read,
        [
            Ok(Some(said("ask by ana"))),
            Ok(Some(said("ask by cy"))),
            Ok(Some(said("reply")))
        ]
    );
    assert_ne!(
        from_ana.envelope.source.author,
        from_cy.envelope.source.author
    );
}

/// A pull shows each task with its message and what the message says, to the seat it pulls at.
///
/// Scenario: `ana` and `cy` each send to `agent/bo`, under acts `first` and `second`; `bo` takes
/// both tasks and pulls them into the turn `work`; the tasks the pull shows are read through the
/// machine as `agent/bo` (§4.6; §8.4, rule 1: the runtime reads what was said with its own
/// credential).
///
/// Expected behavior:
/// - the pull keeps the turn, which fetched both tasks;
/// - each task is shown with its own message, whole, and what its own act carried, in the order
///   asked.
#[test]
fn a_pull_shows_each_task_with_its_message_and_what_it_says() {
    let mut world = seated("pull shows");
    let first = message_of(&send_as(&world, "ana", "first", "bo"));
    let second = message_of(&send_as(&world, "cy", "second", "bo"));
    landed(world.act("bo", Some(agent("bo")), take("task-1")));
    landed(world.act("bo", Some(agent("bo")), take("task-2")));
    let turn = pulled(world.pull("bo", agent("bo"), "work", &["task-1", "task-2"]));

    let read = shown(&world, "bo", &["task-1", "task-2"]);

    assert_eq!(kernel::saying::turn::fetched(&turn).len(), 2);
    assert_eq!(
        read,
        Ok(vec![
            Shown {
                task: id("task-1"),
                message: first,
                told: Some(told("first by ana", None)),
            },
            Shown {
                task: id("task-2"),
                message: second,
                told: Some(told("second by cy", None)),
            },
        ])
    );
}

/// The name an author gives its conversation is kept with its send and told with what the message
/// says, to the seat that pulls it, by a machine started again as well; a conversation given no
/// name tells of none.
///
/// Scenario: `ana` sends to `agent/bo` under `first`, naming the conversation `trip`, and under
/// `second`, naming none; `bo` takes both tasks and pulls them; the tasks the pull shows are read
/// through the machine, and through another started on the same store (§1.1, §4.6, §8.3).
///
/// Expected behavior:
/// - both machines tell `bo` what each message says, the first with the name `trip` and the second
///   with none;
/// - the first send's entry keeps the name as its field `context`, and no fact holds it.
#[test]
fn the_name_an_author_gives_its_conversation_is_kept_with_its_send_and_told_with_what_it_says() {
    let mut world = seated("context kept");
    for (act, context) in [("first", Some("trip")), ("second", None)] {
        let Stated::Send(stated) = send(agent("bo"), act) else {
            panic!("a send");
        };
        let stated = Stated::Send(Send {
            context: context.map(name),
            ..stated
        });
        let made = made("ana", Some(agent("ana")), act, stated);
        landed(answered(world.machine.admit(
            &principal("ana"),
            &made,
            &said(act),
        )));
    }
    let tasks = ["task-1", "task-2"];
    for task in tasks {
        landed(world.act("bo", Some(agent("bo")), take(task)));
    }
    pulled(world.pull("bo", agent("bo"), "work", &tasks));

    let read = shown(&world, "bo", &tasks).unwrap();
    let ids: Vec<Id> = tasks.iter().map(|task| id(task)).collect();
    let again = answered((world.restarted()).read_shown(
        &principal("bo"),
        &reader("bo", agent("bo")),
        &ids,
    ));

    let tells: Vec<Option<Told>> = read.iter().map(|shown| shown.told.clone()).collect();
    assert_eq!(
        tells,
        [
            Some(told("first", Some("trip"))),
            Some(told("second", None))
        ]
    );
    assert_eq!(again, Ok(read));
    let kept = (world.ledger().into_iter())
        .find(|entry| entry.id == id("first"))
        .unwrap();
    assert_eq!(
        kept.declared.fields,
        [(
            name("context"),
            kernel::shape::envelope::Said::Name(name("trip"))
        )]
    );
}

/// A writer that lands between a message's projection and the read of what it says makes the read
/// again, at one head.
///
/// Scenario: `ana` sends to `agent/bo`; `bo` reads the message's content once, and the store counts
/// the reads it took; then another act, `cy`'s send to `agent/ana`, is armed to land before the
/// last of those reads, the read of the content, and `bo` reads it again (§8.3: a read is at one
/// revision).
///
/// Expected behavior:
/// - both reads give what the message says;
/// - the second takes more reads than the first: the head moved under it, and it was made again;
/// - `cy`'s send landed.
#[test]
fn a_writer_between_the_projection_and_the_content_makes_the_read_again() {
    let world = seated("moved under");
    let message = message_of(&send_as(&world, "ana", "ask", "bo"));
    let store = world.machine.store();
    let before = store.reads();
    let first = content(&world, "bo", &message.id);
    let reads = store.reads() - before;
    let writer = world.another();
    store.arm(Point::Read(reads - 1), move || {
        let made = made(
            "cy",
            Some(agent("cy")),
            "between",
            send(agent("ana"), "between"),
        );
        landed(answered(writer.admit(&principal("cy"), &made, b"between")));
    });

    let before = store.reads();
    let second = content(&world, "bo", &message.id);
    let again = store.reads() - before;

    let due = Ok(Some(said("ask by ana")));
    assert_eq!((first, second), (due.clone(), due));
    assert!(again > reads, "{again} reads, against {reads}");
    assert!(
        world.ledger().iter().any(|entry| entry.id == id("between")),
        "cy's send did not land"
    );
}

/// A reader that stops attending the seat it reads as between the projection and the read of what
/// the message says is told nothing of it.
///
/// Scenario: on the embedded store in memory, `ana` sends to `agent/bo`, and `bo` reads what it
/// says once, the store counting the reads it took. Then, armed to land just before the last of
/// those reads, the read of the content, another writer ends `bo`'s registration; in the second
/// case `dee` then takes `agent/bo`, the seat changing hands. `bo` reads again; and in the second
/// case `dee` reads as `agent/bo` (§8.3: a reader reads as a seat it attends; a read is at one
/// revision). What varies is whether the seat stays empty or changes hands.
///
/// Expected behavior:
/// - in each, `bo`'s first read gives what the message says;
/// - in each, its second read stops as not built, a reader that does not attend the seat it reads
///   as, so no content reaches it: the projection was made again at the moved head;
/// - in each, the writer's release landed;
/// - where the seat changed hands, `dee`, now attending `agent/bo`, reads what the message says.
#[test]
fn a_reader_that_stops_attending_before_the_content_is_read_is_told_nothing() {
    for handed in [false, true] {
        let mut world = World::new(&format!("leaves {handed}"), lines());
        landed(world.act("owner", None, declare()));
        let hold = hold_of(&landed(world.act("bo", None, register("bo"))));
        landed(world.act("ana", None, register("ana")));
        let message = message_of(&send_as(&world, "ana", "ask", "bo"));
        let store = world.machine.store();
        let before = store.reads();
        let first = content(&world, "bo", &message.id);
        let reads = store.reads() - before;
        let writer = world.another();
        store.arm(Point::Read(reads - 1), move || {
            let release = Stated::Release(Releasing::Hold(Release { hold }));
            let leaving = made("bo", Some(agent("bo")), "leave", release);
            landed(answered(writer.admit(&principal("bo"), &leaving, b"")));
            if handed {
                let joining = made("dee", None, "join", register("bo"));
                landed(answered(writer.admit(&principal("dee"), &joining, b"")));
            }
        });

        let second = content(&world, "bo", &message.id);
        let by_dee = handed.then(|| content_at(&world, "dee", agent("bo"), &message.id));

        let stopped = "a reader that does not attend the seat it reads as".to_owned();
        assert_eq!(first, Ok(Some(said("ask by ana"))));
        assert_eq!(second, Err(Failed::NotBuilt(stopped)));
        assert!(
            world.ledger().iter().any(|entry| entry.id == id("leave")),
            "bo's release did not land"
        );
        assert_eq!(by_dee, handed.then(|| Ok(Some(said("ask by ana")))));
    }
}

/// One principal's sends from two seats under one act id each read what their own act carried.
///
/// Scenario: `ana` takes two seats of `agent`, `agent/ana` and `agent/desk`, and sends to
/// `agent/bo` from each under the same act id, `note`, each send carrying content that names its
/// seat: two acts, since an act is recorded under its principal, the seat it was made as and its id
/// (§9, clause 3). `bo` reads both messages, and `ana` reads each as the seat it said it from.
///
/// Expected behavior:
/// - `bo` reads, for each message, the content of the send from its own seat;
/// - `ana`, as `agent/ana` and as `agent/desk`, reads the same of the message said as that seat.
#[test]
fn one_principal_s_sends_from_two_seats_under_one_id_each_read_their_own() {
    let mut world = World::new("two seats", lines());
    landed(world.act("owner", None, declare()));
    for (who, point) in [("bo", "bo"), ("ana", "ana"), ("ana", "desk")] {
        landed(world.act(who, None, register(point)));
    }
    let from = |seat: &str| {
        let sending = made("ana", Some(agent(seat)), "note", send(agent("bo"), "note"));
        let carried = said(&format!("note from {seat}"));
        message_of(&landed(answered(world.machine.admit(
            &principal("ana"),
            &sending,
            &carried,
        ))))
    };
    let (own, desk) = (from("ana"), from("desk"));

    let by_bo = [
        content(&world, "bo", &own.id),
        content(&world, "bo", &desk.id),
    ];
    let by_ana = [
        content_at(&world, "ana", agent("ana"), &own.id),
        content_at(&world, "ana", agent("desk"), &desk.id),
    ];

    let due = [
        Ok(Some(said("note from ana"))),
        Ok(Some(said("note from desk"))),
    ];
    assert_eq!(by_bo, due);
    assert_eq!(by_ana, due);
}
