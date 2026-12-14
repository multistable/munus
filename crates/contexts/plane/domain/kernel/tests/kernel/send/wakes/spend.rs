// SPDX-License-Identifier: Apache-2.0
//! The spend on wakes (§6.7; §8.4, rule 7): the owner's line on a wake's estimate, the price the
//! card at its address states, for each send and for the space over the day before; past either,
//! the send keeps its message and its wake is deferred by the spend, with the card's estimate.

use munus_kernel::acts::rule::{Limited, Rule};
use munus_kernel::acts::{Stated, Taking, Witnessed};
use munus_kernel::ledger::meter;
use munus_kernel::saying::cost::Cost;
use munus_kernel::saying::task;
use munus_kernel::shape::ledger::{Amount, Estimate, Id, Meter};
use munus_kernel::shape::machine::Decision;
use munus_kernel::shape::rules::{Bound, Line, Spend};
use munus_kernel::shape::seats::Waking;
use munus_kernel::shape::task::{Deferral, Wake};

use super::{asking, bo, registration, told, woken};
use crate::saying::acts::{by, one};
use crate::saying::world::World;
use crate::talk::name;

/// An estimate of `money` at `amount`, and of `tokens` at `tokens`, each written in decimal, or
/// none.
fn priced(money: Option<&str>, tokens: Option<&str>) -> Estimate {
    Estimate {
        money: money.and_then(meter::exact),
        tokens: tokens.and_then(meter::exact),
    }
}

/// An estimate of `money` at `amount` alone, written in decimal.
fn money(amount: &str) -> Estimate {
    priced(Some(amount), None)
}

/// The world of the four agents under 12 wakes a day, a fold of `fold` seconds and a share of one
/// half, bo's card saying bo may be woken when asked and pricing a wake at `price`.
fn carded(price: Estimate, fold: u64) -> World {
    let mut world = woken(Waking::WhenAsked, 12, fold);
    reprice(&mut world, price);
    world
}

/// Gives bo's card the price `price`.
fn reprice(world: &mut World, price: Estimate) {
    let registration = registration(world, "bo");
    if let Some(card) = world.state.cards.get_mut(&registration) {
        card.price = price;
    }
}

/// The owner sets the spend on wakes at `per_send` for each send and `per_day` for the space in a
/// day, in one limit, which is admitted.
fn spend(world: &mut World, per_send: Estimate, per_day: Estimate) {
    let line = Limited::Line {
        name: name("spend on wakes"),
        line: Line {
            bound: Bound::Spend(Spend { per_send, per_day }),
        },
    };
    let came = world.act("owner", None, Stated::Rule(Rule::Limit { lines: vec![line] }));
    assert!(matches!(came, Ok(Ok(_))), "{came:?}");
}

/// The wake that the task `id` keeps.
fn kept(world: &World, id: &str) -> Option<Option<Wake>> {
    world
        .task(&Id(id.to_owned()))
        .map(|found| task::history(found).wake)
}

/// A wake whose estimate reaches the owner's line for a send is granted; one whose estimate passes
/// it is deferred by the spend, its send admitted with its message and its task kept, the task and
/// the receipt both stating the card's price as the estimate.
///
/// Scenario: bo's card prices a wake at 0.1 money; with no fold, the owner sets the line for a
/// send at 0.1 money and ana asks bo for a wake at 0; the owner sets it at 0.09 and ana asks again
/// at 1 (§6.2: reaching a line is not passing it; §6.7).
///
/// Expected behavior:
/// - the first is granted;
/// - the second is deferred by the spend with the estimate 0.1 money, and `task-2`, the task its
///   send opened, keeps that decision.
#[test]
fn a_wake_past_the_line_for_a_send_is_deferred_by_the_spend_and_its_message_kept() {
    let mut world = carded(money("0.1"), 0);

    spend(&mut world, money("0.1"), Estimate::default());
    let reached = told(&mut world, "ana", asking(), 0);
    spend(&mut world, money("0.09"), Estimate::default());
    let passed = told(&mut world, "ana", asking(), 1);

    let deferred = Wake::Deferred(Deferral::Spend(money("0.1")));
    assert_eq!(reached, Some(Decision::Granted));
    assert_eq!(passed, Some(Decision::Deferred(Deferral::Spend(money("0.1")))));
    assert_eq!(kept(&world, "task-2"), Some(Some(deferred)));
}

/// The line for a day counts the estimates of the wakes granted in the space over the day before
/// the decision, whoever asked them: reaching it is granted, passing it is deferred, a wake deferred
/// adds nothing, and an estimate a day old no longer counts.
///
/// Scenario: bo's card prices a wake at 0.1 money; with no fold, the owner sets the line for a day
/// at 0.3 money; ana asks bo for a wake at 0, cy at 1, di at 2 and ana at 3; then cy at 86400,
/// exactly a day after the first (§6.2; §6.7: "for each space over the 24 hours before the
/// decision").
///
/// Expected behavior:
/// - the first three are granted, the third reaching 0.3; the fourth is deferred by the spend;
/// - at 86400 the first no longer counts and the fourth added nothing, so 0.2 with it reaches the
///   line again, and it is granted.
#[test]
fn the_line_for_a_day_counts_the_estimates_of_the_wakes_granted_in_the_space() {
    let mut world = carded(money("0.1"), 0);
    spend(&mut world, Estimate::default(), money("0.3"));

    let decided = [("ana", 0), ("cy", 1), ("di", 2), ("ana", 3)]
        .map(|(who, now)| told(&mut world, who, asking(), now));
    let later = told(&mut world, "cy", asking(), 86_400);

    let spent = Decision::Deferred(Deferral::Spend(money("0.1")));
    assert_eq!(
        decided,
        [
            Decision::Granted,
            Decision::Granted,
            Decision::Granted,
            spent
        ]
        .map(Some)
    );
    assert_eq!(later, Some(Decision::Granted));
}

/// A wake asked within the fold of one granted is folded before the spend is read, and a wake
/// folded adds no estimate to the day.
///
/// Scenario: bo's card prices a wake at 0.1 money, under a fold of 900 seconds; in one space the
/// line for a day is 0.1 money, and ana asks bo for a wake at 0 and cy at 10; in another it is 0.2
/// money, and ana asks at 0, cy at 10 and di at 900 (§6.7; §8.4, rule 7).
///
/// Expected behavior:
/// - in the first, the second is folded, though its estimate with the first's passes the line;
/// - in the second, the third is granted: the folded wake added nothing, so 0.2 reaches the line.
#[test]
fn a_wake_inside_the_fold_is_folded_before_the_spend_and_adds_no_estimate() {
    let mut narrow = carded(money("0.1"), 900);
    let mut wide = carded(money("0.1"), 900);
    spend(&mut narrow, Estimate::default(), money("0.1"));
    spend(&mut wide, Estimate::default(), money("0.2"));

    let folded = [("ana", 0), ("cy", 10)].map(|(who, now)| told(&mut narrow, who, asking(), now));
    let granted = [("ana", 0), ("cy", 10), ("di", 900)]
        .map(|(who, now)| told(&mut wide, who, asking(), now));

    assert_eq!(folded, [Decision::Granted, Decision::Folded].map(Some));
    assert_eq!(
        granted,
        [Decision::Granted, Decision::Folded, Decision::Granted].map(Some)
    );
}

/// A card that states no price adds no estimate and is never deferred by the spend; a price the
/// card states later counts from then.
///
/// Scenario: with no fold, the owner sets the line for a day at 0.1 money; bo's card states no
/// price, and ana asks bo for a wake at 0 and cy at 1; then bo's card prices a wake at 0.1 money,
/// and di asks at 2 and ana at 3 (§6.7: the estimate is the price that the card states).
///
/// Expected behavior:
/// - the two asked under no price are granted;
/// - di's is granted, 0.1 reaching the line, as nothing before it was estimated;
/// - ana's second is deferred by the spend.
#[test]
fn a_card_that_states_no_price_adds_no_estimate_and_is_never_deferred_by_the_spend() {
    let mut world = carded(Estimate::default(), 0);
    spend(&mut world, Estimate::default(), money("0.1"));

    let unpriced = [("ana", 0), ("cy", 1)].map(|(who, now)| told(&mut world, who, asking(), now));
    reprice(&mut world, money("0.1"));
    let priced = [("di", 2), ("ana", 3)].map(|(who, now)| told(&mut world, who, asking(), now));

    assert_eq!(unpriced, [Decision::Granted, Decision::Granted].map(Some));
    assert_eq!(
        priced,
        [
            Decision::Granted,
            Decision::Deferred(Deferral::Spend(money("0.1")))
        ]
        .map(Some)
    );
}

/// A limit that sets the spend on wakes replaces the whole line: one that states a line for a send
/// alone leaves no line for a day.
///
/// Scenario: bo's card prices a wake at 0.1 money; with no fold, the owner sets the line for a day
/// at 0.1 money and ana asks bo for a wake at 0; the owner then sets the line for a send at 1 money
/// alone, and cy asks at 1 (§6.7; the reference model's `spend_line`).
///
/// Expected behavior:
/// - both are granted: the second is under no line for a day.
#[test]
fn a_limit_of_the_spend_for_a_send_alone_leaves_no_line_for_a_day() {
    let mut world = carded(money("0.1"), 0);
    spend(&mut world, Estimate::default(), money("0.1"));

    let first = told(&mut world, "ana", asking(), 0);
    spend(&mut world, money("1"), Estimate::default());
    let second = told(&mut world, "cy", asking(), 1);

    assert_eq!([first, second], [Decision::Granted, Decision::Granted].map(Some));
}

/// The line for a day reads the estimates of the wakes granted, never a cost reported: a cost
/// recorded against a woken task counts nothing against the spend on wakes.
///
/// Scenario: bo's card prices a wake at 0.1 money; with no fold, the owner sets the line for a day
/// at 0.2 money; ana asks bo for a wake at 0, which `task-1` keeps; bo takes `task-1` and records
/// a cost of 5 money against it; cy asks at 2 (§1.5; §6.7: "the estimated cost of a wake").
///
/// Expected behavior:
/// - the cost is admitted;
/// - cy's wake is granted, 0.2 of estimates reaching the line.
#[test]
fn the_line_for_a_day_counts_no_cost_reported_for_a_woken_task() {
    let mut world = carded(money("0.1"), 0);
    spend(&mut world, Estimate::default(), money("0.2"));
    let first = told(&mut world, "ana", asking(), 0);
    world.must("bo", Some(bo()), Stated::Take(Taking::Task(one())));

    let cost = by(
        &mut world,
        "bo",
        Stated::Witness(Witnessed::Cost(Cost {
            task: one(),
            meter: Meter(name("money")),
            amount: Amount(5),
        })),
    );
    let second = told(&mut world, "cy", asking(), 2);

    assert_eq!(first, Some(Decision::Granted));
    assert!(matches!(cost, Ok(Ok(_))), "{cost:?}");
    assert_eq!(second, Some(Decision::Granted));
}

/// A line bounds only the meters it states, and a price only on the meters it states: a meter one
/// states and the other does not bounds nothing, and an estimate past a line on one meter is
/// deferred, the receipt stating the whole price.
///
/// Scenario: with no fold, the owner sets the line for a send at 0 tokens; bo's card prices a wake
/// at 0.1 money, and ana asks bo for a wake at 0; then at 0.1 money and 500 tokens, and cy asks at
/// 1 (§6.7: "on the meters `money` and `tokens`").
///
/// Expected behavior:
/// - the first is granted: the line states no money, and the price no tokens;
/// - the second is deferred by the spend, with the estimate 0.1 money and 500 tokens.
#[test]
fn a_line_bounds_only_the_meters_it_and_the_price_state() {
    let mut world = carded(money("0.1"), 0);
    spend(&mut world, priced(None, Some("0")), Estimate::default());

    let money_alone = told(&mut world, "ana", asking(), 0);
    let both = priced(Some("0.1"), Some("500"));
    reprice(&mut world, both);
    let with_tokens = told(&mut world, "cy", asking(), 1);

    assert_eq!(money_alone, Some(Decision::Granted));
    assert_eq!(with_tokens, Some(Decision::Deferred(Deferral::Spend(both))));
}
