// SPDX-License-Identifier: Apache-2.0
//! A gated send's pass (§5): read again before the `pass` is recorded, its capacity and then the
//! repeats guard with the act itself left out; then its author's own `send` of what it holds, with
//! the draw it held given to its task; and what a pass meets that is not built.

use munus_kernel::admit::Admit;
use munus_kernel::saying::task;
use munus_kernel::seats::declare::{self, Declaration};
use munus_kernel::shape::act::{Act, Ending, Gated, Opens};
use munus_kernel::shape::ask::{NotBuilt, kind};
use munus_kernel::shape::envelope::{Declared, Said};
use munus_kernel::shape::ledger::{
    Amount, Budget, Carried, Digest, Entry, Fact, Generation, Id, Meter, Outcome, Revision, Time,
};
use munus_kernel::shape::machine::{Reaction, Refusal, Values};
use munus_kernel::shape::parties::{Author, Capacity, Plane};
use munus_kernel::shape::seats::{
    Breaks, Ending as Ended, Hold, Holder, Lapse, Lease, Live, Worked,
};
use munus_kernel::shape::turn::{Item, Served};

use crate::talk::{converse, kinds, name, principal, registration, seat};
use crate::time::waits::{approval, approving, waiting};

/// The entry the scope's owner's approval records at revision 6, naming `gated-1`.
fn approved() -> Entry {
    Entry {
        generation: Generation(1),
        revision: Revision(6),
        time: Time(0),
        author: Author::Owner(principal("owner")),
        act: Act::Witness,
        declared: Declared {
            said: vec![Said::Name(name("approved"))],
            ..Declared::default()
        },
        id: Id("a1".to_owned()),
        digest: Digest("a1's".to_owned()),
        outcome: Outcome::Admitted,
        effects: vec![Id("gated-1".to_owned()).into()],
    }
}

/// The plane's entry for `reaction` at revision 7 on `gated-1`, stating `said`, due at 0.
fn plane(reaction: Reaction, said: Vec<Said>, id: &str) -> Entry {
    Entry {
        generation: Generation(1),
        revision: Revision(7),
        time: Time(0),
        author: Author::Plane(Plane),
        act: Act::Reaction(reaction),
        declared: Declared {
            said,
            ..Declared::default()
        },
        id: Id(id.to_owned()),
        digest: Digest(id.to_owned()),
        outcome: Outcome::Applied { due: Time(0) },
        effects: vec![Id("gated-1".to_owned()).into()],
    }
}

/// The binding `desk-1` of `desk/d1`, held by ana's seat.
fn desk() -> Live {
    let mut binding = registration("ana", &seat("desk", "d1"), 4);
    binding.id = Id("desk-1".to_owned());
    binding.holder = Holder::Seat(seat("agent", "ana"));
    binding
}

/// A budget of `amount` on `money`, drawn on `parent-1`, as `carrier` carries it while it is open.
fn holding(carrier: &str, amount: i64) -> Carried {
    Carried {
        carrier: Id(carrier.to_owned()),
        budget: Budget {
            meter: Meter(name("money")),
            amount: Amount(amount),
            drawn_on: Some(Id("parent-1".to_owned())),
        },
        open: true,
        allotted: Amount(0),
        used: Amount(0),
        overrun: false,
    }
}

/// The same budget once its carrier has ended, or its gated act no longer waits.
fn closed(carrier: &str, amount: i64) -> Carried {
    Carried {
        open: false,
        ..holding(carrier, amount)
    }
}

/// The owner's approval lets a gated send pass: the `pass`, then its author's own `send`, which
/// opens its task with what its admission fixed, and gives its task the draw it held.
///
/// Scenario: `gated-1`, ana's send of `x` to bo admitted at 0, holding 4 on `money` drawn on
/// `parent-1`, waits on an approval that names no witness; no message besides it counts in its group
/// of the repeats guard; the scope's owner approves it at 0 (§5, §1.5, §1.1's table of what each act
/// records: an approval that lets a gated send pass).
///
/// Expected behavior:
/// - its rounds are, by kind, `Principal`, `Entry`, then `Owner Revision Gated`, then what the pass
///   reads, then the count besides it and the door of bo's registration;
/// - it records, in order, the owner's `witness` stating `approved`, the plane's `pass`, and ana's
///   `send` at revision 8, stating bo's seat alone, under the act's own id, naming `message-1` and
///   `task-1`;
/// - the act passed at 0; its task waits at bo's seat with the deadline fourteen days from the
///   act's admission, opened at the act's pass, and is served to bo's head;
/// - the draw it held is closed, with nothing under it, and `task-1` carries the 4, drawn on
///   `parent-1`;
/// - it answers no receipt.
#[test]
fn the_owner_s_approval_lets_a_gated_send_pass_in_its_author_s_own_send() {
    let mut held = waiting();
    let Opens::Send(opened) = &mut held.opens else {
        panic!("the act opens no send");
    };
    opened.budgets = vec![holding("gated-1", 4).budget];
    let (decided, rounds) = converse::<Admit>(
        &approval("owner", None),
        &approving(Gated::Waiting(held), 0),
    );
    let verdict = decided.unwrap();

    assert_eq!(
        kinds(&rounds),
        [
            "Principal",
            "Entry",
            "Owner Revision Gated",
            "Rules Made Made Holders",
            "Without Door"
        ]
    );
    let sent = Entry {
        generation: Generation(1),
        revision: Revision(8),
        time: Time(0),
        author: Author::Principal {
            principal: principal("ana"),
            seat: seat("agent", "ana"),
            capacity: None,
            chain: Vec::new(),
        },
        act: Act::Send,
        declared: Declared {
            said: vec![Said::Seat(seat("agent", "bo"))],
            ..Declared::default()
        },
        id: Id("s1".to_owned()),
        digest: Digest("s1's".to_owned()),
        outcome: Outcome::Admitted,
        effects: vec![
            Id("message-1".to_owned()).into(),
            Id("task-1".to_owned()).into(),
        ],
    };
    let pass = plane(Reaction::Pass, Vec::new(), "pass:gated-1:1:1");
    assert_eq!(verdict.act, Ok(approved()));
    assert_eq!(verdict.follows, vec![pass, sent]);
    let Some(Fact::Gated(Gated::Passed(passed))) = verdict.facts.first() else {
        panic!("no act passed: {:?}", verdict.facts);
    };
    assert_eq!(passed.passed, Time(0));
    let Some(Fact::Task(opened)) = verdict.facts.get(2) else {
        panic!("no task opened: {:?}", verdict.facts);
    };
    assert_eq!(task::id(opened), &Id("task-1".to_owned()));
    assert_eq!(task::to(opened), &seat("agent", "bo"));
    assert_eq!(
        task::deadline(task::envelope(opened)),
        Some(Time(14 * 24 * 60 * 60))
    );
    assert_eq!(task::history(opened).gated, Some(Id("gated-1".to_owned())));
    assert_eq!(
        verdict.heads,
        vec![Served {
            seat: seat("agent", "bo"),
            word: Item::Task,
            fact: Id("task-1".to_owned()),
        }]
    );
    let mut given = holding("task-1", 4);
    given.budget.amount = Amount(4);
    assert_eq!(verdict.budgets, vec![closed("gated-1", 4), given]);
    assert_eq!(verdict.receipt, None);
}

/// A pass is stopped where the act is read again: a capacity no longer live ends it
/// `capacity_gone`, and a message said again ends it `repeat`, each with no `pass`, its author
/// told and the draw it held released.
///
/// Scenario: `gated-1`, ana's send to bo holding 4 on `money` drawn on `parent-1`, which carries 10
/// with those 4 allotted, waits on an approval the owner gives at 0; in turn, it was made in the
/// capacity of `desk-1`, which has since been revoked; and one message besides it counts in its
/// group of the repeats guard, the act itself left out (§5; §1.5; §1.1's table: `end` stating
/// `capacity_gone`, or a code).
///
/// Expected behavior:
/// - each records the owner's `witness`, then the plane's `end` at revision 7, due at 0, stating
///   `capacity_gone` or `repeat`, and no `pass`;
/// - the act ended at 0 by that ending, a `repeat` naming `agent/bo`, its one address, of a count
///   of 1;
/// - an `ending` is served to ana's seat;
/// - the draw is closed, and `parent-1` has none of it allotted.
#[test]
fn a_pass_read_again_ends_at_a_capacity_gone_or_a_repeat_and_releases_its_draw() {
    let mut gone = waiting();
    gone.author = Author::Principal {
        principal: principal("ana"),
        seat: seat("agent", "ana"),
        capacity: Some(Capacity::Hold(Id("desk-1".to_owned()))),
        chain: Vec::new(),
    };
    let revoked = munus_kernel::seats::end::ended(&desk(), Time(0), Ended::Lapse(Lapse::Revoke));
    let repeat = Ending::Refused(Refusal {
        code: name("repeat"),
        rule: Some(name("repeats")),
        values: Values::Unattended {
            address: Box::new(seat("agent", "bo")),
            count: 1,
        },
    });
    for (held, counted, ending, word) in [
        (gone, 0, Ending::CapacityGone, "capacity_gone"),
        (waiting(), 1, repeat, "repeat"),
    ] {
        let mut held = held;
        let Opens::Send(opened) = &mut held.opens else {
            panic!("the act opens no send");
        };
        opened.budgets = vec![holding("gated-1", 4).budget];
        let mut world = approving(Gated::Waiting(held.clone()), counted);
        world.put::<kind::Hold>(Id("desk-1".to_owned()), Some(revoked.clone()));
        let mut parent = holding("parent-1", 10);
        parent.budget.drawn_on = None;
        parent.allotted = Amount(4);
        world.put::<kind::Budget>(
            (Id("gated-1".to_owned()), Meter(name("money"))),
            Some(holding("gated-1", 4)),
        );
        world.put::<kind::Budget>(
            (Id("parent-1".to_owned()), Meter(name("money"))),
            Some(parent.clone()),
        );

        let (decided, _) = converse::<Admit>(&approval("owner", None), &world);
        let verdict = decided.unwrap();

        let id = format!("end:gated-1/{word}:1:1");
        let said = vec![Said::Name(name(word))];
        assert_eq!(verdict.act, Ok(approved()), "{word}");
        assert_eq!(
            verdict.follows,
            vec![plane(Reaction::End, said, &id)],
            "{word}"
        );
        let ended = munus_kernel::time::gated::ended(held, Time(0), ending);
        assert_eq!(
            verdict.facts,
            vec![Fact::Gated(Gated::Ended(ended))],
            "{word}"
        );
        assert_eq!(
            verdict.heads,
            vec![Served {
                seat: seat("agent", "ana"),
                word: Item::Ending,
                fact: Id("gated-1".to_owned()),
            }],
            "{word}"
        );
        parent.allotted = Amount(0);
        assert_eq!(
            verdict.budgets,
            vec![closed("gated-1", 4), parent],
            "{word}"
        );
    }
}

/// What a pass meets after it is read again and has not built stops it as not built: an address
/// a door serves, at which the task it opens would be keyed to be handed.
///
/// Scenario: the owner approves `gated-1`, ana's send to bo, at 0, and bo's registration has a door
/// (§5; §8.4, rule 2).
///
/// Expected behavior:
/// - it stops as not built, as the pass of a gated send at an address a door serves.
#[test]
fn a_pass_at_an_address_a_door_serves_stops_it_as_not_built() {
    let mut woken = approving(Gated::Waiting(waiting()), 0);
    woken.put::<kind::Door>(
        Id("bo's hold".to_owned()),
        Some(munus_kernel::shape::seats::Door {
            registration: Id("bo's hold".to_owned()),
            address: name("door"),
            carries: munus_kernel::shape::hand::Carries::Bell,
            wait: Time(30),
            at_once: 1,
        }),
    );

    let decided = converse::<Admit>(&approval("owner", None), &woken)
        .0
        .map(|_| ());

    assert_eq!(
        decided,
        Err(NotBuilt(
            "the pass of a gated send at an address a door serves (§5; §8.4)"
        ))
    );
}

/// A pass is work under the hold its act names as its capacity, kept as a send's is: the hold's
/// next due time counted from the pass.
///
/// Scenario: the owner approves at 0 `gated-1`, ana's send to bo, made in the capacity of
/// `desk-1`, a live binding of `desk/d1` that ana's seat holds, of a role whose lease of 60 seconds
/// work breaks (§3.2: work under a hold is any admitted act that names it as its capacity; §5: a
/// gated act is work at its pass).
///
/// Expected behavior:
/// - it passes: the plane's `pass` and ana's `send` follow the owner's `witness`;
/// - its verdict keeps work under `desk-1` at 0, the hold next due at 60.
#[test]
fn a_pass_is_work_under_the_hold_its_act_names_as_its_capacity() {
    let mut held = waiting();
    held.author = Author::Principal {
        principal: principal("ana"),
        seat: seat("agent", "ana"),
        capacity: Some(Capacity::Hold(Id("desk-1".to_owned()))),
        chain: Vec::new(),
    };
    let mut world = approving(Gated::Waiting(held), 0);
    world.put::<kind::Hold>(Id("desk-1".to_owned()), Some(Hold::Live(desk())));
    let role = Declaration {
        keys: Some(false),
        lease: Some(Lease {
            silence: Time(60),
            breaks: Breaks::Work,
        }),
        ..crate::talk::declaration()
    };
    world.put::<kind::Role>(
        name("desk"),
        Some(declare::role(name("desk"), &role, principal("owner")).unwrap()),
    );

    let (decided, _) = converse::<Admit>(&approval("owner", None), &world);
    let verdict = decided.unwrap();

    let acts: Vec<_> = verdict.follows.iter().map(|entry| entry.act).collect();
    assert_eq!(acts, [Act::Reaction(Reaction::Pass), Act::Send]);
    assert_eq!(
        verdict.worked,
        Some(Worked {
            hold: Id("desk-1".to_owned()),
            at: Time(0),
            due: Some(Time(60)),
        })
    );
}
