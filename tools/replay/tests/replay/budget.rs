// SPDX-License-Identifier: Apache-2.0
//! The kernel's driver on what the ledger keeps: a budget read in the kit's words, and a measure
//! over a window answered from what the state's verdicts appended.

use kernel::admit::Admit;
use kernel::ledger::measure::summed;
use kernel::project::Project;
use kernel::shape::ask::{Answers, Question, kind};
use kernel::shape::ledger::{Amount, Grouped, Id, Measure, Meter, Name, Time, Window};
use kernel::shape::parties::Party;
use kernel::shape::seats::Seat;
use replay::driver::Built;
use replay::form::Query;
use replay::kernel::answer::{Handed, answer};
use replay::kernel::{self as driver, Kernel, Seeing};
use serde_json::{Map, Value, json};

/// A space with no line but repeats, where the owner declares `agent`, ana and bo take their
/// agent's seats, and ana sends `x` to bo giving its task 10 on `money`.
fn sent() -> Kernel {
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
    let steps = [
        json!({"do": "act", "act": "rule", "by": "owner", "as": null, "declares": "role", "name": "agent", "declaration": {"scope": "key", "eligible": "any"}}),
        json!({"do": "act", "act": "take", "by": "ana", "as": null, "seat": "agent/ana"}),
        json!({"do": "act", "act": "take", "by": "bo", "as": null, "seat": "agent/bo"}),
        json!({"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo", "content": "x", "budget": {"money": 10}}),
    ];
    for step in steps {
        let Ok(Built::Answered((next, _))) =
            driver::step::<Admit>(space, step.as_object().unwrap())
        else {
            panic!("the step was not taken");
        };
        space = next;
    }
    space
}

/// Returns what the driver answers a read of the budget of `task-1` on `money`.
fn read(space: &Kernel) -> Value {
    let query = Query::Budget {
        budget: json!("task-1"),
        meter: json!("money"),
    };
    let Ok(Built::Answered(answer)) = driver::read(&Seeing::<Project>::new(space), &query) else {
        panic!("the read was not answered");
    };
    answer
}

/// A budget is read in the kit's words, what is left of it the kernel's own number.
///
/// Scenario: ana's send to bo that gives its task 10 on `money`, read as its sender; then the
/// same space with that budget's numbers moved by hand to 4 allotted, 1 used and an overrun
/// recorded, as a later step would move them (§1.5, §13).
///
/// Expected behavior:
/// - the read gives the amount 10, drawn on nothing, nothing allotted or used, 10 left and no
///   overrun;
/// - with the numbers moved, it gives 4 allotted, 1 used, 5 left and an overrun.
#[test]
fn a_budget_is_read_in_the_kit_s_words_what_is_left_the_kernel_s_number() {
    let mut space = sent();
    let given = read(&space);
    let key = (Id("task-1".to_owned()), Meter(Name("money".to_owned())));
    let carried = space.state.budgets.get_mut(&key).unwrap();
    carried.allotted = Amount(4);
    carried.used = Amount(1);
    carried.overrun = true;

    assert_eq!(
        given,
        json!({"amount": 10, "drawn_on": null, "allotted": 0, "used": 0, "left": 10, "overrun": false})
    );
    assert_eq!(
        read(&space),
        json!({"amount": 10, "drawn_on": null, "allotted": 4, "used": 1, "left": 5, "overrun": true})
    );
}

/// The driver answers one group of a measure over a window with the sum of what its verdicts
/// appended there, by the kernel's read of a window.
///
/// Scenario: the space of ana's send, whose state holds amounts 2 and 3 appended to bo's group of
/// a measure `spent` at the times 10 and 70, and 5 to another group; the group asked over a
/// rolling window of 60 seconds at time 100, and over the fixed window from 0 to 100 (§1.4).
///
/// Expected behavior:
/// - over the rolling window the answer is 3, the amount appended at 70;
/// - over the fixed window it is 5, both amounts of the group and none of the other.
#[test]
fn the_driver_answers_a_window_with_the_sum_its_verdicts_appended() {
    let mut space = sent();
    let measure = Measure {
        name: Name("spent".to_owned()),
    };
    let group = |point: &str| {
        vec![Grouped::Party(Party::Seat(Seat {
            space: space.start.space.clone(),
            role: Name("agent".to_owned()),
            point: Name(point.to_owned()),
        }))]
    };
    let (bo, cy) = (group("bo"), group("cy"));
    space.state.measures.insert(
        (measure.clone(), bo.clone()),
        vec![(Time(10), 2), (Time(70), 3)],
    );
    space
        .state
        .measures
        .insert((measure.clone(), cy), vec![(Time(70), 5)]);
    let asked = |window: Window| {
        let key = (measure.clone(), bo.clone(), window, Time(100));
        let mut into = Answers::default();
        answer(
            &space,
            &mut Handed::new(),
            &Question::Sum(key.clone()),
            &mut into,
        )
        .unwrap();
        into.get::<kind::Sum>(&key).map(|held| summed(held))
    };

    assert_eq!(asked(Window::Rolling(Time(60))), Some(3));
    assert_eq!(
        asked(Window::Fixed {
            from: Time(0),
            to: Time(100),
        }),
        Some(5)
    );
}
