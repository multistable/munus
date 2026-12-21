# SPDX-License-Identifier: Apache-2.0
"""Which refusal an act gets when it breaks several checks (§8.1): the id first; then the seat acted as; the lookups;
the act's own shape; its parent and turn (§10), the guard on hops last among them; the guards on messages, repeats,
the rate, the burst and the limit for a pair, in that order; the caps; and the budget (§1.5). An answer naming a set,
made as a seat its author does not attend when the act is made or as none, checks what the set is, and whether its
author attends a member seat it is made as, before the seat acted as; one whose author's registration ends on its way is
refused the same way, with what fell due recorded. Admission stops at the first that refuses. The seat an act is made as
is checked before anything is brought up to date, and a take checks it again first at its decision, where what fell due
on its way may have ended its attending. Each test breaks two checks or more and is refused by the first; where
something falls due on the act's way, it says what the refusal keeps."""
import pytest

from kernel import surface as S
from seats import set_lines, hold_seat, seat_of
from kernel import door as D, holds as H, meters as M, tasks as T
from kernel.entry import brief
from kernel.world import Refused, World
from record.driver import NO_LINES

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def space(**lines):
    """ana, bo and cy attend their agents' seats; bo's and cy's seats each hold the review seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    regs = {}
    for p in ("ana", "bo", "cy"):
        w, regs[p] = H.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", p))
    w = set_lines(w, lines)
    return w, regs


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def under_a_turn(w, budget=None):
    """ana gives bo a task (with a budget, if any), which bo takes and pulls in turn `u`."""
    if budget:
        w, t = M.send_under(w, "ana", ANA, BO, "work", budget)
    else:
        w, t = T.send(w, "ana", ANA, BO, "work")
    return D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "u", fetch=[t]), t


def test_the_id_comes_before_the_seat_acted_as():
    w, regs = space()
    w, t = T.send(w, "ana", ANA, BO, "hello", id="i1")
    w = (lambda _w: S.release(_w, "ana", regs["ana"], as_seat=hold_seat(_w, regs["ana"])))(w)                           # ana no longer attends its seat
    w2, again = T.send(w, "ana", ANA, BO, "hello", id="i1")         # a retry: what was recorded, before anything else
    assert again == t
    assert code(T.send, w, "ana", ANA, BO, "reworded", id="i1") == "id_conflict"


def test_the_seat_acted_as_comes_before_a_lookup_that_missed():
    w, _ = space()
    assert code(T.send, w, "ana", BO, ("agnet", "cy"), "x") == "not_holder"


def test_a_lookup_that_missed_comes_before_the_acts_shape():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, ("agnet", "cy"), "x", copies=2, line={"n": 3}) == "undeclared"


def test_the_acts_shape_comes_before_its_turn():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=2, line={"n": 3}, turn="none-such") == "line_past_copies"


def test_the_turn_comes_before_the_guards_on_messages():
    w, _ = space(burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two", turn="none-such") == "no_such_turn"


def test_hops_come_before_repeats():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    w2 = w
    assert code(T.send, w2, "bo", BO, CY, "onward", turn="u") == "hops"


def test_repeats_come_before_the_rate():
    w, _ = space(rate=(1, 3600))
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    assert code(T.send, w, "ana", ANA, BO, "the same") == "repeat"


def test_the_rate_comes_before_the_burst():
    w, _ = space(rate=(1, 3600), burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two") == "rate"


def test_the_burst_comes_before_the_limit_for_a_pair():
    w, _ = space(burst=(1, 60), pair=(1, 86400))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "burst"


def test_the_limit_for_a_pair_comes_before_the_caps():
    w, _ = space(pair=(1, 86400), unattended_cap=1, gated_cap=0)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "pair"


def test_the_caps_come_before_the_budget():
    w, _ = space()
    w, t = under_a_turn(w, budget={"money": 5})
    w = S.rule(w, "owner", "limit", **{'unattended': 0, 'gated': 0})
    assert code(M.send_under, w, "bo", BO, CY, "too much", {"money": 9}, turn="u") == "cap"


def test_the_parent_held_check_comes_before_hops():
    w, _ = space(hops=1)
    w, t = under_a_turn(w, budget={"money": 5})
    w = T.release_task(w, "bo", t)
    assert code(M.send_under, w, "bo", BO, CY, "onward", {"money": 1}, turn="u") == "not_custodian"


def test_at_one_address_the_cap_of_unattended_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=2, gated_cap=100, share=0.5)
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, t = T.send(w, "ana", ANA, BO, "past both")
    assert w.tasks[t]["gated"] == "cap"


def test_at_one_address_the_cap_of_gated_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=0, gated_cap=2, share=0.5)
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    assert code(T.send, w, "ana", ANA, BO, "past both") == "cap"


def test_a_selections_repeated_seats_come_before_its_size():
    w, _ = space(selection_cap=1)
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice") == "selection_repeats"


def test_copies_against_places_come_before_the_line():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=3, line={"n": 4}) == "more_copies_than_places"


def test_a_selections_repeated_seats_come_before_its_line():
    w, _ = space()
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice", line={"n": 0}) == "selection_repeats"


def test_an_asks_line_comes_before_its_turn():
    w, _ = space()
    assert code(T.ask, w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 3}, turn="none-such") == "line_past_copies"


def test_a_plans_turn_comes_before_repeats():
    w, _ = space()
    w, _ = T.plan_send(w, "ana", ANA, [BO, CY], "the notice")
    assert code(T.plan_send, w, "ana", ANA, [BO, CY], "the notice", turn="none-such") == "no_such_turn"


def test_a_plan_is_refused_by_hops_when_it_is_made():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "onward", turn="u") == "hops"


# ---- a take asks its seat before anything is brought up to date, and before its role and incarnation (§8.1) ----
def test_a_take_is_refused_for_the_seat_it_is_made_as_before_anything_is_due_and_before_its_incarnation():
    """A take made as a seat its principal does not attend is refused `not_holder` before anything is brought up to
    date and before the incarnation it presents is read; made as a seat it attends, it is refused `superseded`.

    Scenario: `agent` declared, and `lock` with a term of 100 seconds; ana registers `agent/ana`, and bo registers
    `agent/bo` and binds `lock/x` as that seat. At once ana and then bo take `lock/x` as `agent/bo`, each presenting the
    incarnation 0, below the binding's generation 1. At 200 seconds, with no courier since, when the binding is past its
    term, ana takes `lock/x` as `agent/bo` again (§3.3, §8.1).

    Expected behavior:
    - ana's take, as a seat she does not attend, is refused `not_holder`;
    - bo's take, as the seat he attends, is refused `superseded`;
    - at 200 seconds ana's take is refused `not_holder`, and its refusal records nothing on its way: the binding past
      its term is not ended by it.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", term=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "lock", "x", as_seat=BO)
    assert code(S.take, w, "ana", "lock", "x", as_seat=BO, presenting=0) == "not_holder"
    assert code(S.take, w, "bo", "lock", "x", as_seat=BO, presenting=0) == "superseded"
    with pytest.raises(Refused) as late:
        S.take(S.tick(w, 200), "ana", "lock", "x", as_seat=BO)
    assert (late.value.code, late.value.world) == ("not_holder", None)


def test_a_take_is_refused_for_the_seat_it_is_made_as_before_its_role():
    """A take of a role that is not declared, made as a seat its principal does not attend, is refused `not_holder`:
    the seat it is made as comes before the lookup of the role it names.

    Scenario: `agent` declared; ana registers `agent/ana`, and bo `agent/bo`. With nothing due, ana takes `lokc/x`, of
    a role that is not declared, as `agent/bo` (§2, §8.1).

    Expected behavior:
    - ana's take is refused `not_holder`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    assert code(S.take, w, "ana", "lokc", "x", as_seat=BO) == "not_holder"


def lapsing():
    """Returns the space at 120 seconds, when cy's registration of `runner/cy` is past its lease and di's is not."""
    w = S.space()
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", places=2, lease=100)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, runner = S.take(w, "cy", "runner", "cy")
    w, _ = S.take(w, "cy", "lock", "y", as_seat=("runner", "cy"))
    w, _ = S.take(S.tick(w, 50), "di", "runner", "cy")
    return S.tick(w, 70), runner


def test_a_take_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_its_role():
    """A take made as a seat whose registration ends on its way is refused `not_holder` once that end is recorded,
    before the role it names is looked up.

    Scenario: `runner` declared, whose seats are its keys, with two places and a lease of 100 seconds, and `lock`; cy
    registers `runner/cy` and binds `lock/y` as that seat, and at 50 seconds di registers `runner/cy` too. At 120
    seconds, with no courier since, when cy's registration is past its lease and di's is not, cy takes `lokc/y`, of a
    role that is not declared, as `runner/cy` (§3.2, §8.1).

    Expected behavior:
    - cy's take is refused `not_holder`, and its refusal keeps the end of cy's registration, `lapsed`.
    """
    w, runner = lapsing()
    with pytest.raises(Refused) as r:
        S.take(w, "cy", "lokc", "y", as_seat=("runner", "cy"))
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def test_a_take_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_its_incarnation():
    """A take made as a seat whose registration ends on its way is refused `not_holder` once that end is recorded,
    before the incarnation it presents is read.

    Scenario: `runner` declared, whose seats are its keys, with two places and a lease of 100 seconds, and `lock`; cy
    registers `runner/cy` and binds `lock/y` as that seat, at generation 1, and at 50 seconds di registers `runner/cy`
    too. At 120 seconds, with no courier since, when cy's registration is past its lease and di's is not, cy takes
    `lock/y` as `runner/cy` presenting the incarnation 0 (§3.2, §3.3, §8.1).

    Expected behavior:
    - cy's take is refused `not_holder`, and its refusal keeps the end of cy's registration, `lapsed`.
    """
    w, runner = lapsing()
    with pytest.raises(Refused) as r:
        S.take(w, "cy", "lock", "y", as_seat=("runner", "cy"), presenting=0)
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def handed(**send):
    """Returns the space at 120 s, bo's registration of `runner/bo` past its lease and di's not, it and ana's task."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", places=2, lease=100)
    w, _ = S.take(w, "ana", "agent", "ana")
    w, runner = S.take(w, "bo", "runner", "bo")
    w, t = S.send(w, "ana", ANA, ("runner", "bo"), "work", **send)
    w, _ = S.take(S.tick(w, 50), "di", "runner", "bo")
    return S.tick(w, 70), runner, t


def test_a_take_of_a_task_whose_registration_ends_on_its_way_is_refused_for_its_seat_before_the_tasks_close():
    """A take of a task made as a seat whose registration ends on its way is refused `not_holder` once that end is
    recorded, before the task's own checks: its close, past its deadline, among them.

    Scenario: `agent` declared, and `runner`, whose seats are its keys, with two places and a lease of 100 seconds; ana
    registers `agent/ana` and bo `runner/bo`, and ana sends bo a task due in 50 seconds; at 50 seconds di registers
    `runner/bo` too. At 120 seconds, with no courier since, when the task is past its deadline and bo's registration
    past its lease, bo takes the task as `runner/bo` (§4.4, §8.1).

    Expected behavior:
    - bo's take is refused `not_holder`, and its refusal keeps the end of bo's registration, `lapsed`, its own fact,
      and not the task's end, which is what it acts on (§8.1, "Whose before what").
    """
    w, runner, t = handed(deadline=50)
    with pytest.raises(Refused) as r:
        S.take(w, "bo", t, as_seat=("runner", "bo"))
    kept = (S.read(r.value.world, {"hold": runner})["ended"], S.read(r.value.world, {"task": t})["ending"])
    assert (r.value.code, kept) == ("not_holder", ("lapsed", None))


def test_an_answer_that_would_land_its_take_is_refused_for_its_seat_where_its_registration_ends_on_its_way():
    """An answer of a task that nobody holds, which would land its take, made as a seat whose registration ends on its
    way, is refused `not_holder` once that end is recorded, before the take it would land.

    Scenario: `agent` declared, and `runner`, whose seats are its keys, with two places and a lease of 100 seconds; ana
    registers `agent/ana` and bo `runner/bo`, and ana sends bo a task; at 50 seconds di registers `runner/bo` too. At
    120 seconds, with no courier since, when bo's registration is past its lease, bo answers the task as `runner/bo`
    (§8.1; §8.4, rule 3).

    Expected behavior:
    - bo's answer is refused `not_holder`, and its refusal keeps the end of bo's registration, `lapsed`.
    """
    w, runner, t = handed()
    with pytest.raises(Refused) as r:
        S.answer(w, "bo", t, as_seat=("runner", "bo"))
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def test_a_completion_report_that_would_land_its_take_is_refused_for_its_seat_where_its_registration_ends_on_its_way():
    """A completion report on a task that nobody holds, which would land its take, made as a seat whose registration
    ends on its way, is refused `not_holder` once that end is recorded, before the take it would land.

    Scenario: `agent` declared, and `runner`, whose seats are its keys, with two places and a lease of 100 seconds; ana
    registers `agent/ana` and bo `runner/bo`, and ana sends bo a task; at 50 seconds di registers `runner/bo` too. At
    120 seconds, with no courier since, when bo's registration is past its lease, bo reports the task complete as
    `runner/bo` (§4.5, §8.1; §8.4, rule 3).

    Expected behavior:
    - bo's report is refused `not_holder`, and its refusal keeps the end of bo's registration, `lapsed`.
    """
    w, runner, t = handed()
    with pytest.raises(Refused) as r:
        S.report(w, "bo", t, completion=True, as_seat=("runner", "bo"))
    assert (r.value.code, S.read(r.value.world, {"hold": runner})["ended"]) == ("not_holder", "lapsed")


def test_the_seat_acted_as_comes_before_anything_falls_due():
    """An act made as a seat its author does not attend is refused before anything is brought up to date, so it
    records nothing that was due on what it names.

    Scenario: under no line of §6.7, `agent` declared with two places, and `lock` with a term of 100; p1 and p2 attend
    `agent/k1`; p1 binds `lock/x` as that seat and then releases its registration; at 200, past the binding's term, p1
    sends as `agent/k1` in the binding's capacity, and, on the same space, sends with a budget in that capacity (§8.1,
    steps 3 and 4, and "Which refusal": the seat the act is made as comes first).

    Expected behavior:
    - each send is refused `not_holder`;
    - the space each refusal leaves holds no entry more than the space it was given: the binding's end was not
      recorded.
    """
    k1 = ("agent", "k1")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w = S.rule(w, "owner", "role", "lock", eligible="any", term=100)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, _ = S.take(w, "p2", "agent", "k1")
    w, b = S.take(w, "p1", "lock", "x", as_seat=k1)
    w = S.tick(S.release(w, "p1", registration, as_seat=k1), 200)
    left = []
    for content, budget in (("a", None), ("b", {"money": 1})):
        with pytest.raises(Refused) as r:
            S.send(w, "p1", k1, ("agent", "k2"), content, capacity=b, budget=budget)
        left.append((r.value.code, (r.value.world or w).entries == w.entries))
    assert left == [("not_holder", True), ("not_holder", True)]


def test_the_seat_acted_as_comes_before_an_asks_close_falls_due():
    """An answer of an ask made as a member seat its author does not attend is refused before the ask's close is
    recorded.

    Scenario: under no line of §6.7, `agent` declared with two places; p1 and p2 attend `agent/k1` and p3 attends
    `agent/k3`; p3 asks itself, expecting `agent/k1` and `agent/k3` under `all`, its deadline at 100; p1 releases its
    registration; at 200, before any pass of the courier, p1 answers the ask as `agent/k1` (§8.1, steps 3 and 4; §4.7:
    an answer naming a set checks the seat it is made as first, as every act does).

    Expected behavior:
    - the answer is refused `not_holder`;
    - the space it leaves holds no entry more than the space it was given: the ask's close was not recorded.
    """
    k1, k3 = ("agent", "k1"), ("agent", "k3")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, registration = S.take(w, "p1", "agent", "k1")
    for p, point in (("p2", "k1"), ("p3", "k3")):
        w, _ = S.take(w, p, "agent", point)
    w, s = S.ask(w, "p3", k3, k3, "agree?", expected=[k1, k3], line={"n": "all"}, deadline=100)
    w = S.tick(S.release(w, "p1", registration, as_seat=k1), 200)
    with pytest.raises(Refused) as r:
        S.answer(w, "p1", s, as_seat=k1)
    assert r.value.code == "not_holder"
    assert (r.value.world or w).entries == w.entries


def test_the_seat_an_apply_is_made_as_comes_before_the_plan_it_names():
    """An apply made as a seat its author does not attend is refused for the seat, before the plan it names is looked
    up: whether it names a digest its author never planned or another's plan.

    Scenario: ana, bo and cy attend their agents' seats; ana plans `x` to `agent/cy` as `agent/ana`; ana applies the
    digest `sha:none`, which she never planned, as `agent/bo`; bo applies ana's plan as `agent/ana` (§5; §8.1, "Which
    refusal": the seat an act is made as, and then any lookup the act needs).

    Expected behavior:
    - both applies are refused `not_holder`, neither `plan_digest`.
    """
    w, _ = space()
    w, plan = S.send(w, "ana", ANA, [CY], "x", plan=True)
    assert (code(S.apply, w, "ana", BO, "sha:none"), code(S.apply, w, "bo", ANA, plan["plan"])) == ("not_holder",) * 2


def test_an_apply_that_names_no_seat_is_refused_for_the_seat_before_the_plan_it_names():
    """An apply that names no seat is refused for the seat, before the plan it names is looked up, whoever makes it:
    a plan is made as a seat, and applied as that seat.

    Scenario: ana, bo and cy attend their agents' seats; ana plans `x` to `agent/cy` as `agent/ana`; ana applies her
    plan naming no seat; the scope's owner applies it naming no seat (§5; §8.1, "Which refusal").

    Expected behavior:
    - both applies are refused `not_holder`.
    """
    w, _ = space()
    w, plan = S.send(w, "ana", ANA, [CY], "x", plan=True)
    assert (code(S.apply, w, "ana", None, plan["plan"]), code(S.apply, w, "owner", None, plan["plan"])) == (
        "not_holder",) * 2


def test_the_seat_acted_as_comes_before_a_plans_expiry_falls_due():
    """An apply of a plan made as a seat its author no longer attends is refused before the plan's expiry is recorded.

    Scenario: `agent` declared with two places; p1 and p2 attend `agent/k1`; p1 plans a send as `agent/k1`, its wait
    expiring at 50, and then releases its registration; at 100, before any pass of the courier, p1 applies the plan as
    `agent/k1` (§5, a plan's pass is its author's `apply`; §8.1, steps 3 and 4).

    Expected behavior:
    - the apply is refused `not_holder`;
    - the space it leaves holds no entry more than the space it was given: the plan's expiry was not recorded.
    """
    k1 = ("agent", "k1")
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, registration = S.take(w, "p1", "agent", "k1")
    w, _ = S.take(w, "p2", "agent", "k1")
    w, plan = S.send(w, "p1", k1, [("agent", "k2")], "planned", plan=True, expires=50)
    w = S.tick(S.release(w, "p1", registration, as_seat=k1), 100)
    with pytest.raises(Refused) as r:
        S.apply(w, "p1", k1, plan["plan"])
    assert r.value.code == "not_holder"
    assert (r.value.world or w).entries == w.entries


def test_an_apply_of_a_digest_its_author_never_planned_records_first_what_fell_due_on_its_own_chain():
    """An apply of a digest its author never planned is refused `plan_digest` once what fell due on its author's own
    chain is recorded: of the two registrations that cover the seat it is made as, one has ended, and the other still
    holds the seat.

    Scenario: `agent` declared, matched by prefix, with two places and a lease of 30; p1 registers the region `agent/p1`
    and, 20 seconds later, its key `agent/p1/k`; at 40, with no heartbeat, past the region's lease and within the key's,
    p1 applies the digest `sha:none`, which it never planned, as `agent/p1/k` (§3.2; §8.1, step 4, and "Which refusal":
    the seat an act is made as, what fell due on its author's chain, and then any lookup the act needs).

    Expected behavior:
    - the apply is refused `plan_digest`;
    - the space it leaves records the region's end, `lapsed`, and nothing else.
    """
    key = ("agent", "p1/k")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", match="prefix", places=2, lease=30)
    w, region = S.take(w, "p1", "agent", "p1")
    w, _ = S.take(S.tick(w, 20), "p1", "agent", "p1/k")
    w = S.tick(w, 20)
    with pytest.raises(Refused) as r:
        S.apply(w, "p1", key, "sha:none")
    assert (r.value.code, [brief(e) for e in (r.value.world or w).entries[len(w.entries):]]) == (
        "plan_digest", [("end", region, "lapsed")])


def test_the_seat_acted_as_comes_before_an_overrides_reason():
    """An override made as a seat its author does not attend is refused `not_holder`, before its missing reason.

    Scenario: `agent` and `judge` declared, and a judged kind `safe` with two planted cases; p1 attends `agent/k1`; p2,
    who attends no seat, records an override of `safe` as `agent/k1` with an empty reason (§6.4; §8.1, "Which refusal":
    the seat the act is made as, then the rest).

    Expected behavior:
    - the override is refused `not_holder`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w, _ = S.take(w, "p1", "agent", "k1")
    with pytest.raises(Refused) as r:
        S.witness(w, "p2", ("agent", "k1"), kind="safe", digest="d1", settles=True, reason="")
    assert r.value.code == "not_holder"


def test_a_retry_of_a_send_with_a_budget_or_under_a_judged_clause_comes_before_the_seat_acted_as():
    """A retry under its id of a send with a budget, or of a send that a judged clause covers, is answered with what was
    recorded, though its author no longer attends the seat it sent as.

    Scenario: ana, bo and cy attend their agents' seats; ana sends bo a task with a budget of 5 under the id `b1`, and
    then releases her registration and sends it again under `b1`. Beside it, a judged kind and a judged clause over
    sends are declared, ana sends bo a task under the id `j1`, which the clause covers, and then releases her
    registration and sends it again under `j1` (§8.1, step 2: the id is looked up before the seat).

    Expected behavior:
    - each retry is answered with the task its first send opened.
    """
    w, regs = space()
    w, budgeted = S.send(w, "ana", ANA, BO, "work", budget={"money": 5}, id="b1")
    left = S.release(w, "ana", regs["ana"], as_seat=ANA)
    again = S.send(left, "ana", ANA, BO, "work", budget={"money": 5}, id="b1")[1]
    w, regs = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w, judged = S.send(w, "ana", ANA, BO, "work", id="j1")
    left = S.release(w, "ana", regs["ana"], as_seat=ANA)
    assert (again, S.send(left, "ana", ANA, BO, "work", id="j1")[1]) == (budgeted, judged)



def test_a_retry_of_a_send_with_a_budget_or_under_a_judged_clause_records_nothing_of_what_is_due():
    """A retry under its id of a send with a budget, or of a send that a judged clause covers, is a read, as a plain
    send's retry is: it records nothing, what has fallen due on its author's own chain included.

    Scenario: `agent` is declared with a term of 5 seconds, and ana, bo and cy take their agents' seats; ana sends bo a
    task with a budget of 5 under the id `b1`. Beside it, the same space with a judged kind and a judged clause over
    sends, where ana sends bo a task under the id `j1`, which the clause covers. In each, the clock passes 10 seconds,
    so ana's registration has come to its term with no act to record its end, and ana sends again under the same id
    (§8.1, step 2; §9, clause 3).

    Expected behavior:
    - each retry is answered with the task its first send opened;
    - each records no entry: the end of ana's registration is left for the courier or her next act.
    """
    def termed():
        w = World()
        w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", term=5)
        for p in ("ana", "bo", "cy"):
            w, _ = H.take(w, p, "agent", p)
        return w

    w = termed()
    w, budgeted = S.send(w, "ana", ANA, BO, "work", budget={"money": 5}, id="b1")
    w = H.tick(w, 10)
    before = len(w.entries)
    w, again = S.send(w, "ana", ANA, BO, "work", budget={"money": 5}, id="b1")
    budget_case = (again, len(w.entries) - before)
    w = termed()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w, judged = S.send(w, "ana", ANA, BO, "work", id="j1")
    w = H.tick(w, 10)
    before = len(w.entries)
    w, again = S.send(w, "ana", ANA, BO, "work", id="j1")
    assert (budget_case, (again, len(w.entries) - before)) == ((budgeted, 0), (judged, 0))

# ---- an answer naming a set, as a seat not attended or one that lapses on its way, is refused for the seat (§8.1) ----
def test_an_answer_naming_a_set_as_a_seat_its_author_does_not_attend_or_as_none_is_refused_not_holder():
    """An answer naming a set checks the seat it is made as first, as every act does, and tells nothing of the set:
    made as a seat its author does not attend, or as no seat, it is refused `not_holder`.

    Scenario: ana, bo and cy attend their agents' seats, and bo's holds `review/space`, of two places. ana sends two
    copies to `review/space` under the line `one`, which opens a set of copies, and asks `agent/bo`, expecting
    `agent/bo` and `agent/cy`. cy answers the set of copies as `agent/bo`, a seat cy does not attend; answers the ask
    as `agent/zed`, a seat cy does not attend and no member of its expected set; and answers the ask stating no seat
    (§4.7; §8.1, steps 3 and "Whose before what").

    Expected behavior:
    - the answer of the set of copies is refused `not_holder`;
    - the answer of the ask as `agent/zed` is refused `not_holder`;
    - the answer of the ask that states no seat is refused `not_holder`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO, CY], line={"n": "all"})
    assert code(S.answer, w, "cy", copies, as_seat=BO) == "not_holder"
    assert code(S.answer, w, "cy", asked, as_seat=("agent", "zed")) == "not_holder"
    assert code(S.answer, w, "cy", asked) == "not_holder"


def test_an_answer_naming_a_set_as_a_seat_whose_registration_ends_on_its_way_is_refused_not_holder_with_that_end():
    """An answer naming a set, made as a seat whose registration ends on its way, is refused `not_holder`, whatever
    the set, with that end recorded.

    Scenario: `runner` declared, whose seats are its keys, with a lease of 100 seconds that work or a heartbeat breaks;
    ana and bo attend their agents' seats, bo's holds `review/space`, of two places, and cy registers `runner/cy`. ana
    sends two copies to `review/space` under the line `one`, and asks `agent/bo`, expecting `agent/bo` alone. At 200
    seconds, with no courier since, cy answers the set of copies as `runner/cy`, and the ask as `runner/cy`, no member
    of its expected set (§4.7, §8.1).

    Expected behavior:
    - the answer of the set of copies is refused `not_holder`;
    - the space that refusal leaves holds cy's registration ended `lapsed` at 100 seconds;
    - the answer of the ask is refused `not_holder`;
    - the space that refusal leaves holds the same end.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", lease=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, runner = S.take(w, "cy", "runner", "cy")
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO], line={"n": "all"})
    w = S.tick(w, 200)
    lapsed = dict(seat=("runner", "cy"), holder="cy", live=False, ended="lapsed", ended_at=100, generation=1, units=1)
    with pytest.raises(Refused) as of_copies:
        S.answer(w, "cy", copies, as_seat=("runner", "cy"))
    assert of_copies.value.code == "not_holder"
    assert S.read(of_copies.value.world, {"hold": runner}) == lapsed
    with pytest.raises(Refused) as of_ask:
        S.answer(w, "cy", asked, as_seat=("runner", "cy"))
    assert of_ask.value.code == "not_holder"
    assert S.read(of_ask.value.world, {"hold": runner}) == lapsed


def test_a_selections_capacity_comes_before_what_it_is_about_then_its_seats_then_its_copies():
    """A send to a selection that breaks two neighbouring checks of what it states is refused by the first: its
    capacity, what it is about, its repeated seats, its size against the line on selections, then its copies.

    Scenario: ana, bo and cy attend their agents' seats, under the owner's line of one seat on a selection, and ana
    sends bo a task; then ana sends to `agent/bo` and `agent/cy` in a capacity it does not hold and about that task; to
    `agent/bo` twice about that task; to `agent/bo` twice stating two copies; and to `agent/bo` and `agent/cy` stating
    two copies (§6.7: `selections`, how many seats one selection may name; §8.1, "Which refusal": the lookups, a
    capacity among them, before the act's shape; for a selection, what it is about, its repeated seats, its size, then
    any copies other than one that it states).

    Expected behavior:
    - the four are refused `capacity_ended`, `about_on_a_selection`, `selection_repeats` and `selection_cap`.
    """
    w, _ = space(selections=1)
    w, t = S.send(w, "ana", ANA, BO, "a task")
    assert [code(S.send, w, "ana", ANA, to, "x", **stated) for to, stated in (
        ([BO, CY], {"capacity": "b99", "about": t}), ([BO, BO], {"about": t}), ([BO, BO], {"copies": 2}),
        ([BO, CY], {"copies": 2}))] == ["capacity_ended", "about_on_a_selection", "selection_repeats", "selection_cap"]


def test_a_joined_messages_copies_come_before_a_sends_own_and_no_copies_before_its_line():
    """A message that joins a task and states no copies is refused for joining with copies, and a send of no copies
    under a line for its copies, before its line.

    Scenario: ana, bo and cy attend their agents' seats, and ana sends bo a task; then ana sends bo a message about
    that task stating no copies; and ana sends the review seat no copies under the line `k_of_n(3)` (§8.1, "Which
    refusal": a joined message, which opens no task, checks the copies or the line it states after its lookups; a send
    to one seat checks its copies, then its line).

    Expected behavior:
    - the two are refused `joined_takes_no_copies` and `no_copies`.
    """
    w, _ = space()
    w, t = S.send(w, "ana", ANA, BO, "a task")
    assert [code(S.send, w, "ana", ANA, BO, "x", about=t, copies=0),
            code(S.send, w, "ana", ANA, SEAT, "x", copies=0, line={"n": 3})] == ["joined_takes_no_copies", "no_copies"]


def test_an_addition_is_refused_for_what_it_names_before_whose_it_is():
    """An addition to a set of copies by another principal than its sender is refused for the set, before its author.

    Scenario: ana, bo and cy attend their agents' seats, and bo's and cy's seats hold the review seat; ana sends two
    copies there under the line `all`; cy adds `agent/bo` to their set by an `ask` naming it (§8.1, "Which refusal":
    after the seat, the lookups, what the act names among them, then the rest of step 5; the table of the checks of an
    addition to an ask).

    Expected behavior:
    - the addition is refused `not_an_ask`, not `not_owed`.
    """
    w, _ = space()
    w, s = S.send(w, "ana", ANA, SEAT, "two looks", copies=2, line={"n": "all"})
    assert code(S.ask, w, "cy", CY, add_to=s, members=[BO]) == "not_an_ask"


def test_an_addition_looks_up_what_it_names_and_each_member_before_whose_ask_it_is_and_before_its_close():
    """An addition is refused for a lookup that missed, the id it names or a member it adds, before it is refused for
    whose ask it is or for the ask's close.

    Scenario: ana, bo and cy attend their agents' seats; ana asks bo, expecting bo and cy under `all`. cy, who did not
    ask, adds `agent/bo` to `s99`, an id that names nothing. Then `di`, a principal's name and no seat, and `agnet/di`,
    a seat of a role not declared, are each added to ana's ask three times: by ana; by cy; and by ana again, once ana
    has canceled the ask (§4.7: what is added to an ask is a seat; §6.6; §8.1, "Which refusal": after the seat, any
    lookup the act needs, an address or a name among them, then the rest of step 5; the table of the checks of an
    addition to an ask).

    Expected behavior:
    - cy's addition to `s99` is refused `no_such_fact`, not `not_owed`;
    - ana's two additions to its open ask are refused `undeclared`: `di` by its name, with no nearest name, and
      `agnet/di` by its role, with the nearest name `agent`;
    - cy's two are refused the same way, not `not_owed`;
    - ana's two to the ask it has canceled are refused the same way, not `closed`;
    - the canceled ask still expects bo and cy.
    """
    def missed(world, principal, seat):
        met = []
        for member in ("di", ("agnet", "di")):
            with pytest.raises(Refused) as r:
                S.ask(world, principal, seat, add_to=s, members=[member])
            met.append((r.value.code, r.value.details["name"], r.value.details["candidates"]))
        return met
    w, _ = space()
    w, s = S.ask(w, "ana", ANA, BO, "agree?", expected=[BO, CY], line={"n": "all"})
    assert code(S.ask, w, "cy", CY, add_to="s99", members=[BO]) == "no_such_fact"
    lookups = [("undeclared", "di", []), ("undeclared", "agnet", ["agent"])]
    assert missed(w, "ana", ANA) == lookups
    assert missed(w, "cy", CY) == lookups
    closed = S.cancel(w, "ana", s, as_seat=ANA)
    assert missed(closed, "ana", ANA) == lookups
    assert S.read(closed, {"set": s})["expected"] == [BO, CY]


def test_a_plans_capacity_comes_after_its_seat_and_before_its_turn():
    """A plan of a send to a selection that breaks two neighbouring checks made when it is made is refused by the first:
    the seat it is made as, its capacity, then its turn.

    Scenario: ana, bo and cy attend their agents' seats; ana plans a send to the selection of `agent/cy` in the
    capacity `b99`, an id that names nothing: once as `agent/bo`, a seat ana does not attend; and once as its own seat,
    naming a turn it has not pulled (§8.1, "Which refusal": a plan of a send is refused at its first refusal among the
    checks made when it is made: its seat, its capacity, its parent and turn).

    Expected behavior:
    - the plan made as `agent/bo` is refused `not_holder`, not `capacity_ended`;
    - the plan made as `agent/ana` is refused `capacity_ended`, not `no_such_turn`.
    """
    w, _ = space()
    assert [code(S.send, w, "ana", seat, [CY], "planned", plan=True, capacity="b99", **more)
            for seat, more in ((BO, {}), (ANA, {"turn": "none-such"}))] == ["not_holder", "capacity_ended"]


@pytest.mark.parametrize("state", ["its own chain current", "its own lease run out", "the act's expiry come"])
def test_an_approval_of_an_id_that_names_nothing_leaves_what_an_approval_of_a_hidden_act_leaves(state):
    """An approval of an id that names nothing is answered as an approval of a gated act its author may not see: the
    same refusal, with the same details, recording the same entries, which are its own facts alone; and a witness of
    an act whose expiry came is refused `closed`.

    Scenario: `agent` holds with a lease of 100 where a lease runs out, and else none; ana, bo and cy attend their
    agents' seats. Bo sends `agent/cy` a message gated on cy's approval, expiring at 300. Ana, no witness, approves it
    and approves `g99`, which names nothing: with her own chain current; at 500, her lease run out unrecorded and bo's
    and cy's renewed; and at 500 with no lease, the act's expiry come and unrecorded. Cy approves it then too (§5:
    until it passes, only its author and its witnesses can see a gated act; §8.1, "Whose before what": a refused act
    records what fell due on its author's own facts alone).

    Expected behavior:
    - ana's two approvals are refused alike: `no_power` recording nothing, with her chain current or the act's expiry
      come; `not_holder` recording her lapse alone, with her lease run out;
    - with the act's expiry come, cy is refused `closed`.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any",
               **({"lease": 100, "keepalive": True} if state == "its own lease run out" else {}))
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w, gid = S.send(w, "bo", BO, CY, "needs cy", gate=("approval", {"cy"}), expires=300)
    if state != "its own chain current":
        w = H.tick(w, 500)
    if state == "its own lease run out":
        for p in ("bo", "cy"):
            w = H.heartbeat(w, p, next(b for b, x in w.bindings.items() if x["holder"] == p))

    def told(principal, seat, ref):
        with pytest.raises(Refused) as r:
            S.witness(w, principal, seat, ref)
        kept = r.value.world if r.value.world is not None else w
        return r.value.code, sorted(r.value.details.items()), [(e["act"], e["declared"]) for e in kept.entries[len(w.entries):]]
    hidden, unknown = told("ana", ANA, gid), told("ana", ANA, "g99")
    assert hidden == unknown
    assert hidden[0] == ("not_holder" if state == "its own lease run out" else "no_power")
    assert hidden[2] == ([("end", ["lapsed"])] if state == "its own lease run out" else [])
    if state == "the act's expiry come":
        assert told("cy", CY, gid)[0] == "closed"
