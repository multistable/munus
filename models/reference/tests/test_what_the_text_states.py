# SPDX-License-Identifier: Apache-2.0
"""What the text states that an earlier version left unsaid, and where two of its sentences disagreed, each held
through `kernel/surface.py`. §1.1, §3.3, §4.3 to §4.7, §6.4, §8.3, §8.4, §13."""
import pytest

from kernel import surface as S
from kernel.world import Refused
from record.driver import NO_LINES

import spec

ANA, BO, CY, DI = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def base(**lines):
    w = S.space(**lines)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    return w


def judged(w):
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w, _ = S.take(w, "cy", "judge", "space", as_seat=CY)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w = S.witness(w, "cy", CY, kind="safe", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "cy", CY, kind="safe", digest="d0", belief=0.1, by="m1")
    return S.rule(w, "owner", "enforce", "c")


# §4.7: an ask adds an expected set of seats, and an answer is made under the member's seat
def test_an_ask_whose_expected_set_names_a_principal_is_refused():
    assert code(S.ask, base(), "ana", ANA, BO, "q", expected=["bo"], line={"n": 1}) == "undeclared"


def test_a_send_a_selection_and_an_ask_whose_address_is_a_bare_name_are_refused_by_the_whole_name():
    """A send, a send to a selection and an ask whose address is a bare name, which is no seat, are each refused as a
    lookup that missed, by the whole name.

    Scenario: under no line of §6.7, ana, bo, cy and di attend their agents' seats; as `agent/ana`, ana sends to `bo`,
    a principal's name and no seat; sends to the selection of `agent/bo` and `cy`; and asks `bo`, expecting
    `agent/bo` and `agent/cy` under the line of one (§3.1: every address is a seat; §8.1: an address that does not
    exist is a lookup that missed).

    Expected behavior:
    - the three are refused `undeclared`, each by the whole name it gave, `bo`, `cy` and `bo`, with no nearest name;
    - no refusal leaves an entry.
    """
    w = base(**NO_LINES)
    met = []
    for act, address, more in ((S.send, "bo", {}), (S.send, [BO, "cy"], {}),
                               (S.ask, "bo", {"expected": [BO, CY], "line": {"n": 1}})):
        with pytest.raises(Refused) as r:
            act(w, "ana", ANA, address, "to a name", **more)
        met.append((r.value.code, r.value.details["name"], r.value.details["candidates"],
                    (r.value.world or w).entries == w.entries))
    assert met == [("undeclared", "bo", [], True), ("undeclared", "cy", [], True), ("undeclared", "bo", [], True)]


def test_an_ask_that_names_a_member_twice_is_refused():
    assert code(S.ask, base(), "ana", ANA, BO, "q", expected=[BO, BO], line={"n": 1}) == "selection_repeats"


def test_an_answer_to_an_ask_is_made_as_a_member_seat_the_answerer_attends():
    w, s = S.ask(base(), "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 2})
    assert code(S.answer, w, "bo", s, as_seat=CY) == "not_holder"
    w = S.answer(w, "bo", s, as_seat=BO)
    assert S.read(w, {"set": s})["answers"] == {"bo": "answer"}
    assert w.entries[-1]["author"]["seat"] == BO


def test_an_ask_is_served_at_the_seat_it_is_to():
    w, s = S.ask(base(), "ana", ANA, BO, "q", expected=[CY], line={"n": 1})
    assert ("ask", s) in w.heads[BO] and ("ask", s) not in w.heads.get(CY, [])


# §6.4: a judged clause in force covers a selection, which waits and opens each address at its pass
def test_a_selection_under_a_judged_clause_waits_and_opens_each_address_when_it_passes():
    w = judged(base())
    w, g = S.send(w, "ana", ANA, [BO, DI], "to two")
    assert S.read(w, {"gated": g})["state"] == "waiting" and not [t for t in w.tasks.values() if t["to"] in (BO, DI)]
    w = S.witness(w, "cy", CY, kind="safe", digest=w.judged["waits"][g]["digest"], belief=0.9, by="m1")
    assert S.read(w, {"gated": g})["state"] == "passed"
    assert sorted(t["to"] for t in w.tasks.values()) == [BO, DI]


# §4.4, §4.5: who acts on a task, and one code for a task that waits at a cap
def test_any_act_on_a_task_that_waits_at_a_cap_is_refused_gated():
    w = base(unattended=0)
    w, t = S.send(w, "ana", ANA, BO, "x")
    for act in (lambda: S.take(w, "bo", t, as_seat=("agent", "bo")), lambda: S.report(w, "bo", t, as_seat=("agent", "bo")), lambda: S.report(w, "bo", t, completion=True, as_seat=("agent", "bo")),
                lambda: S.release(w, "bo", t, as_seat=("agent", "bo")), lambda: S.answer(w, "bo", t, as_seat=("agent", "bo")), lambda: S.refuse(w, "bo", t, as_seat=("agent", "bo"))):
        assert code(act) == "gated"


def test_an_act_on_a_task_another_holder_has_is_refused_not_custodian():
    w = S.rule(base(), "owner", "role", "team", places=3)
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "team", "x", as_seat=("agent", p))
    w, t = S.send(w, "ana", ANA, ("team", "x"), "job")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    assert code(S.answer, w, "cy", t, as_seat=("agent", "cy")) == "not_custodian"
    assert code(S.report, w, "di", t, as_seat=("agent", "di")) == "not_custodian"


# §4.6: an attended turn keeps what it fetched
def test_an_attended_turn_still_reads_what_it_fetched():
    w, t = S.send(base(), "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.attend(S.pull(w, "bo", BO, "u", fetch=[t]), "bo", BO, "u")
    reg = [k for k, x in w.bindings.items() if x["role"] == "agent" and x["principal"] == "bo"][0]
    assert S.read(w, {"turn": "u", "registration": reg, "incarnation": 1}) == {"open": False, "fetched": [t]}


# §4.7: a set's detail
def test_a_sets_detail_is_line_when_met_none_when_canceled_and_else_its_default():
    w = base()
    w, s1 = S.ask(w, "ana", ANA, BO, "a", expected=[BO], line={"n": 1}, deadline=10)
    w, s2 = S.ask(w, "ana", ANA, BO, "b", expected=[BO], line={"n": 1}, deadline=10)
    w, s3 = S.ask(w, "ana", ANA, BO, "c", expected=[BO], line={"n": 1}, deadline=10, default="proceed")
    w = S.cancel(S.answer(w, "bo", s1, as_seat=BO), "ana", s2, as_seat=("agent", "ana"))
    w = S.courier(S.tick(w, 11))
    assert [S.read(w, {"set": s})["detail"] for s in (s1, s2, s3)] == ["line met", None, "proceed"]   # the closed set's word (§4.5)


# §8.4 rule 2: a door's reply is recorded as the runtime's take, or as the plane's end
def test_a_doors_taken_is_a_take_and_its_gone_is_the_planes_end():
    w = base()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.door(w, "runtime", b)
    w, t = S.send(w, "ana", ANA, ("agent", "run"), "x")
    w = S.reply(S.courier(w), b, t, "gone")
    assert (w.entries[-1]["act"], w.entries[-1]["author"]) == ("end", "plane")


# §3.3: a role that states no lease has none
def test_a_hold_of_a_role_with_no_lease_never_lapses_by_silence():
    w = S.rule(base(), "owner", "role", "lock")
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    w = S.courier(S.tick(w, 10 ** 7))
    assert S.read(w, {"hold": b})["live"]


# §4.3: a question on a copy under a line stops the copy's clock and not its set's deadline
def test_a_question_on_a_copy_leaves_its_sets_deadline_where_it_was():
    w = S.rule(base(), "owner", "role", "review", places=2, eligible="any")
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    w, s = S.send(w, "ana", ANA, ("review", "space"), "two", copies=2, line={"n": 1}, deadline=1000)
    a = w.sets[s]["copies"][0]
    w, _ = S.take(w, "bo", a, as_seat=("agent", "bo"))
    w, _ = S.send(w, "bo", BO, ANA, "which?", about=a, reply_by=500)
    assert S.read(w, {"set": s})["deadline"] == 1000


# §4.3: a later question replaces the time to reply by, and the pause keeps its start
def test_a_later_question_keeps_the_pauses_start():
    w, t = S.send(base(), "ana", ANA, BO, "x", deadline=1000)
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w, _ = S.send(w, "bo", BO, ANA, "which?", about=t, reply_by=100)
    w, _ = S.send(S.tick(w, 50), "bo", BO, ANA, "and which?", about=t, reply_by=300)
    w, _ = S.send(S.tick(w, 100), "ana", ANA, BO, "this one", about=t)
    assert S.read(w, {"task": t})["deadline"] == 1000 + 150


# §6.7 repeats: the same digest about the same fact; about another fact it is no repeat
def test_the_same_words_about_another_fact_are_no_repeat():
    w = base()
    w, a = S.send(w, "ana", ANA, BO, "first")
    w, b = S.send(w, "ana", ANA, BO, "second")
    w, _ = S.send(w, "ana", ANA, CY, "look at this", about=a)
    w, _ = S.send(w, "ana", ANA, CY, "look at this", about=b)
    assert code(S.send, w, "ana", ANA, CY, "look at this", about=a) == "repeat"


# §4.6: the generated table of what a head holds is the model's
def test_the_texts_table_of_what_a_head_holds_is_the_generators():
    table = spec.generated("heads")["heads"]
    assert table in spec.text()


# §2: every act of a party names the seat it is made as, which it attends; the owner alone names none
def test_an_act_that_names_no_seat_or_one_its_author_does_not_attend_is_refused_not_holder():
    w, t = S.send(base(), "ana", ANA, BO, "x")
    assert code(S.take, w, "bo", t) == "not_holder"
    assert code(S.take, w, "bo", t, as_seat=CY) == "not_holder"
    assert code(S.cancel, w, "ana", t) == "not_holder"
    assert code(S.rule, w, "ana", "role", "lock") == "not_holder"
    assert S.rule(w, "owner", "role", "lock").entries[-1]["author"]["seat"] is None


# §13: a hold's token for each principal acting under it; a door's wait and whether it pushes; a set's detail and reason
def test_the_reads_of_a_holds_tokens_a_doors_wait_and_a_sets_detail_and_reason():
    w = S.rule(base(), "owner", "role", "lock")
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    assert set(S.read(w, {"hold": b})["token"]) == {"bo"}
    w, r = S.take(w, "runtime", "agent", "run")
    w = S.door(w, "runtime", r, push=True, wait=20)
    assert {k: S.read(w, {"door": r})[k] for k in ("wait", "push")} == {"wait": 20, "push": True}
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    w, s = S.send(w, "ana", ANA, ("review", "space"), "two", copies=2, line={"n": 2})
    for p, c in zip(("bo", "cy"), S.read(w, {"set": s})["copies"]):
        w, _ = S.take(w, p, c, as_seat=("agent", p))
        w = S.refuse(w, p, c, as_seat=("agent", p))
    assert (S.read(w, {"set": s})["detail"], S.read(w, {"set": s})["reason"]) == ("stop", "failed")


# ---------------------------------------------------------------- two judged clauses, a revoke since an entry, a closed task
def two_clauses(w):
    """Two judged clauses in force on sends, each over its own kind and its own judge."""
    w = judged(w)
    w = S.rule(w, "owner", "role", "judge2", eligible="any")
    w, _ = S.take(w, "di", "judge2", "space", as_seat=DI)
    w = S.rule(w, "owner", "judged kind", "kind2", statement="is kind", planted=[("d1", True), ("d0", False)],
               role="judge2")
    w = S.rule(w, "owner", "judged clause", "c2", kind="kind2", reads_for="gate", accepts={"m1": 0.5})
    w = S.witness(w, "di", DI, kind="kind2", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "di", DI, kind="kind2", digest="d0", belief=0.1, by="m1")
    return S.rule(w, "owner", "enforce", "c2")


# §6.4: every judged clause in force covers the act: it waits on each, and the first that stops it stops it
def test_an_act_under_two_judged_clauses_waits_until_each_has_passed():
    w = two_clauses(base())
    w, g = S.send(w, "ana", ANA, BO, "x")
    d = w.judged["waits"][g]["digest"]
    w = S.witness(w, "cy", CY, kind="safe", digest=d, belief=0.9, by="m1")
    assert S.read(w, {"gated": g})["state"] == "waiting" and w.judged["waits"][g]["clause"] == "c2"
    w = S.witness(w, "di", DI, kind="kind2", digest=d, belief=0.9, by="m1")
    assert S.read(w, {"gated": g})["state"] == "passed"


def test_the_first_judged_clause_that_stops_an_act_stops_it():
    w = S.rule(two_clauses(base()), "owner", "role", "reviewer", eligible="any")
    w, _ = S.take(w, "bo", "reviewer", "space", as_seat=BO)
    w, g = S.send(w, "ana", ANA, CY, "x")
    d = w.judged["waits"][g]["digest"]
    w = S.witness(w, "bo", BO, kind="safe", digest=d, settles=False, reason="no")
    assert S.read(w, {"gated": g})["state"] == "ended" and not [t for t in w.tasks.values() if t["to"] == CY]


# §10: a revoke voids a principal's records since the entry it names, judged records included
def test_a_revoke_since_an_entry_voids_only_the_records_made_from_it():
    w = base()
    w, t1 = S.send(w, "ana", ANA, BO, "one")
    w = S.witness(w, "di", DI, t1)
    since = w.entries[-1]["revision"] + 1
    w, t2 = S.send(w, "ana", ANA, BO, "two")
    w = S.witness(w, "di", DI, t2)
    w = S.revoke(w, "owner", "di", since=since)
    assert [S.read(w, {"record": r})["counts"] for r in ("r1", "r2")] == [True, False]
    w2 = S.revoke(judged(base()), "owner", "cy", since=10 ** 6)
    assert not w2.judged["voided"] and S.revoke(judged(base()), "owner", "cy").judged["voided"]


# §8.1: an act on a thing that has closed is refused `closed`
def test_an_amend_of_a_closed_task_and_an_addition_to_a_closed_ask_are_refused_closed():
    w, t = S.send(base(), "ana", ANA, BO, "x", deadline=100)
    w = S.answer(w, "bo", t, as_seat=BO)
    assert code(S.amend, w, "ana", t, 200, as_seat=ANA) == "closed"
    w, s = S.ask(w, "ana", ANA, BO, "q", expected=[BO], line={"n": 1})
    w = S.answer(w, "bo", s, as_seat=BO)
    assert code(S.ask, w, "ana", ANA, add_to=s, members=[CY]) == "closed"


# §8.1's order for an approval: `closed`, `not_distinct`, `no_power`, each once
def test_an_approval_of_a_plan_is_not_distinct_by_its_author_and_no_power_by_anyone_else():
    w, p = S.send(base(), "ana", ANA, [BO, CY], "planned", plan=True)
    g = w.plans[(ANA, p["plan"])]["gid"]
    assert code(S.witness, w, "ana", ANA, g) == "not_distinct"
    assert code(S.witness, w, "owner", None, g) == "no_power"


# §12: the scope's owner amends a role another declared; §4.6: a task set aside is served to the owner's seat
def test_the_owner_amends_a_role_another_declared():
    w = S.rule(base(), "ana", "role", "lock", places=2, as_seat=ANA)
    w = S.rule(w, "owner", "role", "lock", places=1)
    assert w.roles["lock"]["places"] == 1


def test_a_task_set_aside_is_served_to_the_scopes_owner_seat():
    w, t = S.send(base(releases=1), "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.release(w, "bo", t, as_seat=BO)
    assert {"word": "aside", "fact": t} in S.read(w, {"head": "owner"})            # a head's items are named fields (§13)


# ---------------------------------------------------------------- who may act, and what a release leaves
# §3.3 rule 4: a hold is released by its holder's own act; one who attends its seat by another hold may not release it
def test_a_registration_is_released_only_by_its_own_principal_not_by_one_whose_region_covers_its_seat():
    w = S.rule(base(), "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    w, _ = S.take(w, "svc", "workflow", "run")
    w, mine = S.take(w, "p2", "workflow", "run/a")
    assert code(S.release, w, "svc", mine, as_seat=("workflow", "run/a")) == "not_holder"
    assert not S.read(S.release(w, "p2", mine, as_seat=("workflow", "run/a")), {"hold": mine})["live"]


# §4.4: a task taken on stays open in the seat's name after a release; one never taken on is unattended again
def test_a_release_leaves_a_task_taken_on_attended_and_one_never_taken_on_unattended():
    w, a = S.send(base(), "ana", ANA, BO, "on")
    w, b = S.send(w, "ana", ANA, BO, "off")
    for t in (a, b):
        w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.report(w, "bo", a, as_seat=BO)                             # a report on it takes it on
    w = S.release(S.release(w, "bo", a, as_seat=BO), "bo", b, as_seat=BO)
    assert (S.read(w, {"task": a})["unattended"], S.read(w, {"task": b})["unattended"]) == (False, True)


# §6.6: a measure grouped by a field, with how it treats the field's absence
def test_a_measure_grouped_by_a_field_counts_open_tasks_of_a_kind_and_says_how_it_treats_absence():
    w = S.rule(base(), "owner", "kind", "quote", fields={"line"})
    w, _ = S.send(w, "ana", ANA, BO, "a", kind="quote", fields={"line": "x"})
    w, _ = S.send(w, "ana", ANA, CY, "b", kind="quote", fields={"line": "x"})
    w, _ = S.send(w, "ana", ANA, DI, "c", kind="quote", fields={})
    assert code(S.read, w, {"measure": "quote", "by": "line"}) == "absence_unstated"
    assert S.read(w, {"measure": "quote", "by": "line", "absent": "skip"}) == {"x": 2}
    assert S.read(w, {"measure": "quote", "by": "line", "absent": "own group"}) == {"x": 2, None: 1}


# §6.3, §10: a revoke voids its principal's records only on what is still open; a task one of them closed stays closed
def test_a_revoke_voids_a_record_only_on_its_own_open_task():
    w, t1 = S.send(base(), "ana", ANA, BO, "one")
    w, t2 = S.send(w, "ana", ANA, BO, "two")
    w = S.witness(S.witness(w, "di", DI, t1), "di", DI, t2)
    w = S.answer(w, "bo", t1, as_seat=BO)                             # t1 closes; t2 stays open
    w = S.revoke(w, "owner", "di")
    assert [S.read(w, {"record": r})["counts"] for r in ("r1", "r2")] == [True, False]


# §6.4: a record serves every act that waits on its digest under a clause of its kind, in the order of their admission
def test_a_record_over_a_digest_two_waiting_acts_share_serves_both_in_their_order():
    w = judged(base())
    w, g1 = S.send(w, "ana", ANA, BO, "same words")
    w, g2 = S.send(w, "di", DI, BO, "same words")
    d = w.judged["waits"][g1]["digest"]
    assert w.judged["waits"][g2]["digest"] == d
    w = S.witness(w, "cy", CY, kind="safe", digest=d, belief=0.9, by="m1")
    passes = [e["effects"][0]["id"] for e in w.entries if e["act"] == "pass"]
    assert passes[-2:] == [g1, g2]


# §13: a post's message reads its author and its audience, in place of a party it is to
def test_a_posts_message_reads_its_author_and_its_audience():
    w, p = S.post(base(), "ana", ANA, ["bo", "cy"], "news")
    assert S.read(w, {"message": p}) == {"author": ANA, "to": None, "about": None, "kind": "post",
                                         "audience": ["bo", "cy"]}


# §6.3: a record stops counting when its witness's principal takes custody of a task opened under the thing
def test_a_record_over_a_task_stops_counting_when_its_witness_takes_a_task_opened_under_it():
    w, p = S.send(base(), "ana", ANA, BO, "the parent")
    w, _ = S.take(w, "bo", p, as_seat=BO)
    w = S.witness(w, "di", DI, p)
    w = S.pull(w, "bo", BO, "u", fetch=[p])
    w, c = S.send(w, "bo", BO, DI, "a part of it", turn="u")
    assert S.read(w, {"record": "r1"})["counts"]
    w, _ = S.take(w, "di", c, as_seat=DI)
    assert not S.read(w, {"record": "r1"})["counts"]


# §1.1: the table of entry forms lists every shape of author the code allows at each form
def test_the_entry_forms_table_lists_a_seat_that_parties_hold_wherever_the_code_allows_one():
    gen = spec.generator("entries")
    shapes = gen["shapes"]()
    held = "a party with a capacity: a seat that parties hold, or a grant"
    for word, states in (("answer", "`late`"), ("send", "`about`"), ("transfer", "taker"), ("witness", "nothing")):
        assert any(k[0] == word and k[2] == states and held in v for k, v in shapes.items()), word
    assert any(k[0] == "report" and k[2] == "`late`" and "a party at its agent's seat" in v for k, v in shapes.items())


# ---------------------------------------------------------------- records, digests and posts
# §4.4: a taking on at a seat that parties hold is not undone by a release, however the take was landed
def test_a_release_after_a_landed_take_at_a_seat_that_parties_hold_leaves_the_task_open_in_the_seats_name():
    w, t = S.send(team_of_two(), "ana", ANA, ("review", "space"), "x")
    w = S.release(w, "bo", t, as_seat=BO)                             # the release lands the take, which takes it on
    assert not S.read(w, {"task": t})["unattended"]
    w, u = S.send(w, "ana", ANA, ("review", "space"), "y")
    w, _ = S.take(w, "bo", u, as_seat=BO)
    w = S.release(w, "bo", u, as_seat=BO)
    assert not S.read(w, {"task": u})["unattended"]


def team_of_two():
    w = S.rule(base(), "owner", "role", "review", places=2, eligible="any")
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    return w


# §8.1 step 2: a retry under its id is answered with the outcome recorded with the act
def test_a_retry_of_a_gated_send_under_its_id_is_answered_gated():
    w, g = S.send(base(), "ana", ANA, BO, "x", gate="approval", id="i1")
    n = len(w.entries)
    w, g2 = S.send(w, "ana", ANA, BO, "x", gate="approval", id="i1")
    assert g2 == g and len(w.entries) == n and S.read(w, {"receipt": g})["outcome"] == "gated"
    w, t = S.send(w, "ana", ANA, CY, "y", id="i2")
    assert S.read(w, {"receipt": t})["outcome"] == "admitted"


# §6.4: a record that does not count for the clause tells nobody, whatever records came before it
def test_a_record_by_an_answerer_the_clause_does_not_accept_tells_nobody():
    w = judged(base())
    w, g = S.send(w, "ana", ANA, BO, "x")
    d = w.judged["waits"][g]["digest"]
    w = S.witness(w, "cy", CY, kind="safe", digest=d, belief=0.1, by="m1")      # accepted, below its floor: told
    told = [h for h in w.heads.get(ANA, []) if h[0] == "record-below-floor"]
    w = S.witness(w, "cy", CY, kind="safe", digest=d, belief=0.1, by="m9")      # not accepted: nobody is told
    assert len(told) == 1 and [h for h in w.heads.get(ANA, []) if h[0] == "record-below-floor"] == told


# §6.7: the spend on wakes is a line the owner's rule sets; the attribute the guards count by may be cleared
def test_the_owner_sets_the_spend_on_wakes_and_clears_the_attribute_the_guards_count_by():
    w = S.rule(base(), "owner", "limit", **{"spend on wakes": {"per_send": {"money": 1}}})
    assert w.wakes["spend"]["per_send"] == {"money": 1}
    w = S.rule(S.rule(w, "owner", "count_by", "org"), "owner", "count_by", None)
    assert w.counts["count_by"] is None


# §1.1: after a restore the revision goes on past every revision issued; the ends it makes are entries of their own
def test_a_restore_is_one_entry_then_the_end_of_each_hold_with_no_revision_skipped_between():
    w = S.backup(base())
    w, _ = S.take(w, "bo", "agent", "bo")                             # a revision issued after the backup
    top = w.entries[-1]["revision"]
    w = S.restore(w)
    after = [e for e in w.entries if e["revision"] > top]
    assert after[0]["act"] == "restore" and after[0]["revision"] == top + 1
    assert [e["revision"] for e in after] == list(range(top + 1, top + 1 + len(after)))
    assert {e["act"] for e in after[1:]} == {"end"}


# ---------------------------------------------------------------- settles, guards and restores
# §3.1: a seat whose places are `any` is never vacant
def test_a_seat_whose_places_are_any_is_never_vacant():
    w = S.rule(base(), "owner", "role", "files", places="any")
    assert S.read(w, {"seat": ("files", "src")})["vacant"] is False
    w = S.rule(w, "owner", "role", "lock")
    assert S.read(w, {"seat": ("lock", "r")})["vacant"] is True


# §4.7, §13: where a line counts each address apart, `counted` holds [seat, principal] for each
def test_counted_holds_seat_and_principal_where_a_line_counts_each_address_apart():
    """Where a line counts each address apart, a set's `counted` holds the seat and the principal of each answer.

    Scenario: ana, bo, cy and di attend their agents' seats; `workflow` declared, whose seats are its keys, matched by
    prefix, and svc registers `workflow/run`, which covers `workflow/run/a` and `workflow/run/b`. ana sends to both
    under the line `all`, and svc answers each copy as that copy's seat (§2, §4.7, §13).

    Expected behavior:
    - the set's `counted` reads `workflow/run/a` with svc, then `workflow/run/b` with svc.
    """
    w = S.rule(base(), "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    w, _ = S.take(w, "svc", "workflow", "run")
    a, b = ("workflow", "run/a"), ("workflow", "run/b")
    w, s = S.send(w, "ana", ANA, [a, b], "both", line={"n": "all"})
    for t in S.read(w, {"set": s})["copies"]:
        w = S.answer(w, "svc", t, as_seat=S.read(w, {"task": t})["to"])
    assert S.read(w, {"set": s})["counted"] == [[a, "svc"], [b, "svc"]]


# §1.1, §2: a send under a grant names the grant as its capacity
def test_a_send_under_a_grant_names_the_grant_as_its_capacity():
    w = base()
    w, gr = S.grant(w, "cy", "ana", {"send"}, as_seat=CY)
    w, _ = S.send(w, "ana", ANA, BO, "for cy", grant=gr)
    sent = [e for e in w.entries if e["act"] == "send"][-1]
    assert sent["author"] == {"principal": "ana", "seat": ANA, "capacity": gr}


# §6.4: of several persons' records that settle a digest, the latest decides
def test_the_latest_persons_settle_decides_a_later_act():
    w = S.rule(judged(base()), "owner", "role", "reviewer", places=2, eligible="any")
    for p in ("bo", "di"):
        w, _ = S.take(w, p, "reviewer", "space", as_seat=("agent", p))
    w, g = S.send(w, "ana", ANA, BO, "x")
    d = w.judged["waits"][g]["digest"]
    w = S.witness(w, "bo", BO, kind="safe", digest=d, settles=False, reason="no")
    w = S.witness(w, "di", DI, kind="safe", digest=d, settles=True, reason="yes after all")
    w, g2 = S.send(w, "ana", ANA, BO, "x")
    assert g2 not in w.gated or S.read(w, {"gated": g2})["state"] == "passed"


# ---------------------------------------------------------------- leases and the detail
# §3.2: a lease that states a silence and not that presence breaks it, a role with no scope, is broken by work or by
# a heartbeat that names the hold: its silence runs from the take or the last of them, its holder's presence aside
def test_a_lease_of_a_number_without_presence_runs_from_the_take_the_last_work_or_the_last_heartbeat():
    w = S.rule(base(), "owner", "role", "lease", lease=100)
    w, b = S.take(w, "bo", "lease", "r", as_seat=BO)
    assert S.read(S.courier(S.tick(w, 99)), {"hold": b})["live"]
    lapsed = S.courier(S.tick(w, 100))                              # bo attends its seat throughout: no matter
    assert (S.read(lapsed, {"hold": b})["ended"], S.read(lapsed, {"hold": b})["ended_at"]) == ("lapsed", 100)
    beat = S.heartbeat(S.tick(w, 60), "bo", b)
    w2, t = S.send(S.tick(w, 60), "cy", CY, ("lease", "r"), "for the hold")
    worked, _ = S.take(w2, "bo", t, as_seat=BO)                     # work under the hold: a take of its task
    for x in (beat, worked):
        assert S.read(S.courier(S.tick(x, 99)), {"hold": b})["live"]
        assert S.read(S.courier(S.tick(x, 100)), {"hold": b})["ended_at"] == 160


# ---------------------------------------------------------------- the three forms of read (§4.5, §13)
# §4.5: a task's or a set's detail is a word of the closed set, never a by-word of the model's code
def test_a_detail_reads_a_word_of_the_closed_set():
    w, s = S.send(base(), "ana", ANA, [BO, CY], "two", line={"n": 1})
    t1, t2 = S.read(w, {"set": s})["copies"]
    w = S.answer(w, "bo", t1, as_seat=BO)                           # the line is met; the close cancels the other copy
    assert S.read(w, {"set": s})["detail"] == "line met"
    assert (S.read(w, {"task": t1})["detail"], S.read(w, {"task": t2})["detail"]) == ("answer", "at the close")
    assert set(S.DETAIL.values()) - {None} == {"answer", "report", "attention", "declined", "failed", "gone",
                                              "at the close", "line met", "stop", "proceed", "escalate"}


def test_the_texts_definition_of_detail_names_exactly_the_closed_set():
    import re
    text = spec.text()
    sentence = re.search(r"A task's or a set's \*\*detail\*\*[^\n]*?Any other ending has none\.", text).group(0)
    assert set(re.findall(r"`([^`]+)`", sentence)) - {"completed", "refused", "canceled", "expired"} == \
        set(S.DETAIL.values()) - {None}


# §13 `{task}` `turn`: one form for no turn; a send's own `turn: none` stays in its entry's `declared`
def test_a_tasks_turn_is_the_turn_it_was_sent_under_or_none_in_one_form():
    from kernel.entry import stated
    w, t = S.send(base(), "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.pull(w, "bo", BO, "work", fetch=[t])
    w, a = S.send(w, "bo", BO, CY, "in the turn", turn="work")
    w, b = S.send(w, "bo", BO, DI, "under none", turn="none")
    sent = next(e for e in w.entries if any(f["id"] == b for f in e["effects"]))
    assert stated(sent)["turn"] == "none"                           # said, on the record
    assert [S.read(w, {"task": x})["turn"] for x in (a, b, t)] == ["work", None, None]


# §4.6, §13 `{head}`: each item is `{word, fact}`
def test_a_heads_items_are_named_fields():
    w, t = S.send(base(), "ana", ANA, BO, "x")
    assert S.read(w, {"head": BO}) == [{"word": "task", "fact": t}]


# ---------------------------------------------------------------- a pass reads its capacity and the repeats guard again
# §5: every pass reads its capacity and the repeats guard again before it is recorded: after a set, at a judged record
def _ended_by(w, g):
    from kernel.entry import brief
    return [brief(e)[2] for e in w.entries if brief(e)[:2] == ("end", g)]


def _team_capacity(w):
    w = S.rule(w, "owner", "role", "team", places=3)
    w, b = S.take(w, "bo", "team", "x", as_seat=BO)
    return w, b


def test_a_pass_after_a_set_reads_its_capacity_and_the_repeats_guard_again():
    w, s = S.ask(base(repeats=10), "ana", ANA, CY, "go?", expected=[CY], line={"n": 1})
    w, g1 = S.send(w, "ana", ANA, DI, "same", gate=("set", s))
    w, g2 = S.send(S.tick(w, 11), "ana", ANA, DI, "same", gate=("set", s))
    w = S.answer(w, "cy", s, as_seat=CY)                            # the set completes: g2 waits saying the same
    assert _ended_by(w, g1) == ["repeat"] and S.read(w, {"gated": g2})["state"] == "passed"
    w, b = _team_capacity(base())
    w, s = S.ask(w, "ana", ANA, CY, "go?", expected=[CY], line={"n": 1})
    w, g = S.send(w, "bo", BO, DI, "under the team", capacity=b, gate=("set", s))
    w = S.answer(S.release(w, "bo", b, as_seat=BO), "cy", s, as_seat=CY)
    assert _ended_by(w, g) == ["capacity_gone"] and not [t for t in w.tasks.values() if t["to"] == DI]


def test_a_judged_pass_reads_its_capacity_and_the_repeats_guard_again():
    w = judged(base(repeats=10))
    w, g1 = S.send(w, "ana", ANA, BO, "same")
    w, g2 = S.send(S.tick(w, 11), "ana", ANA, BO, "same")
    w = S.witness(w, "cy", CY, kind="safe", digest=w.judged["waits"][g1]["digest"], belief=0.9, by="m1")
    assert _ended_by(w, g1) == ["repeat"] and S.read(w, {"gated": g2})["state"] == "passed"
    w, b = _team_capacity(base())
    w = judged(w)
    w, g = S.send(w, "bo", BO, DI, "under the team", capacity=b)
    w = S.release(w, "bo", b, as_seat=BO)
    w = S.witness(w, "cy", CY, kind="safe", digest=w.judged["waits"][g]["digest"], belief=0.9, by="m1")
    assert _ended_by(w, g) == ["capacity_gone"] and not [t for t in w.tasks.values() if t["to"] == DI]


# ---------------------------------------------------------------- what a read shows
# §13 `{message}` `kind`: a send of a declared kind is a message of that kind
def test_a_message_of_a_declared_kind_reads_the_kinds_name():
    w = S.rule(base(), "owner", "kind", "note", fields={"line"})
    w, t = S.send(w, "ana", ANA, BO, "x", kind="note", fields={"line": "1"})
    assert S.read(w, {"message": w.tasks[t]["message"]})["kind"] == "note"
    w, t2 = S.send(w, "ana", ANA, CY, "y")
    assert S.read(w, {"message": w.tasks[t2]["message"]})["kind"] is None


# §9 clause 3: a hold's id, and a seat's count of holds begun, are kept with the ledger: a restore may make one again
def test_a_restore_makes_a_holds_id_again_and_never_a_tasks():
    w = S.rule(base(), "owner", "role", "desk")
    w = S.backup(w)
    w, b1 = S.take(w, "bo", "desk", "front", as_seat=BO)
    w, t1 = S.send(w, "ana", ANA, BO, "x")
    w = S.restore(w)
    w, again = S.take(w, "bo", "agent", "bo")                       # the restore ended every hold; take the seat again
    assert again == b1 and S.read(w, {"hold": again})["seat"] == ("agent", "bo")   # the desk's id, made again
    w, _ = S.take(w, "ana", "agent", "ana")
    w, b2 = S.take(w, "bo", "desk", "front", as_seat=BO)
    w, t2 = S.send(w, "ana", ANA, BO, "x")
    assert S.read(w, {"hold": b2})["generation"] == 1 and t2 != t1  # the seat's count, too; a task's id is never made again


# §1.1, §5: a gated act's `waits`: `approval`, or `[approval, principals]` where its gate names its witnesses
def test_a_gated_acts_waits_is_approval_or_approval_and_its_witnesses():
    from kernel.entry import stated
    w, _ = S.send(base(), "ana", ANA, BO, "x", gate="approval")
    assert stated(w.entries[-1])["waits"] == "approval"
    w, _ = S.send(base(), "ana", ANA, BO, "x", gate=("approval", {"cy", "bo"}))
    assert stated(w.entries[-1])["waits"] == ("approval", {"bo", "cy"})
    w, _ = S.send(base(), "ana", ANA, BO, "x", gate=("approval", set()))
    assert stated(w.entries[-1])["waits"] == "approval"


# §1.1, §5: an approval gate that names no one is written in the record as a bare approval, never with an empty list
def test_an_approval_gate_that_names_no_one_is_written_approval_in_its_entry():
    """`waits` is `approval`, or `[approval, <principals>]` where the gate names its witnesses (§5): a gate that names
    no one, as the wire's `{"approval": []}` reads, names none, so its entry says `approval`, as a bare gate's does.

    Scenario: ana sends bo a message gated on an approval that names no one, then one gated on a bare approval.

    Expected behavior:
    - each gated entry states `waits` as `approval`, the two alike.
    """
    from kernel.entry import stated
    w, _ = S.send(base(), "ana", ANA, BO, "x", gate=("approval", set()))
    w, _ = S.send(w, "ana", ANA, BO, "y", gate="approval")

    assert [stated(e)["waits"] for e in w.entries[-2:]] == ["approval", "approval"]


# §5: at a pass, the repeats guard is read before the `pass` entry, which it stops; the caps after it, as tasks open
def test_at_a_pass_repeats_is_read_before_the_pass_entry_and_the_caps_after_it():
    from kernel.entry import brief
    w, g1 = S.send(base(), "ana", ANA, BO, "same", gate="approval", expires=10 ** 6)
    w, g2 = S.send(S.tick(w, 86401), "ana", ANA, BO, "same", gate="approval", expires=10 ** 6)
    n = len(w.entries)
    w = S.witness(w, "owner", None, g1)                             # g2 says the same and counts: g1 ends, no pass
    assert [brief(e)[:2] for e in w.entries[n:]] == [("witness", g1), ("end", g1)]
    w, g = S.send(base(unattended=0), "ana", ANA, BO, "x", gate="approval")
    n = len(w.entries)
    w = S.witness(w, "owner", None, g)                              # the cap is met after the pass, as the task opens
    assert [brief(e)[0] for e in w.entries[n:]] == ["witness", "pass", "send", "gate"]


# §9 clause 11: an epoch, one more than the last, starts at a `rule` applying a plan and at a field made required
def test_an_epoch_starts_at_an_applied_plan_and_at_a_required_field_and_at_no_other_rule():
    from kernel import names as N
    from kernel.entry import brief, stated
    w = S.rule(base(), "owner", "kind", "note", fields={"line"})
    w = S.rule(w, "owner", "apply", digest="sha:1", commit="c1")
    assert brief(w.entries[-1])[-2:] == ("apply", 2) and N.epoch_record(w, 2) == dict(applied_by="owner", commit="c1",
                                                                                        digest="sha:1")
    w = S.rule(w, "owner", "role", "desk")                          # another rule: no epoch
    w = S.rule(w, "owner", "required", "note", field="line")
    assert brief(w.entries[-1])[-2:] == ("epoch", 3)
    w = S.rule(w, "owner", "apply", digest="sha:2")
    assert N.epoch_record(w, 4) == dict(applied_by="owner", commit=None, digest="sha:2") and stated(w.entries[-1])["commit"] is None


# ---------------------------------------------------------------- epochs and keepalive
# §3.2's `keepalive`: `yes` by default; with `no`, a heartbeat that names the hold breaks no silence, and only work does
def test_keepalive_no_drops_the_heartbeat_and_work_alone_breaks_the_lease():
    w = S.rule(base(), "owner", "role", "lease", lease=100, keepalive=False)
    w, b = S.take(w, "bo", "lease", "r", as_seat=BO)
    beat = S.heartbeat(S.tick(w, 60), "bo", b)
    assert S.read(S.courier(S.tick(beat, 40)), {"hold": b})["ended_at"] == 100
    w2, t = S.send(S.tick(w, 60), "cy", CY, ("lease", "r"), "for the hold")
    worked, _ = S.take(w2, "bo", t, as_seat=BO)
    assert S.read(S.courier(S.tick(worked, 99)), {"hold": b})["live"]


# §13 `late`: for a set of copies, the answers that came after their copy ended; a detached copy's answer is its ending
def test_a_sets_late_holds_answers_after_their_copy_ended_and_not_a_detached_copys_answer():
    for rest, late in (("detach", []), ("cancel", ["cy"])):
        w, s = S.send(base(), "ana", ANA, [BO, CY], "both", line={"n": 1}, rest=rest)
        t_bo, t_cy = S.read(w, {"set": s})["copies"]
        w = S.answer(w, "bo", t_bo, as_seat=BO)                     # the line is met: the set closes
        w = S.answer(w, "cy", t_cy, as_seat=CY)                     # after the close
        assert S.read(w, {"set": s})["late"] == late and S.read(w, {"set": s})["counted"] == [[BO, "bo"]]
        assert S.read(w, {"task": t_cy})["ending"] == ("completed" if rest == "detach" else "canceled")


# ---------------------------------------------------------------- late holds and retries
# §8.1 step 2: a retry of a gated send is answered with its recorded outcome and what became of it, at three moments
def test_a_retry_of_a_gated_send_before_its_pass_after_it_and_after_it_expired():
    w, g = S.send(base(), "ana", ANA, BO, "x", gate="approval", id="i1", expires=50)
    w2, r = S.send(w, "ana", ANA, BO, "x", gate="approval", id="i1", expires=50)          # before its pass
    assert r == g and S.read(w2, {"receipt": r})["outcome"] == "gated"
    w3 = S.witness(w, "owner", None, g)
    w3, r = S.send(w3, "ana", ANA, BO, "x", gate="approval", id="i1", expires=50)         # after its pass
    assert r in w3.tasks and S.read(w3, {"receipt": r})["outcome"] == "gated"
    w4 = S.courier(S.tick(w, 50))
    w4, r = S.send(w4, "ana", ANA, BO, "x", gate="approval", id="i1", expires=50)         # after it expired
    assert r == g and S.read(w4, {"receipt": r})["outcome"] == "gated"
    assert S.read(w4, {"gated": g})["state"] == "expired"


# §8.4 rule 7, §13: a gated send's wake reads `at the pass` on the gated act; its pass's task carries the decision
def test_a_gated_sends_wake_is_decided_at_its_pass_on_the_task_it_opened():
    w = base()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.card(w, "runtime", b, wakeable=True)
    w, g = S.send(w, "ana", ANA, ("agent", "run"), "x", gate="approval", wake=True)
    assert S.read(w, {"receipt": g})["wake"] == {"decision": "at the pass", "why": None}
    w = S.witness(w, "owner", None, g)
    t = [k for k, x in w.tasks.items() if x["to"] == ("agent", "run")][0]
    assert S.read(w, {"receipt": t})["wake"] == {"decision": "granted", "why": None}


# ---------------------------------------------------------------- wakes and selections at a pass
# §13's rows: a selection's message is to its list of seats; what a selection opened carries no outcome
def test_a_selections_message_is_to_its_seats_and_what_it_opened_carries_no_outcome():
    w, s = S.send(base(), "ana", ANA, [BO, CY], "both", line={"n": 1})
    m = [x for x in w.messages if w.messages[x].get("to") == (BO, CY)]
    assert m and S.read(w, {"message": m[0]})["to"] == (BO, CY)
    assert S.read(w, {"receipt": s}) is None
    w, ts = S.send(w, "ana", ANA, [BO, CY], "each")
    assert all(S.read(w, {"receipt": t}) is None for t in ts)


# §13's row: a wake a gated send asked for reads `at the pass` until its pass decides it
def test_a_gated_sends_wake_reads_at_the_pass_until_it_passes():
    w = base()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.card(w, "runtime", b, wakeable=True)
    w, g = S.send(w, "ana", ANA, ("agent", "run"), "x", gate="approval", wake=True)
    assert S.read(w, {"receipt": g})["wake"]["decision"] == "at the pass"


# §2: a party's approval of a gated act, and an addition to an ask, are made as a seat it attends
def test_a_partys_approval_and_an_addition_to_an_ask_with_no_seat_are_refused_not_holder():
    w, g = S.send(base(), "ana", ANA, BO, "x", gate=("approval", {"cy"}))
    assert code(S.witness, w, "cy", None, g) == "not_holder"
    assert S.read(S.witness(w, "cy", CY, g), {"gated": g})["state"] == "passed"
    w2, g2 = S.send(base(), "ana", ANA, BO, "y", gate="approval")
    assert S.read(S.witness(w2, "owner", None, g2), {"gated": g2})["state"] == "passed"   # the owner acts as no seat
    w, s = S.ask(base(), "ana", ANA, BO, "q", expected=[BO], line={"n": 1})
    assert code(S.ask, w, "ana", None, add_to=s, members=[CY]) == "not_holder"
    w, _ = S.ask(w, "ana", ANA, add_to=s, members=[CY])
    assert S.read(w, {"set": s})["expected"] == [BO, CY]


# §13: the generated table of what each read returns names every field the surface gives, and is the model's
def test_the_texts_table_of_what_each_read_returns_is_the_generators():
    table = spec.generated("reads")["reads"]
    assert table in spec.text()


# §6.4: the generated table of what the courier does at a judged gate is the model's
def test_the_texts_table_of_what_the_courier_does_at_a_judged_gate_is_the_generators():
    table = spec.generated("judged_gate")["judgedtime"]
    assert table in spec.text()


# §13: the generated table of the places that read two ways is the model's
def test_the_texts_table_of_the_places_that_read_two_ways_is_the_generators():
    table = spec.generated("two_ways")["twoway"]
    assert table in spec.text()


# §1.1: the generated table of what each act records, in order, is the model's
def test_the_texts_table_of_what_each_act_records_is_the_generators():
    table = spec.generated("sequences")["sequences"]
    assert table in spec.text()


# ---- the kit's reads name no reader; a record over a task is named by its entry (§1.1, §8.3, §13) ----
def test_a_read_of_a_hold_whose_holder_nobody_attends_is_answered_whole():
    """A read of the kit names no reader: a hold whose holder no principal attends is read whole, as the plane holds it.

    Scenario: bo's seat takes the lock `lock/r`, whose role states no lease, and bo then releases his registration of
    `agent/bo`, so no principal attends the lock's holder. The lock is read with no reader (§8.3, §13).

    Expected behavior:
    - the read gives the lock's seat, `agent/bo` as its holder, live, at generation 1, of one unit, with no principal
      acting under it.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, reg = S.take(w, "bo", "agent", "bo")
    w = S.rule(w, "owner", "role", "lock")
    w, lock = S.take(w, "bo", "lock", "r", as_seat=BO)
    w = S.release(w, "bo", reg, as_seat=BO)
    assert S.read(w, {"hold": lock}) == dict(seat=("lock", "r"), holder=BO, live=True, ended=None, ended_at=None,
                                             generation=1, units=1, token={})


def test_a_record_over_a_task_is_named_by_its_entry_and_read():
    """A record over a task is named by the entry of the `witness` that made it, after the task, and is read as a fact.

    Scenario: the agents' role carries the power to witness. ana sends bo a task, and di, who never held it, witnesses
    it: a record over the task (§1.1, §1.2, §6.3, §13).

    Expected behavior:
    - the witness's entry names the task, then the record;
    - the record reads the task it is over, di as its witness, and that it counts.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "di"):
        w, _ = S.take(w, p, "agent", p)
    w, t = S.send(w, "ana", ANA, BO, "the report")
    w = S.witness(w, "di", DI, t)
    effects = w.entries[-1]["effects"]
    assert [f["kind"] for f in effects] == ["task", "record"] and effects[0]["id"] == t
    assert S.read(w, {"record": effects[1]["id"]}) == {"task": t, "witness": "di", "counts": True}


def test_a_message_about_a_fact_that_is_no_task_set_or_message_is_refused_and_told_to_a_stranger_as_no_fact():
    """A send about a fact of a kind that is no task, set or message is refused under a code of its own where its
    sender may see the fact, and where it may not, as one whose `about` is the id of no fact: a lookup that missed, a
    seat's address or a declared name included.

    Scenario: under no line of §6.7, `agent` declared with the power to witness, and `review` with one place; ana, bo,
    cy and di attend their own seats, and bo holds `review/space` as `agent/bo`; ana sends bo a task, which cy
    witnesses, sends bo a message that waits for an approval, and grants bo `send`. Each fact is then the `about` of a
    send by a party that may see it: bo's about his hold, ana's about the waiting act and the grant, and cy's about
    her record; and of a send by di, who may see none of them. ana also sends about `t99`, an id that names nothing,
    `agent/bo`, a seat's address, and `review`, a declared name (§4.3: a message is about a task, a set or a message
    alone, which `about` names by its id; §8.1, "Whose before what": a fact its sender may not see is answered as an
    id that names nothing).

    Expected behavior:
    - each send by a party that may see the fact is refused `not_a_thread`;
    - each send by di is refused `no_such_fact`, with the same details, the id named aside, as ana's about `t99`;
    - each send about the id that names nothing, the seat's address and the declared name is refused `no_such_fact`.
    """
    ana, bo, cy, di = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    w = S.rule(w, "owner", "role", "review", eligible="any")
    for p in ("ana", "bo", "cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    w, hold = S.take(w, "bo", "review", "space", as_seat=bo)
    w, t = S.send(w, "ana", ana, bo, "a task")
    w = S.witness(w, "cy", cy, t)
    record = w.evidence[-1]["id"]
    w, waiting = S.send(w, "ana", ana, bo, "needs approval", gate="approval")
    w, grant = S.grant(w, "ana", "bo", {"send"}, as_seat=ana)

    def told(principal, seat, about):
        with pytest.raises(Refused) as r:
            S.send(w, principal, seat, ana if seat != ana else bo, "about it", about=about)
        return r.value.code, sorted((k, "<id>" if v == about else v) for k, v in r.value.details.items())
    seen = [told("bo", bo, hold), told("ana", ana, waiting), told("ana", ana, grant), told("cy", cy, record)]
    assert [c for c, _ in seen] == ["not_a_thread"] * 4
    unseen = {repr(told("di", di, about)) for about in (hold, waiting, grant, record, "t99")}
    assert unseen == {repr(("no_such_fact", [("about", "<id>")]))}
    assert {told("ana", ana, about)[0] for about in ("t99", "agent/bo", "review")} == {"no_such_fact"}


def test_a_message_about_a_thread_is_refused_as_about_no_fact_from_a_seat_that_does_not_see_it():
    """A message about a task, a set or a message from a seat that may see it opens a task of its own, though that
    seat is neither of the task's two; from a seat that may not see it, it is refused as one about an id that names
    nothing, and records nothing.

    Scenario: under no line of §6.7, ana, bo, cy, di and eve attend their own seats, and eve holds `review/space` as
    `agent/eve`. ana sends bo a task, and asks `agent/bo`, expecting `agent/cy`, with the escalation `agent/di`; ana
    sends `review/space` a task, which eve takes and gives back, and eve then releases her hold. Each thread is then
    the `about` of a send to `agent/zed`, a third party: bo's about the task and the ask's message, cy's about the set, and eve's
    about the task she held; and di's about each of the task, the set and the ask's message (§8.3: a task is seen by
    its sender's seat, its seat and each seat that holds it, and by the seat a principal held its custody as; a set by
    the seat it was sent as and an ask's seats, the escalation's not until it is put (§4.7); a message by the seat it was said as, the seat it is to
    and its audience; §8.1, "Whose before what").

    Expected behavior:
    - each send by bo, cy and eve opens a task of its own, about the thread it names;
    - each send by di is refused `no_such_fact`, and records nothing.
    """
    ana, bo, cy, di, eve = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di"), ("agent", "eve")
    zed = ("agent", "zed")
    w = S.space(**NO_LINES)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", eligible="any")
    for p in ("ana", "bo", "cy", "di", "eve"):
        w, _ = S.take(w, p, "agent", p)
    w, hold = S.take(w, "eve", "review", "space", as_seat=eve)
    w, t = S.send(w, "ana", ana, bo, "a task")
    w, asked = S.ask(w, "ana", ana, bo, "agree?", expected=[cy], line={"n": 1}, escalation=[di])
    w, held = S.send(w, "ana", ana, ("review", "space"), "for the desk")
    w, _ = S.take(w, "eve", held, as_seat=eve)
    w = S.release(w, "eve", held, as_seat=eve)
    w = S.release(w, "eve", hold, as_seat=eve)
    message = w.sets[asked]["message"]

    for principal, seat, about in (("bo", bo, t), ("bo", bo, message), ("cy", cy, asked), ("eve", eve, held)):
        w2, opened = S.send(w, principal, seat, zed, "about it", about=about)
        assert (w2.tasks[opened]["about"], w2.tasks[opened]["to"]) == (about, zed)
    for about in (t, asked, message):
        with pytest.raises(Refused) as r:
            S.send(w, "di", di, zed, "about it", about=about)
        assert r.value.code == "no_such_fact" and (r.value.world is None or r.value.world.entries == w.entries)
