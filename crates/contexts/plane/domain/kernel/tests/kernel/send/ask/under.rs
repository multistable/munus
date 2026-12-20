// SPDX-License-Identifier: Apache-2.0
//! What an ask is made under (§8.1, §10): its author's registration, which a lapse on the way ends
//! before anything is decided, and the turn it is made in, whose task is its parent.

use munus_kernel::acts::{Answering, Asking, Stated, Taking};
use munus_kernel::saying::ask::{Addition, Answer};
use munus_kernel::saying::parent::Said as Turned;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::shape::act::Act;
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Digest, Time};
use munus_kernel::shape::machine::Reaction;
use munus_kernel::shape::saying::{ClosingRule, Of, Rest, Set, SetDefault};
use munus_kernel::shape::seats::{Breaks, Lease};

use super::{asking, id, members, set, stated};
use crate::saying::acts::{AGENTS, by, refusal};
use crate::saying::world::World;
use crate::talk::{name, seat};

/// An ask, an addition and an answer made after their author's registration lapsed are each
/// refused `not_holder`, after the lapse is recorded.
///
/// Scenario: `agent` states a lease of 3 that work breaks; ana asks `agent/bo`, expecting `agent/cy`;
/// at 6, a table of cases, each in a space of its own: ana asks again; ana adds `agent/di`; cy
/// answers the ask (§8.1, steps 3 and 4; §13, where a sentence reads two ways: "an answer to an ask
/// made as a member seat its author does not attend", refused `not_holder`).
///
/// Expected behavior:
/// - the ask, the addition and the answer are each refused `not_holder`;
/// - the plane's `end`, `lapsed`, is the last entry recorded, and the ask's set stays open.
#[test]
fn an_ask_an_addition_and_an_answer_after_their_author_s_registration_lapsed_are_refused() {
    let again = stated(asking(
        &seat("agent", "bo"),
        &members(&["cy"]),
        ClosingRule::One,
    ));
    let added = Stated::Ask(Asking::Addition(Addition {
        set: id("set-1"),
        members: members(&["di"]),
    }));
    let answer = Stated::Answer(Answering::Set(Answer {
        set: id("set-1"),
        kind: name("answer"),
    }));
    for (who, act, code) in [
        ("ana", again, "not_holder"),
        ("ana", added, "not_holder"),
        ("cy", answer, "not_holder"),
    ] {
        let mut world = World::new(&AGENTS, &[]);
        by(
            &mut world,
            "ana",
            stated(asking(
                &seat("agent", "bo"),
                &members(&["cy"]),
                ClosingRule::One,
            )),
        )
        .unwrap()
        .unwrap();
        if let Some(role) = world.state.roles.get_mut(&name("agent")) {
            role.lease = Some(Lease {
                silence: Time(3),
                breaks: Breaks::Work,
            });
        }
        world.now = Time(6);
        let said = format!("{who}: {act:?}");

        let came = by(&mut world, who, act);

        assert_eq!(came, Ok(Err(refusal(code))), "{said}");
        let last = world
            .state
            .entries
            .last()
            .map(|entry| (entry.act, entry.declared.said.clone()));
        assert_eq!(
            last,
            Some((
                Act::Reaction(Reaction::End),
                vec![Said::Name(name("lapsed"))]
            )),
            "{said}"
        );
        assert!(matches!(set(&world), Set::Open(_)), "{said}");
    }
}

/// A cancel of an ask's set made after its author's registration lapsed is refused `not_holder`,
/// after the lapse is recorded.
///
/// Scenario: `agent` states a lease of 3 that work breaks; ana asks `agent/bo`, expecting `agent/cy`;
/// at 6 ana cancels the ask's set (§8.1, steps 3 and 4: a registration that ended on the way leaves
/// its author attending no seat).
///
/// Expected behavior:
/// - the cancel is refused `not_holder`;
/// - the plane's `end`, `lapsed`, is the last entry recorded, and the ask's set stays open.
#[test]
fn a_cancel_of_an_ask_after_its_author_s_registration_lapsed_is_refused_not_holder() {
    let mut world = World::new(&AGENTS, &[]);
    by(
        &mut world,
        "ana",
        stated(asking(
            &seat("agent", "bo"),
            &members(&["cy"]),
            ClosingRule::One,
        )),
    )
    .unwrap()
    .unwrap();
    if let Some(role) = world.state.roles.get_mut(&name("agent")) {
        role.lease = Some(Lease {
            silence: Time(3),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(6);

    let came = by(
        &mut world,
        "ana",
        Stated::Cancel(munus_kernel::acts::Canceling::Set(id("set-1"))),
    );

    assert_eq!(came, Ok(Err(refusal("not_holder"))));
    let last = world
        .state
        .entries
        .last()
        .map(|entry| (entry.act, entry.declared.said.clone()));
    assert_eq!(
        last,
        Some((
            Act::Reaction(Reaction::End),
            vec![Said::Name(name("lapsed"))]
        ))
    );
    assert!(matches!(set(&world), Set::Open(_)));
}

/// An answer naming a set, made as a seat whose registration ends on its way, is refused
/// `not_holder`, whatever the set, after the end is recorded.
///
/// Scenario: `agent` states a lease of 3 that work breaks; a table of cases, each in a space of its
/// own: ana sends to the selection of `agent/bo` and `agent/di` under `all`, which opens the set of
/// copies `set-1`; and ana asks `agent/bo`, expecting `agent/di`. At 6 cy answers `set-1` as
/// `agent/cy`, whose registration lapsed at 3 (§8.1, steps 3 and 4: a registration that ended on
/// the way leaves its author attending no seat, whatever the set).
///
/// Expected behavior:
/// - each answer is refused `not_holder`;
/// - in each, the plane's `end`, `lapsed`, is the last entry recorded, and the set stays open.
#[test]
fn an_answer_naming_a_set_as_a_seat_whose_registration_ends_on_its_way_is_refused_not_holder() {
    let copies = Stated::Send(Send {
        to: Addressed::Selection(vec![seat("agent", "bo"), seat("agent", "di")]),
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
        set: Some(Closing {
            line: ClosingRule::All,
            rest: Rest::Cancel,
            default: SetDefault::Stop,
        }),
        wake: false,
        plan: false,
    });
    let ask = stated(asking(
        &seat("agent", "bo"),
        &members(&["di"]),
        ClosingRule::One,
    ));
    for (opens, code) in [(copies, "not_holder"), (ask, "not_holder")] {
        let mut world = World::new(&AGENTS, &[]);
        let said = format!("{opens:?}");
        by(&mut world, "ana", opens).unwrap().unwrap();
        if let Some(role) = world.state.roles.get_mut(&name("agent")) {
            role.lease = Some(Lease {
                silence: Time(3),
                breaks: Breaks::Work,
            });
        }
        world.now = Time(6);

        let came = by(
            &mut world,
            "cy",
            Stated::Answer(Answering::Set(Answer {
                set: id("set-1"),
                kind: name("answer"),
            })),
        );

        assert_eq!(came, Ok(Err(refusal(code))), "{said}");
        let last = world
            .state
            .entries
            .last()
            .map(|entry| (entry.act, entry.declared.said.clone()));
        assert_eq!(
            last,
            Some((
                Act::Reaction(Reaction::End),
                vec![Said::Name(name("lapsed"))]
            )),
            "{said}"
        );
        assert!(matches!(set(&world), Set::Open(_)), "{said}");
    }
}

/// An ask made in a turn has the task its turn fetched as its parent, and its entry states the turn.
///
/// Scenario: ana sent bo `x`; bo took `task-1` and pulled it in its turn `w`; bo asks `agent/cy`,
/// expecting `agent/cy`, under `one`, in its turn `w` (§10; §13, a set's `parent`; §1.1, a turn an act
/// states is the pair `[turn, <its name>]`).
///
/// Expected behavior:
/// - its entry states `agent/cy`, and the pair `turn` with `w`;
/// - its set's parent is `task-1`.
#[test]
fn an_ask_made_in_a_turn_has_its_turn_s_task_as_its_parent() {
    let mut world = World::new(&AGENTS, &[]);
    let bo = seat("agent", "bo");
    let send = Send {
        to: Addressed::Seat(bo.clone()),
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
    };
    world.must("ana", Some(seat("agent", "ana")), Stated::Send(send));
    world.must(
        "bo",
        Some(bo.clone()),
        Stated::Take(Taking::Task(id("task-1"))),
    );
    world.pull("bo", &bo, "w", &[&id("task-1")]);
    let mut ask = asking(&seat("agent", "cy"), &members(&["cy"]), ClosingRule::One);
    ask.turn = Some(Turned::Turn(name("w")));

    let came = by(&mut world, "bo", stated(ask));

    let Ok(Ok(verdict)) = came else {
        panic!("not admitted: {came:?}");
    };
    let entry = verdict.act.as_ref().expect("an entry");
    assert_eq!(
        (&entry.declared.said, &entry.declared.fields),
        (
            &vec![Said::Seat(seat("agent", "cy"))],
            &vec![(name("turn"), Said::Name(name("w")))]
        )
    );
    let parent = match set(&world) {
        Set::Open(open) => match open.of {
            Of::Ask(asked) => asked.parent,
            Of::Copies(_) => None,
        },
        Set::Closed(_) => None,
    };
    assert_eq!(parent, Some(id("task-1")));
}
