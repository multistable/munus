// SPDX-License-Identifier: Apache-2.0
//! An act that came too late: an `answer`, or a `report` that completes, of a task that had already
//! ended, which the plane records as late and which counts for nothing (§4.5). Its receipt says how
//! the task had ended, so that its author knows that nothing of it was kept as the task's answer.
//!
//! Which act is late is the kernel's: its entry states it. A task that ended never changes, so a
//! retry of the act, which answers its entry alone, reads the task back and says the same.

use kernel::saying::task;
use kernel::shape::act::Act;
use kernel::shape::ask::Verdict;
use kernel::shape::envelope::Said;
use kernel::shape::ledger::{Fact, Id};
use kernel::shape::task::Task;
use store::{Anchor, Beside, By, Ledger};
use wire::{Ending, Open};

use super::Acted;
use super::reads::ended;
use crate::machine::{Admission, Failed, Machine};
use crate::spell::{self, door::Row};

/// What the entry of a late act states, as the kernel writes it.
const LATE: &str = "late";

impl<S: Ledger + Beside, A: Anchor> Machine<S, A> {
    /// Returns how the task of the act that came to `admission` had already ended, where the act
    /// came too late; none for every other act.
    ///
    /// # Errors
    ///
    /// The store's error, where a retry's read of the task fails; and a fault, where a row it
    /// holds does not read back.
    pub(super) async fn late(&self, admission: &Admission) -> Result<Option<Ending>, Failed> {
        let (Admission::Landed { verdict, .. } | Admission::Retried { verdict }) = admission else {
            return Ok(None);
        };
        let named = named_late(verdict);
        if named.is_empty() {
            return Ok(None);
        }
        if let Some(ending) = ending(&verdict.facts, &named) {
            return Ok(Some(ending));
        }
        let facts = self.read_back(named.clone()).await?;
        Ok(ending(&facts, &named))
    }

    /// Returns the facts that `named` names as the store keeps them, as a retry, whose verdict
    /// holds its entry alone, reads back what that entry named.
    ///
    /// # Errors
    ///
    /// The store's error, where its read fails; and a fault, where a row it holds does not read
    /// back.
    pub(super) async fn read_back(&self, named: Vec<Id>) -> Result<Vec<Fact>, Failed> {
        let read = (self.store.read(&self.setting.space, By::Facts(named)))
            .await
            .map_err(Failed::Store)?;
        let mut facts = Vec::with_capacity(read.rows.len());
        for row in &read.rows {
            match spell::door::read_row(&row.written) {
                Ok(Row::Fact(fact)) => facts.push(*fact),
                Ok(Row::Hands(..) | Row::Ended(_)) => {}
                Err(spell::Unread(what)) => {
                    return Err(Failed::Fault(format!("a fact's bytes read as {what}")));
                }
            }
        }
        Ok(facts)
    }
}

impl Acted {
    /// Returns the answer with `late`, how its act's task had already ended, in its receipt, where it
    /// is one.
    pub(super) fn saying(mut self, late: Option<Ending>) -> Self {
        if let Self::Receipt(receipt) = &mut self {
            receipt.late = late.map(Open::Known);
        }
        self
    }
}

/// Returns the facts that the entry of `verdict` names, where it states that its act came too late;
/// none otherwise.
fn named_late(verdict: &Verdict) -> Vec<Id> {
    match &verdict.act {
        Ok(entry)
            if (entry.act == Act::Answer || entry.act == Act::Report)
                && matches!(entry.declared.said.as_slice(), [Said::Name(said)] if said.0 == LATE) =>
        {
            (entry.effects.iter())
                .map(|effect| effect.fact.clone())
                .collect()
        }
        Ok(_) | Err(_) => Vec::new(),
    }
}

/// Returns how the task among `facts` that `named` names ended, where one that has is there.
fn ending(facts: &[Fact], named: &[Id]) -> Option<Ending> {
    facts.iter().filter_map(task::of).find_map(|found| {
        if let Task::Closed(closed) = found
            && named.contains(&closed.id)
        {
            Some(ended(closed.ending).0)
        } else {
            None
        }
    })
}
