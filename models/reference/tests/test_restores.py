# SPDX-License-Identifier: Apache-2.0
"""A restore (§9, clause 4): what survives it outside the revision (§1.1), and the properties that hold within
one generation of the space (P4, P5, P6)."""
import pytest

from kernel import holds as H, surface as S, tasks as T, wakes as W
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from seats import seat_of, set_lines

K1, K2 = ("agent", "k1"), ("agent", "k2")
ANA, BO = ("agent", "ana"), ("agent", "bo")


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def first(bad, prefix):
    return [b for b in bad if b.startswith(prefix)]


def space_of_four(**lines):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, lines)
    return w


# ---- a refusal's count is kept outside the revision, and no restore of the ledger reaches it (§1.1) ----
def test_a_restore_keeps_the_count_of_refusals_made_after_the_backup():
    w = fleet()
    w = H.backup(w)
    with pytest.raises(Refused):
        T.send(w, "p1", K1, ("nobody", "x"), "to a role that is not declared")
    assert w.refusals["undeclared"] == 1
    w = H.restore(w)
    assert w.refusals["undeclared"] == 1


# ---- a restore may lose an ending or a pass; P4, P5 and P6 hold within one generation (§9, clause 4) ----
def test_a_task_whose_served_ending_a_restore_lost_ends_again_in_the_new_generation():
    w = fleet()
    w, t = T.send(w, "p1", K1, K2, "status?", deadline=100)
    w = H.backup(w)
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(T.take_task(w, "p2", t))                  # the sender is told `completed`
    told = [e for e in w.entries if brief(e) == ("end", t, "completed")]
    w = H.restore(w)
    assert w.G == 2 and w.tasks[t]["open"]                          # the ending was after the last surviving bookmark
    assert told and told[0]["revision"] > max(e["revision"] for e in w.entries if e["generation"] == 1)
    w = H.courier(H.tick(w, 200))                                   # and the task ends again, otherwise
    assert w.tasks[t]["ending"] == "expired" and check(w) == []


def test_the_checker_catches_a_second_ending_within_one_generation():
    w = fleet(restore_advances_G=False)                             # the mistake: a restore keeps the generation
    w, t = T.send(w, "p1", K1, K2, "status?", deadline=100)
    w = H.backup(w)
    w = (lambda _w: S.answer(_w, "p2", t, as_seat=seat_of(_w, "p2", t)))(T.take_task(w, "p2", t))
    w = H.restore(w)
    w = H.courier(H.tick(w, 200))
    assert first(check(w), "P4 endings")


def test_a_gated_act_may_pass_again_after_a_restore_and_the_checker_sees_it_in_one_generation():
    w = space_of_four()
    w, g = T.send(w, "ana", ANA, BO, "needs approval", gate="approval")
    w = H.backup(w)
    w = S.witness(w, "owner", None, g)
    w = H.restore(w)
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w = S.witness(w, "owner", None, g)
    assert w.G == 2 and check(w) == []
    w2 = space_of_four(**{})
    w2.sw["restore_advances_G"] = False                                  # the mistake: one generation
    w2, g2 = T.send(w2, "ana", ANA, BO, "needs approval", gate="approval")
    w2 = H.backup(w2)
    w2 = H.restore(S.witness(w2, "owner", None, g2))
    w2 = S.witness(w2, "owner", None, g2)
    assert any(b.startswith("P5 waiting") for b in check(w2))


# ---- a restore never makes a task's, a set's or a gated act's id again (§9, clause 3) ----
def test_a_restore_never_makes_a_task_set_or_gated_acts_id_again():
    w = H.backup(fleet())
    w, t = T.send(w, "p1", K1, K2, "lost with the restore")
    w, g = T.send(w, "p1", K1, K2, "gated, and lost", gate="approval")
    w = H.restore(w)
    w, _ = H.take(w, "p1", "agent", "k1")                           # every hold ended with the restore
    w, t2 = T.send(w, "p1", K1, K2, "after the restore")
    w, g2 = T.send(w, "p1", K1, K2, "gated, after", gate="approval")
    assert t2 != t and g2 != g


# ---- a restore takes the whole state of its backup: nothing made after it stays, and no grant's id is made again ----
ELI, RUN = ("agent", "eli"), ("agent", "run")


def space_with_a_rate_of_one():
    w = S.space(rate=(1, 3600))
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("ana", "ana"), ("bo", "bo"), ("eli", "eli"), ("runtime", "run")):
        w, _ = S.take(w, p, "agent", k)
    return w


def taken_again(w):
    for p, k in (("ana", "ana"), ("bo", "bo"), ("eli", "eli"), ("runtime", "run")):
        w, _ = S.take(w, p, "agent", k)                             # every hold ended with the restore
    return w


def test_a_restore_keeps_nothing_made_after_its_backup_and_never_remakes_a_grant_id():
    w = S.backup(space_with_a_rate_of_one())
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    w, made = S.send(w, "eli", ELI, [RUN], "planned", plan=True)
    w, _ = S.send(w, "bo", BO, RUN, "the one send of bo's hour")
    w = S.restore(w)
    assert set(vars(w)) - {"outside"} == set(w.outside["backup"])
    w = taken_again(w)
    assert S.read(w, {"grant": g}) is None
    with pytest.raises(Refused) as r:
        S.apply(w, "eli", ELI, made["plan"])
    assert r.value.code == "plan_digest"
    w, _ = S.send(w, "bo", BO, RUN, "the lost send counts against no hour")
    w, g2 = S.grant(w, "ana", "bo", {"send"}, as_seat=ANA)
    assert g2 != g


def test_a_restore_keeps_no_receipt_and_no_wake_owed_for_a_send_made_after_its_backup():
    w = space_with_a_rate_of_one()
    run = [k for k, b in w.bindings.items() if b["principal"] == "runtime"][0]
    w = W.card(w, "runtime", run, wakeable=True, arrivals_wake=True)
    w = S.backup(w)
    w, t = S.send(w, "ana", ANA, RUN, "a wake granted, then lost")
    w = taken_again(S.restore(w))
    assert S.read(w, {"receipt": t}) is None and S.read(w, {"wakes": RUN}) == []


def test_an_act_a_restore_lost_made_again_under_its_id_is_a_new_act():
    """An id a restore lost names nothing: the same act made again under it is a new act, and not an answer naming the
    one the restore lost.

    Scenario: after a backup ana posts to `agent/run` under the id `p`, and sends to it under the id `s`; the space
    is restored, every hold taken again, and ana makes the same post and the same send under the same ids (§9,
    clauses 3 and 4).

    Expected behavior:
    - the post is a new post, and the one the restore lost reads as nothing;
    - the send opens a new task, and the one the restore lost reads as nothing.
    """
    w = S.backup(space_with_a_rate_of_one())
    w, p = S.post(w, "ana", ANA, [RUN], "lost with the restore", id="p")
    w, t = S.send(w, "eli", ELI, RUN, "lost with the restore", id="s")
    w = taken_again(S.restore(w))
    w, p2 = S.post(w, "ana", ANA, [RUN], "lost with the restore", id="p")
    w, t2 = S.send(w, "eli", ELI, RUN, "lost with the restore", id="s")
    assert p2 != p and S.read(w, {"message": p}) is None
    assert t2 != t and S.read(w, {"task": t}) is None


def test_a_seat_whose_role_a_restore_lost_reads_as_nothing():
    """A seat whose role a restore lost names nothing: it reads as nothing, as a task the restore lost does.

    Scenario: after a backup of a space where `agent` is declared and ana holds `agent/ana`, the owner declares the
    role `desk` and ana takes `desk/a`; the space is restored (§9, clause 4).

    Expected behavior:
    - before the restore, `desk/a` reads its counts: nothing unattended, nothing gated, and not vacant;
    - after it, `desk/a` reads as nothing, and `agent/ana` still reads its counts, vacant now that the restore
      ended its hold.
    """
    w = S.backup(space_with_a_rate_of_one())
    w = S.rule(w, "owner", "role", "desk", scope="key", eligible="any")
    w, _ = S.take(w, "ana", "desk", "a")
    before = S.read(w, {"seat": ("desk", "a")})
    w = S.restore(w)
    assert before == {"unattended": 0, "gated": 0, "vacant": False, "waiting": [], "held": [], "sent": []}
    assert S.read(w, {"seat": ("desk", "a")}) is None
    assert S.read(w, {"seat": ANA}) == {"unattended": 0, "gated": 0, "vacant": True, "waiting": [], "held": [],
                                      "sent": []}
