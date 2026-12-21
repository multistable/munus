// SPDX-License-Identifier: Apache-2.0
//! The constructors of the plane's refusals by what an act is on and who makes it: a seat, a task,
//! a capacity, a fact, a set, an ask, a witness, a send's turn and parent, and budgets and meters.

use super::Refusal;
use serde_json::{Map, Value};

use crate::{Reason, Text};

/// The constructors of the plane's refusals by what an act is on and who makes it, one for each reason.
impl Refusal {
    /// Returns the plane's refusal of a take at a seat whose places are all held; it declares no
    /// key, and names under `holders` who holds them, as the role's `listed` lets the taker read: a
    /// principal by its name for a registration, the agent's seat its taker acted as for a binding.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::full(&[Text::new("runtime")?]);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["holders"], serde_json::json!(["runtime"]));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn full(holders: &[Text]) -> Self {
        Self::new(Reason::Full, &[]).listing("holders", holders)
    }

    /// Returns the plane's refusal for `gated`: the act is on a task that waits at a cap; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::gated().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn gated() -> Self {
        Self::new(Reason::Gated, &[])
    }

    /// Returns the plane's refusal for `taken`: the take is of a task that another holds; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::taken().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn taken() -> Self {
        Self::new(Reason::Taken, &[])
    }

    /// Returns the plane's refusal for `revoked`: the take's principal is revoked in the space; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::revoked().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn revoked() -> Self {
        Self::new(Reason::Revoked, &[])
    }

    /// Returns the plane's refusal for `one_copy_each`: the take would give one principal a second copy of what was said at one seat; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::one_copy_each().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn one_copy_each() -> Self {
        Self::new(Reason::OneCopyEach, &[])
    }

    /// Returns the plane's refusal for `not_a_registration`: the door or the card names a hold that is no registration; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_a_registration().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_a_registration() -> Self {
        Self::new(Reason::NotARegistration, &[])
    }

    /// Returns the plane's refusal of an act made in a capacity that has ended or is not its
    /// author's; it declares no key, and names under `nearest` the capacities its author holds at
    /// the seat it acts as, nearest the one it named first, as `undeclared` names roles.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::capacity_ended(&[Text::new("hold-2")?]);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["nearest"], serde_json::json!(["hold-2"]));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn capacity_ended(nearest: &[Text]) -> Self {
        Self::new(Reason::CapacityEnded, &[]).listing("nearest", nearest)
    }

    /// Returns the plane's refusal for `no_such_fact`: the act names an id that names no fact its author may see; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::no_such_fact().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn no_such_fact() -> Self {
        Self::new(Reason::NoSuchFact, &[])
    }

    /// Returns the plane's refusal for `plan_digest`: the apply names no plan its author made as the seat it acts as; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::plan_digest().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn plan_digest() -> Self {
        Self::new(Reason::PlanDigest, &[])
    }

    /// Returns the plane's refusal of an apply of a plan that no longer waits; it declares `state`,
    /// how the plan stopped waiting: `passed`, `expired`, or the code its pass was refused with.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::plan_ended(&Text::new("expired")?);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["state"], "expired");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn plan_ended(state: &Text) -> Self {
        Self::new(Reason::PlanEnded, &[state])
    }

    /// Returns `plan_ended` as an `apply` whose plan's pass failed is answered, by its receipt's
    /// `ended` (§5), its `ending` and its `details`: `state` is the code the pass was refused with,
    /// followed by each value of the
    /// check that failed, under the key that check's own refusal gives it, so that the check reads
    /// the same at a pass as on a send. The plane admits such an apply and sends nothing; a reader
    /// that answers it with this refusal says what was not sent and what a second `apply` is told.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Ended, Open, Reason, Refusal, Text};
    ///
    /// let mut ended = Ended::new(Text::new("gated act-1")?, Text::new("undeclared")?);
    /// ended.details.insert("nearest".to_owned(), serde_json::json!(["agent"]));
    /// let refusal = Refusal::plan_ended_as(&ended.ending, &ended.details);
    /// assert_eq!(refusal.reason(), &Open::Known(Reason::PlanEnded));
    /// assert_eq!(refusal.details()["state"], "undeclared");
    /// assert_eq!(refusal.details()["nearest"], serde_json::json!(["agent"]));
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn plan_ended_as(ending: &Text, details: &Map<String, Value>) -> Self {
        let mut refusal = Self::plan_ended(ending);
        for (key, value) in details {
            (refusal.details.entry(key.clone())).or_insert_with(|| value.clone());
        }
        refusal
    }

    /// Returns the plane's refusal for `no_change`: the act would change nothing; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::no_change().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn no_change() -> Self {
        Self::new(Reason::NoChange, &[])
    }

    /// Returns the plane's refusal for `no_offer`: the take names no amendment offered of the task that its author may take; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::no_offer().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn no_offer() -> Self {
        Self::new(Reason::NoOffer, &[])
    }

    /// Returns the plane's refusal for `cancel_the_root`: the act would cancel or amend one copy of a set under a line; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::cancel_the_root().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn cancel_the_root() -> Self {
        Self::new(Reason::CancelTheRoot, &[])
    }

    /// Returns the plane's refusal for `not_set_aside`: the act would offer again a task that is not set aside; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_set_aside().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_set_aside() -> Self {
        Self::new(Reason::NotSetAside, &[])
    }

    /// Returns the plane's refusal for `reason_class`: the refusal of the task states a reason of no class; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::reason_class().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn reason_class() -> Self {
        Self::new(Reason::ReasonClass, &[])
    }

    /// Returns the plane's refusal for `answer_a_copy`: the answer names a set of copies, which no answer completes; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::answer_a_copy().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn answer_a_copy() -> Self {
        Self::new(Reason::AnswerACopy, &[])
    }

    /// Returns the plane's refusal for `not_an_ask`: the addition names a set of copies, which has no expected set to add to; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_an_ask().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_an_ask() -> Self {
        Self::new(Reason::NotAnAsk, &[])
    }

    /// Returns the plane's refusal for `not_asked`: the answer is made as a seat outside the ask's expected set; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_asked().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_asked() -> Self {
        Self::new(Reason::NotAsked, &[])
    }

    /// Returns the plane's refusal for `not_distinct`: the witness is the grantor that the gate asks another witness than; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_distinct().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_distinct() -> Self {
        Self::new(Reason::NotDistinct, &[])
    }

    /// Returns the plane's refusal for `turn_unnamed`: the send states no turn while its registration has a turn open at the seat; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::turn_unnamed().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn turn_unnamed() -> Self {
        Self::new(Reason::TurnUnnamed, &[])
    }

    /// Returns the plane's refusal for `parent_without_turn`: the send names a parent and no turn; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::parent_without_turn().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn parent_without_turn() -> Self {
        Self::new(Reason::ParentWithoutTurn, &[])
    }

    /// Returns the plane's refusal for `not_fetched`: the send names a parent that its turn did not fetch; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::not_fetched().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn not_fetched() -> Self {
        Self::new(Reason::NotFetched, &[])
    }

    /// Returns the plane's refusal for `parent_unnamed`: the send names a turn that fetched several tasks, and none of them as its parent; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::parent_unnamed().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn parent_unnamed() -> Self {
        Self::new(Reason::ParentUnnamed, &[])
    }

    /// Returns the plane's refusal of a send that would give more than is left of the budget it
    /// draws on; it declares `left`, what is left of it on the meter its sum would pass.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal, Text};
    ///
    /// let refusal = Refusal::over_budget(&Text::new("4")?);
    /// assert_eq!(refusal.code(), Code::Refused);
    /// assert_eq!(refusal.details()["left"], "4");
    /// # Ok::<(), munus_wire::Error>(())
    /// ```
    #[must_use]
    pub fn over_budget(left: &Text) -> Self {
        Self::new(Reason::OverBudget, &[left])
    }

    /// Returns the plane's refusal for `overrun`: the send would draw on a budget that has been passed; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::overrun().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn overrun() -> Self {
        Self::new(Reason::Overrun, &[])
    }

    /// Returns the plane's refusal for `budget_without_task`: the act states a budget, and opens no task to carry it; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::budget_without_task().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn budget_without_task() -> Self {
        Self::new(Reason::BudgetWithoutTask, &[])
    }

    /// Returns the plane's refusal for `undeclared_meter`: the act names a meter that is neither built in nor declared; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::undeclared_meter().code(), Code::Refused);
    /// ```
    #[must_use]
    pub fn undeclared_meter() -> Self {
        Self::new(Reason::UndeclaredMeter, &[])
    }

    /// Returns the plane's refusal for `negative_cost`: the cost is below zero; it declares no key.
    ///
    /// # Examples
    ///
    /// ```
    /// use munus_wire::{Code, Refusal};
    ///
    /// assert_eq!(Refusal::negative_cost().code(), Code::InvalidInput);
    /// ```
    #[must_use]
    pub fn negative_cost() -> Self {
        Self::new(Reason::NegativeCost, &[])
    }
}
