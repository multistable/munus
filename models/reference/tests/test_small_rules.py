# SPDX-License-Identifier: Apache-2.0
"""Small rules inside the areas the model runs, and a test for each rule that no test held before (twelve faults,
each put into the model on purpose, that no test caught). §1.1, §3.2, §3.3, §4.5, §4.7,
§5, §6.4, §6.7, §8.2, §8.4, §9, §10."""
import pytest

from kernel import surface as S
from seats import hold_seat, seat_of
from kernel import door as D, grants as GR, holds as H, judged as J, rules as R, tasks as T, wakes as W
from kernel.world import Refused, World
from kernel.entry import brief, stated

ANA, BO, CY, DI = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")
SEAT = ("review", "space")


def space(*names):
    """ana, bo, cy and di attend their agents' seats; bo's and cy's seats each hold the review seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in names or ("ana", "bo", "cy", "di"):
        w, _ = H.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", p))
    return w


def pool():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("ana", "ana"), ("r1", "pool"), ("r2", "pool")):
        w, _ = H.take(w, p, "agent", k)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- §8.1, §1.1: a refusal carries the rule that refused it, and is counted by code, rule and author ----
def test_a_guards_refusal_names_its_rule_and_is_counted_by_code_rule_and_author():
    w = space()
    w = S.rule(w, "owner", "limit", **{'rate': (1, 3600)})
    w, _ = T.send(w, "ana", ANA, BO, "one")
    with pytest.raises(Refused) as r:
        T.send(w, "ana", ANA, CY, "two")
    assert r.value.code == "rate" and r.value.rule == "rate"
    assert w.refusals[("rate", "rate", "ana")] == 1


# ---- §3.2: in a space with an empty charter, the first register declares the agent and takes its seat in one step
def test_the_first_register_in_an_empty_charter_declares_its_role_and_takes_its_seat_in_one_entry():
    w = World()
    w, bid = H.take(w, "ana", "agent", "ana")
    assert "agent" in w.roles and w.bindings[bid]["live"]
    assert len(w.entries) == 1 and stated(w.entries[0])["declared"] == "agent"


# ---- §10: a revoke of a principal ends its grants and bars a later take ----
def test_a_revoked_principal_loses_its_grants_and_takes_nothing_again():
    w = space()
    w, g = S.grant(w, "ana", "bo", {"send"}, as_seat=seat_of(w, "ana"))
    w = S.revoke(w, "owner", "ana")
    assert not S.read(w, {"grant": g})["live"]
    assert code(H.take, w, "ana", "agent", "ana") == "revoked"


# ---- §5: a question's time to reply runs out: the custodian is told ----
def test_a_questions_time_to_reply_running_out_tells_the_custodian():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=1000)
    w = T.take_task(w, "bo", t, via="agent")
    w, _ = T.send(w, "bo", BO, ANA, "which one?", about=t, reply_by=50)
    w = H.courier(H.tick(w, 50))
    assert ("unanswered", t) in w.heads[BO] and brief(w.entries[-1]) == ("unanswered", t, "unanswered")


def test_a_courier_records_every_question_whose_time_ran_out_before_any_task_s_deadline():
    """One pass of the courier records the clock of every question whose time to reply ran out before the deadline of
    any task, whichever task was opened first.

    Scenario: ana sends bo a first task with a deadline at 100, and a second with a deadline at 1,000, which bo takes
    and asks about with a time to reply by of 100. The courier passes at 100 (§8.2: the clock of a question, step 3,
    before the deadlines of tasks, step 4).

    Expected behavior:
    - the pass records the second task's question as unanswered, then the first task's end, `expired`.
    """
    w = space()
    w, first = T.send(w, "ana", ANA, BO, "first", deadline=100)
    w, second = T.send(w, "ana", ANA, BO, "second", deadline=1000)
    w = T.take_task(w, "bo", second, via="agent")
    w, _ = T.send(w, "bo", BO, ANA, "which one?", about=second, reply_by=100)
    before = len(w.entries)
    w = H.courier(H.tick(w, 100))
    assert [brief(e) for e in w.entries[before:]] == [("unanswered", second, "unanswered"), ("end", first, "expired")]


# ---- §8.2: within one step, reactions follow the order of the revisions that made their facts ----
@pytest.mark.parametrize("due", [(100, 100), (60, 40)])
def test_a_courier_records_the_questions_whose_time_ran_out_in_the_order_they_were_asked(due):
    """The clocks of questions that ran out are recorded in the order the questions were asked, not the order their
    tasks were opened, nor the order their times ran out.

    Scenario: ana sends bo a task A, then a task B, and bo takes both. bo asks ana about B first, then about A, each
    with its time to reply by: both at 100, or B's at 60 and A's at 40. The courier passes at 100 (§8.2, step 3:
    within one kind, reactions follow the order of the revisions that made the facts; here, the questions).

    Expected behavior:
    - the pass records B's question as unanswered, then A's.
    """
    w = space()
    w, a = T.send(w, "ana", ANA, BO, "A, opened first", deadline=1000)
    w, b = T.send(w, "ana", ANA, BO, "B, opened second", deadline=1000)
    w = T.take_task(T.take_task(w, "bo", a, via="agent"), "bo", b, via="agent")
    w, _ = T.send(w, "bo", BO, ANA, "asked first, about B", about=b, reply_by=due[0])
    w, _ = T.send(w, "bo", BO, ANA, "asked second, about A", about=a, reply_by=due[1])
    before = len(w.entries)
    w = H.courier(H.tick(w, 100))
    assert [brief(e) for e in w.entries[before:]] == [("unanswered", b, "unanswered"), ("unanswered", a, "unanswered")]


@pytest.mark.parametrize("act", ["cancel", "answer", "refuse", "complete", "take", "amend", "message"])
def test_an_act_on_a_task_given_back_whose_question_ran_out_with_no_pass_since_does_what_it_says(act):
    """An act on a task whose question's time to reply ran out does to the task what it says, though the courier has not
    passed since, and the plane records the question as unanswered in the act's own step.

    Scenario: di's door is rung ana's task and takes it; at 5 di asks ana about it, to be answered by 95, and at 50 di
    gives it back. At 111, with no pass since, ana cancels the task, gives it a later deadline or sends a message about
    it, or di takes it, answers it, refuses it or reports it complete.

    Expected behavior:
    - the question is recorded as unanswered first, then the act;
    - the task has ended after the cancel, the answer, the refusal and the completion; di holds it after the take; it
      has the later deadline after the amend; and the message has joined it.
    """
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "di", "agent", "di")
    w, t = T.send(D.open_door(w, "di", b), "ana", ANA, DI, "x")
    w = D.reply(D.react(w), b, t, "taken")
    w, _ = T.send(H.tick(w, 5), "di", DI, ANA, "which one?", about=t, reply_by=95)
    w = H.tick(D.release(H.tick(w, 45), "di", t), 61)
    before = len(w.entries)
    if act == "message":
        w, said = S.send(w, "ana", ANA, DI, "this one", about=t)
        done = said in w.tasks[t]["joined"]
    elif act == "amend":
        w = S.amend(w, "ana", t, 2000000, as_seat=ANA)
        done = w.tasks[t]["deadline"] == 2000000
    elif act == "take":
        w, _ = S.take(w, "di", t, as_seat=DI, task=True)
        done = w.tasks[t]["custody"][-1]["outcome"] is None
    else:
        ends = {"cancel": lambda: S.cancel(w, "ana", t, as_seat=ANA),
                "answer": lambda: S.answer(w, "di", t, as_seat=DI),
                "refuse": lambda: S.refuse(w, "di", t, as_seat=DI),
                "complete": lambda: S.report(w, "di", t, completion=True, as_seat=DI)}
        w = ends[act]()
        done = not w.tasks[t]["open"]
    assert done and brief(w.entries[before]) == ("unanswered", t, "unanswered") and len(w.entries) > before + 1


def test_a_cancel_of_a_task_whose_question_ran_out_ends_it_though_its_seat_has_no_door_any_more():
    """A cancel ends a task whose question's time to reply ran out with no pass since, where the registration whose
    door was rung for it has ended too, so that no door serves its seat.

    Scenario: di's door is rung ana's task and takes it; at 5 di asks ana about it, to be answered by 95, gives it back
    at 50, and ends the registration at 60. At 111, with no pass since, ana cancels the task.

    Expected behavior:
    - the question is recorded as unanswered first, then the cancel, and the task has ended.
    """
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "di", "agent", "di")
    w, t = T.send(D.open_door(w, "di", b), "ana", ANA, DI, "x")
    w = D.reply(D.react(w), b, t, "taken")
    w, _ = T.send(H.tick(w, 5), "di", DI, ANA, "which one?", about=t, reply_by=95)
    w = H.release(H.tick(D.release(H.tick(w, 45), "di", t), 10), "di", b)
    before = len(w.entries)
    w = S.cancel(H.tick(w, 51), "ana", t, as_seat=ANA)
    assert [brief(e)[:2] for e in w.entries[before:]] == [("unanswered", t), ("cancel", t)]
    assert not w.tasks[t]["open"]


def test_a_courier_ends_a_task_at_its_deadline_before_a_set_whose_deadline_is_the_same_instant():
    """At one instant the deadlines of tasks come before the deadlines of sets, whichever was opened first.

    Scenario: ana sends bo and cy a set with a line of all and a deadline at 100, then sends bo a task with a deadline
    at 100. The courier passes at 100 (§8.2: the deadlines of tasks, step 4, before the deadlines of sets, step 5).

    Expected behavior:
    - the pass ends the task `expired`, then closes the set `expired`, and its close cancels its two copies.
    """
    w = space()
    w, s = T.send_each(w, "ana", ANA, [BO, CY], "a set, by 100", line={"n": "all"}, deadline=100)
    w, t = T.send(w, "ana", ANA, BO, "a task, by 100, opened after the set", deadline=100)
    copies = w.sets[s]["copies"]
    before = len(w.entries)
    w = H.courier(H.tick(w, 100))
    assert [brief(e) for e in w.entries[before:]] == [("end", t, "expired"), ("close", s, "expired")] + [
        ("end", c, "canceled") for c in copies]


R1, R2 = ("agent", "run1"), ("agent", "run2")


def two_doors():
    """ana attends her agent's seat; the runtimes r1 and r2 each register at their own seat, with a door."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    bids = []
    for p, seat in (("r1", R1), ("r2", R2)):
        w, b = H.take(w, p, *seat)
        w = D.open_door(W.card(w, p, b), p, b)
        bids.append(b)
    return w, bids


def test_a_courier_takes_back_the_tasks_not_fetched_in_the_order_they_were_taken():
    """Tasks taken at a door and not fetched in time are taken back in the order they were taken, not the order they
    were opened.

    Scenario: ana sends a task A to r1's seat, then a task B to r2's seat. Each door is handed its task, and at one
    instant r2's door takes B, then r1's door takes A. Neither is fetched. The courier passes a day later (§8.2,
    step 9; within one kind, the order of the revisions that made the facts: here, the takes).

    Expected behavior:
    - the pass takes B back, then A.
    """
    w, (b1, b2) = two_doors()
    w, a = T.send(w, "ana", ANA, R1, "A, opened first", deadline=10 * 86400)
    w, b = T.send(w, "ana", ANA, R2, "B, opened second", deadline=10 * 86400)
    w = D.reply(D.reply(D.react(w), b2, b, "taken"), b1, a, "taken")
    before = len(w.entries)
    w = D.react(H.tick(w, 86400))
    assert [brief(e)[:2] for e in w.entries[before:] if brief(e)[0] == "take back"] == [("take back", b),
                                                                                          ("take back", a)]


def test_a_courier_lapses_the_hands_whose_wait_ran_out_in_the_order_they_were_handed():
    """Hands at different doors whose wait ran out lapse in the order they were handed, not the order of the doors.

    Scenario: ana sends a task B to r2's seat, then a task A to r1's seat, whose door was opened first. One pass of
    the courier hands B at r2's door, then A at r1's, and neither door replies within its wait of 30 seconds. The
    courier passes at 30 (§8.2, step 8; within one kind, the order of the revisions that made the facts: here, the
    hands).

    Expected behavior:
    - the pass records B's hand as `unknown`, and r2's door as `unreached`, then A's hand, and r1's door.
    """
    w, (b1, b2) = two_doors()
    w, b = T.send(w, "ana", ANA, R2, "B, opened first", deadline=10 * 86400)
    w, a = T.send(w, "ana", ANA, R1, "A, opened second", deadline=10 * 86400)
    w = D.react(w)
    before = len(w.entries)
    w = D.react(H.tick(w, 30))
    assert [brief(e)[:3] for e in w.entries[before:]][:4] == [("hand", b, "unknown"), ("change status", b2, "unreached"),
                                                              ("hand", a, "unknown"), ("change status", b1, "unreached")]


def test_a_courier_lapses_a_hand_at_a_door_before_it_takes_back_a_task_not_fetched():
    """At one instant the hands whose wait ran out lapse before the tasks not fetched in time are taken back.

    Scenario: ana sends a task A to r1's seat, and r1's door takes it and never fetches it. A day less 30 seconds
    later ana sends a task B to r2's seat, and r2's door is handed it and does not reply within its wait of 30
    seconds. The courier passes when both have run out (§8.2: the hands whose wait ran out, step 8, before the tasks
    taken and not fetched, step 9).

    Expected behavior:
    - the pass records B's hand as `unknown`, and r2's door as `unreached`, then takes A back.
    """
    w, (b1, b2) = two_doors()
    w, a = T.send(w, "ana", ANA, R1, "A, taken and never fetched", deadline=10 * 86400)
    w = D.reply(D.react(w), b1, a, "taken")
    w, b = T.send(H.tick(w, 86400 - 30), "ana", ANA, R2, "B, handed and not answered", deadline=10 * 86400)
    w = D.react(w)
    before = len(w.entries)
    w = D.react(H.tick(w, 30))
    assert [brief(e)[:3] for e in w.entries[before:]][:3] == [("hand", b, "unknown"), ("change status", b2, "unreached"),
                                                              ("take back", a)]


# ---- §4.7: an escalated ask is put to its new party ----
def test_an_escalated_ask_is_served_to_its_next_party():
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": "all"}, deadline=100, default="escalate",
                 escalation=[DI])
    w, g = T.send(w, "ana", ANA, CY, "after it", gate=("set", s), expires=1000)
    w = H.courier(H.tick(w, 100))
    new = w.gated[g]["gate"][1]
    assert ("ask", new) in w.heads[DI]


# ---- §4.7: a cancel naming the message, the root of copies with no line, ends every copy ----
def test_a_cancel_of_the_root_of_copies_with_no_line_ends_every_copy():
    w = space()
    w, ts = T.send(w, "ana", ANA, SEAT, "two", copies=2)
    w = T.cancel(w, "ana", w.tasks[ts[0]]["message"])
    assert {w.tasks[t]["ending"] for t in ts} == {"canceled"}


# ---- §6.4: a judged record below its floor: the act's author is told of it ----
def test_a_judged_record_below_its_floor_is_told_to_the_acts_author():
    w = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w, _ = H.take(w, "di", "judge", "j", as_seat=DI)
    w = J.declare_kind(w, "owner", "safe", "is safe", planted=[("d1", True), ("d0", False)], role="judge")
    w = J.declare_clause(w, "owner", "c", "safe", "gate", accepts={"m1": 0.5})
    w.judged["clauses"]["c"]["rollout"] = "enforce"
    w, g = J.send(w, "ana", ANA, BO, "check me", "c")
    w = J.record(w, "di", DI, "safe", w.gated[g]["digest"], 0.2, "m1")
    assert ("record-below-floor", g) in w.heads[ANA] and w.gated[g]["state"] == "waiting"


# ---- §8.2: a reaction's id is derived from its kind, its fact, the generation and its count ----
def test_a_reactions_id_is_derived_from_its_kind_its_fact_and_the_generation():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=10)
    w = H.courier(H.tick(w, 10))
    assert w.entries[-1]["id"] == "end:%s:1:1" % t


# ---- §8.4 rule 5: an ending is noticed at every door at which the task was handed ----
def test_an_ending_is_noticed_at_every_door_that_was_handed_the_task():
    w = space()
    b = [k for k, x in w.bindings.items() if x["principal"] == "bo" and x["role"] == "agent"][0]
    w = D.open_door(w, "bo", b)
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.cancel(D.react(w), "ana", t)
    assert t in w.doors[b]["notices"]


# ---- §4.5: a refusal's reason is of one of three classes ----
def test_a_refusal_with_a_reason_outside_the_three_classes_is_refused():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    assert code(T.refuse_task, w, "bo", t, reason="busy") == "reason_class"


# ---- §4.5: a release counts towards the line of 12 however it is made ----
def test_every_release_counts_towards_the_line_of_releases():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.release_task(T.take_task(w, "bo", t, via="agent"), "bo", t)
    assert w.tasks[t]["releases"] == 1


# ---- §9 clause 3: the ids of what was said are never made twice, a restore included ----
def test_a_restore_never_makes_a_messages_id_again():
    w = H.backup(space())
    w, t = T.send(w, "ana", ANA, BO, "lost")
    m = w.tasks[t]["message"]
    w = H.restore(w)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, t2 = T.send(w, "ana", ANA, BO, "after")
    assert w.tasks[t2]["message"] != m


# ---- nine planted faults that no test held ----
def test_a_cancel_by_a_party_the_task_is_not_owed_to_is_refused():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    assert code(T.cancel, w, "cy", t) == "not_owed"


def test_a_late_answer_by_its_former_custodian_is_recorded():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.cancel(T.take_task(w, "bo", t, via="agent"), "ana", t)
    n = len(w.entries)
    w = (lambda _w: S.answer(_w, "bo", t, as_seat=seat_of(_w, "bo", t)))(w)
    assert w.entries[n:] and brief(w.entries[-1]) == ("answer", t, "late")


def test_a_report_on_a_task_makes_it_attended():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.take_on(T.take_task(w, "bo", t, via="agent"), "bo", t)
    assert w.tasks[t]["attended"]


def test_a_task_that_was_not_set_aside_cannot_be_redriven():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    assert code(D.redrive, w, "owner", t) == "not_set_aside"


def test_a_redrive_is_refused_by_the_tasks_state_by_power_and_by_sight():
    """A redrive is refused for a task not set aside, for one who sees the task and has no power over it, and for a task
    that does not exist or that its author may not see, the two alike.

    Scenario: the owner declares `agent`; ana, bo and cy attend their agents' seats; ana sends bo a task, and bo takes
    it. The owner redrives it, as no seat; ana, its sender, and bo, its holder, each as its agent's seat, redrive it; cy,
    as `agent/cy`, redrives it; and the owner redrives `task-99`, which names nothing (§4.5; §8.1, "Whose before what";
    §12).

    Expected behavior:
    - the owner's is refused `not_set_aside`, ana's and bo's `no_power`, and cy's and the owner's of `task-99`
      `no_such_fact`.
    """
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    assert [code(S.assign, w, "owner", t), code(S.assign, w, "ana", t, as_seat=ANA),
            code(S.assign, w, "bo", t, as_seat=BO), code(S.assign, w, "cy", t, as_seat=CY),
            code(S.assign, w, "owner", "task-99")] == ["not_set_aside", "no_power", "no_power", "no_such_fact",
                                                       "no_such_fact"]


def test_an_offer_of_a_seat_makes_an_entry():
    w = pool()
    n = len(w.entries)
    w = S.assign(w, "owner", "agent", "pool", "r3")
    assert brief(w.entries[n]) == ("assign", "agent", "pool", "r3")


def test_a_hold_released_by_a_principal_that_does_not_hold_it_is_refused():
    w = space()
    b = [k for k, x in w.bindings.items() if x["principal"] == "bo" and x["role"] == "agent"][0]
    assert code(lambda _w: S.release(_w, "cy", b, as_seat=hold_seat(_w, b)), w) == "not_holder"


def test_a_hold_revoked_by_a_party_without_the_power_is_refused():
    w = space()
    b = [k for k, x in w.bindings.items() if x["principal"] == "bo" and x["role"] == "agent"][0]
    assert code(S.revoke, w, "cy", b, ground="a ground", as_seat=CY) == "no_power"


def test_an_approval_after_its_grant_ended_ends_the_act():
    w = space()
    w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=seat_of(w, "ana"))
    w, g = S.send(w, "bo", BO, CY, "for ana", grant=gr, gate="approval")
    w = S.revoke(w, "ana", gr, as_seat=ANA)
    w = S.witness(w, "owner", None, g)
    assert w.gated[g]["state"] == "ended"


def test_a_grant_revoked_by_another_than_its_grantor_is_refused():
    w = space()
    w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=seat_of(w, "ana"))
    assert code(S.revoke, w, "cy", gr, as_seat=CY) == "no_power"


# ---- three more ----
def test_attend_completes_only_what_the_seat_has_not_taken_on():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.take_on(T.take_task(w, "bo", t, via="agent"), "bo", t)
    w = T.show(D.pull(w, "bo", BO, "u", fetch=[t]), "bo", t)        # fetched and shown in the turn
    w = D.turn_ended(w, "bo", BO, "u")
    assert w.tasks[t]["open"]


def test_a_wake_asked_exactly_one_fold_after_the_doors_ok_is_granted():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, wakeable=True)
    w, t = W.send(D.open_door(w, "runtime", b), "ana", ANA, ("agent", "run"), "one", wake=True)
    w = D.wake_reply(D.react(w), b, t, "ok")
    w = H.tick(w, 900)
    w, t = W.send(w, "ana", ANA, ("agent", "run"), "two", wake=True)
    assert w.receipts[t]["wake"]["decision"] == "granted"


def test_a_places_delay_counts_from_when_the_lapse_fell_due():
    w = space()
    w = S.rule(w, "owner", "role", "edit", eligible="any", lease=5, keepalive=False, delay=10)
    w, bid = H.take(w, "ana", "edit", "/a", as_seat=ANA)
    w = H.courier(H.tick(w, 8))                                       # the lapse fell due at 5, recorded at 8
    assert w.bindings[bid]["ended_at"] == 5
    w = H.tick(w, 7)                                                  # 15: the delay, counted from 5, has ended
    w, _ = H.take(w, "bo", "edit", "/a", as_seat=BO)


# ---- §8.1: a retry under its id is answered before anything that is due is recorded ----
def test_a_retry_is_answered_before_what_is_due_is_recorded():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", id="i1")
    w, u = T.send(w, "ana", ANA, BO, "about it", about=t, deadline=5)
    w = H.tick(w, 10)
    n = len(w.entries)
    w, again = T.send(w, "ana", ANA, BO, "x", id="i1")
    assert again == t and len(w.entries) == n


# ---- §4.5: a refusal by act lands the take first, with its entry ----
def test_a_refusal_by_act_makes_the_takes_entry_then_the_ending():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    n = len(w.entries)
    w = T.refuse_task(w, "bo", t)
    assert [e["act"] for e in w.entries[n:]] == ["take", "refuse"]


# ---- §1.1: a take refused for its seat is counted under its own principal, however it lands
def test_a_take_refused_for_its_seat_is_counted_under_its_own_principal_however_it_lands():
    """A take refused for the seat it is made as is counted under the principal that made it, whether it takes a seat,
    takes a task by an act, or lands by a door's `taken`.

    Scenario: `agent`, `review` and `lock` declared; ana, bo and cy attend their agents' seats, and the runtime
    registers `agent/run` and opens its door; ana sends bo a task and the runtime another, which the courier hands at
    its door, and the runtime then releases its registration. ana takes `lock/x` as `agent/bo`; cy takes bo's task as
    `agent/bo`; and the door replies `taken` (§1.1, §2, §8.1).

    Expected behavior:
    - each is refused `not_holder`;
    - each refusal is counted once, under ana, cy and the runtime in turn.
    """
    w = space("ana", "bo", "cy")
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.door(S.card(w, "runtime", b), "runtime", b)
    w, t = S.send(w, "ana", ANA, BO, "work")
    w, handed = S.send(w, "ana", ANA, ("agent", "run"), "work")
    w = S.release(S.courier(w), "runtime", b, as_seat=("agent", "run"))
    seat = code(S.take, w, "ana", "lock", "x", as_seat=BO)
    task = code(S.take, w, "cy", t, as_seat=BO)
    door = code(S.reply, w, b, handed, "taken")
    assert (seat, task, door) == ("not_holder", "not_holder", "not_holder")
    assert [w.refusals.get(("not_holder", None, p)) for p in ("ana", "cy", "runtime")] == [1, 1, 1]
