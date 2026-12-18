// SPDX-License-Identifier: Apache-2.0
//! A registration of a prefix over the wire (§3.1; §3.3; §3.4): a role whose seats match by
//! prefix and whose holds have no lease, a runtime's one registration covering every key under
//! its seat, its door ringing a task at any of them, before it opened and after; a replica that
//! presents the live incarnation, which it reads from its registration, joining it; a new start
//! fencing the former; a release that gives back what the registration held, and its seat; and a
//! role that admits the principals it names alone (§3.2).

use kernel::saying::task::{self, Position};
use kernel::seats::door::Replying;
use kernel::shape::hand::Reply;
use kernel::shape::ledger::Id;
use munus_machine::{Acted, Failed};
use wire::{MadeAs, Read, Seen, Text, Thing};

use super::signals::signalled;
use super::spoken;
use crate::space::{World, answered, lines};

/// The owner's rule of `review`: any principal eligible, no lease, matched by prefix, a key's.
const RULE: &str = r#"{"id":"o1","act":"rule","as":"owner","declared":["review",["eligible","any"],["lease","none"],["match","prefix"],["scope","key"]]}"#;

/// The owner's rule of `agent`: any principal eligible, a key's.
const AGENT: &str = r#"{"id":"o2","act":"rule","as":"owner","declared":["agent",["eligible","any"],["scope","key"]]}"#;

/// The pairs of the rule of `review` after its eligibility: no lease, matched by prefix, a key's.
const PREFIX: &str = r#",["lease","none"],["match","prefix"],["scope","key"]"#;

/// The owner's rule of `review` under the id `id`, eligible to the principals `named`, a list in
/// the wire's form, then the pairs `rest`.
fn ruled(id: &str, named: &str, rest: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"rule","as":"owner","declared":["review",["eligible",{named}]{rest}]}}"#
    )
}

/// A take of `review/<key>` as that seat, under the id `id`.
fn taken(id: &str, key: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"review/{key}"}},"declared":["review/{key}"]}}"#
    )
}

/// Ana's registration of `agent/ana`.
const ANA: &str = r#"{"id":"a1","act":"take","as":{"seat":"agent/ana"},"declared":["agent/ana"]}"#;

/// The runtime's take of `review/cases` under the id `id`, presenting `incarnation` where given.
fn take(id: &str, incarnation: Option<&str>) -> String {
    let presented =
        incarnation.map_or_else(String::new, |at| format!(r#",["incarnation","{at}"]"#));
    format!(
        r#"{{"id":"{id}","act":"take","as":{{"seat":"review/cases"}},"declared":["review/cases"{presented}]}}"#
    )
}

/// Ana's send to `review/cases/<key>` under the id `id`.
fn send(id: &str, key: &str) -> String {
    format!(
        r#"{{"id":"{id}","act":"send","as":{{"seat":"agent/ana"}},"declared":["review/cases/{key}"],"content":"{key}"}}"#
    )
}

/// The fact the act `line`, made by `by`, opened or holds; it must land.
fn opened(world: &World, by: &str, line: &str) -> String {
    match spoken(world, by, line) {
        Ok(Acted::Receipt(receipt)) => receipt.opened[0].fact.as_str().to_owned(),
        other => panic!("{line}: {other:?}"),
    }
}

/// A space where the owner declared `review` and `agent`, and ana registered.
fn declared(name: &str) -> World {
    let world = World::new(name, lines());
    for (by, line) in [("owner", RULE), ("owner", AGENT), ("ana", ANA)] {
        opened_or_ruled(&world, by, line);
    }
    world
}

/// Makes the act `line` by `by`, which must land.
fn opened_or_ruled(world: &World, by: &str, line: &str) {
    let came = spoken(world, by, line);
    assert!(matches!(came, Ok(Acted::Receipt(_))), "{line}: {came:?}");
}

/// What the runtime sees of the hold `hold`, read as `review/cases`.
fn seen(world: &World, hold: &str) -> Result<Option<Seen>, Failed> {
    seen_by(world, ("runtime", "review/cases"), hold)
}

/// What `who`, reading as `seat`, sees of the hold `hold`.
fn seen_by(world: &World, (who, seat): (&str, &str), hold: &str) -> Result<Option<Seen>, Failed> {
    let read = Read::new(
        MadeAs::Seat(Text::new(seat).unwrap()),
        Thing::Hold(Text::new(hold).unwrap()),
    );
    answered(world.machine.viewed(&Text::new(who).unwrap(), &read))
}

/// The tasks each pass of the courier at 0 rings, pass after pass, until one rings nothing.
fn rung(world: &World) -> Vec<String> {
    world.at(0);
    let mut rung = Vec::new();
    for _ in 0..8 {
        let pass = world.react().unwrap();
        let bells = pass.bells();
        if bells.is_empty() {
            return rung;
        }
        rung.extend(bells.into_iter().map(|bell| bell.task.0));
    }
    panic!("no pass rang nothing in 8 passes")
}

/// The hand of the task `task` outstanding at the door of the hold `hold`, as the runtime reads
/// its door at `review/cases`: the hand a bell named, which the door's reply answers.
fn hand(world: &World, hold: &str, task: &str) -> Id {
    let cases = kernel::shape::seats::Seat {
        space: crate::space::space(),
        role: crate::space::name("review"),
        point: kernel::shape::ledger::Name("cases".to_owned()),
    };
    let door = kernel::project::Thing::Door(Id(hold.to_owned()));
    match world.read("runtime", cases, door) {
        Ok(kernel::project::Seen::Door { hands, .. }) => (hands.outstanding.into_iter())
            .find(|outstanding| outstanding.task.0 == task)
            .map(|outstanding| outstanding.id)
            .expect("a hand of the task outstanding"),
        other => panic!("the door did not read: {other:?}"),
    }
}

/// One registration of a prefix, taken over the wire, covers every key under its seat: its door
/// rings a task sent to a key under it before the door opened, and one sent after; and its
/// runtime reads it as a hold of the prefix, live, at its first incarnation.
///
/// Scenario: in a space where the owner declared `review`, whose seats match by prefix and whose
/// holds have no lease, and `agent`, and ana registered: the runtime takes `review/cases`; ana
/// sends a task to `review/cases/case-1`; the runtime opens its door over the wire, one hand at
/// once; the courier passes; the door takes the task it rang; ana sends a task to
/// `review/cases/case-2`; the courier passes again (§3.1, §3.4, §8.4).
///
/// Expected behavior:
/// - the take opens one hold, which the runtime reads as `review/cases`, a prefix, live, at
///   incarnation 1;
/// - the passes ring `task-1`, then `task-2`, at the runtime's door.
#[test]
fn a_registration_of_a_prefix_over_the_wire_rings_every_key_under_it() {
    let world = declared("regions-rung");
    let hold = opened(&world, "runtime", &take("r1", None));
    let before = opened(&world, "ana", &send("a2", "case-1"));
    let door =
        format!(r#"{{"door":{{"registration":"{hold}","url":"http://door.example/bell"}}}}"#);
    let opened_door = signalled(&world, "runtime", &door);
    let first = rung(&world);
    let replying = Replying {
        door: Id(hold.clone()),
        hand: hand(&world, &hold, &before),
        task: Id(before.clone()),
        answer: Some(Reply::Taken),
    };
    let taken = answered(world.machine.reply(&replying));
    let after = opened(&world, "ana", &send("a3", "case-2"));
    let second = rung(&world);
    let read = seen(&world, &hold);

    assert!(opened_door.is_ok(), "{opened_door:?}");
    assert!(taken.is_ok(), "{taken:?}");
    assert_eq!((first, second), (vec![before], vec![after]));
    let Ok(Some(Seen::Hold(seen_hold))) = read else {
        panic!("{read:?}");
    };
    assert_eq!(
        (
            seen_hold.seat.as_str(),
            seen_hold.prefix,
            seen_hold.live,
            seen_hold.incarnation.get()
        ),
        ("review/cases", true, true, 1)
    );
}

/// A replica that presents the live incarnation joins it, and fences nobody; a take that presents
/// none is a new start, which fences every runtime of the incarnation it replaces; and a take that
/// presents that older one is refused.
///
/// Scenario: in the space above, the runtime takes `review/cases`, and reads its hold's
/// incarnation; a replica takes it presenting that incarnation; another take presents none; then a
/// take presents the first incarnation again (§3.3, the same principal supersedes itself).
///
/// Expected behavior:
/// - the replica's take lands on the same hold, which still reads incarnation 1;
/// - the new start lands on the same hold, which then reads incarnation 2;
/// - the take that presents incarnation 1 is refused, and the hold still reads incarnation 2.
#[test]
fn a_replica_joins_the_live_incarnation_and_a_new_start_fences_the_former() {
    let world = declared("regions-replica");
    let incarnation = |hold: &str| match seen(&world, hold) {
        Ok(Some(Seen::Hold(seen_hold))) => seen_hold.incarnation.get(),
        other => panic!("{other:?}"),
    };
    let hold = opened(&world, "runtime", &take("r1", None));
    let live = incarnation(&hold).to_string();

    let replica = opened(&world, "runtime", &take("r2", Some(&live)));
    let joined = incarnation(&hold);
    let anew = opened(&world, "runtime", &take("r3", None));
    let started = incarnation(&hold);
    let former = spoken(&world, "runtime", &take("r4", Some(&live)));

    assert_eq!(
        (replica.as_str(), anew.as_str()),
        (hold.as_str(), hold.as_str())
    );
    assert_eq!((joined, started), (1, 2));
    assert!(matches!(former, Ok(Acted::Refused { .. })), "{former:?}");
    assert_eq!(incarnation(&hold), 2);
}

/// A release of a registration of a prefix returns each task in hand under it to the key it was
/// sent to, closes its door, and leaves its seat to another principal, whose door is then rung
/// every task that waits there.
///
/// Holds `nothing-lost`.
///
/// Scenario: in the space above, ana sends a task to `review/cases/case-1` and one to
/// `review/cases/case-2`; the runtime takes `review/cases`, opens its door, three hands at once,
/// and answers each bell `taken`, so that it has both in hand; it releases its registration, and ana sends a third, to
/// `review/cases/case-3`; the courier passes. Then bo takes `review/cases` and opens a door there,
/// and the courier passes until nothing is rung (§3.3, rules 4 and 5; §4.4; §8.4).
///
/// Expected behavior:
/// - both tasks read as taken while the runtime has them, and the release lands;
/// - each task then reads as waiting at the key it was sent to, its holder none, and the runtime's
///   hold as ended;
/// - the released door is rung none of the three;
/// - bo's take opens a hold of his own, and his door is rung all three, in the order sent.
#[test]
fn a_release_of_a_registration_of_a_prefix_gives_back_what_it_held_at_each_key() {
    let world = declared("regions-released");
    let tasks = [("a2", "case-1"), ("a3", "case-2")].map(|(id, key)| {
        let task = opened(&world, "ana", &send(id, key));
        (task, format!("review/cases/{key}"))
    });
    let hold = opened(&world, "runtime", &take("r1", None));
    let door = |hold: &str| {
        format!(
            r#"{{"door":{{"registration":"{hold}","url":"http://door.example/bell","at_once":"3"}}}}"#
        )
    };
    signalled(&world, "runtime", &door(&hold)).unwrap();
    let first = rung(&world);
    for task in &first {
        let replying = Replying {
            door: Id(hold.clone()),
            hand: hand(&world, &hold, task),
            task: Id(task.clone()),
            answer: Some(Reply::Taken),
        };
        answered(world.machine.reply(&replying)).unwrap();
    }
    let position = |task: &str| match world.read(
        "ana",
        crate::space::agent("ana"),
        kernel::project::Thing::Task(Id(task.to_owned())),
    ) {
        Ok(kernel::project::Seen::Task { task, .. }) => {
            (task::position(&task), task::to(&task).point.0.clone())
        }
        other => panic!("{task}: {other:?}"),
    };
    let in_hand = [&tasks[0].0, &tasks[1].0].map(|task| position(task).0);
    let release = format!(
        r#"{{"id":"r2","act":"release","as":{{"seat":"review/cases"}},"declared":[["hold","{hold}"]]}}"#
    );

    let released = spoken(&world, "runtime", &release);
    let third = opened(&world, "ana", &send("a4", "case-3"));
    let back = [&tasks[0].0, &tasks[1].0].map(|task| position(task));
    let after = rung(&world);
    let anew = opened(&world, "bo", &take("b1", None));
    signalled(&world, "bo", &door(&anew)).unwrap();
    let again = rung(&world);

    assert_eq!(first, [tasks[0].0.clone(), tasks[1].0.clone()]);
    assert_eq!(in_hand, [Position::Taken; 2]);
    assert!(matches!(released, Ok(Acted::Receipt(_))), "{released:?}");
    assert_eq!(
        back,
        ["cases/case-1", "cases/case-2"].map(|key| (Position::Waiting, key.to_owned()))
    );
    assert!(matches!(seen(&world, &hold), Ok(Some(Seen::Hold(seen_hold))) if !seen_hold.live));
    assert_eq!(after, Vec::<String>::new());
    assert_ne!(anew, hold);
    assert_eq!(again, [tasks[0].0.clone(), tasks[1].0.clone(), third]);
}

/// A role whose rule names principals admits each of them, and no other: each one's registration
/// lands, and another principal's take of a seat of the role is refused.
///
/// Scenario: in a space with the journey's lines, the owner rules `review` eligible to bo and the
/// runtime, in that order, its seats matched by prefix, no lease; the runtime takes
/// `review/cases`; bo takes `review/desk`; ana takes `review/other` (§3.2, `eligible` naming
/// principals; §3.1).
///
/// Expected behavior:
/// - the runtime's take and bo's each open a hold, which each reads live: the list's first
///   principal and its last are both admitted;
/// - ana's take is refused `not_eligible`, the wire's reason with its words, by no guard;
/// - the ledger holds the rule and the two takes, and nothing else.
#[test]
fn a_role_that_names_principals_admits_each_of_them_and_no_other() {
    let world = World::new("regions-named", lines());
    opened_or_ruled(&world, "owner", &ruled("o1", r#"["bo","runtime"]"#, PREFIX));

    let runtime = opened(&world, "runtime", &taken("r1", "cases"));
    let bo = opened(&world, "bo", &taken("b1", "desk"));
    let other = spoken(&world, "ana", &taken("a1", "other"));

    let live = |who: &str, seat: &str, hold: &str| matches!(seen_by(&world, (who, seat), hold), Ok(Some(Seen::Hold(seen_hold))) if seen_hold.live);
    assert!(live("runtime", "review/cases", &runtime));
    assert!(live("bo", "review/desk", &bo));
    assert_eq!(
        other,
        Ok(Acted::Refused {
            refusal: wire::Refusal::not_eligible(),
            rule: None
        })
    );
    assert_eq!(world.ledger().len(), 3);
}

/// A list is always principals: `any` in a list names a principal so called, and opens the role to
/// no other, while the bare word `any` is what admits every principal.
///
/// Scenario: in a space with the journey's lines, the owner rules `review` eligible to `["any"]`,
/// its seats matched by prefix, no lease; ana takes `review/desk`; the principal `any` takes
/// `review/cases` (§3.2, `eligible`).
///
/// Expected behavior:
/// - ana's take is refused `not_eligible`;
/// - the principal `any`'s take opens a hold.
#[test]
fn any_in_a_list_names_a_principal_and_opens_the_role_to_no_other() {
    let world = World::new("regions-any-named", lines());
    opened_or_ruled(&world, "owner", &ruled("o1", r#"["any"]"#, PREFIX));

    let other = spoken(&world, "ana", &taken("a1", "desk"));
    let named = spoken(&world, "any", &taken("n1", "cases"));

    assert_eq!(
        other,
        Ok(Acted::Refused {
            refusal: wire::Refusal::not_eligible(),
            rule: None
        })
    );
    assert!(matches!(named, Ok(Acted::Receipt(_))), "{named:?}");
}

/// A later rule of a role that states `eligible` again replaces whom the role admits, and ends no
/// hold already taken: a principal it leaves out keeps its hold, live, but can neither take
/// another seat, nor start again at its own, nor join it as a replica.
///
/// Scenario: in the space above, whose `review` admits any principal, the owner rules `review`
/// eligible to the runtime alone; ana's take of `review/desk` and the runtime's of `review/cases`
/// follow; then the owner rules `review` again, stating its eligibility alone, to ana; the runtime
/// takes `review/more`, starts again at `review/cases`, and joins it as a replica presenting
/// incarnation 1; ana takes `review/desk` (§3.2; §3.3, a change to a role revokes nobody).
///
/// Expected behavior:
/// - under the first list, ana's take is refused `not_eligible` and the runtime's lands;
/// - under the second, the runtime's take, its new start and its replica's are each refused
///   `not_eligible`, and ana's take lands;
/// - the runtime's hold of `review/cases` still reads live, a prefix, at incarnation 1: the rule
///   ended it not, nor moved it, and the rule's other fields were kept.
#[test]
fn a_later_rule_that_names_others_replaces_the_list_and_ends_no_hold() {
    let world = declared("regions-renamed");
    let refused = || {
        Ok(Acted::Refused {
            refusal: wire::Refusal::not_eligible(),
            rule: None,
        })
    };
    opened_or_ruled(&world, "owner", &ruled("o3", r#"["runtime"]"#, PREFIX));

    let first = spoken(&world, "ana", &taken("a2", "desk"));
    let hold = opened(&world, "runtime", &taken("r1", "cases"));
    opened_or_ruled(&world, "owner", &ruled("o4", r#"["ana"]"#, ""));
    let another = spoken(&world, "runtime", &taken("r2", "more"));
    let again = spoken(&world, "runtime", &take("r3", None));
    let replica = spoken(&world, "runtime", &take("r4", Some("1")));
    let ana = spoken(&world, "ana", &taken("a3", "desk"));

    assert_eq!(first, refused());
    assert_eq!((another, again, replica), (refused(), refused(), refused()));
    assert!(matches!(ana, Ok(Acted::Receipt(_))), "{ana:?}");
    let read = seen(&world, &hold);
    assert!(
        matches!(&read, Ok(Some(Seen::Hold(seen_hold)))
            if seen_hold.live && seen_hold.prefix && seen_hold.incarnation.get() == 1),
        "{read:?}"
    );
}

/// A hold read by a principal that does not hold it answers as a hold no id names does: nothing,
/// so that the answer tells nobody which ids exist (§8.3).
///
/// Scenario: in the space above, the runtime takes `review/cases`; ana, as `agent/ana`, reads
/// that hold, and then `hold-99`, which names nothing.
///
/// Expected behavior:
/// - both reads answer nothing, the same answer.
#[test]
fn a_hold_read_by_one_that_does_not_hold_it_answers_as_an_unknown_id() {
    let world = declared("regions-unseen");
    let hold = opened(&world, "runtime", &take("r1", None));

    let not_held = seen_by(&world, ("ana", "agent/ana"), &hold);
    let unknown = seen_by(&world, ("ana", "agent/ana"), "hold-99");

    assert_eq!(not_held, Ok(None));
    assert_eq!(not_held, unknown);
}
