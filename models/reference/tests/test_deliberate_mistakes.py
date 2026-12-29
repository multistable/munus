# SPDX-License-Identifier: Apache-2.0
"""Deliberate mistakes, kept as standing tests: a checker that cannot fail proves nothing.

Each case puts one mistake into the model (a monkeypatch, undone after the test), runs a short scenario, and asserts
that the property of §11 or the rule it breaks is caught: by `props.check` or `meters.check` where the property is
checked on a state, and otherwise by the rule's own outcome. Where a rule is already a switch of `world.SWITCHES`, its
switched-off form is the deliberate mistake, and the switch tests hold it (`test_switches.py`, `test_rebuild.py`); the
cases here cover what no switch does."""
import pytest

from kernel import surface as S
from seats import attended, hold_seat, seat_of
from kernel import door as D, guards as G, holds as H, meters as M, names as N, props, rules as R, tasks as T, wakes as W
from kernel.props import check
from kernel.world import OWNER, Refused, World

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
ANA, RUN, SEAT = ("agent", "ana"), ("agent", "run"), ("review", "space")


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def team(n=3):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=n)
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
        w, _ = H.take(w, "p%d" % i, "review", "space", as_seat=("agent", "k%d" % i))
    w, _ = H.take(w, "asker", "agent", "asker")
    return w


def door(push=False, **card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, **card)
    return D.open_door(w, "runtime", b, push=push), b


def found(w, prefix):
    return any(b.startswith(prefix) for b in check(w))


def refused(fn, *a, **kw):
    try:
        fn(*a, **kw)
    except Refused as r:
        return r.code
    return None


# ---- the properties that a state shows (§11) ----
def p1_places(mp):
    mp.setattr(H, "depth", lambda w, name, region, units, skip=None: (0, []))
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", places=1)
    w, _ = H.take(w, "p1", "edit", "x", as_seat=K1)
    if refused(H.take, w, "p2", "edit", "x", as_seat=K2) == "full":
        return False                                                  # the rule refused the second take: nothing to catch
    w, _ = H.take(w, "p2", "edit", "x", as_seat=K2)
    return found(w, "P1 capacity")


def p1_one_copy_at_a_seat(mp):
    mp.setattr(T, "_one_copy_each", lambda w, t, principal: None)
    w = team()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "two", copies=2, line={"n": 2}, deadline=100)
    first, second = w.sets[s]["copies"]
    w = T.take_task(w, "p1", first, via="agent")
    if refused(T.take_task, w, "p1", second, via="agent") == "one_copy_each":
        return False                                                  # the rule refused the second copy
    w = T.take_task(w, "p1", second, via="agent")
    return found(w, "P1 capacity")


def p1_the_cap_of_unattended_tasks(mp):
    mp.setattr(G, "place", lambda w, unit, addresses, *more: ([None] * len(addresses), None, None))
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'unattended': 1})
    w, _ = T.send(w, "p1", K1, K2, "one")
    w, _ = T.send(w, "p3", K3, K2, "two")
    return found(w, "P1 line")


def p2_an_ending_that_leaves_the_task_open(mp):
    real = T._end
    mp.setattr(T, "_end", lambda w, t, *a, **kw: (real(w, t, *a, **kw), t.__setitem__("open", True)))
    w = fleet()
    w, t = T.send(w, "p1", K1, K2, "status?")
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(T.take_task(w, "p2", t))
    return found(w, "P2 nothing lost")


def p4_an_ending_recorded_twice(mp):
    real = T._end

    def twice(w, t, *a, **kw):
        real(w, t, *a, **kw)
        w.outside["endings"].append((w.G, t["id"]))
    mp.setattr(T, "_end", twice)
    w = fleet()
    w, t = T.send(w, "p1", K1, K2, "status?")
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(T.take_task(w, "p2", t))
    return found(w, "P4 endings")


def p6_a_set_closed_twice(mp):
    real = T._close_set
    mp.setattr(T, "_close_set", lambda w, s, *a, **kw: (real(w, s, *a, **kw), real(w, s, *a, **kw)))
    w = team()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "one of two", copies=2, line={"n": 1}, deadline=100)
    t = w.sets[s]["copies"][0]
    w = T.complete(T.take_on(T.take_task(w, "p1", t, via="agent"), "p1", t), "p1", t)
    return found(w, "P6 closing")


def p7_a_retry_that_opens_a_second_task(mp):
    real = T._open

    def forget(w, v, *a, **kw):
        out = real(w, v, *a, **kw)
        w.ids.pop((v["principal"], v["as_seat"], v["id"]), None)
        return out
    mp.setattr(T, "_open", forget)
    w = fleet()
    w, _ = T.send(w, "p1", K1, K2, "status?", id="i1")
    w, _ = T.send(H.tick(w, 86401), "p1", K1, K2, "status?", id="i1")
    return found(w, "P7 identity")


def p10_a_token_of_one_place_with_no_order(mp):
    real = H.token
    mp.setattr(H, "token", lambda w, b, principal=None: (w.G, 0) if b["role"] == "edit" else real(w, b, principal))
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=1, lease=5)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.tick(w, 10)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, _ = H.effect(w, "p2", c2, "repo")
    w, _ = H.effect(w, "p1", c1, "repo")
    return found(w, "P10 fencing")


def p19_an_overrun_never_recorded(mp):
    mp.setattr(M, "settle", lambda w: None)
    w = fleet()
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"p2"})
    w, parent = M.send_under(w, "p1", K1, K2, "a task", budget={"tokens": 10})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w, _ = M.send_under(w, "p2", K2, K3, "a part", budget={"tokens": 6}, parent=parent, turn="work")
    w = S.witness(w, "p2", seat_of(w, "p2", parent), parent, meter="tokens", amount=5)
    return any(b.startswith("P19") for b in M.check(w))


def l1_a_copys_ending_served_to_nobody(mp):
    real = T._serve_ending
    mp.setattr(T, "_serve_ending", lambda w, t: None if t["parent"] else real(w, t))
    w = team()
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "one of two", copies=2, line={"n": 1}, deadline=100)
    t = w.sets[s]["copies"][0]
    w = T.complete(T.take_on(T.take_task(w, "p1", t, via="agent"), "p1", t), "p1", t)
    return found(w, "L1 served")


# ---- the rules that version 5 of the specification corrected (§3.3, §4.4 to §4.7, §5, §6.7, §8.4) ----
def p5_a_gated_act_that_passes_twice(mp):
    real = R.approve

    def again(w, principal, gid, *a, **kw):
        w = real(w, principal, gid, *a, **kw)
        w.gated[gid]["state"] = "waiting"
        return w
    mp.setattr(R, "approve", again)
    w = fleet()
    w, g = T.send(w, "p1", K1, K2, "needs approval", gate="approval")
    w = S.witness(w, "owner", None, g)
    first = [t for t in w.tasks][-1]
    w = T.take_on(T.take_task(w, "p2", first, via="agent"), "p2", first)   # attended: the repeats guard lets a second pass by
    if w.gated[g]["state"] == "waiting":                       # only the deliberate mistake leaves it waiting again
        w = S.witness(w, "owner", None, g)
    return found(w, "P5 waiting")


def a_chain_of_many_places_that_shows_a_token(mp):
    mp.setattr(H, "_of_one_place", lambda w, b: True)
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", match="prefix", places=2)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w, c2 = H.take(w, "p2", "edit", "/a", as_seat=K2)
    w, _ = H.effect(w, "p2", c2, "repo")
    w, ok1 = H.effect(w, "p1", c1, "repo")
    return not ok1                                                    # a live co-holder fenced


def an_open_turn_counted_as_unfinished(mp):
    real = D._turn_state
    mp.setattr(D, "_turn_state", lambda w, t, r: "unfinished" if real(w, t, r) == "open" else real(w, t, r))
    w, b = door()
    w, t = T.send(w, "ana", ANA, RUN, "long work", deadline=10 ** 7)
    w = D.reply(D.react(w), b, t, "taken")
    for n in ("A", "B", "C", "D"):
        w = D.pull(w, "runtime", RUN, n, fetch=[t])
    return bool(w.tasks[t].get("aside"))


def a_cost_counted_only_against_its_own_task(mp):
    mp.setattr(M, "home", lambda w, tid, meter: tid)
    w = fleet()
    w, t = M.send_under(w, "p1", K1, K2, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "p2", t, via="agent"), "p2", K2, "work", fetch=[t])
    w, c = T.send(w, "p2", K2, K3, "a part, with no budget", turn="work")
    w = (lambda _w: S.witness(_w, "p3", seat_of(_w, "p3", c), c, meter="money", amount=1000))(T.take_task(w, "p3", c, via="agent"))
    return M.left(w, t, "money") == 10                                # the cost never reached the budget above


def a_budget_drawn_from_outside_the_task_chain(mp):
    real = M.source
    mp.setattr(M, "source", lambda w, start, meter: real(w, start, meter) or ("seat", "anywhere"))
    w = fleet()
    return refused(M.send_under, w, "p1", K1, K2, "no budget above it", {"money": 10}) is not None   # bounded by no task


def a_task_ended_when_no_door_remains(mp):
    real = D.react

    def end_it(w):
        w = real(w)
        for tid, t in w.tasks.items():
            if t["open"] and t.get("noes") and not D.doors_at(w, t["to"]):
                t["open"], t["ending"], t["by"], t["closes"] = False, "refused", "declined", t["closes"] + 1
        return w
    mp.setattr(D, "react", end_it)
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=3)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    w = D.open_door(D.open_door(w, "r1", b1), "r2", b2)
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.react(w), b1, t, "refused")
    w = D.react(H.tick((lambda _w: S.release(_w, "r2", b2, as_seat=hold_seat(_w, b2)))((lambda _w: S.release(_w, "r1", b1, as_seat=hold_seat(_w, b1)))(w)), 1))
    return not w.tasks[t]["open"]


def a_gated_sends_budget_lost_at_the_pass(mp):
    real = T._open

    def drop(w, v, *a, **kw):
        if v.get("id_"):
            M._m(w)["budgets"].pop(v["id_"], None)
        return real(w, v, *a, **kw)
    mp.setattr(T, "_open", drop)
    mp.setattr(R, "_open", drop)
    w = fleet()
    w, t = M.send_under(w, "p1", K1, K2, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "p2", t, via="agent"), "p2", K2, "work", fetch=[t])
    w, g = M.send_under(w, "p2", K2, K3, "gated", {"money": 4}, turn="work", gate="approval")
    w = S.witness(w, "owner", None, g)
    c = max(w.tasks, key=lambda x: int(x[1:]))
    return c not in M._m(w)["budgets"]


def a_gated_send_forgotten_under_its_id(mp):
    real = T.commit_send

    def forget(w, v):
        ref = real(w, v)
        if v.get("gate"):
            w.ids.pop((v["principal"], v["as_seat"], v["id"]), None)
        return ref
    mp.setattr(T, "commit_send", forget)
    w = fleet()
    w, g = T.send(w, "p1", K1, K2, "needs approval", gate="approval", id="i1")
    if refused(T.send, w, "p1", K1, K2, "needs approval", gate="approval", id="i1") is not None:
        return True                                                   # the retry did not get its first answer
    w, again = T.send(w, "p1", K1, K2, "needs approval", gate="approval", id="i1")
    return again != g


def a_gated_message_no_repeat(mp):
    mp.setattr(T, "_repeats", lambda w, as_seat, tos, digest, retry=False: None)
    w = fleet()
    w, g = T.send(w, "p1", K1, K2, "the same words", gate="approval")
    return refused(T.send, w, "p1", K1, K2, "the same words", gate="approval") is None


def a_budget_drawn_once_for_many_copies(mp):
    real = M.left
    mp.setattr(M, "left", lambda w, key, meter: real(w, key, meter) + (10 ** 6 if key in w.tasks and w.tasks[key]["to"] == K2 else 0))
    w = fleet()
    w = S.rule(w, "owner", "role", "review", eligible="any", places=3)
    w, t = M.send_under(w, "p1", K1, K2, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "p2", t, via="agent"), "p2", K2, "work", fetch=[t])
    return refused(M.send_under, w, "p2", K2, ("review", "space"), "three of 4", {"money": 4},
                   copies=3, line={"n": 1}, turn="work") is None   # the sum went unchecked


def a_selection_drawn_for_one_address(mp):
    real = M.draw
    mp.setattr(M, "draw", lambda w, cause, budget, n: real(w, cause, budget, 1))
    w = fleet()
    w, t = M.send_under(w, "p1", K1, K2, "a task with 10", {"money": 10})
    w = D.pull(T.take_task(w, "p2", t, via="agent"), "p2", K2, "work", fetch=[t])
    return refused(T.send_each, w, "p2", K2, [K1, K3], "to both", turn="work", budget={"money": 6}) is None


def an_ask_that_carries_a_budget(mp):
    mp.setattr(T, "_carries_no_budget", lambda w, budget: None)
    w = fleet()
    return refused(T.ask, w, "p1", K1, K2, "may I?", expected=[("agent", "k2")], line={"n": 1}, budget={"money": 3}) is None


def _budget_chain():
    w = fleet()
    w, r = M.send_under(w, "p1", K1, K2, "R", {"money": 5})
    w = D.pull(T.take_task(w, "p2", r, via="agent"), "p2", K2, "u1", fetch=[r])
    w, c = M.send_under(w, "p2", K2, K3, "C", {"money": 5}, turn="u1")
    w = T.complete(T.take_on(T.take_task(w, "p3", c, via="agent"), "p3", c), "p3", c)
    w, _ = M.send_under(w, "p2", K2, K1, "D", {"money": 5}, turn="u1")
    return w, r, c


def an_overrun_recorded_only_where_the_cost_counts(mp):
    def only_there(w):
        m = M._m(w)
        for tid, b in m["budgets"].items():
            for meter, amount in b["amounts"].items():
                direct = any(c[3] == tid and c[1] == meter for c in m["costs"])
                if direct and M.used(w, tid, meter) + M.allotted(w, tid, meter) > amount:
                    m["overruns"].add((tid, meter))
    mp.setattr(M, "settle", only_there)
    w, r, c = _budget_chain()
    w = S.witness(w, "p3", seat_of(w, "p3", c), c, meter="money", amount=3)                 # late, on an ended child: it reaches R
    return M.check(w) != []


def a_pass_that_reads_the_overrun(mp):
    real = T.apply_plan

    def reading(w, principal, as_seat, digest):
        p = w.plans[(as_seat, digest)]
        held = M._m(w)["budgets"].get(p["gid"], {})
        if any((held.get("parent"), k) in M._m(w)["overruns"] for k in held.get("amounts", {})):
            w.refuse("overrun")
        return real(w, principal, as_seat, digest)
    mp.setattr(T, "apply_plan", reading)
    w = fleet()
    w, r = M.send_under(w, "p1", K1, K2, "R", {"money": 10})
    w = D.pull(T.take_task(w, "p2", r, via="agent"), "p2", K2, "u1", fetch=[r])
    w, plan = T.plan_send(w, "p2", K2, [K3], "planned", turn="u1", budget={"money": 6})
    w = S.witness(w, "p2", seat_of(w, "p2", r), r, meter="money", amount=5)
    return refused(T.apply_plan, w, "p2", K2, plan["plan"]) is not None


def a_second_copy_for_a_principal_at_another_agents_seat(mp):
    mp.setattr(T, "_one_copy_each", lambda w, t, principal: None)
    w = World()
    w = S.rule(w, "owner", "role", "agent", eligible="any", scope="key")
    w = S.rule(w, "owner", "role", "review", places=3, eligible="any")
    for k in ("k1", "k2"):
        w, _ = H.take(w, "p1", "agent", k)
        w, _ = H.take(w, "p1", "review", "space", as_seat=("agent", k))
    w, _ = H.take(w, "asker", "agent", "asker")
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "two reviews", copies=2, line={"n": "all"}, deadline=100)
    a, b = w.sets[s]["copies"]
    w = T.take_task(w, "p1", a, via="agent")
    return refused(T.take_task, w, "p1", b, via="agent") is None


def a_revoke_that_keeps_custody_at_a_seat_that_parties_hold(mp):
    real = R.revoke_principal

    def keeping(w, by, principal, since=0):
        w = real(w, by, principal, since)
        for t in w.tasks.values():
            for c in t["custody"]:
                if c["principal"] == principal and c["outcome"] == "returned" and t["to"] == SEAT:
                    c["outcome"] = None
        return w
    mp.setattr(R, "revoke_principal", keeping)
    w = World()
    w = S.rule(w, "owner", "role", "agent", eligible="any", scope="key")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w, _ = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p1", "review", "space", as_seat=K1)
    w, _ = H.take(w, "asker", "agent", "asker")
    w, t = T.send(w, "asker", ("agent", "asker"), SEAT, "a review")
    w = R.revoke_principal(T.take_task(w, "p1", t, via="agent"), "owner", "p1")
    return T._custodian(w.tasks[t]) is not None


def a_miss_with_no_canonical_form(mp):
    mp.setattr(N, "canonical", lambda name: str(name))
    w = N.declare_kind(fleet(), "owner", "quote-request", {"line"})
    return _candidates(N.send_kind, w, "p1", K1, K2, "QUOTE_REQUESTS", {"line": "GL"}, "terms") != ["quote-request"]


def _candidates(fn, *a, **kw):
    try:
        fn(*a, **kw)
    except Refused as r:
        return r.details.get("candidates")
    return None


def an_agent_open_to_any_principal_by_default(mp):
    real = H.declare

    def open_to_any(w, name, by, **decl):
        decl.setdefault("eligible", "any")
        return real(w, name, by, **decl)
    mp.setattr(H, "declare", open_to_any)
    w = World()
    H.declare(w, "agent", "alice", scope="key")
    w, _ = H.take(w, "alice", "agent", "alice")
    return refused(H.take, w, "bob", "agent", "bob") is None


def a_budget_checked_before_the_caps(mp):
    real = M.send_under

    def budget_first(w, principal, as_seat, to, content, budget, parent=None, **kw):
        from kernel.tasks import _parent
        cause = _parent(w, principal, as_seat, parent, kw.get("turn"), budget=True)
        for meter, a in budget.items():
            src = M.source(w, cause, meter)
            if src is not None and a > M.left(w, src, meter):
                w.refuse("over_budget")
        return real(w, principal, as_seat, to, content, budget, parent=parent, **kw)
    mp.setattr(M, "send_under", budget_first)
    w = fleet()
    w, t = M.send_under(w, "p1", K1, K2, "work", {"money": 5})
    w = D.pull(T.take_task(w, "p2", t, via="agent"), "p2", K2, "u", fetch=[t])
    w = S.rule(w, "owner", "limit", **{'unattended': 0, 'gated': 0})
    return refused(M.send_under, w, "p2", K2, K3, "too much", {"money": 9}, turn="u") != "cap"


def a_pass_that_keeps_the_held_draw(mp):
    real = T.apply_plan

    def keeping(w, principal, as_seat, digest):
        gid = w.plans[(as_seat, digest)]["gid"]
        held = dict(M._m(w)["budgets"][gid])
        w, out = real(w, principal, as_seat, digest)
        M._m(w)["budgets"][gid] = held                  # the held draw stays beside the tasks that carry it
        return w, out
    mp.setattr(T, "apply_plan", keeping)
    w = fleet()
    w, r = M.send_under(w, "p1", K1, K2, "R", {"money": 10})
    w = D.pull(T.take_task(w, "p2", r, via="agent"), "p2", K2, "u", fetch=[r])
    w, plan = T.plan_send(w, "p2", K2, [K3], "planned", turn="u", budget={"money": 3})
    w, _ = T.apply_plan(w, "p2", K2, plan["plan"])
    return check(w) != []


def a_copy_completed_by_attention_left_uncounted(mp):
    real = T._results

    def answers_only(w, s):
        out = real(w, s)
        if s["expected"] is None:
            done = {k for k, v in out.items() if v == "attention"}
            out = {k: v for k, v in out.items() if k not in done}
        return out
    mp.setattr(T, "_results", answers_only)
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("asker", "asker"), ("r1", "pool"), ("r2", "pool")):
        w, _ = H.take(w, p, "agent", k)
    w, s = T.send(w, "asker", ("agent", "asker"), ("agent", "pool"), "x", copies=2, line={"n": 1}, deadline=100)
    c = w.sets[s]["copies"][0]
    w = attended(T.show(T.take_task(w, "r1", c, via="door"), "r1", c), "r1", c)
    return w.sets[s]["open"]


def a_budgeted_selection_under_a_parent_no_longer_held(mp):
    real = T._parent
    mp.setattr(T, "_parent", lambda w, principal, as_seat, parent, turn, budget=False: real(w, principal, as_seat, parent, turn))
    w = fleet()
    w, r = M.send_under(w, "p1", K1, K2, "R", {"money": 10})
    w = D.pull(T.take_task(w, "p2", r, via="agent"), "p2", K2, "u", fetch=[r])
    w = T.release_task(w, "p2", r)
    return refused(T.send_each, w, "p2", K2, [K1, K3], "x", turn="u", budget={"money": 1}) is None


def a_plan_whose_failed_pass_leaves_it_waiting(mp):
    def refusing(w, principal, as_seat, digest):              # the apply raises what the pass met, and nothing ends
        p = w.plans[(as_seat, digest)]
        return T.send_each(w, principal, as_seat, p["seats"], p["content"], counted=True, fixed=(p["cause"], p["turn"]),
                           deadline=p["task_deadline"])
    mp.setattr(T, "apply_plan", refusing)
    w = fleet()
    w, plan = T.plan_send(w, "p1", K1, [K2, K3], "the notice")
    gid = w.plans[(K1, plan["plan"])]["gid"]
    w = S.rule(w, "owner", "limit", **{'selections': 1})                               # tightened after the plan: its pass fails
    try:
        w, _ = T.apply_plan(w, "p1", K1, plan["plan"])
    except Refused:
        pass
    return w.gated[gid]["state"] == "waiting"


def an_ended_tasks_open_child_released_above(mp):
    mp.setattr(M, "OWNER", dict(OWNER, ended_child_budgets="released"))
    w = fleet()
    w, r = M.send_under(w, "p1", K1, K2, "R", {"money": 10})
    w = D.pull(T.take_task(w, "p2", r, via="agent"), "p2", K2, "u", fetch=[r])
    w, c = M.send_under(w, "p2", K2, K3, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "p3", c, via="agent"), "p3", c), "p3", K3, "v", fetch=[c])
    w, _ = M.send_under(w, "p3", K3, K1, "G", {"money": 4}, turn="v")
    w = T.complete(w, "p3", c)
    return M.left(w, r, "money") != 6


def a_renewal_that_moves_the_generation(mp):
    real = H.commit_take

    def renew_anew(w, v):
        if v["renew"] and not isinstance(v["holder"], str):
            w.bindings[v["renew"]]["gen"] += 1
        return real(w, v)
    mp.setattr(H, "commit_take", renew_anew)
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", places=1)
    w, c = H.take(w, "p1", "edit", "x", as_seat=K1)
    gen = w.bindings[c]["gen"]
    w, _ = H.take(w, "p1", "edit", "x", as_seat=K1)
    return w.bindings[c]["gen"] != gen


def a_revoked_place_free_at_once(mp):
    mp.setattr(H, "LAPSES", ("lapsed",))
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", places=1, delay=100)
    w, c = H.take(w, "p1", "edit", "x", as_seat=K1)
    w = H.revoke(w, "owner", c, "removed")
    return refused(H.take, w, "p2", "edit", "x", as_seat=K2) != "full"


def no_burst(mp):
    mp.setattr(G, "message", lambda w, unit, principal, as_seat, tos, **kw: dict(time=w.now, unit=unit, pairs=[]))
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'burst': (1, 60)})
    w, _ = T.send(w, "p1", K1, K2, "one")
    return refused(T.send, w, "p1", K1, K3, "two") != "burst"


def a_pair_counted_one_way(mp):
    mp.setattr(G, "pair_of", lambda w, principal, as_seat, to: (as_seat, to))
    w = fleet()
    w.counts.update(pair=(1, 86400), pair_unit="seats")
    w, _ = T.send(w, "p1", K1, K2, "there")
    return refused(T.send, w, "p2", K2, K1, "and back") != "pair"


def a_cap_that_refuses_instead_of_gating(mp):
    real = G.place

    def refusing(w, unit, addresses, *more):
        out, why, whose = real(w, unit, addresses, *more)
        return (None, "cap", None) if out and any(out) else (out, why, whose)
    mp.setattr(G, "place", refusing)
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'unattended': 1})
    w, _ = T.send(w, "p1", K1, K2, "one")
    return refused(T.send, w, "p3", K3, K2, "two") is not None


def a_share_that_holds_back_another_principal(mp):
    mp.setattr(G, "start_gated", lambda w: None)
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'unattended': 1})
    w, t1 = T.send(w, "p1", K1, K2, "one")
    w, t2 = T.send(w, "p3", K3, K2, "two")
    w = T.cancel(w, "p1", t1)
    w = H.courier(w)
    return bool(w.tasks[t2]["gated"])


def a_pass_that_reads_no_cap(mp):
    real = R._open                                                     # what the pass calls
    mp.setattr(R, "_open", lambda w, v, *a, **kw: real(w, dict(v, id_=None, positions=[None] * v["copies"]), *a, **kw))
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'unattended': 1})
    w, g = T.send(w, "p1", K1, K2, "needs approval", gate="approval")
    w, _ = T.send(w, "p3", K3, K2, "fills the cap")
    w = S.witness(w, "owner", None, g)
    return found(w, "P1 line")


def a_repeat_with_no_window(mp):
    mp.setattr(G, "DAY", 10 ** 9)
    w = fleet()
    w, _ = T.send(w, "p1", K1, K2, "the same words", deadline=10 ** 7)
    return refused(T.send, H.tick(w, 86401), "p1", K1, K2, "the same words") == "repeat"


def a_line_above_the_copies(mp):
    mp.setattr(T, "_line_within", lambda w, line, n: None)
    w = team()
    return refused(T.send, w, "asker", ("agent", "asker"), SEAT, "three of two", copies=2, line={"n": 3}) is None


def hops_never_counted(mp):
    mp.setattr(T, "_depth", lambda w, tid: 0)
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'hops': 1})
    w, t1 = T.send(w, "p1", K1, K2, "start")
    w = T.take_task(w, "p2", t1, via="agent")
    w = D.pull(w, "p2", K2, "work", fetch=[t1])
    return refused(T.send, w, "p2", K2, K3, "a part", turn="work") != "hops"


def a_pool_that_ends_on_the_first_no(mp):
    real = D.doors_at
    mp.setattr(D, "doors_at", lambda w, seat: real(w, seat)[:1])     # the mistake: one door counted as all
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    for p, b in (("r1", b1), ("r2", b2)):
        w = D.open_door(w, p, b)
    w, t = T.send(w, "ana", ANA, RUN, "for whichever runtime")
    w = D.reply(D.react(w), b1, t, "refused")
    return not w.tasks[t]["open"]


def a_hand_across_an_outage_charged_to_the_task(mp):
    real = H.outage

    def forget(w, n):
        w = real(w, n)
        for d in getattr(w, "doors", {}).values():
            for o in d["out"].values():
                o.pop("interrupted", None)
        return w
    mp.setattr(H, "outage", forget)
    w, b = door(push=True, repeat_safe=True)
    w, h0 = T.send(w, "ana", ANA, RUN, "warm-up")
    w = D.reply(D.react(w), b, h0, "taken")
    w, t = T.send(w, "ana", ANA, RUN, "pushed as the plane went down")
    w = D.react(H.outage(D.react(w), 120))
    w = D.reply(w, b, w.doors[b]["outstanding"]["task"], "taken")     # the door answers its next hand
    return D.counts(w, t)["showings"] > 0


def a_new_start_that_keeps_the_old_turns(mp):
    w, b = door()
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=100_000)
    w = D.reply(D.react(w), b, t, "taken")
    w = D.pull(w, "runtime", RUN, "main", fetch=[t])
    real = H.commit_take

    def same_incarnation(w, v):
        gen = w.bindings[v["renew"]]["gen"] if v["renew"] else None
        out = real(w, v)
        if gen is not None:
            w.bindings[v["renew"]]["gen"] = gen
        return out
    mp.setattr(H, "commit_take", same_incarnation)
    w, _ = H.take(w, "runtime", "agent", "run")                       # a new start
    return refused(D.turn_ended, w, "runtime", RUN, "main") is None


def a_fold_from_the_grant(mp):
    real = W.request

    def counted(w, seat, ref, units, c):
        d = real(w, seat, ref, units, c)
        w.wakes["granted"].append((seat, w.now, units))
        return d
    mp.setattr(W, "request", counted)
    w, b = door(wakeable=True)
    w, _ = W.send(w, "ana", ANA, RUN, "now please", wake=True)
    w = D.react(w)
    return not any(c["call"] == "wake" for c in w.doors[b]["calls"])   # nobody was woken, and the call waits for a fold


def a_fold_from_a_call_with_no_answer(mp):
    real = D.react

    def counted(w):
        made = dict(W._wk(w)["calls"])
        w = real(w)
        w.wakes["granted"] += [(s, w.now, c["pays"]) for s, c in w.wakes["calls"].items() if c != made.get(s)]
        return w
    mp.setattr(D, "react", counted)
    w, b = door(wakeable=True)
    w, _ = W.send(w, "ana", ANA, RUN, "now please", wake=True)
    w = D.react(H.tick(D.react(w), 90))                               # its retry's time, the call at 0 unanswered
    return len([c for c in w.doors[b]["calls"] if c["call"] == "wake"]) == 1


def an_ok_after_its_time_counted(mp):
    mp.setattr(W, "outstanding", lambda w, seat: seat in w.wakes["calls"])
    w, b = door(wakeable=True)
    w, t = W.send(w, "ana", ANA, RUN, "now please", wake=True)
    w = D.wake_reply(H.tick(D.react(w), 31), b, t, "ok")
    return W.owed(w, RUN) == []


def a_wake_that_never_lapses(mp):
    mp.setattr(W, "over", lambda w, ref: False)
    w, b = door(wakeable=True)
    w, t = W.send(w, "ana", ANA, RUN, "now please", wake=True)
    w = D.react(H.tick(w, 600))
    w = D.react(H.tick(w, 86400))
    return len([c for c in w.doors[b]["calls"] if c["call"] == "wake"]) > 1


def a_binding_acted_under_by_its_taker(mp):
    def by_taker(w, principal, seat):
        for x in w.bindings.values():
            if x["live"] and x["principal"] == principal and (x["role"], x["region"]) == seat:
                return x
        return None
    mp.setattr(T, "_binding", by_taker)
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, reg = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p1", "review", "space", as_seat=K1)
    w = (lambda _w: S.release(_w, "p1", reg, as_seat=hold_seat(_w, reg)))(w)
    w, _ = H.take(w, "p9", "agent", "k1")
    w, t = T.send(w, "ana", ANA, SEAT, "review this")
    return refused(T.take_task, w, "p9", t, via="agent") is not None


# ---- §3.1: a principal holds an agent's seats and nothing else; any other seat, an agent's seat ----
def a_principal_holding_a_role_that_is_not_an_agents(mp):
    real = H._holder_by_scope
    mp.setattr(H, "_holder_by_scope", lambda w, name, as_seat: real(w, name, as_seat) if as_seat else None)
    w = fleet()
    w = S.rule(w, "owner", "role", "edit", places=1)
    return refused(H.take, w, "p1", "edit", "x") != "not_eligible"


def a_seat_holding_an_agents_seat(mp):
    real = H._holder_by_scope
    mp.setattr(H, "_holder_by_scope", lambda w, name, as_seat: real(w, name, as_seat) if not as_seat else None)
    w = fleet()
    return refused(H.take, w, "p1", "agent", "k9", as_seat=K1) != "not_eligible"


CASES = [a_copy_completed_by_attention_left_uncounted, a_budgeted_selection_under_a_parent_no_longer_held, a_plan_whose_failed_pass_leaves_it_waiting, an_ended_tasks_open_child_released_above, an_agent_open_to_any_principal_by_default, a_budget_checked_before_the_caps, a_pass_that_keeps_the_held_draw, an_overrun_recorded_only_where_the_cost_counts, a_pass_that_reads_the_overrun, a_second_copy_for_a_principal_at_another_agents_seat, a_revoke_that_keeps_custody_at_a_seat_that_parties_hold, a_miss_with_no_canonical_form, an_ask_that_carries_a_budget, a_selection_drawn_for_one_address, a_budget_drawn_once_for_many_copies, a_gated_message_no_repeat, a_gated_send_forgotten_under_its_id, a_gated_sends_budget_lost_at_the_pass, a_task_ended_when_no_door_remains, a_cost_counted_only_against_its_own_task, a_budget_drawn_from_outside_the_task_chain,
         p5_a_gated_act_that_passes_twice, a_chain_of_many_places_that_shows_a_token, an_open_turn_counted_as_unfinished,
         p1_places, p1_one_copy_at_a_seat, p1_the_cap_of_unattended_tasks, p2_an_ending_that_leaves_the_task_open,
         p4_an_ending_recorded_twice, p6_a_set_closed_twice, p7_a_retry_that_opens_a_second_task,
         p10_a_token_of_one_place_with_no_order, p19_an_overrun_never_recorded, l1_a_copys_ending_served_to_nobody,
         a_renewal_that_moves_the_generation, a_revoked_place_free_at_once, no_burst, a_pair_counted_one_way,
         a_cap_that_refuses_instead_of_gating, a_share_that_holds_back_another_principal, a_pass_that_reads_no_cap,
         a_repeat_with_no_window, a_line_above_the_copies, hops_never_counted, a_pool_that_ends_on_the_first_no,
         a_hand_across_an_outage_charged_to_the_task, a_new_start_that_keeps_the_old_turns,
         a_fold_from_the_grant, a_fold_from_a_call_with_no_answer, an_ok_after_its_time_counted,
         a_wake_that_never_lapses, a_binding_acted_under_by_its_taker,
         a_principal_holding_a_role_that_is_not_an_agents, a_seat_holding_an_agents_seat]


@pytest.mark.parametrize("case", CASES, ids=[c.__name__ for c in CASES])
def test_a_deliberate_mistake_is_caught(case, monkeypatch):
    assert case(monkeypatch)


@pytest.mark.parametrize("case", CASES, ids=[c.__name__ for c in CASES])
def test_the_same_scenario_without_the_mistake_is_clean(case, monkeypatch):
    """The other half: with no mistake put in, the same scenario is clean, so each case catches its mistake alone."""
    class Inert:
        def setattr(self, *a, **kw):
            pass
    assert not case(Inert())                                          # run to its check: a refusal here fails
