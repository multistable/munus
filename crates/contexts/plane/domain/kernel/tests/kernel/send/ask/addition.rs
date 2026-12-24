// SPDX-License-Identifier: Apache-2.0
//! An addition to an ask, by an `ask` naming its set (§4.7, §8.1): its asker adds members to the
//! expected set until the close; its refusals in §8.1's order, and what is not built.

use munus_kernel::acts::{Answering, Asking, Stated, Taking};
use munus_kernel::saying::ask::{Addition, Answer, Member};
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::seats::take::Take;
use munus_kernel::shape::act::Act;
use munus_kernel::shape::ask::{Missing, NotBuilt};
use munus_kernel::shape::ledger::{Digest, Time};
use munus_kernel::shape::machine::{Receipt, Referred, Refusal, Values};
use munus_kernel::shape::saying::{Asked, ClosingRule, Ending, Of, Rest, Set, SetDefault};
use munus_kernel::shape::seats::Seat;

use super::{asking, id, members, set, stated};
use crate::saying::acts::{AGENTS, bare, by, refusal, words};
use crate::saying::world::World;
use crate::send::selection::twice;
use crate::talk::{name, seat};

/// An addition of `added` to `set-1`.
fn adding(added: Vec<Member>) -> Stated {
    Stated::Ask(Asking::Addition(Addition {
        set: id("set-1"),
        members: added,
    }))
}

/// An answer of `set-1`.
fn answering() -> Stated {
    Stated::Answer(Answering::Set(Answer {
        set: id("set-1"),
        kind: name("answer"),
    }))
}

/// A space of the agents ana, bo, cy and di in which ana has asked `agent/bo`, expecting
/// `agent/cy`, under `line`, its deadline at 100.
fn asked(line: ClosingRule) -> World {
    let mut world = World::new(&AGENTS, &[]);
    let mut ask = asking(&seat("agent", "bo"), &members(&["cy"]), line);
    ask.deadline = Some(Time(100));
    world.must("ana", Some(seat("agent", "ana")), stated(ask));
    world
}

/// Returns the expected set of `set-1`.
fn expected(world: &World) -> Vec<Seat> {
    let of = match set(world) {
        Set::Open(open) => open.of,
        Set::Closed(closed) => closed.of,
    };
    match of {
        Of::Ask(Asked {
            expected,
            escalation: _,
            parent: _,
        }) => expected,
        Of::Copies(_) => Vec::new(),
    }
}

/// An addition appends its members to the expected set, and the line then counts over them.
///
/// Scenario: ana asks `agent/bo`, expecting `agent/cy`, under `all`; ana adds `agent/di`; cy
/// answers, then di (§4.7: "to which the asker may add, by an `ask` naming it, until the close";
/// `all` is every member of the expected set).
///
/// Expected behavior:
/// - the addition is one entry, `ask`, stating `add` and naming `set-1`, which serves nothing, and
///   its receipt refers to `set-1` with no outcome;
/// - the expected set is `agent/cy` then `agent/di`;
/// - after cy's answer the set is open, and after di's it is closed `completed`.
#[test]
fn an_addition_appends_its_members_to_the_expected_set_and_the_line_counts_over_them() {
    let mut world = asked(ClosingRule::All);

    let added = by(&mut world, "ana", adding(members(&["di"])));
    let after_cy = {
        by(&mut world, "cy", answering()).unwrap().unwrap();
        set(&world)
    };
    by(&mut world, "di", answering()).unwrap().unwrap();

    assert_eq!(words(&added), vec![(Act::Ask, vec![bare("add")])]);
    let Ok(Ok(added)) = added else {
        panic!("not admitted");
    };
    let entry = added.act.as_ref().expect("an entry");
    assert_eq!(
        entry
            .effects
            .iter()
            .map(|effect| &effect.fact)
            .collect::<Vec<_>>(),
        vec![&id("set-1")]
    );
    assert_eq!(added.heads, Vec::new());
    assert_eq!(
        added.receipt,
        Some(Receipt {
            refers: Referred::One(id("set-1")),
            outcome: None,
            wake: None,
            incarnation: None,
        })
    );
    assert_eq!(
        expected(&world),
        vec![seat("agent", "cy"), seat("agent", "di")]
    );
    assert!(matches!(after_cy, Set::Open(_)), "{after_cy:?}");
    let Set::Closed(closed) = set(&world) else {
        panic!("an open set");
    };
    assert_eq!(closed.ending, Ending::Completed);
}

/// An addition that names a seat already expected is admitted, as the reference model takes it:
/// the expected set then holds the seat twice, and `all` needs one more answer than its distinct
/// seats can give.
///
/// Scenario: ana asks `agent/bo`, expecting `agent/cy`, under `all`; ana adds `agent/cy` again;
/// cy answers (§4.7; the model appends what is added, and its repeats are among the added seats
/// alone).
///
/// Expected behavior:
/// - the addition is admitted, and the expected set is `agent/cy` twice;
/// - after cy's answer the set is still open.
#[test]
fn an_addition_of_a_seat_already_expected_holds_it_twice_as_the_model_does() {
    let mut world = asked(ClosingRule::All);

    let added = by(&mut world, "ana", adding(members(&["cy"])));
    by(&mut world, "cy", answering()).unwrap().unwrap();

    assert!(matches!(added, Ok(Ok(_))), "{added:?}");
    assert_eq!(
        expected(&world),
        vec![seat("agent", "cy"), seat("agent", "cy")]
    );
    assert!(matches!(set(&world), Set::Open(_)));
}

/// An addition is refused in §8.1's order: its seat, then a set another principal asked, then a
/// set that has closed, then a member that is no seat, then a seat it adds twice.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/cy`; a table of cases: ana adds `agent/di`
/// as `agent/bo`, which it does not attend; bo adds `agent/di` as `agent/bo`; ana adds `di`, a name
/// that is no seat; ana adds `agent/di` twice; and, once cy's answer has met the line `one`, ana
/// adds `agent/di` (§8.1, "Which refusal"; §4.7).
///
/// Expected behavior:
/// - the addition not attended is refused `not_holder`;
/// - bo's is refused `not_owed`;
/// - the member that is no seat is refused `undeclared`, with no nearest value;
/// - the seat added twice is refused `selection_repeats`, naming `agent/di`;
/// - the addition after the close is refused `closed`.
#[test]
fn an_addition_is_refused_in_the_text_s_order() {
    let di = || members(&["di"]);
    let cases: Vec<(&str, &str, Vec<Member>, Refusal)> = vec![
        ("ana", "bo", di(), refusal("not_holder")),
        ("bo", "bo", di(), refusal("not_owed")),
        (
            "ana",
            "ana",
            vec![Member::Name(name("di"))],
            Refusal {
                code: name("undeclared"),
                rule: None,
                values: Values::Nearest(Vec::new()),
            },
        ),
        (
            "ana",
            "ana",
            members(&["di", "di"]),
            twice(seat("agent", "di")),
        ),
    ];
    for (who, point, added, refused) in cases {
        let mut world = asked(ClosingRule::One);

        let came = world.act(who, Some(seat("agent", point)), adding(added));

        assert_eq!(came, Ok(Err(refused)), "{who} as {point}");
    }
    let mut world = asked(ClosingRule::One);
    by(&mut world, "cy", answering()).unwrap().unwrap();

    let after = by(&mut world, "ana", adding(di()));

    assert_eq!(after, Ok(Err(refusal("closed"))));
}

/// An addition at the ask's deadline is refused `closed`, and records nothing: the set's close is
/// what it acts on, the plane's own step to record.
///
/// Scenario: ana asks `agent/bo`, expecting `agent/cy`, under `one`, its deadline at 100; at 100,
/// before any courier, ana adds `agent/di` (§8.1, step 4: the set is a fact the addition names;
/// "Whose before what": a refused act commits only what fell due on its author's own facts).
///
/// Expected behavior:
/// - the addition is refused `closed`, and the ledger is as it was;
/// - the set still stands open, its expected set `agent/cy` alone.
#[test]
fn an_addition_at_the_deadline_is_refused_closed_and_leaves_the_close_to_the_plane() {
    let mut world = asked(ClosingRule::One);
    world.now = Time(100);
    let before = world.state.entries.len();

    let came = by(&mut world, "ana", adding(members(&["di"])));

    assert_eq!(came, Ok(Err(refusal("closed"))));
    assert_eq!(world.state.entries.len(), before);
    assert!(!matches!(set(&world), Set::Closed(_)));
    assert_eq!(expected(&world), vec![seat("agent", "cy")]);
}

/// An addition made as another seat of its asker's principal, or to a set of copies, stops as not
/// built.
///
/// Scenario: ana, which also attends `agent/ana2`, asks `agent/bo`, expecting `agent/cy`, and adds
/// `agent/di` as `agent/ana2`; apart, ana adds `agent/di` to the set of copies its send to the
/// selection of `agent/bo` and `agent/cy` under `all` opened (§4.7: the asker adds; a set of copies
/// has no expected set).
///
/// Expected behavior:
/// - the addition as `agent/ana2` stops on an act on a set made as another seat;
/// - the addition to the set of copies stops on an addition to a set of copies.
#[test]
fn an_addition_as_another_seat_or_to_a_set_of_copies_stops_as_not_built() {
    let mut world = asked(ClosingRule::One);
    let take = Take {
        seat: seat("agent", "ana2"),
        incarnation: None,
    };
    world.must("ana", None, Stated::Take(Taking::Seat(take)));
    let mut copies = World::new(&AGENTS, &[]);
    let send = Send {
        to: Addressed::Selection(vec![seat("agent", "bo"), seat("agent", "cy")]),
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
    };
    copies.must("ana", Some(seat("agent", "ana")), Stated::Send(send));

    let elsewhere = world.act("ana", Some(seat("agent", "ana2")), adding(members(&["di"])));
    let of_copies = by(&mut copies, "ana", adding(members(&["di"])));

    assert_eq!(
        elsewhere,
        Err(NotBuilt(
            "an act on a set made as a seat other than the one it was sent as"
        ))
    );
    assert_eq!(
        of_copies,
        Err(NotBuilt(
            "an addition to a set of copies, which has no expected set (§4.7)"
        ))
    );
}

/// An addition to a set that does not exist meets a lookup that missed, whose refusal is not
/// built, and stops there as at a check not built.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/cy`; ana adds `agent/di` to `set-9`, which
/// names no set, twice (§8.1: an addition looks up the id it names first; §13).
///
/// Expected behavior:
/// - it stops in the words that name what it meets;
/// - the lookup that missed named a set.
#[test]
fn an_addition_to_a_set_that_does_not_exist_stops_at_a_lookup_that_missed() {
    let mut world = asked(ClosingRule::One);
    let to_nothing = || {
        Stated::Ask(Asking::Addition(Addition {
            set: id("set-9"),
            members: members(&["di"]),
        }))
    };

    let came = by(&mut world, "ana", to_nothing());

    assert_eq!(came, Err(NotBuilt("an act on a set that does not exist")));
    assert_eq!(
        world.missed("ana", Some(seat("agent", "ana")), to_nothing()),
        Some(Missing::Set)
    );
}

/// An addition by another principal to an ask that has closed is refused `not_owed`, before the
/// close is looked at.
///
/// Scenario: ana's ask of `agent/bo`, expecting `agent/cy`, under `one`, met by cy's answer; then bo
/// adds `agent/di` as `agent/bo` (§8.1, "Which refusal": an act on a set is its asker's before it is
/// on an open set; the model's order, `not_owed` before `closed`).
///
/// Expected behavior:
/// - bo's addition is refused `not_owed`.
#[test]
fn an_addition_by_another_principal_to_a_closed_ask_is_refused_not_owed() {
    let mut world = asked(ClosingRule::One);
    by(&mut world, "cy", answering()).unwrap().unwrap();

    let stranger = by(&mut world, "bo", adding(members(&["di"])));

    assert_eq!(stranger, Ok(Err(refusal("not_owed"))));
}

/// An addition and a cancel naming an ask's set, made as a member seat their author does not
/// attend, are refused `not_holder`: only an answer of an ask is refused `not_asked` there.
///
/// Scenario: ana asks `agent/bo`, expecting `agent/cy`; a table of cases, each in a space of its
/// own: di, as `agent/cy`, which it does not attend, adds `agent/di`; and di, as `agent/cy`,
/// cancels the ask's set (§2; §8.1, step 3; §13, where a sentence reads two ways, whose row names
/// an answer alone).
///
/// Expected behavior:
/// - each is refused `not_holder`.
#[test]
fn an_addition_and_a_cancel_as_a_member_seat_not_attended_are_not_holder() {
    let cancel = Stated::Cancel(munus_kernel::acts::Canceling::Set(id("set-1")));
    for act in [adding(members(&["di"])), cancel] {
        let mut world = asked(ClosingRule::One);
        let said = format!("{act:?}");

        let came = world.act("di", Some(seat("agent", "cy")), act);

        assert_eq!(came, Ok(Err(refusal("not_holder"))), "{said}");
    }
}
