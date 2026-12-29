// SPDX-License-Identifier: Apache-2.0
//! A courier's pass that cannot be decided within a conversation's rounds, seen from inside the
//! machine, where a test lowers the cap: what cannot be decided even alone stops nothing else and
//! is said once for each head; no task is handed past its deadline on the way; and the rounds of a
//! pass do not grow with what is due, whatever its kind.

mod alone;
mod due;

use kernel::react::apart::Part;
use kernel::shape::ledger::Id;

use crate::converse::ROUNDS;
use crate::machine::Pass;
use crate::tests::ready;
use due::{DAY_ON, Due, RAN_OUT, at};

/// `count` registrations with a door each, `each` tasks waiting at the key of each.
fn doors(count: usize, each: usize) -> Due {
    let mut due = Due::new(None, None);
    for door in 0..count {
        due.doored(&format!("r{door}"));
    }
    for _ in 0..each {
        for door in 0..count {
            due.sent(&format!("r{door}/k"), None);
        }
    }
    due
}

/// Bells out at `count` doors.
fn rung(count: usize, each: usize) -> Due {
    let due = doors(count, each);
    assert_eq!(due.passed(0).bells().len(), count);
    due
}

/// Tasks taken at `count` doors and never fetched.
fn unfetched(count: usize) -> Due {
    let due = doors(count, 1);
    due.passed(0)
        .bells()
        .iter()
        .for_each(|bell| due.replied(bell));
    due
}

/// Tasks taken at `count` keys of one door and never fetched.
fn unfetched_keys(count: usize) -> Due {
    let mut due = Due::new(None, None);
    due.doored("r0");
    for key in 0..count {
        due.sent(&format!("r0/k{key}"), None);
    }
    for _ in 0..count {
        due.passed(0)
            .bells()
            .iter()
            .for_each(|bell| due.replied(bell));
    }
    due
}

/// `count` holds of one term, each with `each` tasks in hand to which a wake is owed that no door
/// was there to be called for.
fn held(count: usize, each: usize) -> Due {
    let mut due = Due::new(Some(1_000), None);
    for hold in 0..count {
        let who = format!("r{hold}");
        due.registered(&who);
        for _ in 0..each {
            let task = due.sent(&who, None);
            due.taken(&who, &task);
        }
    }
    due
}

/// `count` seats with a door each, which took the task in the way at each, and one gated behind it
/// under a cap of one, which the owner's rule then raises to a hundred.
fn raised(count: usize) -> Due {
    let mut due = Due::new(None, Some(1));
    for door in 0..count {
        due.doored(&format!("r{door}"));
        due.sent(&format!("r{door}/k"), None);
        due.sent(&format!("r{door}/k"), None);
    }
    due.passed(0)
        .bells()
        .iter()
        .for_each(|bell| due.replied(bell));
    due.capped_at(100);
    due
}

/// `count` doors that answered nothing, at each of whose keys the first of two tasks passed its
/// deadline while its bell was out.
fn expiring(count: usize) -> Due {
    let mut due = Due::new(None, None);
    for door in 0..count {
        due.doored(&format!("r{door}"));
        due.sent(&format!("r{door}/k"), Some(80));
        due.sent(&format!("r{door}/k"), None);
    }
    assert_eq!(due.passed(0).bells().len(), count);
    due
}

/// `count` doors at each of which a wake is owed and called, and answered by nothing.
fn woken(count: usize) -> Due {
    let mut due = Due::new(None, None);
    for door in 0..count {
        let who = format!("r{door}");
        let registration = due.doored(&who);
        due.wakeable(&who, &registration);
        due.waking(&who);
    }
    due.passed(0);
    due
}

/// `count` seats under a cap of one, a door at each whose card says it may be woken: the task in the
/// way at each passes its deadline, which starts the one gated behind it, to which a wake is owed.
fn started(count: usize) -> Due {
    let mut due = Due::new(None, Some(1));
    for door in 0..count {
        let who = format!("r{door}");
        let registration = due.doored(&who);
        due.wakeable(&who, &registration);
        due.sent(&who, Some(80));
        due.waking(&who);
    }
    assert_eq!(due.passed(0).bells().len(), count);
    due
}

/// `count` holds that end, each returning a task whose holder had asked its sender for a wake, each
/// sender another, at a seat with no door.
fn owing(count: usize) -> Due {
    let mut due = Due::new(Some(1_000), None);
    for pair in 0..count {
        let (holder, sender) = (format!("r{pair}"), format!("s{pair}"));
        due.registered(&holder);
        let registration = due.registered(&sender);
        due.wakeable(&sender, &registration);
        let task = due.sent_by(&sender, &holder);
        due.taken(&holder, &task);
        due.said(&holder, &sender, &task);
    }
    due
}

/// A kind of thing that falls due together: its name, how the space with so many of it is made, and
/// the time of the pass that meets them.
type Kind = (&'static str, fn(usize) -> Due, u64);

/// Those of `kinds` whose pass over everything due takes other rounds at 20 of the thing than at 2,
/// each with its rounds at 2 and at 20: the least cap that is enough, each cap tried from one round
/// up. A loop that asks for one, waits for its answer, and only then asks for the next is seen as it
/// is written.
fn grown(kinds: &[Kind]) -> Vec<(&'static str, usize, usize)> {
    (kinds.iter())
        .map(|(kind, made, now)| {
            let [few, many] = [2, 20].map(|count| made(count).rounds(*now, None));
            (*kind, few, many)
        })
        .filter(|(_, few, many)| few != many)
        .collect()
}

/// The rounds of the kernel's pass over everything due do not grow with what is due at doors: bells
/// run out, tasks never fetched, and deadlines.
///
/// Scenario: five spaces, each with one kind of thing due together, 2 of it and then 20: bells that
/// run out; bells run out whose keys are due again; tasks taken at a door and never fetched; the
/// same at the keys of one door; and deadlines of tasks whose bells are out. What else falls due
/// together is the next two tests', so that each takes a share of the time.
///
/// Expected behavior:
/// - for each kind, the least cap at 20 is the least cap at 2.
#[test]
fn the_rounds_of_a_pass_do_not_grow_with_what_is_due_at_doors() {
    let grown = grown(&[
        ("bells that run out", |count| rung(count, 1), RAN_OUT),
        ("bells run out and due again", |count| rung(count, 2), 200),
        ("tasks never fetched", unfetched, DAY_ON),
        ("keys of one door never fetched", unfetched_keys, DAY_ON),
        ("deadlines at doors", expiring, 91),
    ]);

    assert_eq!(grown, []);
}

/// Nor do they grow with the holds that end, or with what those return.
///
/// Scenario: three spaces, each with one kind of thing due together, 2 of it and then 20: holds that
/// end; one hold that ends with many tasks; and wakes owed to the senders of the tasks that ended
/// holds return.
///
/// Expected behavior:
/// - for each kind, the least cap at 20 is the least cap at 2.
#[test]
fn the_rounds_of_a_pass_do_not_grow_with_the_holds_that_end() {
    let grown = grown(&[
        ("holds that end", |count| held(count, 1), 1_001),
        ("tasks of one hold that ends", |count| held(1, count), 1_001),
        ("wakes to senders of tasks returned", owing, 1_001),
    ]);

    assert_eq!(grown, []);
}

/// Nor do they grow with the gated tasks that start, or with the wakes that are called.
///
/// Scenario: three spaces, each with one kind of thing due together, 2 of it and then 20: tasks
/// gated under a cap the owner raised; wakes called again; and wakes of tasks that start.
///
/// Expected behavior:
/// - for each kind, the least cap at 20 is the least cap at 2.
#[test]
fn the_rounds_of_a_pass_do_not_grow_with_what_starts_or_is_woken() {
    let grown = grown(&[
        ("a cap raised", raised, 1),
        ("wakes called again", woken, 91),
        ("wakes of tasks that start", started, 91),
    ]);

    assert_eq!(grown, []);
}

/// A cap raised over many gated seats starts the task gated at each, and rings it.
///
/// Scenario: forty seats under a cap of one, a door at each that took the one task it was rung, and
/// one more gated behind it; the owner raises the cap to a hundred, and the courier passes.
///
/// Expected behavior:
/// - forty bells, and no pass fails.
#[test]
fn a_cap_raised_over_forty_gated_seats_starts_the_task_at_each() {
    let passed = raised(40).passed(1);

    assert_eq!((passed.bells().len(), passed.said), (40, Vec::new()));
}

/// Wakes that no door answered are all called again, at any number of doors.
///
/// Scenario: a task sent to each of forty doors, whose cards say what runs there is woken when
/// asked, each send asking for a wake; no door answers its bell or its call; the courier passes a
/// minute after they ran out.
///
/// Expected behavior:
/// - forty calls, and no pass fails.
#[test]
fn wakes_that_forty_doors_left_unanswered_are_all_called_again() {
    let passed = woken(40).passed(91);

    assert_eq!((passed.called(), passed.said), (40, Vec::new()));
}

/// Of two tasks at one key past their deadlines, neither is handed by passes over one due thing at
/// a time: the first's end, which frees the key, comes before the second's, and the hand after both
/// (§8.2, steps 4 and 10).
///
/// Scenario: a door with a bell out for the first of three tasks at one key, the first two of one
/// deadline; the bell runs out, both deadlines come, and the courier passes over one due thing at a
/// time until nothing is left.
///
/// Expected behavior:
/// - the first pass of all rang the first task;
/// - the passes after the deadlines ring the third alone.
#[test]
fn no_task_past_its_deadline_is_handed_by_a_pass_over_one_due_thing_at_a_time() {
    let mut due = Due::new(None, None);
    due.doored("r0");
    let first = due.sent("r0/k", Some(80));
    due.sent("r0/k", Some(80));
    let last = due.sent("r0/k", None);
    let before = due.passed(0).rung();
    due.passed(RAN_OUT);
    due.at(91);

    let mut after = Vec::new();
    while let Ok(pass @ Pass::Landed { .. }) = ready(due.machine.apart()) {
        after.extend(pass.bells().into_iter().map(|bell| bell.task));
    }

    assert_eq!((before, after), (vec![first], vec![last]));
}

/// Whatever a conversation's rounds, so whichever due thing cannot be decided, no task is handed
/// once its deadline has come: neither by the pass that ends it nor by one that passed its end over.
///
/// Scenario: a door with one hand at once and a bell out at one key; at another key three tasks
/// queued, the first of a deadline that comes while they wait for the door. The bell runs out, and
/// the courier passes with each cap from 3 rounds to 16, each in a space of its own.
///
/// Expected behavior:
/// - under none of those caps is a bell rung for the task whose deadline came.
#[test]
fn no_task_past_its_deadline_is_handed_whatever_cannot_be_decided() {
    let handed: Vec<usize> = (3..=ROUNDS)
        .filter(|rounds| {
            let mut due = Due::new(None, None);
            due.doored("r0");
            due.sent("r0/j", None);
            let late = due.sent("r0/k", Some(20));
            due.sent("r0/k", None);
            due.sent("r0/k", None);
            due.passed(0);
            due.machine.rounds = *rounds;
            due.passed(RAN_OUT).rung().contains(&late)
        })
        .collect();

    assert_eq!(handed, Vec::<usize>::new());
}

/// A due thing whose pass cannot be decided even alone holds back only what waits on it, such as the
/// next task at its key, is said once for each head it was tried at, by name, and is not tried again
/// while the head and what is due stand.
///
/// Scenario: a door's first bell ran out; behind its task wait one whose deadline then passes, and
/// whose end takes 9 rounds, and one more. A task whose deadline passes waits at a seat with no
/// door, and one was just sent to a door that has none out. The courier passes with a cap of 8
/// rounds until nothing is left, again with nothing new, and again once a task was sent to the seat
/// with no door.
///
/// Expected behavior:
/// - the healthy door is rung, the first door again, and the task at the seat with no door ends,
///   each in its own pass;
/// - the task that cannot be ended is said at each of the four heads, in the same words;
/// - with nothing new nothing is said, and at the next head it is said once more.
#[test]
fn what_cannot_be_decided_even_alone_stops_nothing_else_and_is_said_once_for_each_head() {
    let mut due = Due::new(None, None);
    due.doored("r0");
    let first = due.sent("r0/k", None);
    let stuck = due.sent("r0/k", Some(150));
    due.sent("r0/k", None);
    due.sent("none", Some(150));
    due.passed(0);
    due.passed(RAN_OUT);
    due.doored("ok");
    let new = due.sent("ok", None);
    due.machine.rounds = 8;

    let passed = due.passed(200);
    let again = due.passed(200);
    due.sent("none", None);
    let moved = due.passed(200);

    let words = format!(
        "the courier's pass of the space `work` passed over the task `{}`, left due, and went on: \
         even alone, the decider gave no output in 8 rounds; it is passed again once the space's \
         head moves or more falls due",
        stuck.0
    );
    assert_eq!((passed.rung(), passed.landed.len()), (vec![first, new], 3));
    assert_eq!(passed.said, vec![words.clone(); 4]);
    assert_eq!((again.landed.len(), again.said), (0, Vec::new()));
    assert_eq!((moved.landed.len(), moved.said), (0, vec![words]));
}

/// A task held at what is not built holds back nothing beside it where the courier passes over one
/// due thing at a time, and is named once nothing else is left.
///
/// Scenario: two doors serve one seat, where a task waits, a pool's; a task's deadline passes at a
/// seat with no door; the courier passes over one due thing at a time, twice.
///
/// Expected behavior:
/// - the first pass lands;
/// - the second lands nothing, and holds the pool's task alone.
#[test]
fn a_task_held_at_a_pool_holds_back_nothing_of_a_pass_over_one_due_thing_at_a_time() {
    let mut due = Due::new(None, None);
    due.doored("r0");
    due.doored("r0/k");
    let pooled = due.sent("r0/k", None);
    due.sent("none", Some(50));
    due.at(51);

    let first = ready(due.machine.apart()).unwrap();
    let second = ready(due.machine.apart()).unwrap();

    assert!(matches!(first, Pass::Landed { .. }), "{first:?}");
    let Pass::Held(held) = second else {
        panic!("the second pass came to {second:?}");
    };
    let held: Vec<Id> = held.into_iter().map(|held| held.fact).collect();
    assert_eq!(held, [pooled]);
}

/// A pass over one due thing at a time that landed nothing is not made again while the space's head
/// and what is due stand; where something else falls due it is, and says that alone; and once the
/// head moves it is, over everything due.
///
/// Scenario: three tasks at a seat with no door, the deadlines of two at 50 and of the third at 60,
/// and a cap of 3 rounds, under which none can be ended: the courier passes at 50, at 55 and at 60.
/// Then the cap is 16 again: the courier passes with nothing new, and once a fourth task was sent.
///
/// Expected behavior:
/// - one fault at 50, which names the first task and says that there is 1 more; none at 55; one at
///   60, which names the third alone; after which all three tasks are kept as tried;
/// - with nothing new, no pass is made, though the cap would now let it land;
/// - once the task was sent, one pass lands.
#[test]
fn a_pass_that_met_the_cap_is_not_made_again_while_the_head_stands() {
    let mut due = Due::new(None, None);
    let first = due.sent("none", Some(50));
    due.sent("none", Some(50));
    let third = due.sent("none", Some(60));
    due.machine.rounds = 3;

    let said = [50, 55, 60].map(|now| due.passed(now).said);
    let asked = due
        .machine
        .left()
        .tried
        .clone()
        .map(|tried| tried.due.len());
    due.machine.rounds = ROUNDS;
    let stands = due.passed(60).landed.len();
    due.sent("none", None);
    let moved = due.passed(60).landed.len();

    let words = |over: &str| {
        vec![format!(
            "the courier's pass of the space `work` passed over {over}, left due, and went on: even \
             alone, the decider gave no output in 3 rounds; it is passed again once the space's \
             head moves or more falls due"
        )]
    };
    let [at_first, between, at_last] = said;
    assert_eq!(
        at_first,
        words(&format!("the task `{}` and 1 more", first.0))
    );
    assert_eq!(between, Vec::<String>::new());
    assert_eq!(at_last, words(&format!("the task `{}`", third.0)));
    assert_eq!(asked, Some(3));
    assert_eq!((stands, moved), (0, 1));
}

/// A fault that says an address was passed over names it by its role alone, since its key may say whose
/// it is, as the log's other lines do.
///
/// Scenario: a pass over what is owed of wakes at `agent/r0/k` alone could not be decided (§8.4, rule 7).
///
/// Expected behavior:
/// - what the log says of it names `agent`, and nothing of the key.
#[test]
fn a_fault_names_an_address_passed_over_by_its_role_alone() {
    let due = Due::new(None, None);
    let over = (Part::Wakes(at("r0/k")), "it gave no output".to_owned());

    let words = due.machine.passed_over(&[&over]);

    let words = words.expect("what was passed over");
    assert!(words.contains("a seat of `agent`"), "{words}");
    assert!(!words.contains("r0"), "{words}");
}
