// SPDX-License-Identifier: Apache-2.0
//! The kernel's driver on the kit's first vector, one message sent and read by its sender: it
//! passes; it goes out of scope, and breaches the floor, when either decider is put aside, and
//! goes out of scope when its decider of an act stops at a lookup that missed; the state it
//! leaves is the fold of its verdicts from the start; the repeats guard counts what the state
//! holds; what the kernel cannot hold is not built, in the step's own words; and a cancel of a
//! message is of the root of its copies, which the driver answers in their order.

use std::marker::PhantomData;

use kernel::acts::Made;
use kernel::admit::Admit;
use kernel::ledger::{State, apply};
use kernel::project::{Project, Read, Seen};
use kernel::rules::guards;
use kernel::saying::task;
use kernel::shape::ask::{
    Answers, Decider, Missed, Missing, NotBuilt, Question, Round, Stop, Verdict, Written, kind,
};
use kernel::shape::ledger::{Fact, Id, Name, Time};
use kernel::shape::seats::Seat;
use replay::driver::{Built, Driver, Fault, Observation};
use replay::floor::{self, HEADER};
use replay::form::{self, Query};
use replay::kernel::answer::{Handed, answer};
use replay::kernel::{self as driver, Kernel, KernelDriver, Seeing};
use replay::replay::{Replayed, vector};
use replay::report::{self, Vector};
use serde_json::{Map, Value, json};

/// The kit's first vector: the owner declares `agent`, four principals take their agent's
/// seats, and ana sends to bo, with the reads of each.
const FIRST: (&str, &str) = (
    "test_rules_held_by_one_test_each__test_taking_on_or_completing_a_task_one_does_not_hold_is_refused",
    include_str!(
        "../../../../spec/vectors/test_rules_held_by_one_test_each__test_taking_on_or_completing_a_task_one_does_not_hold_is_refused.jsonl"
    ),
);

/// A decider put aside: whatever it is asked, it stops as not built.
#[derive(Debug)]
struct Aside<H, O>(PhantomData<(H, O)>);

impl<H, O: Written> Decider for Aside<H, O> {
    type Happened = H;
    type Output = O;

    fn reads(_: &H, _: Time, _: &mut Round<'_>) {}

    fn checks(_: &H, _: Time, _: &mut Round<'_>) -> Result<O, Stop> {
        Err(Stop::NotBuilt(NotBuilt("put aside")))
    }
}

/// A decider whose every lookup misses: whatever it is asked, it stops at a lookup that missed,
/// whose refusal it has not built.
#[derive(Debug)]
struct Misser<H, O>(PhantomData<(H, O)>);

impl<H, O: Written> Decider for Misser<H, O> {
    type Happened = H;
    type Output = O;

    fn reads(_: &H, _: Time, _: &mut Round<'_>) {}

    fn checks(_: &H, _: Time, _: &mut Round<'_>) -> Result<O, Stop> {
        Err(Stop::Missed(Missed {
            missing: Missing::Task,
            stop: NotBuilt("a lookup that missed"),
        }))
    }
}

/// The kernel's driver with its decider of an act `A` and of a read `P`.
#[derive(Debug)]
struct With<A, P>(PhantomData<(A, P)>);

impl<A, P> Driver for With<A, P>
where
    A: Decider<Happened = Made, Output = Verdict>,
    P: Decider<Happened = Read, Output = Seen>,
{
    type State = Kernel;

    fn new(&mut self, settings: &Map<String, Value>) -> Result<Built<Kernel>, Fault> {
        driver::new(settings)
    }

    fn step(
        &mut self,
        space: Kernel,
        input: &Map<String, Value>,
    ) -> Result<Built<(Kernel, Observation)>, Fault> {
        driver::step::<A>(space, input)
    }

    fn read(&mut self, space: &Kernel, query: &Query) -> Result<Built<Value>, Fault> {
        driver::read(&Seeing::<P>::new(space), query)
    }
}

/// Replays the first vector through `driver`, as the file `spec/vectors/<name>.jsonl`.
fn first<D: Driver>(driver: &mut D) -> Vector {
    report::file(driver, &format!("spec/vectors/{}.jsonl", FIRST.0), FIRST.1)
}

/// The kit's first vector, one message sent and read by its sender, passes against the
/// kernel's driver.
///
/// Scenario: the vector recorded from the model's suite in which the owner declares `agent`,
/// ana, bo, cy and dee take their agent's seats, and ana sends to bo, with every guard set to
/// no line but repeats; each step's reads, of the holds, the seats, bo's head, the task and the
/// message, stand after every later step (§8.1, §8.3).
///
/// Expected behavior:
/// - it passes after its 6 steps.
#[test]
fn the_kit_s_first_vector_passes_against_the_kernel_s_driver() {
    assert_eq!(
        first(&mut KernelDriver).result,
        report::Replay::Replayed(Replayed::Passed { steps: 6 })
    );
}

/// With either decider put aside, the first vector is out of scope, and a floor that names it
/// gives the finding of a vector that passed and passes no longer.
///
/// Scenario: the kit's first vector, replayed through the kernel's driver twice: once with its
/// decider of an act put aside, and once with its decider of a read put aside, each answering
/// whatever it is asked as not built; each held to a floor that names the vector on its line 5,
/// beside a kit that holds it.
///
/// Expected behavior:
/// - with the act's decider aside, the vector is out of scope at line 2, `step 1`, where `act
///   rule: put aside` is not built;
/// - with the read's decider aside, it is out of scope at line 3, at its first read, where
///   `read hold: put aside` is not built;
/// - each run gives the floor's one finding, at the floor's line 5, naming where it stopped.
#[test]
fn with_either_decider_put_aside_the_first_vector_is_out_of_scope_and_breaches_the_floor() {
    let floor_text = format!("{HEADER}{}\n", FIRST.0);
    let without_admit = first(&mut With::<Aside<Made, Verdict>, Project>(PhantomData));
    let without_project = first(&mut With::<Admit, Aside<Read, Seen>>(PhantomData));

    assert_eq!(
        without_admit.result,
        report::Replay::Replayed(Replayed::OutOfScope {
            line: 2,
            at: "step 1".to_owned(),
            not_built: "act rule: put aside".to_owned(),
        })
    );
    assert_eq!(
        without_project.result,
        report::Replay::Replayed(Replayed::OutOfScope {
            line: 3,
            at: "step 2 read {\"hold\": \"@hold1\"}".to_owned(),
            not_built: "read hold: put aside".to_owned(),
        })
    );
    for (run, at, what) in [
        (without_admit, "step 1", "act rule: put aside"),
        (
            without_project,
            "step 2 read {\"hold\": \"@hold1\"}",
            "read hold: put aside",
        ),
    ] {
        assert_eq!(
            floor::findings(
                "spec/passed.txt",
                &floor_text,
                &[run],
                &floor::Kit {
                    folder: "spec/vectors".to_owned(),
                    names: [FIRST.0.to_owned()].into(),
                },
            ),
            [format!(
                "[replay] spec/passed.txt:5: The vector `{}` passed, and is now out of scope at {at}, where `{what}` is not built. — fix: Mend the kernel so that the vector passes again; a vector that passed stays passed.",
                FIRST.0
            )]
        );
    }
}

/// A decider that stops at a lookup that missed, whose refusal it has not built, puts the first
/// vector out of scope as one at a check not built does, in the stop's words: it decided nothing,
/// so neither passes nor fails it (§13).
///
/// Scenario: the kit's first vector, replayed through the kernel's driver with its decider of an
/// act stopping at a lookup that missed, whatever it is asked.
///
/// Expected behavior:
/// - the vector is out of scope at line 2, `step 1`, where `act rule: a lookup that missed` is not
///   built.
#[test]
fn a_decider_that_stops_at_a_lookup_that_missed_puts_the_vector_out_of_scope() {
    let missed = first(&mut With::<Misser<Made, Verdict>, Project>(PhantomData));

    assert_eq!(
        missed.result,
        report::Replay::Replayed(Replayed::OutOfScope {
            line: 2,
            at: "step 1".to_owned(),
            not_built: "act rule: a lookup that missed".to_owned(),
        })
    );
}

/// The state the first vector leaves is the fold of its verdicts from the start.
///
/// Scenario: the kit's first vector, each step taken by the kernel's driver while the verdict
/// of each is kept apart, and those verdicts then folded into an empty state with the kernel's
/// own `apply` (§9, clause 10).
///
/// Expected behavior:
/// - every step gives a verdict;
/// - the folded state is the state the driver left, whole: its ledger of 6 entries, its facts,
///   its roles and its heads.
#[test]
fn the_state_the_first_vector_leaves_is_the_fold_of_its_verdicts_from_the_start() {
    let read = form::read(FIRST.1).unwrap();
    let Ok(Built::Answered(mut space)) = driver::new(&read.head.settings) else {
        panic!("no space");
    };
    let mut verdicts = Vec::new();

    for step in &read.steps {
        let Ok(Built::Answered((verdict, _))) = driver::verdict::<Admit>(&space, &step.input)
        else {
            panic!("step {} gave no verdict", step.number);
        };
        verdicts.push(verdict);
        let Ok(Built::Answered((next, _))) = driver::step::<Admit>(space, &step.input) else {
            panic!("step {} was not taken", step.number);
        };
        space = next;
    }

    assert_eq!(verdicts.len(), 6);
    assert_eq!(space.state.entries.len(), 6);
    assert_eq!(verdicts.iter().fold(State::default(), apply), space.state);
}

/// An input the kernel's types cannot hold, and a setting the driver cannot make a space
/// under, are not built in their own words.
///
/// Scenario: a vector whose head sets `task deadline` to a day, and one whose one step is a
/// send of two copies to one seat whose plan is the text `p`, each replayed through the kernel's
/// driver.
///
/// Expected behavior:
/// - the first is out of scope at line 1, at `new`, where what is not built is the setting
///   `task deadline`, named in the words of the space's making;
/// - the second is out of scope at line 2, at `step 1`, where what is not built is the plan
///   `"p"`, which is neither true nor false, named in the words of the send.
#[test]
fn an_input_or_a_setting_the_kernel_cannot_hold_is_not_built_in_its_own_words() {
    let head = json!({"vector": "v", "settings": {"task deadline": 86400}});
    let step = json!({"step": 1, "do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "copies": 2, "plan": "p", "expect": {"outcome": "admitted", "entries": []}});

    let deadline = vector(
        &mut KernelDriver,
        &form::read(&format!("{head}\n")).unwrap(),
    );
    let copies = vector(
        &mut KernelDriver,
        &form::read(&format!("{}\n{step}\n", json!({"vector": "v"}))).unwrap(),
    );

    assert_eq!(
        deadline,
        Replayed::OutOfScope {
            line: 1,
            at: "new".to_owned(),
            not_built: "new: the setting `task deadline`".to_owned(),
        }
    );
    assert_eq!(
        copies,
        Replayed::OutOfScope {
            line: 2,
            at: "step 1".to_owned(),
            not_built: "act send: the plan `\"p\"`".to_owned(),
        }
    );
}

/// The same words to the same address, while the first is unattended, are refused by the
/// repeats guard, as the driver counts the state; other words, or another address, are not.
///
/// Scenario: a space with every guard set to no line but repeats, where the owner declares
/// `agent`, and ana, bo and cy take their agent's seats; then ana sends `x` to bo, `x` again
/// to bo, `y` to bo and `x` to cy, each at time 0 (§6.7).
///
/// Expected behavior:
/// - the first send is admitted;
/// - the second is refused `repeat`, under the rule `repeats`, and appends no entry;
/// - the third and the fourth are admitted.
#[test]
fn the_same_words_to_the_same_address_while_the_first_is_unattended_are_refused_by_repeats() {
    let settings: Map<String, Value> = [
        "rate",
        "burst",
        "limit for a pair",
        "hops",
        "unattended",
        "gated",
        "share",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), Value::Null))
    .collect();
    let Ok(Built::Answered(mut space)) = driver::new(&settings) else {
        panic!("no space");
    };
    let act = |value: Value| value.as_object().cloned().unwrap_or_default();
    let mut steps = vec![act(
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
    )];
    for who in ["ana", "bo", "cy"] {
        steps.push(act(json!({"do": "act", "act": "take", "by": who, "as": null, "seat": format!("agent/{who}")})));
    }
    let mut outcomes = Vec::new();
    for step in steps {
        let Ok(Built::Answered((next, _))) = driver::step::<Admit>(space, &step) else {
            panic!("the setup was not taken");
        };
        space = next;
    }

    for (to, content) in [("bo", "x"), ("bo", "x"), ("bo", "y"), ("cy", "x")] {
        let send = act(
            json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": format!("agent/{to}"), "content": content}),
        );
        let Ok(Built::Answered((next, observed))) = driver::step::<Admit>(space, &send) else {
            panic!("the send was not taken");
        };
        space = next;
        outcomes.push((observed.outcome, observed.refusal, observed.entries.len()));
    }

    assert_eq!(
        outcomes,
        [
            ("admitted".to_owned(), None, 1),
            (
                "refused".to_owned(),
                Some(json!({"code": "repeat", "rule": "repeats"})),
                0
            ),
            ("admitted".to_owned(), None, 1),
            ("admitted".to_owned(), None, 1),
        ]
    );
}

/// A cancel that the kit names under `task` is the cancel of the root where it names a message,
/// and the driver answers a message's copies in the order its send named them, counting the
/// message once for the repeats guard.
///
/// Scenario: a space with every guard set to no line but repeats, where the owner declares
/// `agent` and `pool`, a role whose seats parties hold, of `any` places; ana and bo take their
/// agent's seats, and bo binds `pool/space`; ana sends `x` there in eleven copies, `message-1`
/// opening `task-1` to `task-11`, which no order of their ids as text keeps; then ana cancels
/// `message-1`, named under the kit's field `task` (§4.7, §6.7).
///
/// Expected behavior:
/// - the send's receipt refers to `message-1`, the root of its copies;
/// - the driver answers the copies of `message-1`, `task-1` to `task-11`, in that order;
/// - it counts the message once in its group of the repeats guard;
/// - the cancel is admitted as one `cancel` entry stating `canceled`, whose effects name each
///   copy in the same order.
#[test]
fn a_cancel_of_a_message_is_of_its_root_and_its_copies_are_answered_in_their_order() {
    let act = |value: Value| value.as_object().cloned().unwrap_or_default();
    let order: Vec<String> = (1..=11).map(|n| format!("task-{n}")).collect();
    let eleven = json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "pool/space", "content": "x", "copies": 11});
    let cancel =
        json!({"do": "act", "act": "cancel", "by": "ana", "as": "agent/ana", "task": "message-1"});

    let Ok(Built::Answered((after, opened))) = driver::step::<Admit>(pooled(), &act(eleven)) else {
        panic!("the send was not taken");
    };
    let message = Id("message-1".to_owned());
    let copies = asked(&after, &Question::Copies(message.clone()));
    let answered: Vec<String> = copies
        .get::<kind::Copies>(&message)
        .unwrap()
        .iter()
        .map(|copy| task::id(copy).0.clone())
        .collect();
    let Some(Fact::Message(said)) = after.state.facts.get(&message) else {
        panic!("no message");
    };
    let at = |role: &str, point: &str| Seat {
        space: after.start.space.clone(),
        role: Name(role.to_owned()),
        point: Name(point.to_owned()),
    };
    let group = guards::group(
        &at("agent", "ana"),
        &at("pool", "space"),
        &said.content,
        None,
    );
    let key = (guards::repeats(), group, Time(0));
    let counted = asked(&after, &Question::Measure(key.clone()))
        .get::<kind::Measure>(&key)
        .copied();
    let Ok(Built::Answered((_, canceled))) = driver::step::<Admit>(after, &act(cancel)) else {
        panic!("the cancel was not taken");
    };

    assert_eq!(opened.receipt, Some(json!({"ref": "message-1"})));
    assert_eq!(answered, order);
    assert_eq!(counted, Some(1));
    let effects: Vec<Value> = order
        .iter()
        .map(|id| json!({"kind": "task", "id": id}))
        .collect();
    let [entry] = canceled.entries.as_slice() else {
        panic!("{:?}", canceled.entries);
    };
    assert_eq!(
        (
            canceled.outcome.as_str(),
            &entry["act"],
            &entry["declared"],
            &entry["effects"]
        ),
        (
            "admitted",
            &json!("cancel"),
            &json!(["canceled"]),
            &Value::Array(effects)
        )
    );
}

/// Returns what the driver answers `question` with over `space`.
fn asked(space: &Kernel, question: &Question) -> Answers {
    let mut into = Answers::default();
    answer(space, &mut Handed::new(), question, &mut into).unwrap();
    into
}

/// Returns a space with every guard set to no line but repeats, where the owner declared `agent`
/// and `pool`, whose seats parties hold, of `any` places; ana and bo took their agent's seats, and
/// bo bound `pool/space`.
fn pooled() -> Kernel {
    let settings: Map<String, Value> = [
        "rate",
        "burst",
        "limit for a pair",
        "hops",
        "unattended",
        "gated",
        "share",
    ]
    .iter()
    .map(|name| ((*name).to_owned(), Value::Null))
    .collect();
    let Ok(Built::Answered(mut space)) = driver::new(&settings) else {
        panic!("no space");
    };
    let act = |value: Value| value.as_object().cloned().unwrap_or_default();
    for step in [
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "pool", "declaration": {"eligible": "any", "places": "any"}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": "agent/bo", "seat": "pool/space"}),
    ] {
        let Ok(Built::Answered((next, _))) = driver::step::<Admit>(space, &act(step)) else {
            panic!("the setup was not taken");
        };
        space = next;
    }
    space
}
