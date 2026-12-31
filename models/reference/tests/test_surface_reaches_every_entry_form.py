# SPDX-License-Identifier: Apache-2.0
"""Every form of entry in §1.1's generated table is recorded by some run made through the surface alone
(`kernel/surface.py`): the runs below, and the refusal runs of `test_surface_reaches_every_code.py`. A form the
surface cannot reach is listed in UNREACHED with why."""
import os
import pathlib
import sys

from kernel import surface as S
from kernel.world import PLANE, Refused, World

import test_surface_reaches_every_code as CODES
from test_surface_reaches_every_code import ANA, BO, CY, DI, REVIEW, held, space

import spec

GEN = spec.generator("entries")
UNREACHED = {
    ("reveal", "the plane", "reader", "fact"): "`reveal` awaits the model (§13, the rules awaiting the model)",
    ("wake", "the plane", "seat, decision", "fact"):
        "a notice that a subscription serves: the text gives no input that makes a subscription (§8.4 rule 7)",
}


AUTHORS = []
KERNEL = pathlib.Path(os.path.realpath(os.path.dirname(os.path.abspath(S.__file__))))


def _recorded(fn):
    """What `fn` records, each entry with the place in the model's code that recorded it."""
    made = []
    real = World.entry

    def entry(self, author, act, *a, **k):
        f = sys._getframe(1)                           # the nearest caller in the model's kernel, however deep
        while f is not None and (pathlib.Path(os.path.realpath(f.f_code.co_filename)).parent != KERNEL or f.f_code.co_name == "entry"):
            f = f.f_back
        out = real(self, author, act, *a, **k)
        e = self.entries[-1]
        made.append((pathlib.Path(f.f_code.co_filename).stem, f.f_lineno, e["act"],
                     "the plane" if e["author"] == "plane" else "a party"))
        AUTHORS.append((e, {r: d.get("scope") for r, d in self.roles.items()}))
        return out
    World.entry = entry
    try:
        fn()
    except Refused:
        pass
    finally:
        World.entry = real
    return made


RUN = ("agent", "run")


def registered(push=False, **card):
    """A space with a runtime registered at ("agent", "run"), its door and its card."""
    w = space()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.card(w, "runtime", b, **card)
    return S.door(w, "runtime", b, push=push), b


def judged(on_silence="stop", wait=60, aim="send"):
    """A judged kind with a judge `cy` at the seat ("judge", "space"), and a clause that gates sends, in force."""
    w = S.rule(CODES.judged_space(), "owner", "role", "reviewer", eligible="any")
    w, _ = S.take(w, "cy", "judge", "space", as_seat=CY)
    w, _ = S.take(w, "di", "reviewer", "space", as_seat=DI)
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5}, on_silence=on_silence,
               wait=wait, aim=aim)
    w = S.witness(w, "cy", CY, kind="safe", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "cy", CY, kind="safe", digest="d0", belief=0.1, by="m1")
    return S.rule(w, "owner", "enforce", "c")


def runs():
    later = {**CODES.misstated(), **CODES.unmarked()}
    r = {code: run for code, run in CODES.scenarios().items() if code not in later}

    def life_of_a_task():
        w, t = held(space())
        w, m = S.post(w, "bo", BO, t, "progress")
        w = S.report(w, "bo", t, as_seat=("agent", "bo"))
        w = S.report(w, "bo", t, completion=True, as_seat=("agent", "bo"))
        w = S.witness(w, "cy", CY, t)
        w, t2 = S.send(w, "ana", ANA, BO, "declined")
        return S.refuse(w, "bo", t2, as_seat=("agent", "bo"))
    r["life_of_a_task"] = life_of_a_task

    def at_a_seat_that_parties_hold():
        """The same acts where the task is at a seat that parties hold: each lands its take, as the holder's agent's
        seat with the shared seat as its capacity; and the turn that fetched one is attended as the agent's seat whose
        registration pulled it, with no capacity (§1.1, §2, §4.6)."""
        w = space()
        made = []
        for content, act in (("a", "join"), ("b", "report"), ("c", "complete"), ("d", "answer"), ("e", "refuse"),
                             ("f", "release"), ("g", "attend")):
            w, t = S.send(w, "ana", ANA, REVIEW, content)
            made.append(t)
            if act == "join":
                w, _ = S.send(w, "bo", BO, ANA, "about it", about=t)
            elif act == "report":
                w = S.report(w, "bo", t, as_seat=BO)
            elif act == "complete":
                w = S.report(w, "bo", t, completion=True, as_seat=BO)
            elif act == "answer":
                w = S.answer(w, "bo", t, as_seat=BO)
            elif act == "refuse":                     # at a seat that parties hold, a refusal is its custodian's
                w, _ = S.take(w, "bo", t, as_seat=BO)
                w = S.refuse(w, "bo", t, as_seat=BO)
            elif act == "release":
                w, _ = S.take(w, "bo", t, as_seat=BO)
                w = S.release(w, "bo", t, as_seat=BO)
            else:
                w, _ = S.take(w, "cy", t, as_seat=CY)
                w = S.cursor(S.pull(w, "cy", REVIEW, "u", fetch=[t], as_seat=CY), "cy", t)
                w = S.attend(w, "cy", CY, "u")
        return w
    r["at_a_seat_that_parties_hold"] = at_a_seat_that_parties_hold

    def a_declarers_and_a_named_witnesss_acts():
        """The acts a party other than the owner makes under its own power: a role it declares and amends, its seat's
        offer and a hold's revoke; and a named witness's approval (§3.2, §5, §12)."""
        w = S.rule(space(), "ana", "role", "lock", as_seat=ANA)
        w = S.rule(w, "ana", "role", "lock", places=2, as_seat=ANA)
        w = S.assign(w, "ana", "lock", "r", "bo", as_seat=ANA)
        w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
        w = S.revoke(w, "ana", b, ground="policy", as_seat=ANA)
        w, g = S.send(w, "ana", ANA, BO, "x", gate=("approval", {"cy"}))
        return S.witness(w, "cy", CY, g)
    r["a_declarers_and_a_named_witnesss_acts"] = a_declarers_and_a_named_witnesss_acts

    def amend_and_take_the_offer():
        w, t = held(space())
        w = S.amend(w, "ana", t, 10 ** 6, as_seat=("agent", "ana"))                                # a later deadline holds at once
        w = S.amend(w, "ana", t, 10, as_seat=("agent", "ana"))                                     # an earlier one is an offer
        return S.take(w, "bo", t, amend=True, as_seat=("agent", "bo"))
    r["amend_and_take_the_offer"] = amend_and_take_the_offer

    def a_message_about_a_task_and_its_question():
        w, t = held(space())
        w, _ = S.send(w, "bo", BO, ANA, "a question back", about=t, reply_by=5, turn="u")
        return S.courier(S.tick(w, 6))
    r["a_message_about_a_task_and_its_question"] = a_message_about_a_task_and_its_question

    def answers_late_and_in_time():
        w = space()
        w, s = S.ask(w, "ana", ANA, BO, "q", expected=[BO], line={"n": 1}, deadline=10)
        w, _ = S.ask(w, "ana", ANA, add_to=s, members=[CY])
        w, _ = S.answer(w, "bo", s, as_seat=BO, kind="yes"), None
        w, t = S.send(w, "ana", ANA, BO, "x")
        w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
        w = S.answer(w, "bo", t, as_seat=("agent", "bo"))
        w = S.answer(w, "bo", t, as_seat=("agent", "bo"))                                        # late: the task has ended
        w, s2 = S.ask(w, "ana", ANA, CY, "q2", expected=[CY], line={"n": 1}, deadline=5)
        w = S.courier(S.tick(w, 6))
        return S.answer(w, "cy", s2, as_seat=CY)
    r["answers_late_and_in_time"] = answers_late_and_in_time

    def a_completion_after_its_set_closed():
        w = space()
        w, s = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 1})
        a, b = w.sets[s]["copies"]
        w, _ = S.take(w, "bo", a, as_seat=("agent", "bo"))
        w, _ = S.take(w, "cy", b, as_seat=("agent", "cy"))
        w = S.report(w, "bo", a, completion=True, as_seat=("agent", "bo"))
        return S.report(w, "cy", b, completion=True, as_seat=("agent", "cy"))
    r["a_completion_after_its_set_closed"] = a_completion_after_its_set_closed

    def a_cancel_of_a_set():
        w = space()
        w, s = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 2})
        return S.cancel(w, "ana", s, as_seat=("agent", "ana"))
    r["a_cancel_of_a_set"] = a_cancel_of_a_set

    def defaults_of_an_ask():
        w = space()
        w, s = S.ask(w, "ana", ANA, BO, "may I?", expected=[BO], line={"n": 1}, deadline=10, default="escalate",
                     escalation=[CY])
        w, g = S.send(w, "ana", ANA, DI, "if yes", gate=("set", s))
        w = S.courier(S.tick(w, 11))                                     # escalate
        w = S.courier(S.tick(w, 11))                                     # the escalation expires: stop
        w, s3 = S.ask(w, "ana", ANA, BO, "may I?", expected=[BO], line={"n": 1})
        w, g3 = S.send(w, "ana", ANA, DI, "if yes", gate=("set", s3))
        return S.answer(w, "bo", s3, as_seat=BO, kind="yes")             # proceed: the act passes
    r["defaults_of_an_ask"] = defaults_of_an_ask

    def a_release_sets_aside_and_assign_redrives():
        w, t = held(space(releases=1))
        w = S.release(w, "bo", t, as_seat=("agent", "bo"))
        return S.assign(w, "owner", t)
    r["a_release_sets_aside_and_assign_redrives"] = a_release_sets_aside_and_assign_redrives

    r["assign_a_seat"] = lambda: S.assign(space(), "owner", "review", "space", "di")

    def a_transfer():
        w, t = held(space())
        return S.transfer(w, "bo", t, "di", as_seat=("agent", "bo"))
    r["a_transfer"] = a_transfer

    def approvals_and_what_a_pass_reads_again():
        w = space(repeats=10)
        w, g = S.send(w, "ana", ANA, BO, "x", gate="approval")
        w = S.witness(w, "owner", None, g)                               # it passes
        w, g2 = S.send(w, "ana", ANA, BO, "again", gate="approval")
        w, _ = S.send(S.tick(w, 11), "ana", ANA, BO, "again")            # past the line on repeats, as it waits
        w = S.witness(w, "owner", None, g2)                              # a repeat, read again at the pass: it ends
        b = [k for k, x in w.bindings.items() if x["role"] == "review" and x["holder"] == BO][0]
        w, g3 = S.send(w, "bo", BO, CY, "y", gate="approval", capacity=b)
        w = S.release(w, "bo", b, as_seat=("agent", "bo"))
        w = S.witness(w, "owner", None, g3)                              # its capacity is gone at the pass
        w, g4 = S.send(w, "ana", ANA, CY, "z", gate="approval")
        return S.revoke(w, "owner", "ana")                               # its author revoked: it ends
    r["approvals_and_what_a_pass_reads_again"] = approvals_and_what_a_pass_reads_again

    def under_a_grant():
        w = space()
        w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
        w, g = S.send(w, "bo", BO, CY, "for ana", grant=gr, gate="approval")
        w = S.witness(w, "owner", None, g)
        w, g2 = S.send(w, "bo", BO, DI, "for ana again", grant=gr, gate="approval")
        w = S.revoke(w, "ana", gr, as_seat=("agent", "ana"))
        return S.witness(w, "owner", None, g2)
    r["under_a_grant"] = under_a_grant

    def a_line_that_refuses_at_the_pass():
        w = space()
        w, g = S.send(w, "ana", ANA, BO, "x", gate="approval")
        w = S.rule(w, "owner", "limit", unattended=0, gated=0)
        return S.witness(w, "owner", None, g)
    r["a_line_that_refuses_at_the_pass"] = a_line_that_refuses_at_the_pass

    def a_plan_that_fails_at_its_apply():
        w = space()
        w, p = S.send(w, "ana", ANA, [BO, CY], "planned", plan=True)
        w = S.rule(w, "owner", "limit", selections=1)
        return S.apply(w, "ana", ANA, p["plan"])
    r["a_plan_that_fails_at_its_apply"] = a_plan_that_fails_at_its_apply

    def a_gated_task_starts_when_there_is_room():
        w = space(unattended=1, share=1)
        w, a = S.send(w, "ana", ANA, BO, "first")
        w, b = S.send(w, "ana", ANA, BO, "second")
        w, _ = S.take(w, "bo", a, as_seat=("agent", "bo"))
        w = S.report(w, "bo", a, completion=True, as_seat=("agent", "bo"))
        return S.courier(w)
    r["a_gated_task_starts_when_there_is_room"] = a_gated_task_starts_when_there_is_room

    def the_rules_of_a_space():
        w = space()
        w = S.rule(w, "owner", "meter", "minutes", recorders=("bo",))
        w = S.rule(w, "owner", "recorders", "money", recorders=("bo",))
        w = S.rule(w, "owner", "kind", "quote", fields={"line"})
        w = S.rule(w, "owner", "reader", "quote", reader="r", field="line")
        w = S.rule(w, "owner", "required", "quote", field="line")
        w = S.rule(w, "owner", "count_by", "org")
        return S.rule(w, "owner", "apply", digest="sha:1", commit="c1")
    r["the_rules_of_a_space"] = the_rules_of_a_space

    def a_restore():
        w = space()
        w = S.backup(w)
        return S.restore(w)
    r["a_restore"] = a_restore

    def a_door_hands_and_is_answered():
        w, b = registered()
        w, t = S.send(w, "ana", ANA, RUN, "x")
        w = S.courier(w)                                                 # handed
        w = S.courier(S.tick(w, 31))                                     # no reply: unknown, unreached
        w = S.courier(S.tick(w, 100))                                    # handed again
        w = S.reply(w, b, t, "taken")                                    # present again; taken
        return S.courier(S.tick(w, 86400))                               # taken and never fetched: taken back
    r["a_door_hands_and_is_answered"] = a_door_hands_and_is_answered

    def a_push_unsent():
        w, b = registered(push=True)
        w, t = S.send(w, "ana", ANA, RUN, "x")
        return S.unsent(S.courier(w), b)
    r["a_push_unsent"] = a_push_unsent

    def a_wake():
        w, b = registered(wakeable=True, arrivals_wake=True)
        w, t = S.send(w, "ana", ANA, RUN, "x")
        w = S.courier(w)
        return S.wake_reply(w, b, t, "ok")
    r["a_wake"] = a_wake

    def a_judged_gate():
        w = judged()
        w, g = S.send(w, "ana", ANA, BO, "d9")
        w = S.witness(w, "cy", CY, kind="safe", digest=w.judged["waits"][g]["digest"], belief=0.9, by="m1")
        w, g2 = S.send(w, "ana", ANA, BO, "another")
        w = S.witness(w, "di", DI, kind="safe", digest=w.judged["waits"][g2]["digest"], settles=False, reason="no")
        return w
    r["a_judged_gate"] = a_judged_gate

    def a_judged_gate_on_silence():
        w = judged(on_silence="escalate", wait=10)
        w, g = S.send(w, "ana", ANA, BO, "quiet")
        w = S.courier(S.tick(w, 11))
        w = S.courier(S.tick(w, 11))
        w2 = judged(on_silence="proceed", wait=10)
        w2, g2 = S.send(w2, "ana", ANA, BO, "quiet")
        return S.courier(S.tick(w2, 11))
    r["a_judged_gate_on_silence"] = a_judged_gate_on_silence

    def a_judged_clause_in_log():
        w = CODES.judged_space()
        w, _ = S.take(w, "cy", "judge", "space", as_seat=CY)
        w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
        w, t = S.send(w, "ana", ANA, BO, "logged")
        d = [x["digest"] for k, x in w.judged["waits"].items() if k[0] == "log"][0]
        return S.witness(w, "cy", CY, kind="safe", digest=d, belief=0.1, by="m1")
    r["a_judged_clause_in_log"] = a_judged_clause_in_log

    def a_cancel_naming_the_message_of_a_set():
        w = space()
        w, s = S.send(w, "ana", ANA, REVIEW, "two", copies=2, line={"n": 2})
        return S.cancel(w, "ana", w.sets[s]["message"], as_seat=ANA)
    r["a_cancel_naming_the_message_of_a_set"] = a_cancel_naming_the_message_of_a_set
    r.update(CODES.misstated())                    # after the runs above, so that each keeps its place in the kit

    def a_plan_that_passes_at_its_apply():         # after those too, for the same reason
        w = space()
        w, p = S.send(w, "ana", ANA, [BO, CY], "planned", plan=True)
        return S.apply(w, "ana", ANA, p["plan"])
    r["a_plan_that_passes_at_its_apply"] = a_plan_that_passes_at_its_apply

    def a_grant_whose_source_ends():
        """§2, §9 clause 9: the grantor releases the hold she granted in, and the plane ends the grant, stating
        `source`."""
        w = space()
        w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=ANA)
        return S.release(w, "ana", next(b for b, x in w.bindings.items() if x["holder"] == "ana"), as_seat=ANA)
    r["a_grant_whose_source_ends"] = a_grant_whose_source_ends

    def a_declarer_redrives_from_its_seat():
        """§4.5, §12: a role's declarer, as its own agent's seat, redrives a task of that role set aside."""
        w = S.rule(space(releases=1), "ana", "role", "svc", scope="key", eligible="any", as_seat=ANA)
        w, _ = S.take(w, "s1", "svc", "k")
        w, t = S.send(w, "bo", BO, ("svc", "k"), "x")
        w, _ = S.take(w, "s1", t, as_seat=("svc", "k"))
        w = S.release(w, "s1", t, as_seat=("svc", "k"))
        return S.assign(w, "ana", t, as_seat=ANA)
    r["a_declarer_redrives_from_its_seat"] = a_declarer_redrives_from_its_seat

    def a_door_answers_for_a_canceled_task():
        w, b = registered()
        w, t = S.send(w, "ana", ANA, RUN, "x")
        w = S.cancel(S.courier(w), "ana", t, as_seat=ANA)
        return S.reply(w, b, t, "refused")                               # its hand ends, and no task moves
    r["a_door_answers_for_a_canceled_task"] = a_door_answers_for_a_canceled_task
    r.update(CODES.unmarked())                     # last, for the same reason
    return r


def reached():
    sites = GEN["sites"]()
    seen, stray = set(), []
    for name, fn in runs().items():
        for stem, line, word, who in _recorded(fn):
            site = next((k for (m, a, b), k in sites.items() if m == stem and a <= line <= b), None)
            form = next((f for f in site or () if f[0] == word and f[1] == who), None)
            if form is None:
                stray.append((name, stem, line, word, who))
            else:
                seen.add(form)
    return seen, stray


def test_every_entry_recorded_through_the_surface_is_a_form_of_the_table():
    assert reached()[1] == []


def test_every_entry_recorded_through_the_surface_has_its_author_and_due_as_the_text_says():
    """§1.1, §2: a party's entry names the principal that acted, as an agent's seat that it attends (the owner acts in
    its own office, with no seat), any other seat only as a capacity, and no `due`; the plane's names when it was due."""
    del AUTHORS[:]
    reached()
    wrong = []
    for e, scope in AUTHORS:
        a = e["author"]
        if a == "plane":
            ok = e.get("due") is not None
        else:
            seat_ok = (a["seat"] is None and a["principal"] == "owner") or (
                isinstance(a["seat"], tuple) and scope.get(a["seat"][0]) == "key")
            cap_ok = a["capacity"] is None or scope.get(a["capacity"][0]) != "key"
            ok = a["principal"] is not None and seat_ok and cap_ok and "due" not in e
        if not ok:
            wrong.append((e["act"], a, e.get("due")))
    assert wrong == []


def test_every_form_of_the_table_is_recorded_through_the_surface_or_listed_with_why():
    seen, _ = reached()
    missing = [f for f in GEN["_forms"]() if f not in seen and f not in UNREACHED]
    assert missing == []


def test_the_acts_at_a_seat_that_parties_hold_are_each_admitted_and_name_the_agents_seat():
    """Each act on a task at a seat that parties hold is admitted as the holder's agent's seat, with the shared seat as
    its capacity; the attend of a turn that fetched one is made as the agent's seat itself.

    Scenario: the run of the acts at a seat that parties hold: ana, bo, cy and di attend their agents' seats, and bo's
    and cy's hold `review/space`. ana sends a task there for each act; bo joins one, reports on one, completes one,
    answers one, and takes one and refuses it, and another and releases it, each as `agent/bo`; cy takes the last as
    `agent/cy`, pulls it in the turn `u` at `review/space`, and attends that turn as `agent/cy` (§1.1, §2, §4.6).

    Expected behavior:
    - the entries made with `review/space` as their capacity hold a take, a report, an answer, a refuse and a release;
    - the take that bo's message about a task lands is the entry just before it, made as `agent/bo`;
    - every entry made with that capacity names `agent/bo` or `agent/cy` as its seat;
    - the one attend is cy's, made as `agent/cy` with no capacity.
    """
    w = runs()["at_a_seat_that_parties_hold"]()
    parties = [e for e in w.entries if e["author"] != "plane" and e["author"]["capacity"] == REVIEW]
    assert {e["act"] for e in parties} >= {"take", "report", "answer", "refuse", "release"}
    joined = [i for i, e in enumerate(w.entries) if e["act"] == "send" and e["declared"][:1] == ["about"]][0]
    assert w.entries[joined - 1]["act"] == "take" and w.entries[joined - 1]["author"]["seat"] == BO   # the take first
    assert all(e["author"]["seat"] in (BO, CY) for e in parties)
    attended = [e["author"] for e in w.entries if e["act"] == "attend"]
    assert attended == [{"principal": "cy", "seat": CY, "capacity": None}]
