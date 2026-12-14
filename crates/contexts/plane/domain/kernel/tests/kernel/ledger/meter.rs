// SPDX-License-Identifier: Apache-2.0
//! Meters (§1.5): the two built in, a declared one, who records a cost, that an amount on one
//! meter moves nothing on another, and an amount written in decimal, read exactly.

use munus_kernel::ledger::meter::{self, By, Refused};
use munus_kernel::shape::ledger::{Amount, Estimate, Exact};
use munus_kernel::shape::parties::Party;

use crate::ledger::budgets::{Budgets, meter as named};
use crate::talk::seat;

/// The two meters built in may be named with nothing declared, and not declared; any other
/// only once it is declared.
///
/// Scenario: `money`, `tokens` and `minutes`, each named by a budget where the space declares
/// no meter, `minutes` again where the space declares it, and each offered to a declaration
/// (§1.5, §6.6).
///
/// Expected behavior:
/// - `money` and `tokens` may be named with nothing declared, and their declaration is refused
///   `built_in`;
/// - `minutes` is refused `undeclared_meter` until it is declared, and may then be named, and
///   be declared.
#[test]
fn the_two_meters_built_in_need_no_declaration_and_any_other_does() {
    let recorders: Vec<Party> = Vec::new();

    for built_in in ["money", "tokens"] {
        assert_eq!(meter::named(&named(built_in), None), Ok(()), "{built_in}");
        assert_eq!(
            meter::declarable(&named(built_in)).map_err(Refused::code),
            Err("built_in")
        );
    }
    assert_eq!(
        meter::named(&named("minutes"), None).map_err(Refused::code),
        Err("undeclared_meter")
    );
    assert_eq!(meter::named(&named("minutes"), Some(&recorders)), Ok(()));
    assert_eq!(meter::declarable(&named("minutes")), Ok(()));
}

/// A cost is recorded by a party that held custody of its task, else by a party the meter
/// names, and by nobody else; and never below 0.
///
/// Scenario: a cost made as `agent/bo`, which held custody of the task, and also named by the
/// meter; as `agent/cy`, named by the meter alone; and as `agent/di`, which is neither; then
/// amounts of -1, 0 and a great amount (§1.5).
///
/// Expected behavior:
/// - bo records it as its custodian, cy as a witness, and di is refused `no_power`;
/// - -1 is refused `negative_cost`; 0 and the great amount are recorded, never refused for
///   their size.
#[test]
fn a_cost_is_recorded_by_a_custodian_or_a_party_the_meter_names_and_never_below_zero() {
    let (bo, cy, di) = (
        Party::Seat(seat("agent", "bo")),
        Party::Seat(seat("agent", "cy")),
        Party::Seat(seat("agent", "di")),
    );
    let held = [bo.clone()];
    let recorders = [bo.clone(), cy.clone()];

    assert_eq!(meter::recorder(&bo, &held, &recorders), Ok(By::Custodian));
    assert_eq!(meter::recorder(&cy, &held, &recorders), Ok(By::Witness));
    assert_eq!(
        meter::recorder(&di, &held, &recorders).map_err(Refused::code),
        Err("no_power")
    );
    assert_eq!(
        meter::spent(Amount(-1)).map_err(Refused::code),
        Err("negative_cost")
    );
    assert_eq!(meter::spent(Amount(0)), Ok(()));
    assert_eq!(meter::spent(Amount(i64::MAX)), Ok(()));
}

/// Nothing converts one meter into another: a cost on one meter moves no budget on another.
///
/// Scenario: R carrying 5 on `money` and 5 on `tokens`, and C drawn on it with 5 on each; a
/// cost of 9 on `tokens` against C (§1.5).
///
/// Expected behavior:
/// - the cost records an overrun at C, on `tokens`, and nowhere else;
/// - what is allotted and used on `money` under R and under C is as before the cost, with no
///   overrun there.
#[test]
fn a_cost_on_one_meter_moves_no_budget_on_another() {
    let mut space = Budgets::default();
    space
        .open(&["R"], None, &[("money", 5), ("tokens", 5)])
        .unwrap();
    space
        .open(&["C"], Some("R"), &[("money", 5), ("tokens", 5)])
        .unwrap();
    let money = |space: &Budgets| {
        ["R", "C"].map(|carrier| {
            space
                .kept(carrier, &named("money"))
                .map(|carried| (carried.allotted, carried.used, carried.overrun))
        })
    };
    let before = money(&space);

    let overruns = space.cost("C", "tokens", 9);

    assert_eq!(
        overruns.iter().map(|id| id.0.as_str()).collect::<Vec<_>>(),
        ["C"]
    );
    assert_eq!(money(&space), before);
}

/// An amount written in decimal is read exactly, in millionths, and spelled back as it is read;
/// a text that is no such amount, or one finer than a millionth or past 64 bits of millionths,
/// is none.
///
/// Scenario: the prices and lines the kit writes, `0.1`, `0.09`, `0.3`, `1`, `50` and `140`, a
/// half, nothing, and texts that are no amount of at most six places (§1.5; §6.2, "Which side of a
/// line").
///
/// Expected behavior:
/// - `0.1` is 100000 millionths, `0.09` 90000, `140` 140000000, and `0` is 0;
/// - each spells back as written, and `1.50` as `1.5`;
/// - an empty text, a bare point, a point with nothing after or before it, a sign, an exponent,
///   seven places and 18446744073710 are none;
/// - an estimate names each amount it states with its meter, `money` first.
#[test]
fn an_amount_in_decimal_is_read_exactly_and_spelled_back() {
    let read = |text: &str| meter::exact(text);

    assert_eq!(
        ["0.1", "0.09", "140", "0"].map(read),
        [Exact(100_000), Exact(90_000), Exact(140_000_000), Exact(0)].map(Some)
    );
    for written in ["0.1", "0.09", "0.3", "1", "50", "140", "0.5", "0", "0.000001"] {
        assert_eq!(read(written).map(meter::shown).as_deref(), Some(written));
    }
    assert_eq!(read("1.50").map(meter::shown).as_deref(), Some("1.5"));
    for refused in ["", ".", "1.", ".5", "-1", "+1", "1e3", "0.0000001", "18446744073710"] {
        assert_eq!(read(refused), None, "{refused}");
    }
    let both = Estimate {
        money: Some(Exact(1)),
        tokens: Some(Exact(2)),
    };
    assert_eq!(
        meter::stated(&both),
        vec![(named("money"), Exact(1)), (named("tokens"), Exact(2))]
    );
    assert_eq!(meter::stated(&Estimate::default()), Vec::new());
}
