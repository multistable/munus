// SPDX-License-Identifier: Apache-2.0
//! A space's budgets for the ledger's tests, moved only by the ledger's own functions and
//! applied by `apply`: each move reads the chain of budgets a decider would read, passes it to
//! `ledger::budget`, and folds the verdict carrying the new numbers. It keeps, as the deciders
//! of later sections will, each task's nearest budget at or above it on each meter, stamped
//! when it opens, and the costs recorded.

use std::collections::BTreeMap;

use munus_kernel::ledger::budget::{self, Moved, Refused, tree::Cost};
use munus_kernel::ledger::{State, apply};
use munus_kernel::shape::ask::Verdict;
use munus_kernel::shape::envelope::Declared;
use munus_kernel::shape::ledger::{
    Amount, Budget, Carried, Digest, Entry, Generation, Id, Meter, Name, Outcome, Revision, Time,
};
use munus_kernel::shape::parties::{Author, Plane};

/// A meter by its name.
pub fn meter(named: &str) -> Meter {
    Meter(Name(named.to_owned()))
}

/// An id by its text.
pub fn id(text: &str) -> Id {
    Id(text.to_owned())
}

/// A space's budgets, the costs recorded against them, and each task's nearest budget.
#[derive(Default)]
pub struct Budgets {
    /// The state the moves are folded into.
    pub state: State,
    /// Each cost recorded, where it counts.
    pub costs: Vec<Cost>,
    /// Each task's nearest budget at or above it on a meter, stamped when it opened.
    pub nearest: BTreeMap<(Id, Meter), Option<Id>>,
}

impl Budgets {
    /// Returns the budget `carrier` carries on `meter`, where it carries one.
    pub fn kept(&self, carrier: &str, meter: &Meter) -> Option<&Carried> {
        self.state.budgets.get(&(id(carrier), meter.clone()))
    }

    /// Returns what is left of the budget `carrier` carries on `meter`.
    pub fn left(&self, carrier: &str, named: &str) -> Option<i64> {
        self.kept(carrier, &meter(named))
            .map(|carried| budget::left(carried).0)
    }

    /// Returns the nearest budget at or above `task` on `meter`: its own, or the one stamped.
    pub fn home(&self, task: &str, meter: &Meter) -> Option<Id> {
        if self.kept(task, meter).is_some() {
            return Some(id(task));
        }
        self.nearest
            .get(&(id(task), meter.clone()))
            .cloned()
            .flatten()
    }

    /// Returns the chain a change at `from` reaches: its budget, then each that `reaches`
    /// names, up to the first whose carrier is open.
    pub fn chain(&self, from: Option<&Id>, meter: &Meter) -> Vec<Carried> {
        let mut chain = Vec::new();
        let mut at = from.cloned();
        while let Some(next) = at {
            let Some(carried) = self.state.budgets.get(&(next, meter.clone())) else {
                break;
            };
            at = budget::reaches(carried).cloned();
            chain.push(carried.clone());
        }
        chain
    }

    /// A send under `under`, the task its turn fetched, that opens each of `opens` giving it
    /// `stated` on each meter: it draws each sum from the nearest budget above, refused whole
    /// where one draw is.
    pub fn open(
        &mut self,
        opens: &[&str],
        under: Option<&str>,
        stated: &[(&str, i64)],
    ) -> Result<(), Refused> {
        let count = i64::try_from(opens.len()).unwrap();
        self.give(opens, under, stated, count)
    }

    /// A gated send under `under` that holds, as the one allotment of `gated`, what it draws for
    /// `copies` tasks of `stated` each.
    pub fn hold(
        &mut self,
        gated: &str,
        under: Option<&str>,
        stated: &[(&str, i64)],
        copies: i64,
    ) -> Result<(), Refused> {
        let held: Vec<(&str, i64)> = stated
            .iter()
            .map(|(named, each)| (*named, each * copies))
            .collect();
        self.give(&[gated], under, &held, 1)
    }

    /// Draws and gives: each meter's sum, `stated` times `per`, on the nearest budget above
    /// `under`, then each of `opens` carrying its amount, drawn there.
    fn give(
        &mut self,
        opens: &[&str],
        under: Option<&str>,
        stated: &[(&str, i64)],
        per: i64,
    ) -> Result<(), Refused> {
        let mut moved = Vec::new();
        let mut drawn_on = BTreeMap::new();
        for (named, amount) in stated {
            let meter = meter(named);
            let above = under.and_then(|task| self.home(task, &meter));
            let kept = above
                .as_ref()
                .and_then(|at| self.state.budgets.get(&(at.clone(), meter.clone())));
            if let Some(drawn) = budget::draw(kept, Amount(amount * per))? {
                moved.push(drawn);
            }
            drawn_on.insert(meter, above);
        }
        for task in opens {
            for (named, amount) in stated {
                let meter = meter(named);
                let budget = Budget {
                    meter: meter.clone(),
                    amount: Amount(*amount),
                    drawn_on: drawn_on.get(&meter).cloned().flatten(),
                };
                moved.push(budget::given(id(task), budget));
            }
            for named in ["money", "tokens"] {
                let meter = meter(named);
                let nearest = under.and_then(|parent| self.home(parent, &meter));
                self.nearest.insert((id(task), meter), nearest);
            }
        }
        self.fold(moved);
        Ok(())
    }

    /// A gated send's pass: `gated`'s held draw ends with nothing under it, and each of `tasks`
    /// carries `each` of it on `named`.
    pub fn pass(&mut self, gated: &str, tasks: &[&str], named: &str, each: i64) {
        let meter = meter(named);
        let Some(held) = self.kept(gated, &meter).cloned() else {
            return;
        };
        let parts: Vec<Id> = tasks.iter().map(|task| id(task)).collect();
        for task in &parts {
            self.nearest
                .insert((task.clone(), meter.clone()), Some(task.clone()));
        }
        self.fold(budget::pass(held, &parts, Amount(each)));
    }

    /// A cost of `amount` on `named` against `task`, counted at its nearest budget at or above
    /// it; returns the carriers at which it records an overrun.
    pub fn cost(&mut self, task: &str, named: &str, amount: i64) -> Vec<Id> {
        let meter = meter(named);
        let Some(home) = self.home(task, &meter) else {
            return Vec::new();
        };
        self.costs.push(Cost {
            counts_at: home.clone(),
            meter: meter.clone(),
            amount: Amount(amount),
        });
        let moved = budget::cost(self.chain(Some(&home), &meter), Amount(amount));
        self.moved(moved)
    }

    /// The end of `carrier`, a task, or a gated send that ends without passing, on every meter
    /// it carries a budget on; returns the carriers at which it records an overrun.
    pub fn end(&mut self, carrier: &str) -> Vec<Id> {
        let mut overruns = Vec::new();
        for named in ["money", "tokens"] {
            let meter = meter(named);
            let Some(own) = self.kept(carrier, &meter).cloned() else {
                continue;
            };
            if !own.open {
                continue;
            }
            let mut chain = vec![own.clone()];
            chain.extend(self.chain(own.budget.drawn_on.as_ref(), &meter));
            let moved = budget::ended(chain);
            overruns.extend(self.moved(moved));
        }
        overruns
    }

    /// Folds what a step moved, and returns the carriers at which it records an overrun.
    fn moved(&mut self, moved: Moved) -> Vec<Id> {
        let overruns = moved
            .overruns
            .iter()
            .map(|carried| carried.carrier.clone())
            .collect();
        self.fold(moved.budgets);
        overruns
    }

    /// Folds a verdict whose entry is the plane's next, carrying `budgets`.
    fn fold(&mut self, budgets: Vec<Carried>) {
        let revision = u64::try_from(self.state.entries.len()).unwrap() + 1;
        let entry = Entry {
            generation: Generation(1),
            revision: Revision(revision),
            time: Time(0),
            author: Author::Plane(Plane),
            act: munus_kernel::shape::act::Act::Send,
            declared: Declared::default(),
            id: Id(format!("e{revision}")),
            digest: Digest(String::new()),
            outcome: Outcome::Admitted,
            effects: Vec::new(),
        };
        let verdict = Verdict {
            due: Vec::new(),
            act: Ok(entry),
            facts: Vec::new(),
            measures: Vec::new(),
            budgets,
            heads: Vec::new(),
            receipt: None,
            landed: None,
            follows: Vec::new(),
            turns: Vec::new(),
            signals: Vec::new(),
            worked: None,
            doors: Vec::new(),
            ended: Vec::new(),
            retried: false,
        };
        self.state = apply(std::mem::take(&mut self.state), &verdict);
    }
}
