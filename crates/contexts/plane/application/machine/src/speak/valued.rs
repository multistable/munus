// SPDX-License-Identifier: Apache-2.0
//! The refusals whose reason carries what the kernel's refusal says beside its code (§8.1): the
//! nearest names of a lookup that missed, with the address of a send whose role is not declared,
//! who holds a full seat's places, what is left of a budget, what an id is recorded for, the line a
//! message is past with from when its guard admits it, how a plan stopped waiting, the address a
//! list names twice, the line on how many addresses one act may name, and the first address that
//! holds an unattended copy of a message said again, with how many do.

use kernel::shape::machine::Values;
use kernel::shape::seats::{Holder, Seat};
use wire::{Natural, Refusal, Text};

use super::written;
use crate::machine::Failed;

/// Returns the refusal `undeclared`, with the declared names nearest the one the act gave, which
/// the kernel's refusal carries (§8.1), nearest first, none where it carries none; and, of a send,
/// the address whose role is not declared, the first in the order it states its addresses.
pub(super) fn undeclared(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Missed { address, nearest } => Ok(Refusal::undeclared_at(
            &addressed(address)?,
            &texts(nearest)?,
        )),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Nearest(_)
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Ok(Refusal::undeclared(&named(values)?)),
        // jscpd:ignore-end
    }
}

/// Returns the refusal `selection_repeats`, naming the first address the act names twice, which
/// the kernel's refusal carries (§4.7).
pub(super) fn selection_repeats(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Address(address) => Ok(Refusal::selection_repeats(&addressed(address)?)),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Nearest(_)
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused a list `selection_repeats` that names no address".to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns the refusal `selection_cap`, with the line in force on how many addresses one act may
/// name, which the kernel's refusal carries (§6.7).
pub(super) fn selection_cap(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Most(line) => Text::new(&line.to_string())
            .map(|line| Refusal::selection_cap(&line))
            .map_err(|error| Failed::Fault(format!("a line on selections `{line}`: {error}"))),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Nearest(_)
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused a list `selection_cap` that says no line".to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns the refusal `repeat`, naming the first address that holds an unattended copy of the
/// same message from the seat the send is made as, and how many of its addresses do, which the
/// kernel's refusal carries (§6.7).
pub(super) fn repeat(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Unattended { address, count } => Ok(Refusal::repeat(
            &addressed(address)?,
            &Natural::from(u64::from(*count)),
        )),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Nearest(_)
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused a send `repeat` that names no address".to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns the address `seat`, as the wire writes one: `<role>/<key>`.
fn addressed(seat: &Seat) -> Result<Text, Failed> {
    let said = format!("{}/{}", seat.role.0, seat.point.0);
    Text::new(&said).map_err(|error| Failed::Fault(format!("an address `{said}`: {error}")))
}

/// Returns each of `names` as a text, in order.
fn texts(names: &[kernel::shape::ledger::Name]) -> Result<Vec<Text>, Failed> {
    (names.iter())
        .map(|name| {
            Text::new(&name.0)
                .map_err(|error| Failed::Fault(format!("a nearest name `{}`: {error}", name.0)))
        })
        .collect()
}

/// Returns the refusal `capacity_ended`, with the capacities its author holds at the seat it acts
/// as, nearest the one it named first, which the kernel's refusal carries (§8.1); none where it
/// carries none.
pub(super) fn capacity_ended(values: &Values) -> Result<Refusal, Failed> {
    Ok(Refusal::capacity_ended(&named(values)?))
}

/// Returns the names `values` carries as the nearest of a lookup that missed, each a text, nearest
/// first; none where it carries none.
fn named(values: &Values) -> Result<Vec<Text>, Failed> {
    let nearest = match values {
        Values::Nearest(names) => names.as_slice(),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => &[],
        // jscpd:ignore-end
    };
    texts(nearest)
}

/// Returns the refusal `full`, naming who holds the seat's places, which the kernel's refusal
/// carries as its role's `listed` lets the taker read (§3.3): a principal by its name, the agent's
/// seat of a binding as `<role>/<key>`.
pub(super) fn full(values: &Values) -> Result<Refusal, Failed> {
    let holders = match values {
        Values::Holders(holders) => holders.as_slice(),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Nearest(_)
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => &[],
        // jscpd:ignore-end
    };
    let named = (holders.iter())
        .map(|holder| {
            let said = match holder {
                Holder::Principal(principal) => principal.0.0.clone(),
                Holder::Seat(seat) => format!("{}/{}", seat.role.0, seat.point.0),
            };
            Text::new(&said).map_err(|error| Failed::Fault(format!("a holder `{said}`: {error}")))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Refusal::full(&named))
}

/// Returns the refusal `over_budget`, saying what is left of the budget the send would draw on,
/// which the kernel's refusal carries (§1.5).
pub(super) fn over_budget(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Left(left) => Text::new(&left.0.to_string())
            .map(|left| Refusal::over_budget(&left))
            .map_err(|error| Failed::Fault(format!("what is left `{}`: {error}", left.0))),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Nearest(_)
        | Values::Recorded(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused a send `over_budget` that says nothing of what is left".to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns the refusal `plan_ended`, saying how the plan stopped waiting, which the kernel's
/// refusal carries (§5).
pub(super) fn plan_ended(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::State(state) => Text::new(&state.0)
            .map(|state| Refusal::plan_ended(&state))
            .map_err(|error| Failed::Fault(format!("how a plan stopped `{}`: {error}", state.0))),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Nearest(_)
        | Values::Recorded(_)
        | Values::Holders(_)
        | Values::Left(_)
        | Values::Past { line: _, until: _ } => Err(Failed::Fault(
            "the kernel refused an apply `plan_ended` that says nothing of how it stopped"
                .to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns the refusal `id_conflict`, naming what the act recorded under the id refers to, which
/// the kernel's refusal carries, as a retry would see it (§8.1, step 2; §9, clause 3).
pub(super) fn conflict(values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Recorded(id) => Text::new(&id.0)
            .map(|recorded| Refusal::id_conflict(Some(&recorded)))
            .map_err(|error| Failed::Fault(format!("a recorded fact's id `{}`: {error}", id.0))),
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Nearest(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::Past { line: _, until: _ }
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused an act `id_conflict` that names nothing recorded under its id"
                .to_owned(),
        )),
        // jscpd:ignore-end
    }
}

/// Returns `refusal`, of a guard on messages, with the line it refused at, as the settings write
/// it, and from when the guard admits the act, where the kernel's refusal says when (§6.7).
pub(super) fn at_line(refusal: &Refusal, values: &Values) -> Result<Refusal, Failed> {
    match values {
        Values::Past { line, until } => {
            let line = written(line);
            Text::new(&line)
                .map(|line| refusal.at_line(&line, until.map(|until| Natural::from(until.0))))
                .map_err(|error| Failed::Fault(format!("a line `{line}`: {error}")))
        }
        // jscpd:ignore-start: the kernel's other cases, each named as the workspace asks
        Values::None
        | Values::Missed {
            address: _,
            nearest: _,
        }
        | Values::Address(_)
        | Values::Most(_)
        | Values::Unattended {
            address: _,
            count: _,
        }
        | Values::Nearest(_)
        | Values::Recorded(_)
        | Values::Left(_)
        | Values::Holders(_)
        | Values::State(_) => Err(Failed::Fault(
            "the kernel refused a message past a line that it does not say".to_owned(),
        )),
        // jscpd:ignore-end
    }
}
