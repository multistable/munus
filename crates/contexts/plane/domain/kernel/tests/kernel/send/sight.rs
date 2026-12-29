// SPDX-License-Identifier: Apache-2.0
//! Who sees a thread (§8.3), through a send about it: the address's role is looked up before
//! sight; a former custodian sees the task it held, and the message that opened it; a selection's
//! addressees and the holders of a copy's seat, a region's included, see its set and its message;
//! a seat that may witness sees every task; and a hold past its lease lets nothing be seen, every
//! such hold brought up to date first, in the order of their takes, and recorded whatever the act's
//! outcome.

mod gated;
mod lapsed;
mod owners;

use std::collections::BTreeMap;

use munus_kernel::acts::rule::Rule;
use munus_kernel::acts::{Releasing, Stated, Taking};
use munus_kernel::admit::Admit;
use munus_kernel::saying::send::{Addressed, Closing, Send};
use munus_kernel::seats::end::Release;
use munus_kernel::seats::take::Take;
use munus_kernel::shape::ask::{Answers, Asked, Question, decide, kind};
use munus_kernel::shape::envelope::Said;
use munus_kernel::shape::ledger::{Effect, Fact, Id, Time};
use munus_kernel::shape::saying::{ClosingRule, Rest, SetDefault};
use munus_kernel::shape::seats::{Breaks, Eligible, Hold, Holder, Lease, Match, Places, Seat};

use crate::saying::acts::{AGENTS, bare, one, refusal, send};
use crate::saying::joined::about;
use crate::saying::world::{Came, World};
use crate::talk::{declaration, made, name, seat};

/// `who`'s send, as `agent/<who>`, of `x` to `to` about `fact`.
fn said(world: &mut World, who: &str, to: &Seat, fact: &Id) -> Came {
    world.act(
        who,
        Some(seat("agent", who)),
        Stated::Send(about(to, &fact.0)),
    )
}

/// Whether `came` was admitted.
fn admitted(came: &Came) -> bool {
    matches!(came, Ok(Ok(_)))
}

/// The id of the one binding `world` holds, live: bo's of `review/space`.
fn binding(world: &World) -> Id {
    world
        .state
        .facts
        .iter()
        .find_map(|(id, fact)| match fact {
            Fact::Hold(Hold::Live(live)) => match live.holder {
                Holder::Seat(_) => Some(id.clone()),
                Holder::Principal(_) => None,
            },
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .expect("bo's binding")
}

/// A space in which bo's seat binds `review/space` and ana sent `x` to the selection of
/// `review/space` and `agent/cy` under the line `one`. Returns it, the set and its message.
fn selected() -> (World, Id, Id) {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Selection(vec![seat("review", "space"), seat("agent", "cy")]),
            set: Some(Closing {
                line: ClosingRule::One,
                rest: Rest::Cancel,
                default: SetDefault::Stop,
            }),
            ..send(&seat("agent", "cy"), Vec::new())
        }),
    );
    let found = |fact: fn(&Fact) -> bool| {
        world
            .state
            .facts
            .iter()
            .find_map(|(id, found)| fact(found).then(|| id.clone()))
            .expect("the fact")
    };
    let set = found(|fact| matches!(fact, Fact::Set(_)));
    let message = found(|fact| matches!(fact, Fact::Message(_)));
    (world, set, message)
}

/// The address's role is looked up before the fact a send is about: one about a task its author
/// does not see, to a seat of a role not declared, is refused `undeclared`.
///
/// Scenario: ana sends `x` to bo; cy, as `agent/cy`, sends a message about the task to
/// `nobody/x`, whose role is not declared, and one to `agent/bo` (§8.1, step 5: the lookups an act
/// needs, the address's first; §8.3).
///
/// Expected behavior:
/// - the first is refused `undeclared`, and the second `no_such_fact`.
#[test]
fn a_send_about_a_task_its_author_does_not_see_looks_its_address_up_first() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    let nobody = said(&mut world, "cy", &seat("nobody", "x"), &one());
    let bo = said(&mut world, "cy", &seat("agent", "bo"), &one());

    assert!(
        matches!(&nobody, Ok(Err(refused)) if refused.code == name("undeclared")),
        "{nobody:?}"
    );
    assert_eq!(bo, Ok(Err(refusal("no_such_fact"))));
}

/// A former custodian sees the task it held, as the seat it held it as, once it holds neither the
/// task nor its seat.
///
/// Scenario: bo's seat binds `review/space`; ana sends `x` there, which bo takes as `agent/bo`
/// and releases; bo then releases the binding. As `agent/bo`, bo sends `agent/cy` a message about
/// the task, and di, as `agent/di`, does the same (§8.3: a task is seen by the seat each of its
/// custodians held it as).
///
/// Expected behavior:
/// - bo's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_former_custodian_sees_the_task_it_held() {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let hold = binding(&world);
    for stated in [
        Stated::Take(Taking::Task(one())),
        Stated::Release(Releasing::Task(one())),
        Stated::Release(Releasing::Hold(Release { hold })),
    ] {
        world.must("bo", Some(seat("agent", "bo")), stated);
    }

    let former = said(&mut world, "bo", &seat("agent", "cy"), &one());
    let stranger = said(&mut world, "di", &seat("agent", "cy"), &one());

    assert!(admitted(&former), "{former:?}");
    assert_eq!(stranger, Ok(Err(refusal("no_such_fact"))));
}

/// A selection's set and its message are seen by each of its addressees and by each seat that
/// holds one.
///
/// Scenario: bo's seat binds `review/space`; ana sends `x` to the selection of `review/space` and
/// `agent/cy` under the line `one`. bo as `agent/bo`, cy as `agent/cy` and di as `agent/di` each
/// send `agent/ana` a message about the set, then about its message (§4.2: a copy's stakeholders
/// may read its message; §4.7; §8.3).
///
/// Expected behavior:
/// - bo's and cy's are admitted, and di's refused `no_such_fact`.
#[test]
fn a_selection_s_addressees_and_the_holders_of_a_copy_s_seat_see_its_set_and_its_message() {
    let (mut world, set, message) = selected();

    for fact in [&set, &message] {
        let mut by = |who: &str| said(&mut world, who, &seat("agent", "ana"), fact);
        let (bo, cy, di) = (by("bo"), by("cy"), by("di"));

        assert!(admitted(&bo), "{fact:?}: {bo:?}");
        assert!(admitted(&cy), "{fact:?}: {cy:?}");
        assert_eq!(di, Ok(Err(refusal("no_such_fact"))), "{fact:?}");
    }
}

/// A hold whose lease has run out lets nothing be seen: sight records its end first, its author's
/// own fact, and the message is refused as about no fact.
///
/// Scenario: as above, with `review` stating a lease of 100 that work breaks; at 150, with nothing
/// brought up to date since, bo, as `agent/bo`, sends `agent/ana` a message about the set (§2;
/// §8.1, step 4; §8.3).
///
/// Expected behavior:
/// - it is refused `no_such_fact`, recording the end of bo's binding, `lapsed`, alone.
#[test]
fn a_hold_past_its_lease_lets_nothing_be_seen_and_its_end_is_recorded_first() {
    let (mut world, set, _) = selected();
    if let Some(role) = world.state.roles.get_mut(&name("review")) {
        role.lease = Some(Lease {
            silence: Time(100),
            breaks: Breaks::Work,
        });
    }
    world.now = Time(150);
    let before = world.state.entries.len();

    let lapsed = said(&mut world, "bo", &seat("agent", "ana"), &set);

    assert_eq!(lapsed, Ok(Err(refusal("no_such_fact"))));
    assert_eq!(
        world.state.entries[before..]
            .iter()
            .map(|entry| entry.declared.said[0].clone())
            .collect::<Vec<_>>(),
        vec![bare("lapsed")]
    );
}

/// A selection's addressee sees its message as a seat the message is to, and not only through the
/// copy it holds: with its copies no longer stored, it still sees it.
///
/// Scenario: as above; then the selection's copies leave the store, as a closed task may (§4.2).
/// cy as `agent/cy` and di as `agent/di` each send `agent/ana` a message about the selection's
/// message (§8.3: a message is seen by each seat it is to).
///
/// Expected behavior:
/// - cy's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_selection_s_addressee_sees_its_message_as_a_seat_it_is_to() {
    let (mut world, _, message) = selected();
    world
        .state
        .facts
        .retain(|_, fact| !matches!(fact, Fact::Task(_)));

    let cy = said(&mut world, "cy", &seat("agent", "ana"), &message);
    let di = said(&mut world, "di", &seat("agent", "ana"), &message);

    assert!(admitted(&cy), "{cy:?}");
    assert_eq!(di, Ok(Err(refusal("no_such_fact"))));
}

/// A world where `review` matches by prefix, with two places, under a lease of 100 that work
/// breaks; ana, bo, cy and di register their own agent's seats.
fn regions() -> World {
    let mut world = World::default();
    let mut review = declaration();
    review.keys = Some(false);
    review.eligible = Some(Eligible::Any);
    review.matching = Some(Match::Prefix);
    review.places = Some(Places {
        lower: 1,
        upper: Some(2),
    });
    review.lease = Some(Lease {
        silence: Time(100),
        breaks: Breaks::Work,
    });
    review.keepalive = Some(false);
    for (role, declared) in [("agent", declaration()), ("review", review)] {
        world.must(
            "owner",
            None,
            Stated::Rule(Rule::Role {
                name: name(role),
                declaration: declared,
            }),
        );
    }
    for who in ["ana", "bo", "cy", "di"] {
        world.must(who, None, taking("agent", who));
    }
    world
}

/// A take of the seat `role/point`.
fn taking(role: &str, point: &str) -> Stated {
    Stated::Take(Taking::Seat(Take {
        seat: seat(role, point),
        incarnation: None,
    }))
}

/// bo's take, as `agent/bo`, of `review/<point>`: the id of the hold it begins.
fn bound(world: &mut World, point: &str) -> Id {
    let verdict = world.must("bo", Some(seat("agent", "bo")), taking("review", point));
    verdict
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Hold(Hold::Live(live)) => Some(live.id.clone()),
            Fact::Hold(Hold::Ended(_))
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Set(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .expect("bo's hold")
}

/// ana's send of `x`, as `agent/ana`, to the selection `seats` under the line `one`: its set.
fn selection(world: &mut World, seats: Vec<Seat>) -> Id {
    let verdict = world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(Send {
            to: Addressed::Selection(seats),
            set: Some(Closing {
                line: ClosingRule::One,
                rest: Rest::Cancel,
                default: SetDefault::Stop,
            }),
            ..send(&seat("agent", "cy"), Vec::new())
        }),
    );
    verdict
        .facts
        .iter()
        .find_map(|fact| match fact {
            Fact::Set(_) => Some(fact_id(world, fact)),
            Fact::Hold(_)
            | Fact::Role(_)
            | Fact::Message(_)
            | Fact::Task(_)
            | Fact::Gated(_)
            | Fact::Offer(_)
            | Fact::Clause(_)
            | Fact::PlanIndex(_)
            | Fact::Wakes(_) => None,
        })
        .expect("the set")
}

/// The id under which `world` stores `fact`.
fn fact_id(world: &World, fact: &Fact) -> Id {
    (world.state.facts.iter())
        .find_map(|(id, found)| (found == fact).then(|| id.clone()))
        .expect("a stored fact")
}

/// The hold each entry recorded from `before` on ends, in order, and the word of each.
fn recorded(world: &World, before: usize) -> Vec<(Said, Vec<Id>)> {
    world.state.entries[before..]
        .iter()
        .map(|entry| {
            let named = entry
                .effects
                .iter()
                .map(|effect: &Effect| effect.fact.clone());
            (entry.declared.said[0].clone(), named.collect())
        })
        .collect()
}

/// A seat that holds a region covering a copy's seat sees the copy's set and its message, as it
/// may take the copy.
///
/// Scenario: `review` matches by prefix; bo binds the prefix `a` as `agent/bo`; ana sends `x` to
/// the selection of `review/a/x` and `agent/cy` under the line `one`. bo as `agent/bo` and di as
/// `agent/di` each send `agent/ana` a message about the set (§3.1: a region covers the seats under
/// it; §8.3).
///
/// Expected behavior:
/// - bo's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_hold_of_a_region_that_covers_a_copy_s_seat_sees_its_set() {
    let mut world = regions();
    bound(&mut world, "a");
    let set = selection(&mut world, vec![seat("review", "a/x"), seat("agent", "cy")]);

    let bo = said(&mut world, "bo", &seat("agent", "ana"), &set);
    let di = said(&mut world, "di", &seat("agent", "ana"), &set);

    assert!(admitted(&bo), "{bo:?}");
    assert_eq!(di, Ok(Err(refusal("no_such_fact"))));
}

/// A message is seen by each seat that sees a task it opened: a former custodian of the task,
/// which no longer holds the seat the message is to, sees the message.
///
/// Scenario: bo's seat binds `review/space`; ana sends `x` there, which bo takes as `agent/bo` and
/// releases; bo then releases the binding. As `agent/bo`, bo sends `agent/cy` a message about the
/// task's message, and di, as `agent/di`, does the same (§4.2: a copy's stakeholders may read its
/// message; §8.3).
///
/// Expected behavior:
/// - bo's is admitted, and di's refused `no_such_fact`.
#[test]
fn a_former_custodian_sees_the_message_that_opened_the_task_it_held() {
    let mut world = World::new(&AGENTS, &["bo"]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "space"), Vec::new())),
    );
    let hold = binding(&world);
    let message = (world.state.facts.iter())
        .find_map(|(id, fact)| matches!(fact, Fact::Message(_)).then(|| id.clone()))
        .expect("the message");
    for stated in [
        Stated::Take(Taking::Task(one())),
        Stated::Release(Releasing::Task(one())),
        Stated::Release(Releasing::Hold(Release { hold })),
    ] {
        world.must("bo", Some(seat("agent", "bo")), stated);
    }

    let former = said(&mut world, "bo", &seat("agent", "cy"), &message);
    let stranger = said(&mut world, "di", &seat("agent", "cy"), &message);

    assert!(admitted(&former), "{former:?}");
    assert_eq!(stranger, Ok(Err(refusal("no_such_fact"))));
}

/// A seat whose role carries the power to witness may act on every task, and so sees it.
///
/// Scenario: ana sends `x` to bo; cy, as `agent/cy`, sends `agent/di` a message about the task,
/// first while `agent` carries no power, then once it carries `witness` (§6.3; §12: the power to
/// witness; §8.3).
///
/// Expected behavior:
/// - the first is refused `no_such_fact`, and the second admitted.
#[test]
fn a_seat_that_may_witness_sees_every_task() {
    let mut world = World::new(&AGENTS, &[]);
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("agent", "bo"), Vec::new())),
    );

    let unseen = said(&mut world, "cy", &seat("agent", "di"), &one());
    if let Some(role) = world.state.roles.get_mut(&name("agent")) {
        role.carries.push(name("witness"));
    }
    let seen = said(&mut world, "cy", &seat("agent", "di"), &one());

    assert_eq!(unseen, Ok(Err(refusal("no_such_fact"))));
    assert!(admitted(&seen), "{seen:?}");
}

/// Every hold that sight of a thread rests on is brought up to date before any is judged, in the
/// order of the takes that began them, whatever the order of the thread's seats.
///
/// Scenario: as `regions`; bo binds the prefix `b`, then the prefix `a`, as `agent/bo`; ana sends
/// `x` to the selection of `review/a/x` and `review/b/x` under the line `one`. At 150, with
/// nothing brought up to date since, bo, as `agent/bo`, sends `agent/ana` a message about the set
/// (§8.1, step 4; §8.2: the order of the revisions that made the facts; §8.3).
///
/// Expected behavior:
/// - it is refused `no_such_fact`;
/// - it records the end of bo's hold of `b`, then of `a`, each `lapsed`, and nothing else.
#[test]
fn every_hold_sight_rests_on_ends_in_the_order_of_the_takes() {
    let mut world = regions();
    let b = bound(&mut world, "b");
    let a = bound(&mut world, "a");
    let set = selection(
        &mut world,
        vec![seat("review", "a/x"), seat("review", "b/x")],
    );
    world.now = Time(150);
    let before = world.state.entries.len();

    let lapsed = said(&mut world, "bo", &seat("agent", "ana"), &set);

    assert_eq!(lapsed, Ok(Err(refusal("no_such_fact"))));
    assert_eq!(
        recorded(&world, before),
        vec![(bare("lapsed"), vec![b]), (bare("lapsed"), vec![a])]
    );
}

/// A seat holds another while any live hold of it that covers that seat survives what falls due;
/// a send about a thread that opens a task of its own records first the ends sight brought due.
///
/// Scenario: as `regions`; bo binds the prefix `a` as `agent/bo` at 0, and the seat `review/a/x`
/// at 90; ana sends `x` there at 90. At 150, the first hold past its lease and the second not, bo,
/// as `agent/bo`, sends `agent/cy` a message about the task (§3.1; §8.1, step 4; §8.3: a seat
/// holds another where it holds a live hold that covers it).
///
/// Expected behavior:
/// - it is admitted, opening a task of its own;
/// - its step records the end of bo's hold of `a`, `lapsed`, then its own entry.
#[test]
fn a_seat_holds_another_while_any_of_its_holds_survives_and_a_send_records_what_sight_brought_due()
{
    let mut world = regions();
    let a = bound(&mut world, "a");
    world.now = Time(90);
    bound(&mut world, "a/x");
    world.must(
        "ana",
        Some(seat("agent", "ana")),
        Stated::Send(send(&seat("review", "a/x"), Vec::new())),
    );
    world.now = Time(150);
    let before = world.state.entries.len();

    let came = said(&mut world, "bo", &seat("agent", "cy"), &one());

    assert!(admitted(&came), "{came:?}");
    let words = recorded(&world, before);
    assert_eq!(words.first(), Some(&(bare("lapsed"), vec![a])));
    assert_eq!(words.len(), 2, "{words:?}");
}

/// The holds sight brings up to date end in the order of their takes however the holds of the seat
/// are answered.
///
/// Scenario: as `every_hold_sight_rests_on_ends_in_the_order_of_the_takes`, each answer of the
/// holds `agent/bo` holds given in the reverse of the order of their takes (§8.2).
///
/// Expected behavior:
/// - the message's refusal carries the end of bo's hold of `b`, then of `a`.
#[test]
fn the_holds_sight_brings_due_end_in_the_order_of_the_takes_however_they_are_answered() {
    let mut world = regions();
    let b = bound(&mut world, "b");
    let a = bound(&mut world, "a");
    let set = selection(
        &mut world,
        vec![seat("review", "a/x"), seat("review", "b/x")],
    );
    world.now = Time(150);
    let act = made(
        "bo",
        Some(seat("agent", "bo")),
        "s9",
        Stated::Send(about(&seat("agent", "ana"), &set.0)),
    );
    let mut known = Answers::default();
    let mut handed = BTreeMap::new();
    let mut verdict = None;
    for _ in 0..16 {
        match decide::<Admit>(&act, world.now, &known) {
            Ok(Asked::Questions(questions)) => {
                for question in &questions {
                    world.answer(question, &mut handed, &mut known);
                    if let Question::Held(key) = question
                        && let Some(mut holds) = known.get::<kind::Held>(key).cloned()
                    {
                        holds.reverse();
                        known.put::<kind::Held>(key.clone(), holds);
                    }
                }
            }
            Ok(Asked::Output(output)) => {
                verdict = Some(output);
                break;
            }
            Ok(Asked::NotBuilt(what)) => panic!("not built: {what:?}"),
            Ok(Asked::Missed(missed)) => panic!("missed: {missed:?}"),
            Err(fault) => panic!("{fault:?}"),
        }
    }

    let ends: Vec<Vec<Id>> = (verdict.expect("a verdict").due.iter())
        .map(|entry| {
            entry
                .effects
                .iter()
                .map(|effect| effect.fact.clone())
                .collect()
        })
        .collect();
    assert_eq!(ends, vec![vec![b], vec![a]]);
}
