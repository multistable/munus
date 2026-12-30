// SPDX-License-Identifier: Apache-2.0
//! The texts of the plane's reasons about what an act is on and who makes it: a seat whose places
//! are held, a task gated, another's or copied once each, a capacity ended, a fact not found, an
//! act that changes nothing, a set's copy, an ask's seats, a witness, a send's turn and parent, and
//! budgets and meters (§1.5, §3.3, §4.5, §4.7, §6.3, §7, §8.1, §10). Each fix gives the act up, or
//! says how to make it again, and tells the person who runs munus what only the charter changes.

/// The message of `full`.
pub(super) const FULL_MESSAGE: &str =
    "The take would take a place at a seat whose places are all held.";

/// The usual causes of `full`.
pub(super) const FULL: &str = "Every place of the seat is held: another principal's registration holds the seat, or a prefix over it, or the seat has as many holds as its role allows. The refusal's `holders` names who holds them, as the role's `listed` lets the taker read (§3.3).";

/// What to do about `full`.
pub(super) const FULL_FIX: &str = "Give the take up, and tell the person who runs munus who holds the seat; take it again only once a holder releases it or its hold ends.";

/// The message of `gated`.
pub(super) const GATED_MESSAGE: &str = "The act is on a task that waits at a cap.";

/// The usual causes of `gated`.
pub(super) const GATED: &str = "The task was opened past the cap of unattended tasks at its address, or its principal's share of it, and waits gated until a place is free; no act lands on it until it starts (§4.5, §6.7).";

/// What to do about `gated`.
pub(super) const GATED_FIX: &str = "Wait until the task starts, which a read of it shows as `waiting`, then make the act again; or give it up.";

/// The message of `taken`.
pub(super) const TAKEN_MESSAGE: &str = "The take is of a task that is not its author's to take: another holds it, or the author holds no seat the take lands at.";

/// The usual causes of `taken`.
pub(super) const TAKEN: &str = "The task is in another's custody, or its author holds neither the task nor a seat the take lands at, so no take of it lands (§3.3, §4.4).";

/// What to do about `taken`.
pub(super) const TAKEN_FIX: &str =
    "Give the take up, and leave the task to whoever holds it or its seat.";

/// The message of `revoked`.
pub(super) const REVOKED_MESSAGE: &str = "The take's principal is revoked in the space.";

/// The usual causes of `revoked`.
pub(super) const REVOKED: &str =
    "The principal was revoked in the space, so it takes no seat there (§10).";

/// What to do about `revoked`.
pub(super) const REVOKED_FIX: &str = "Give the take up, and tell the person who runs munus that this principal is revoked in the space.";

/// The message of `one_copy_each`.
pub(super) const ONE_COPY_EACH_MESSAGE: &str =
    "The take would give one principal a second copy of what was said at one seat.";

/// The usual causes of `one_copy_each`.
pub(super) const ONE_COPY_EACH: &str = "The principal holds, or has held to its end, another copy of the same message at the same seat, whichever agent's seat it acted as: one principal holds at most one copy of what was said at a seat (§4.7).";

/// What to do about `one_copy_each`.
pub(super) const ONE_COPY_EACH_FIX: &str =
    "Give the take up, and leave this copy to another principal.";

/// The message of `not_a_registration`.
pub(super) const NOT_A_REGISTRATION_MESSAGE: &str =
    "The door or the card names a hold that is no registration.";

/// The usual causes of `not_a_registration`.
pub(super) const NOT_A_REGISTRATION: &str = "A `door` or a `card` names its opener's own hold that is a binding, an agent's seat taken as a seat, not a registration of its principal: only a registration has a door (§3.4).";

/// What to do about `not_a_registration`.
pub(super) const NOT_A_REGISTRATION_FIX: &str = "Give the signal up, and open the door on the registration, the hold that the runtime's take of its seat as its principal began.";

/// The message of `capacity_ended`.
pub(super) const CAPACITY_ENDED_MESSAGE: &str =
    "The act names a capacity, a hold or a grant, that has ended or is not its author's.";

/// The usual causes of `capacity_ended`.
pub(super) const CAPACITY_ENDED: &str = "The capacity the act is made in has ended, names nothing, or is not held by its author at the seat it acts as; a grant made in the capacity of a grant whose grantee is not its author is refused so too (§2, §8.1). The refusal's `nearest` names the capacities its author holds there, nearest first, and is empty where none is near.";

/// What to do about `capacity_ended`.
pub(super) const CAPACITY_ENDED_FIX: &str = "Give the act up, and tell the person who runs munus the capacity it named. Never make the act again in a capacity `nearest` lists: a near one is a guess, and acting in it uses power never given.";

/// The message of `no_such_fact`.
pub(super) const NO_SUCH_FACT_MESSAGE: &str =
    "The act names an id that names no fact its author may see.";

/// The usual causes of `no_such_fact`.
pub(super) const NO_SUCH_FACT: &str = "What the act is `about`, the task a cost is on or a redrive offers again, the ask an addition names, or another id it names, is the id of no fact, of a fact of another kind than the act names it as, or of one its author may not see, a seat's address or a declared name among them: both miss alike, so an author learns nothing of what it may not read (§4.3, §8.1).";

/// What to do about `no_such_fact`.
pub(super) const NO_SUCH_FACT_FIX: &str = "Give the act up, and read the id it named; make the act again only with an id that read shows.";

/// The message of `plan_digest`.
pub(super) const PLAN_DIGEST_MESSAGE: &str =
    "The apply names no plan its author made as the seat it acts as.";

/// The usual causes of `plan_digest`.
pub(super) const PLAN_DIGEST: &str = "An `apply` names a plan by its digest, and the seat it acts as made no plan under that digest, or another principal made it: a plan is applied only by its author, as the seat it made it as, and an author learns nothing of another's plans (§5, §8.1).";

/// What to do about `plan_digest`.
pub(super) const PLAN_DIGEST_FIX: &str = "Give the apply up, and read the digest the plan's admission answered; apply only a digest that answer gave, as the seat that made the plan.";

/// The message of `plan_ended`.
pub(super) const PLAN_ENDED_MESSAGE: &str = "The apply names a plan that no longer waits.";

/// The usual causes of `plan_ended`.
pub(super) const PLAN_ENDED: &str = "The plan the `apply` names has passed, has reached its expiry, or was ended at its pass by a check its send failed; `state` says which: `passed`, `expired`, or that check's code. A plan passes once, and a plan cannot be withdrawn: it ends at its expiry where it is not applied (§5, §8.1).";

/// What to do about `plan_ended`.
pub(super) const PLAN_ENDED_FIX: &str = "Give the apply up. Where `state` is `passed`, the plan's send was made already; else make the plan again, once what `state` names is fixed, and apply the digest that its admission answers.";

/// The message of `no_change`.
pub(super) const NO_CHANGE_MESSAGE: &str = "The act would change nothing.";

/// The usual causes of `no_change`.
pub(super) const NO_CHANGE: &str = "An `amend` states what the task already holds, or a grant gives what its grantee already holds: an act that would change nothing is refused, and never admitted (§8.1, §10).";

/// What to do about `no_change`.
pub(super) const NO_CHANGE_FIX: &str = "Give the act up: what it asks for already holds.";

/// The message of `no_offer`.
pub(super) const NO_OFFER_MESSAGE: &str =
    "The take names no amendment offered of the task that its author may take.";

/// The usual causes of `no_offer`.
pub(super) const NO_OFFER: &str = "No amendment of the task stands offered, or the take is made by another than the task's custodian: only the custodian takes the earlier deadline the task's sender offered (§7).";

/// What to do about `no_offer`.
pub(super) const NO_OFFER_FIX: &str = "Give the act up. Read the task, and take an offer only while the read shows one, and only of a task in this seat's custody.";

/// The message of `cancel_the_root`.
pub(super) const CANCEL_THE_ROOT_MESSAGE: &str =
    "The act would cancel or amend one copy of a set under a line.";

/// The usual causes of `cancel_the_root`.
pub(super) const CANCEL_THE_ROOT: &str = "A `cancel` or an `amend` names one copy of a send of several under a line: a copy is never canceled or amended alone, whether it is open or has closed, and only the set's root is (§4.7).";

/// What to do about `cancel_the_root`.
pub(super) const CANCEL_THE_ROOT_FIX: &str =
    "Give the act up; to end or change the set, cancel or amend its root, as its sender.";

/// The message of `not_set_aside`.
pub(super) const NOT_SET_ASIDE_MESSAGE: &str =
    "The act would offer again a task that is not set aside.";

/// The usual causes of `not_set_aside`.
pub(super) const NOT_SET_ASIDE: &str = "A redrive names a task that waits, is held or has ended, not one that its line of showings or its line of releases set aside (§4.5).";

/// What to do about `not_set_aside`.
pub(super) const NOT_SET_ASIDE_FIX: &str =
    "Give the act up: only a task set aside is offered again.";

/// The message of `reason_class`.
pub(super) const REASON_CLASS_MESSAGE: &str =
    "The refusal of the task states a reason of no class.";

/// The usual causes of `reason_class`.
pub(super) const REASON_CLASS: &str =
    "A `refuse` gives a reason that is none of the classes `declined`, `failed` and `gone` (§4.5).";

/// What to do about `reason_class`.
pub(super) const REASON_CLASS_FIX: &str =
    "Make the act again with a reason of the class `declined`, `failed` or `gone`.";

/// The message of `answer_a_copy`.
pub(super) const ANSWER_A_COPY_MESSAGE: &str =
    "The answer names a set of copies, which no answer completes.";

/// The usual causes of `answer_a_copy`.
pub(super) const ANSWER_A_COPY: &str = "An `answer` names a set that a send of several copies opened, not an ask: a set of copies has no expected set, and each copy ends as a task does (§4.7).";

/// What to do about `answer_a_copy`.
pub(super) const ANSWER_A_COPY_FIX: &str =
    "Give the act up; answer or report each copy by its own id.";

/// The message of `not_an_ask`.
pub(super) const NOT_AN_ASK_MESSAGE: &str =
    "The addition names a set of copies, which has no expected set to add to.";

/// The usual causes of `not_an_ask`.
pub(super) const NOT_AN_ASK: &str = "An `ask` adds to a set that a send of several copies opened: only an ask has an expected set (§4.7).";

/// What to do about `not_an_ask`.
pub(super) const NOT_AN_ASK_FIX: &str = "Give the act up; to reach more seats, send to them.";

/// The message of `not_asked`.
pub(super) const NOT_ASKED_MESSAGE: &str =
    "The answer is made as a seat outside the ask's expected set.";

/// The usual causes of `not_asked`.
pub(super) const NOT_ASKED: &str = "An `answer` naming an ask is made as a seat that is not in its expected set, nor among the seats its escalation has put it to (§4.7, §8.1).";

/// What to do about `not_asked`.
pub(super) const NOT_ASKED_FIX: &str =
    "Give the act up: only the seats the ask was put to answer it.";

/// The message of `not_distinct`.
pub(super) const NOT_DISTINCT_MESSAGE: &str =
    "The witness is the grantor that the gate asks another witness than.";

/// The usual causes of `not_distinct`.
pub(super) const NOT_DISTINCT: &str = "A gate that asks a distinct witness is met by the act's grantor approving or recording under it: the grantor's own yes counts only where the gate names it (§6.3).";

/// What to do about `not_distinct`.
pub(super) const NOT_DISTINCT_FIX: &str =
    "Give the act up, and tell the person who runs munus that another witness must approve it.";

/// The message of `turn_unnamed`.
pub(super) const TURN_UNNAMED_MESSAGE: &str =
    "The send states no turn while its registration has a turn open at the seat.";

/// The usual causes of `turn_unnamed`.
pub(super) const TURN_UNNAMED: &str = "A send made as a seat at which its registration has pulled a turn that is still open says nothing of its turn: it must name the turn, or state `turn` as `none` (§10).";

/// What to do about `turn_unnamed`.
pub(super) const TURN_UNNAMED_FIX: &str =
    "Make the act again naming its turn, or stating `turn` as `none`.";

/// The message of `parent_without_turn`.
pub(super) const PARENT_WITHOUT_TURN_MESSAGE: &str = "The send names a parent and no turn.";

/// The usual causes of `parent_without_turn`.
pub(super) const PARENT_WITHOUT_TURN: &str = "A send names a parent task and no turn, or states `turn` as `none` and names a parent: a parent is named only in the turn that fetched it (§10).";

/// What to do about `parent_without_turn`.
pub(super) const PARENT_WITHOUT_TURN_FIX: &str =
    "Make the act again naming the turn that fetched its parent, or with no parent.";

/// The message of `not_fetched`.
pub(super) const NOT_FETCHED_MESSAGE: &str = "The send names a parent that its turn did not fetch.";

/// The usual causes of `not_fetched`.
pub(super) const NOT_FETCHED: &str =
    "A send made in a turn names as its parent a task that the turn's pull did not fetch (§10).";

/// What to do about `not_fetched`.
pub(super) const NOT_FETCHED_FIX: &str = "Make the act again naming as its parent a task its turn fetched; leave the parent out only where the turn fetched one task at most.";

/// The message of `parent_unnamed`.
pub(super) const PARENT_UNNAMED_MESSAGE: &str =
    "The send names a turn that fetched several tasks, and none of them as its parent.";

/// The usual causes of `parent_unnamed`.
pub(super) const PARENT_UNNAMED: &str = "A send made in a turn whose pull fetched several tasks names none of them as its parent, so the plane cannot tell which it is for (§10).";

/// What to do about `parent_unnamed`.
pub(super) const PARENT_UNNAMED_FIX: &str =
    "Make the act again naming as its parent the task it is for, one its turn fetched.";

/// The message of `over_budget`.
pub(super) const OVER_BUDGET_MESSAGE: &str =
    "The send would give more than is left of the budget it draws on.";

/// The usual causes of `over_budget`.
pub(super) const OVER_BUDGET: &str = "The sum of the budgets a send gives its tasks on a meter is more than is left of the nearest budget above it on that meter; the refusal's `left` says what is left (§1.5).";

/// What to do about `over_budget`.
pub(super) const OVER_BUDGET_FIX: &str = "Make the act again giving no more than `left`; or tell the person who runs munus that the work needs more budget.";

/// The message of `overrun`.
pub(super) const OVERRUN_MESSAGE: &str = "The send would draw on a budget that has been passed.";

/// The usual causes of `overrun`.
pub(super) const OVERRUN: &str = "The nearest budget above the send on a meter it gives has been passed by the costs recorded against it, and gives nothing more on that meter, an amount of 0 included (§1.5).";

/// What to do about `overrun`.
pub(super) const OVERRUN_FIX: &str =
    "Give the act up, and tell the person who runs munus that the budget it draws on is overrun.";

/// The message of `budget_without_task`.
pub(super) const BUDGET_WITHOUT_TASK_MESSAGE: &str =
    "The act states a budget, and opens no task to carry it.";

/// The usual causes of `budget_without_task`.
pub(super) const BUDGET_WITHOUT_TASK: &str = "An `ask` or a joined message states a budget: neither opens a task, and only the tasks a send opens carry a budget (§1.5).";

/// What to do about `budget_without_task`.
pub(super) const BUDGET_WITHOUT_TASK_FIX: &str = "Make the act again with no budget.";

/// The message of `undeclared_meter`.
pub(super) const UNDECLARED_METER_MESSAGE: &str =
    "The act names a meter that is neither built in nor declared.";

/// The usual causes of `undeclared_meter`.
pub(super) const UNDECLARED_METER: &str = "A cost or a budget names a meter that the space's charter does not declare and the grammar does not build in (§1.5).";

/// What to do about `undeclared_meter`.
pub(super) const UNDECLARED_METER_FIX: &str = "Give the act up, and tell the person who runs munus the meter it named; the space's owner declares it.";

/// The message of `negative_cost`.
pub(super) const NEGATIVE_COST_MESSAGE: &str = "The cost is below zero.";

/// The usual causes of `negative_cost`.
pub(super) const NEGATIVE_COST: &str =
    "A `cost` records an amount below 0: a cost only adds to what a task has used (§1.5).";

/// What to do about `negative_cost`.
pub(super) const NEGATIVE_COST_FIX: &str = "Make the act again with an amount of 0 or more.";
