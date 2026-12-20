// SPDX-License-Identifier: Apache-2.0
//! What a reader sees of a send to a selection (§4.7, §8.3): each addressee reads its own task and
//! the selection's message, as its author does, since a message is seen by each seat it is to; a
//! seat outside the list is no stakeholder of either; and a seat that holds an addressee's seat
//! by a live region sees that addressee's task as it sees any other.

use munus_kernel::project::{Project, Read, Reader, Seen, Thing};
use munus_kernel::saying::selection;
use munus_kernel::saying::send::Opened;
use munus_kernel::saying::task::Position;
use munus_kernel::shape::ask::{Answers, NotBuilt, kind};
use munus_kernel::shape::ledger::{Digest, Generation, Id, Revision, Time};
use munus_kernel::shape::parties::{Chain, Credential, Selection};
use munus_kernel::shape::seats::{Hold, Holder, Live, Region, Seat, Token};

use super::sent;
use crate::talk::{converse, name, principal, registration, seat, space, world};

/// The seat `review/cases/case-1`, under the region eve's seat holds.
fn case() -> Seat {
    seat("review", "cases/case-1")
}

/// ana's send to the selection of `review/cases/case-1` and `agent/bo`, in that order: what it
/// opened at each, `case-task` and `bo-task`, and its one message, `case-message`, to the
/// selection.
fn opened() -> (Opened, Opened) {
    let ana = seat("agent", "ana");
    let mut case = sent("case", &ana, &case());
    let bo = sent("bo", &ana, &seat("agent", "bo"));
    let to = Selection {
        seats: vec![self::case(), seat("agent", "bo")],
        digest: Digest("selection".to_owned()),
    };
    case.message = selection::addressed(case.message, to);
    (case, bo)
}

/// eve's seat's live hold of every seat under `review/cases`.
fn cases() -> Hold {
    Hold::Live(Live {
        id: Id("hold-7".to_owned()),
        holder: Holder::Seat(seat("agent", "eve")),
        region: Region::Prefix {
            space: space(),
            role: name("review"),
            prefix: name("cases"),
        },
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
    })
}

/// A world in which ana, bo, cy and eve each attend their agent's seat, and bo also attends
/// `review/cases/case-1`; eve's seat holds every seat under `review/cases`, and bo's and cy's
/// hold nothing; and ana's send to the selection opened its two tasks and its message.
fn reading() -> Answers {
    let mut world = world(&["ana", "bo", "cy", "eve"], "none", &[]);
    let attending = [
        ("ana", seat("agent", "ana")),
        ("bo", seat("agent", "bo")),
        ("bo", case()),
        ("cy", seat("agent", "cy")),
        ("eve", seat("agent", "eve")),
    ];
    for (who, at) in attending {
        world.put::<kind::Chain>(
            (principal(who), at.clone(), None),
            Some(Chain {
                registration: registration(who, &at, 2),
                binding: None,
            }),
        );
    }
    for (at, held) in [
        (seat("agent", "bo"), Vec::new()),
        (seat("agent", "cy"), Vec::new()),
        (seat("agent", "eve"), vec![cases()]),
    ] {
        world.put::<kind::Held>(at, held);
    }
    let (case, bo) = opened();
    for (id, task) in [("case-task", case.task), ("bo-task", bo.task)] {
        world.put::<kind::Task>(Id(id.to_owned()), Some(task));
        world.put::<kind::Shown>(Id(id.to_owned()), Vec::new());
    }
    world.put::<kind::Message>(Id("case-message".to_owned()), Some(case.message));
    world
}

/// What `who` sees of `thing`, reading as `at` and naming no capacity.
fn seen(who: &str, at: Seat, thing: Thing) -> Result<Seen, NotBuilt> {
    let read = Read {
        reader: Reader {
            credential: Credential(who.to_owned()),
            seat: at,
            capacity: None,
        },
        of: thing,
    };
    converse::<Project>(&read, &reading()).0
}

/// The task under `id`.
fn task(id: &str) -> Thing {
    Thing::Task(Id(id.to_owned()))
}

/// The selection's message, `case-message`.
fn message() -> Thing {
    Thing::Message(Id("case-message".to_owned()))
}

/// A task as a reader sees it whole: waiting, unattended, shown in no turn.
fn whole(task: munus_kernel::shape::task::Task) -> Seen {
    Seen::Task {
        task,
        position: Position::Waiting,
        unattended: true,
        showings: 0,
    }
}

/// Each addressee of a selection reads its own task and the selection's message, and so does the
/// message's author.
///
/// Scenario: ana's send to the selection of `review/cases/case-1` and `agent/bo` opened
/// `case-task` and `bo-task`, and its message `case-message`, to the selection. bo reads
/// `bo-task` as `agent/bo`; bo reads the message as `review/cases/case-1` and as `agent/bo`;
/// ana reads it as `agent/ana` (§4.7; §8.3: a message is seen by each seat it is to).
///
/// Expected behavior:
/// - bo sees `bo-task` whole;
/// - each read of the message sees it whole, its `to` the selection.
#[test]
fn an_addressee_of_a_selection_reads_its_own_task_and_the_selection_s_message() {
    let (case, bo) = opened();

    let own = seen("bo", seat("agent", "bo"), task("bo-task"));
    let read = vec![
        seen("bo", self::case(), message()),
        seen("bo", seat("agent", "bo"), message()),
        seen("ana", seat("agent", "ana"), message()),
    ];

    assert_eq!(own, Ok(whole(bo.task)));
    assert_eq!(read, vec![Ok(Seen::Message(case.message)); 3]);
}

/// A seat outside a selection is no stakeholder of its message, and an addressee none of another
/// addressee's task.
///
/// Scenario: the same send; cy, whose seat the selection does not name, reads `case-message` as
/// `agent/cy`; bo, an addressee, reads `case-task`, opened at the other seat, as `agent/bo`
/// (§8.3).
///
/// Expected behavior:
/// - each read stops as not built, as no stakeholder's, which a caller answers as an id that names
///   nothing.
#[test]
fn a_seat_outside_a_selection_is_no_stakeholder_of_its_message_nor_an_addressee_of_another_s_task()
{
    let none = Err(NotBuilt("a reader that is no stakeholder of what it reads"));

    let outside = seen("cy", seat("agent", "cy"), message());
    let another = seen("bo", seat("agent", "bo"), task("case-task"));

    assert_eq!((outside, another), (none.clone(), none));
}

/// A seat that holds an addressee's seat by a live region sees the task opened at it, as it sees
/// any task at a seat it holds.
///
/// Scenario: the same send; eve's seat holds every seat under `review/cases`, live; eve reads
/// `case-task`, opened at `review/cases/case-1`, as `agent/eve` (§3.1, §8.3).
///
/// Expected behavior:
/// - eve sees `case-task` whole.
#[test]
fn a_seat_that_holds_an_addressee_s_seat_sees_the_task_opened_at_it() {
    let (case, _) = opened();

    let held = seen("eve", seat("agent", "eve"), task("case-task"));

    assert_eq!(held, Ok(whole(case.task)));
}
