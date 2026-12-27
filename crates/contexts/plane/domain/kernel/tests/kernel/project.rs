// SPDX-License-Identifier: Apache-2.0
//! What a reader sees (§8.3): a stakeholder reads a task, a message, a hold, a seat and its
//! head at the grade of the envelope, as the seat it attends or in the capacity it names, and a
//! message at the grade of its audience, content; any other reader stops as not built.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing, grade};
use munus_kernel::saying::send::{self, Addressed, Send, Sent};
use munus_kernel::saying::task::Position;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Digest, Generation, Grouped, Id, Measure, Revision, Time};
use munus_kernel::shape::machine::{Grade, Timing};
use munus_kernel::shape::parties::{Author, Capacity, Chain, Credential, Party};
use munus_kernel::shape::seats::{Hold, Holder, Live, Region, Seat, Token};
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{
    agent, converse, declaration, kinds, name, principal, registration, scope, seat, world,
};

mod budget;
mod gated;
mod health;
mod held;
mod owner;
mod registrants;
mod seat;
mod selected;

/// What ana's send of `x` to bo opened.
fn opened() -> send::Opened {
    send::opened(
        &Send {
            to: Addressed::Seat(seat("agent", "bo")),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        },
        &seat("agent", "bo"),
        Sent {
            act: Id("s1".to_owned()),
            author: Author::Principal {
                principal: principal("ana"),
                seat: seat("agent", "ana"),
                capacity: None,
                chain: Vec::new(),
            },
            sender: seat("agent", "ana"),
            message: Id("message-1".to_owned()),
            task: Id("task-1".to_owned()),
            budgets: Vec::new(),
            parent: None,
            stamp: munus_kernel::shape::task::Stamp {
                depth: 1,
                nearest: Vec::new(),
            },
            set: None,
        },
        Time(0),
    )
}

/// A world in which ana and cy each attend their agent's seat, ana's send to bo opened
/// `message-1` and `task-1`, bo's head was served it, and `owner` owns the space.
fn reading() -> Answers {
    let (ana, cy) = (seat("agent", "ana"), seat("agent", "cy"));
    let opened = opened();
    let mut world = world(&["ana", "cy"], "none", &[]);
    for (who, at) in [("ana", &ana), ("cy", &cy)] {
        world.put::<kind::Chain>(
            (principal(who), at.clone(), None),
            Some(Chain {
                registration: registration(who, at, 2),
                binding: None,
            }),
        );
    }
    world.put::<kind::Chain>((principal("cy"), ana.clone(), None), None);
    world.put::<kind::Held>(cy, Vec::new());
    world.put::<kind::Task>(Id("task-1".to_owned()), Some(opened.task));
    world.put::<kind::Shown>(Id("task-1".to_owned()), Vec::new());
    world.put::<kind::Task>(Id("task-9".to_owned()), None);
    world.put::<kind::Shown>(Id("task-9".to_owned()), Vec::new());
    world.put::<kind::Message>(Id("message-1".to_owned()), Some(opened.message));
    world.put::<kind::Hold>(
        Id("ana's hold".to_owned()),
        Some(Hold::Live(registration("ana", &ana, 2))),
    );
    world.put::<kind::Head>(ana.clone(), vec![opened.served]);
    world.put::<kind::Holders>(ana.clone(), vec![Hold::Live(registration("ana", &ana, 2))]);
    world.put::<kind::Role>(name("agent"), Some(agent()));
    for (measure, count) in [("unattended", 1), ("gated", 0)] {
        world.put::<kind::Measure>(
            (
                Measure {
                    name: name(measure),
                },
                vec![Grouped::Party(Party::Seat(ana.clone()))],
                Time(0),
            ),
            count,
        );
    }
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world
}

/// A read of `thing` by `who`, as its agent's seat.
fn read(who: &str, thing: Thing) -> Read {
    Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: seat("agent", who),
            capacity: None,
        },
        of: thing,
    }
}

/// A task's sender sees it, waiting and unattended, in two rounds.
///
/// Scenario: ana, the sender of `task-1`, a stakeholder its envelope names, reads it as
/// `agent/ana` (§8.3).
///
/// Expected behavior:
/// - the rounds are, by kind, `Principal`, then `Chain`, `Task` and `Shown`, the turns that
///   fetched it;
/// - she sees the task whole, its position `waiting`, unattended, shown in no turn.
#[test]
fn a_task_s_sender_sees_it_waiting_and_unattended_in_two_rounds() {
    let (seen, rounds) = converse::<Project>(
        &read("ana", Thing::Task(Id("task-1".to_owned()))),
        &reading(),
    );

    assert_eq!(kinds(&rounds), ["Principal", "Chain Task Shown"]);
    assert_eq!(
        seen,
        Ok(Seen::Task {
            task: opened().task,
            position: Position::Waiting,
            unattended: true,
            showings: 0,
        })
    );
}

/// A stakeholder sees a message, a hold with its token, a seat's counts and its head, and
/// nothing of a thing that does not exist.
///
/// Scenario: ana reads, as `agent/ana`: `message-1`, which she said; her own registration,
/// with its token of revision 2; her seat, at which one task is unattended and none gated;
/// her seat's head, served one task; and `task-9`, which does not exist.
///
/// Expected behavior:
/// - she sees the message whole;
/// - she sees her hold, with her token, the space's generation 1 and the revision 2;
/// - she sees her seat with 1 unattended task, 0 gated, and not vacant;
/// - she sees her head, with `task-1` served as a `task`;
/// - of `task-9` she sees nothing.
#[test]
fn a_stakeholder_sees_a_message_a_hold_a_seat_and_its_head_and_nothing_of_what_is_not() {
    let world = reading();
    let seen = |thing| converse::<Project>(&read("ana", thing), &world).0.unwrap();
    let hold = registration("ana", &seat("agent", "ana"), 2);

    assert_eq!(
        seen(Thing::Message(Id("message-1".to_owned()))),
        Seen::Message(opened().message)
    );
    assert_eq!(
        seen(Thing::Hold(Id("ana's hold".to_owned()))),
        Seen::Hold {
            hold: Hold::Live(hold.clone()),
            tokens: vec![(principal("ana"), hold.token)],
        }
    );
    assert_eq!(
        seen(Thing::Seat(seat("agent", "ana"))),
        Seen::Seat {
            unattended: 1,
            gated: 0,
            vacant: false,
        }
    );
    assert_eq!(
        seen(Thing::Head(seat("agent", "ana"))),
        Seen::Head(vec![Served {
            seat: seat("agent", "bo"),
            word: Item::Task,
            fact: Id("task-1".to_owned()),
        }])
    );
    assert_eq!(seen(Thing::Task(Id("task-9".to_owned()))), Seen::Nothing);
}

/// A reader that does not attend the seat it reads as, that is no stakeholder of what it
/// reads, or that reads a seat other than its own, stops as not built.
///
/// Scenario: a table of reads: cy reads `task-1` as `agent/ana`, which cy does not attend;
/// cy reads `task-1` as `agent/cy`, though the task names ana and bo alone and cy's seat holds
/// neither; and cy reads the head of `agent/ana`. What varies is the read.
///
/// Expected behavior:
/// - each stops as not built, in the specification's words, and sees nothing.
#[test]
fn a_reader_that_is_no_stakeholder_of_what_it_reads_stops_as_not_built() {
    let world = reading();
    let mut as_ana = read("cy", Thing::Task(Id("task-1".to_owned())));
    as_ana.reader.seat = seat("agent", "ana");
    let cases = [
        (as_ana, "a reader that does not attend the seat it reads as"),
        (
            read("cy", Thing::Task(Id("task-1".to_owned()))),
            "a reader that is no stakeholder of what it reads",
        ),
        (
            read("cy", Thing::Head(seat("agent", "ana"))),
            "a reader that reads a seat other than its own",
        ),
    ];

    for (read, why) in cases {
        assert_eq!(
            converse::<Project>(&read, &world).0,
            Err(NotBuilt(why)),
            "{why}"
        );
    }
}

/// What `sender`'s send to `to` opened, under the ids `<name>-task` and `<name>-message`.
fn sent(name: &str, sender: &Seat, to: &Seat) -> send::Opened {
    send::opened(
        &Send {
            to: Addressed::Seat(to.clone()),
            content: Digest("x".to_owned()),
            deadline: None,
            expires: None,
            budget: Vec::new(),
            turn: None,
            parent: None,
            about: None,
            context: None,
            reply_by: None,
            copies: 1,
            set: None,
            wake: false,
            plan: false,
        },
        to,
        Sent {
            act: Id(format!("{name}-act")),
            author: Author::Principal {
                principal: principal("ana"),
                seat: sender.clone(),
                capacity: None,
                chain: Vec::new(),
            },
            sender: sender.clone(),
            message: Id(format!("{name}-message")),
            task: Id(format!("{name}-task")),
            budgets: Vec::new(),
            parent: None,
            stamp: munus_kernel::shape::task::Stamp {
                depth: 1,
                nearest: Vec::new(),
            },
            set: None,
        },
        Time(0),
    )
}

/// A world in which ana attends `agent/ana`, whose seat binds `team/x` by `hold-7`; the seats
/// `team/x` and `team/c` hold nothing open and their heads are empty; and three sends were made:
/// `lent`, from `team/x` to bo; `own`, from `agent/ana` to bo; and `other`, from cy's seat to
/// `team/c`; `owner` owns the space.
fn lending() -> Answers {
    let (ana, x) = (seat("agent", "ana"), seat("team", "x"));
    let mut world = world(&["ana"], "none", &[]);
    let binding = Live {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(ana.clone()),
        region: Region::Seat(x.clone()),
        units: 1,
        limit: Some(1),
        generation: Generation(1),
        token: Token {
            generation: Generation(1),
            revision: Some(Revision(4)),
        },
        began: Time(0),
        taken: Revision(4),
        renewed: Time(0),
        source: None,
    };
    world.put::<kind::Chain>(
        (
            principal("ana"),
            ana.clone(),
            Some(Capacity::Seat(x.clone())),
        ),
        Some(Chain {
            registration: registration("ana", &ana, 2),
            binding: Some(binding.clone()),
        }),
    );
    world.put::<kind::Held>(ana.clone(), vec![Hold::Live(binding.clone())]);
    let team = declare::role(
        name("team"),
        &Declaration {
            keys: Some(false),
            ..declaration()
        },
        principal("owner"),
    )
    .unwrap();
    world.put::<kind::Role>(name("team"), Some(team));
    for (at, holders) in [
        (x, vec![Hold::Live(binding)]),
        (seat("team", "c"), Vec::new()),
    ] {
        world.put::<kind::Holders>(at.clone(), holders);
        world.put::<kind::Head>(at.clone(), Vec::new());
        for measure in ["unattended", "gated"] {
            world.put::<kind::Measure>(
                (
                    Measure {
                        name: name(measure),
                    },
                    vec![Grouped::Party(Party::Seat(at.clone()))],
                    Time(0),
                ),
                0,
            );
        }
    }
    let bo = seat("agent", "bo");
    for (opened, id) in [
        (sent("lent", &seat("team", "x"), &bo), "lent"),
        (sent("own", &ana, &bo), "own"),
        (
            sent("other", &seat("agent", "cy"), &seat("team", "c")),
            "other",
        ),
    ] {
        world.put::<kind::Task>(Id(format!("{id}-task")), Some(opened.task));
        world.put::<kind::Shown>(Id(format!("{id}-task")), Vec::new());
        world.put::<kind::Message>(Id(format!("{id}-message")), Some(opened.message));
    }
    world.put::<kind::Owner>(scope(), Some(principal("owner")));
    world
}

/// A read of `thing` by ana, as `agent/ana`, in the capacity of the seat `team/x`.
fn lent_read(thing: Thing) -> Read {
    Read {
        reader: Reader {
            credential: Credential("ana".to_owned()),
            seat: seat("agent", "ana"),
            capacity: Some(Capacity::Seat(seat("team", "x"))),
        },
        of: thing,
    }
}

/// A reader in a capacity reads the seat and the head that its capacity covers, and no third
/// seat's.
///
/// Scenario: ana reads as `agent/ana` in the capacity of `team/x`, which her seat binds: the seat
/// `team/x` and its head; then the seat `team/c` and its head, which neither the seat she attends
/// nor the one her capacity covers is (§2, §8.3).
///
/// Expected behavior:
/// - she sees `team/x` with nothing unattended or gated, and not vacant, and its head empty;
/// - the read of the seat `team/c`, and of its head, each stops as not built, a reader that
///   reads a seat other than its own.
#[test]
fn a_reader_in_a_capacity_reads_the_seat_and_head_it_covers_and_no_third_seat() {
    let world = lending();
    let seen = |thing| converse::<Project>(&lent_read(thing), &world).0;
    let other = Err(NotBuilt("a reader that reads a seat other than its own"));

    assert_eq!(
        seen(Thing::Seat(seat("team", "x"))),
        Ok(Seen::Seat {
            unattended: 0,
            gated: 0,
            vacant: false,
        })
    );
    assert_eq!(
        seen(Thing::Head(seat("team", "x"))),
        Ok(Seen::Head(Vec::new()))
    );
    assert_eq!(seen(Thing::Seat(seat("team", "c"))), other);
    assert_eq!(seen(Thing::Head(seat("team", "c"))), other);
}

/// A message's stakeholders read it at the grade of content, as its send stamped its audience.
///
/// Scenario: ana's send to bo leaves `message-1`, whose audience the send stamps by default: its
/// stakeholders alone, ana's seat and bo's, as of now (§8.1, step 3); the projection shows the
/// message to those two alone (§8.3).
///
/// Expected behavior:
/// - its audience names no party beyond its stakeholders, as of now;
/// - the grade at which a reader the projection shows it reads it is content.
#[test]
fn a_message_s_stakeholders_read_it_at_the_grade_of_content() {
    let message = opened().message;

    assert_eq!(message.envelope.audience.parties, Vec::<Party>::new());
    assert_eq!(message.envelope.audience.timing, Timing::Now);
    assert_eq!(grade(&message), Grade::Content);
}

/// A reader in a capacity reads a task and a message whose envelope names the seat it attends
/// or the one its capacity covers, and no other.
///
/// Scenario: ana reads as `agent/ana` in the capacity of `team/x` the task and the message of
/// three sends: `lent`, from `team/x`; `own`, from `agent/ana`; and `other`, from cy's seat to
/// `team/c`, which names neither of hers (§2, §8.3).
///
/// Expected behavior:
/// - she sees the task and the message of `lent` and of `own`, each whole;
/// - the task and the message of `other` each stop as not built, a reader that is no stakeholder
///   of what it reads.
#[test]
fn a_reader_in_a_capacity_reads_what_names_either_of_its_seats_and_nothing_else() {
    let world = lending();
    let seen = |thing| converse::<Project>(&lent_read(thing), &world).0;
    let none = Err(NotBuilt("a reader that is no stakeholder of what it reads"));
    let bo = seat("agent", "bo");

    for (id, sender) in [("lent", seat("team", "x")), ("own", seat("agent", "ana"))] {
        let opened = sent(id, &sender, &bo);
        assert_eq!(
            seen(Thing::Task(Id(format!("{id}-task")))),
            Ok(Seen::Task {
                task: opened.task,
                position: Position::Waiting,
                unattended: true,
                showings: 0,
            })
        );
        assert_eq!(
            seen(Thing::Message(Id(format!("{id}-message")))),
            Ok(Seen::Message(opened.message))
        );
    }
    assert_eq!(seen(Thing::Task(Id("other-task".to_owned()))), none);
    assert_eq!(seen(Thing::Message(Id("other-message".to_owned()))), none);
}
