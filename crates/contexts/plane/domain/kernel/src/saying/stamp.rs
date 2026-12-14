// SPDX-License-Identifier: Apache-2.0
//! A task's stamp (§1.5, §6.7, §10): what it is stamped with when it opens, so that neither its
//! depth nor the nearest budget above it is a walk of questions. Both are read off its parent's
//! own stamp and budgets, which never change once the parent has opened.

use alloc::vec::Vec;

use crate::saying::task;
use crate::shape::ledger::{Id, Meter};
use crate::shape::task::{Stamp, Task};

/// Returns the stamp of a task opened under `parent`, or under none (§10): its depth is one more
/// than its parent's, 1 with none; and on each meter the nearest budget at or above the parent is
/// the parent's own where it carries one there, and else the nearest above the parent. It keeps no
/// value asserted: the act that opens the task counts it, and stamps that value
/// (`rules::unit::Unit::stamp`), never its parent's.
#[must_use]
pub fn stamped(parent: Option<&Task>) -> Stamp {
    let Some(parent) = parent else {
        return Stamp {
            depth: 1,
            nearest: Vec::new(),
            asserted: None,
        };
    };
    let above = &task::history(parent).stamp;
    let own: Vec<(Meter, Id)> = task::envelope(parent)
        .declared
        .budgets
        .iter()
        .map(|budget| (budget.meter.clone(), task::id(parent).clone()))
        .collect();
    let mut nearest = own.clone();
    nearest.extend(
        above
            .nearest
            .iter()
            .filter(|(meter, _)| !own.iter().any(|(mine, _)| mine == meter))
            .cloned(),
    );
    Stamp {
        depth: above.depth.saturating_add(1),
        nearest,
        asserted: None,
    }
}

/// Returns the task that carries the nearest budget at or above `found` on `meter` (§1.5): its
/// own, where it carries one there; else the one its stamp names; none where nothing above
/// carries one, and nothing bounds it.
#[must_use]
pub fn nearest(found: &Task, meter: &Meter) -> Option<Id> {
    let own = task::envelope(found)
        .declared
        .budgets
        .iter()
        .any(|budget| budget.meter == *meter);
    if own {
        return Some(task::id(found).clone());
    }
    task::history(found)
        .stamp
        .nearest
        .iter()
        .find(|(named, _)| named == meter)
        .map(|(_, carrier)| carrier.clone())
}
