# SPDX-License-Identifier: Apache-2.0
"""Every refusal code of §8.1's generated table that the unmarked text states can be produced through the surface
alone (`kernel/surface.py`), and each act's entry forms with them. The codes the surface cannot produce are listed in
UNREACHED, each with why."""
import pytest

from kernel import surface as S
from kernel.world import Refused

ANA, BO, CY, DI, REVIEW = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di"), ("review", "space")
UNREACHED = {
    "no_such_call": "a door's call that is not `hand` or `wake`: the plane makes calls, no input does (§8.4)",
}


def space(**lines):
    w = S.space(**lines)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in ("ana", "bo", "cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    return w


def held(w, budget=None):
    """ana gives bo a task (with a budget, if any); bo takes it and pulls it in turn `u`."""
    w, t = S.send(w, "ana", ANA, BO, "R", budget=budget)
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    return S.pull(w, "bo", BO, "u", fetch=[t]), t


def lim(**lines):
    w = space()
    return S.rule(w, "owner", "limit", **lines)


def gated_send():
    w = space()
    return S.send(w, "ana", ANA, BO, "needs approval", gate="approval")


def judged_space():
    w = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    return w


def scenarios():
    s = {}
    s["not_holder"] = lambda: S.send(space(), "ana", BO, CY, "x")
    s["undeclared"] = lambda: S.send(space(), "ana", ANA, ("agnet", "x"), "x")
    s["capacity_ended"] = lambda: S.send(space(), "ana", ANA, BO, "x", capacity="b99")
    s["no_such_fact"] = lambda: S.send(space(), "ana", ANA, BO, "x", about="t999")
    s["more_copies_than_places"] = lambda: S.send(space(), "ana", ANA, REVIEW, "x", copies=3)
    s["line_over_one_copy"] = lambda: S.send(space(), "ana", ANA, BO, "x", line={"n": 1})
    s["line_past_copies"] = lambda: S.send(space(), "ana", ANA, REVIEW, "x", copies=2, line={"n": 3})
    s["line_below_one"] = lambda: S.send(space(), "ana", ANA, [BO, CY], "x", line={"n": 0})
    s["selection_repeats"] = lambda: S.send(space(), "ana", ANA, [BO, BO], "x")
    s["selection_cap"] = lambda: S.send(lim(selections=1), "ana", ANA, [BO, CY], "x")
    s["rate"] = lambda: S.send(S.send(lim(rate=(1, 3600)), "ana", ANA, BO, "one")[0], "ana", ANA, CY, "two")
    s["burst"] = lambda: S.send(S.send(lim(burst=(1, 60)), "ana", ANA, BO, "one")[0], "ana", ANA, CY, "two")
    s["pair"] = lambda: S.send(S.send(lim(**{"limit for a pair": (1, 86400)}), "ana", ANA, BO, "one")[0], "ana", ANA, BO, "two")
    s["repeat"] = lambda: S.send(S.send(space(), "ana", ANA, BO, "same")[0], "ana", ANA, BO, "same")
    s["cap"] = lambda: S.send(lim(unattended=0, gated=0), "ana", ANA, BO, "x")

    def share():
        w = lim(unattended=0, gated=4)
        w, _ = S.send(w, "cy", CY, BO, "c")
        for i in range(2):
            w, _ = S.send(w, "ana", ANA, BO, "a%d" % i)
        S.send(w, "ana", ANA, BO, "a past its share")
    s["share"] = share
    s["parent_without_turn"] = lambda: S.send(held(space())[0], "bo", BO, CY, "x", parent="t1", turn="none")
    s["turn_unnamed"] = lambda: S.send(held(space())[0], "bo", BO, CY, "x")
    s["no_such_turn"] = lambda: S.send(held(space())[0], "bo", BO, CY, "x", turn="zz")
    s["turn_ended"] = lambda: S.send(S.attend(held(space())[0], "bo", BO, "u"), "bo", BO, CY, "x", turn="u")

    def not_fetched():
        w, t = held(space())
        w, t2 = S.send(w, "ana", ANA, BO, "another")
        S.send(w, "bo", BO, CY, "x", turn="u", parent=t2)
    s["not_fetched"] = not_fetched

    def parent_unnamed():
        w = space()
        w, a = S.send(w, "ana", ANA, BO, "a")
        w, b = S.send(w, "ana", ANA, BO, "b")
        w, _ = S.take(w, "bo", a, as_seat=("agent", "bo"))
        w, _ = S.take(w, "bo", b, as_seat=("agent", "bo"))
        S.send(S.pull(w, "bo", BO, "u", fetch=[a, b]), "bo", BO, CY, "x", turn="u")
    s["parent_unnamed"] = parent_unnamed

    def hops():
        w, t = held(lim(hops=1))
        S.send(w, "bo", BO, CY, "onward", turn="u")
    s["hops"] = hops
    s["over_budget"] = lambda: S.send(held(space(), {"money": 5})[0], "bo", BO, CY, "x", budget={"money": 9}, turn="u")

    def overrun():
        w, t = held(space(), {"money": 5})
        w = S.witness(w, "bo", BO, t, meter="money", amount=9)
        S.send(w, "bo", BO, CY, "x", budget={"money": 1}, turn="u")
    s["overrun"] = overrun
    s["undeclared_meter"] = lambda: S.witness(held(space())[0], "bo", BO, "t1", meter="minutes", amount=1)
    s["budget_without_task"] = lambda: S.ask(space(), "ana", ANA, BO, "q", expected=[BO], line={"n": 1}, budget={"money": 1})
    s["negative_cost"] = lambda: S.witness(held(space())[0], "bo", BO, "t1", meter="money", amount=-1)
    s["no_power"] = lambda: S.witness(held(space())[0], "di", DI, "t1", meter="money", amount=1)

    def not_custodian():
        w, t = held(space())
        S.report(w, "cy", t, completion=True, as_seat=("agent", "cy"))
    s["not_custodian"] = not_custodian

    def closed():
        w = space()
        w, t = S.send(w, "ana", ANA, BO, "x")
        S.cancel(S.cancel(w, "ana", t, as_seat=("agent", "ana")), "ana", t, as_seat=("agent", "ana"))
    s["closed"] = closed

    def gated():
        w = lim(unattended=0)
        w, t = S.send(w, "ana", ANA, BO, "x")
        S.refuse(w, "bo", t, as_seat=("agent", "bo"))
    s["gated"] = gated

    def taken():
        w = space()
        w, t = S.send(w, "ana", ANA, REVIEW, "x")
        w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
        S.take(w, "cy", t, as_seat=("agent", "cy"))
    s["taken"] = taken

    def one_copy_each():
        w = space()
        w, _ = S.take(w, "bo", "agent", "bo2")
        w, _ = S.rule(w, "owner", "role", "review", places=3), None
        w, _ = S.take(w, "bo", "review", "space", as_seat=("agent", "bo2"))
        w, s_ = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 2})
        a, b = w.sets[s_]["copies"]
        w, _ = S.take(w, "bo", a, as_seat=("agent", "bo"))
        S.take(w, "bo", b, as_seat=("agent", "bo"))
    s["one_copy_each"] = one_copy_each
    s["not_owed"] = lambda: S.cancel(S.send(space(), "ana", ANA, BO, "x")[0], "cy", "t1", as_seat=("agent", "cy"))

    def cancel_the_root():
        w = space()
        w, s_ = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 2})
        S.cancel(w, "ana", w.sets[s_]["copies"][0], as_seat=("agent", "ana"))
    s["cancel_the_root"] = cancel_the_root
    s["no_change"] = lambda: S.amend(S.send(space(), "ana", ANA, BO, "x", deadline=100)[0], "ana", "t1", 100, as_seat=("agent", "ana"))
    s["no_offer"] = lambda: S.take(held(space())[0], "bo", "t1", amend=True, as_seat=("agent", "bo"))
    s["reason_class"] = lambda: S.refuse(S.send(space(), "ana", ANA, BO, "x")[0], "bo", "t1", reason="busy", as_seat=("agent", "bo"))

    def answer_a_copy():
        w = space()
        w, s_ = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 2})
        S.answer(w, "bo", s_, as_seat=BO)
    s["answer_a_copy"] = answer_a_copy

    def not_asked():
        w = space()
        w, s_ = S.ask(w, "ana", ANA, BO, "q", expected=[BO], line={"n": 1})
        S.answer(w, "ana", s_, as_seat=ANA)              # its sender sees it, and is no member
    s["not_asked"] = not_asked
    s["plan_digest"] = lambda: S.apply(space(), "ana", ANA, "sha:none")

    def plan_ended():
        w = space()
        w, p = S.send(w, "ana", ANA, [BO], "planned", plan=True, expires=5)
        S.apply(S.courier(S.tick(w, 5)), "ana", ANA, p["plan"])
    s["plan_ended"] = plan_ended
    s["not_set_aside"] = lambda: S.assign(S.send(space(), "ana", ANA, BO, "x")[0], "owner", "t1")
    s["absence_unstated"] = lambda: S.read(S.send(S.rule(space(), "owner", "kind", "note", fields={"line"}), "ana", ANA,
                                                  BO, "x", kind="note", fields={})[0], {"measure": "note", "by": "line"})

    def not_distinct():
        w = space()
        w, g = S.send(w, "ana", ANA, BO, "needs ana's", gate=("approval", {"ana"}))
        S.witness(w, "ana", ANA, g)
    s["not_distinct"] = not_distinct

    def grant_ended():
        w = space()
        w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
        w = S.revoke(w, "ana", gr, as_seat=("agent", "ana"))
        S.send(w, "bo", BO, CY, "for ana", grant=gr)
    s["grant_ended"] = grant_ended

    def not_granted():
        w = space()
        w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
        S.send(w, "cy", CY, BO, "for ana", grant=gr)
    s["not_granted"] = not_granted
    s["id_conflict"] = lambda: S.send(S.send(space(), "ana", ANA, BO, "x", id="i1")[0], "ana", ANA, BO, "y", id="i1")
    s["revoked"] = lambda: S.take(S.revoke(space(), "owner", "di"), "di", "agent", "di")
    s["not_eligible"] = lambda: S.take(space(), "ana", "review", "space")

    def full():
        w = space()
        w, _ = S.take(w, "ana", "review", "space", as_seat=ANA)
    s["full"] = full

    def superseded():
        w = space()
        w, _ = S.take(w, "ana", "agent", "ana")
        S.take(w, "ana", "agent", "ana", presenting=1)
    s["superseded"] = superseded
    s["cannot_hand"] = lambda: S.transfer(held(space())[0], "cy", "t1", "di", as_seat=("agent", "cy"))
    s["fetch_unnamed"] = lambda: S.pull(space(), "bo", BO, "u", fetch=[])
    s["not_held"] = lambda: S.pull(S.send(space(), "ana", ANA, BO, "x")[0], "bo", BO, "u", fetch=["t1"])
    s["built_in"] = lambda: S.rule(space(), "owner", "meter", "money")

    def kind_space():
        return S.rule(space(), "owner", "kind", "quote", fields={"line"}, required={"line"}, synopsis="full")
    s["field_required"] = lambda: S.send(S.rule(space(), "owner", "kind", "note", fields={"line"}, required={"line"}),
                                         "ana", ANA, BO, "x", kind="note", fields={})
    s["synopsis_required"] = lambda: S.send(kind_space(), "ana", ANA, BO, "x", kind="quote", fields={"line": 1})
    s["synopsis_malformed"] = lambda: S.send(kind_space(), "ana", ANA, BO, "x", kind="quote", fields={"line": 1},
                                             synopsis={"question": 1})
    s["synopsis_unread"] = lambda: S.rule(kind_space(), "owner", "reader", "quote", reader="r", field="synopsis")
    s["binding_unstated"] = lambda: S.rule(kind_space(), "owner", "reader", "quote", reader="r", field="line", effect="gate")
    s["confidential_refuse_only"] = lambda: S.rule(space(), "owner", "clause", "c", effect="gate", confidential=True)
    s["planted_cases_needed"] = lambda: S.rule(space(), "owner", "judged kind", "k", statement="s", planted=[("d", True)])
    s["judged_confers"] = lambda: S.rule(judged_space(), "owner", "judged clause", "c", kind="safe", reads_for="eligible",
                                         accepts={"m1": 0.5})
    s["unknown_effect"] = lambda: S.rule(judged_space(), "owner", "judged clause", "c", kind="safe", reads_for="nothing",
                                         accepts={"m1": 0.5})
    s["floor_needed"] = lambda: S.rule(judged_space(), "owner", "judged clause", "c", kind="safe", reads_for="gate",
                                       accepts={})

    def planted_case_fails():
        w = S.rule(judged_space(), "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
        S.rule(w, "owner", "enforce", "c")
    s["planted_case_fails"] = planted_case_fails

    def reason_needed():                               # as a seat its author attends: §8.1 checks the seat first
        w = judged_space()
        S.witness(w, "ana", ANA, kind="safe", digest="d1", settles=True, reason="")
    s["reason_needed"] = reason_needed
    s.update(misstated())
    s.update(unmarked())
    return s


def unmarked():
    """The code of a cursor for what came back whose mark no item of the seat's news carries (§4.6)."""
    return {"malformed": lambda: S.news(space(), "ana", ANA, "no mark")}


def misstated():
    """The codes of a send or an addition that states what it may not: no seats of a selection, copies on one or
    what it is about, no copies at a seat, a fact with no thread, copies on a joined message, and an addition to
    copies (§4.3, §4.7)."""
    s = {}
    s["empty_selection"] = lambda: S.send(space(), "ana", ANA, [], "x")
    s["copies_on_a_selection"] = lambda: S.send(space(), "ana", ANA, [BO, CY], "x", copies=2)
    s["about_on_a_selection"] = lambda: S.send(space(), "ana", ANA, [BO, CY], "x", about="b1")
    s["no_copies"] = lambda: S.send(space(), "ana", ANA, REVIEW, "x", copies=0)
    s["not_a_thread"] = lambda: S.send(space(), "ana", ANA, BO, "x", about="b1")
    s["not_a_registration"] = lambda: S.door(space(), "bo", "b5")
    s["joined_takes_no_copies"] = lambda: S.send(S.send(space(), "ana", ANA, BO, "a")[0], "ana", ANA, BO, "x",
                                                  about="t1", copies=2)
    s["not_an_ask"] = lambda: S.ask(S.send(space(), "ana", ANA, REVIEW, "x", copies=2, line={"n": 1})[0], "ana",
                                    ANA, add_to="s1", members=[BO])
    return s


@pytest.mark.parametrize("code", sorted(scenarios()))
def test_the_surface_produces_this_refusal(code):
    with pytest.raises(Refused) as r:
        scenarios()[code]()
    assert r.value.code == code


def test_every_code_of_the_table_is_produced_through_the_surface_or_listed_with_why():
    import spec
    made, _ = spec.generator("refusals")["scan"]()
    assert sorted(set(made) - set(scenarios()) - set(UNREACHED)) == []


def test_every_code_listed_unreached_is_a_code_of_the_table_that_no_scenario_produces():
    """An entry of UNREACHED names a code of §8.1's generated table that no scenario here produces, so that no entry
    outlives its code or its reason.

    Scenario: the codes of the generated table that the unmarked text states, the scenarios of this file, and
    UNREACHED.

    Expected behavior:
    - every code UNREACHED lists is a code of the table;
    - no code UNREACHED lists has a scenario.
    """
    import spec
    made, _ = spec.generator("refusals")["scan"]()
    assert sorted(set(UNREACHED) - set(made)) == [] and sorted(set(UNREACHED) & set(scenarios())) == []
