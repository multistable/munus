# SPDX-License-Identifier: Apache-2.0
"""Acting in a person's name under a grant, and who may approve what a delegate does (§6.3)."""
import copy

import pytest

from kernel import door as D, holds as H, surface as S
from kernel.entry import brief, stated
from kernel.props import check, for_whom
from kernel.world import Refused, World
from seats import seat_of

ASSISTANT, RUN = ("agent", "assistant"), ("agent", "run")
ELI, RUN = ("agent", "eli"), ("agent", "run")


def space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("eli", "eli"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return S.grant(w, "ana", "eli", {"send"}, as_seat=seat_of(w, "ana"))


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- an act under a grant to act in the grantor's name records both parties (§6.3) ----
def test_an_act_under_a_grant_records_its_grantor_and_a_revoked_grant_refuses_the_next():
    w, g = space()
    w, t = S.send(w, "eli", ELI, RUN, "for Ana", grant=g)
    e = [e for e in w.entries if e["act"] == "send"][-1]
    assert stated(e)["for"] == "ana" and e["author"]["seat"] == ELI
    w = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    assert code(S.send, w, "eli", ELI, RUN, "again", grant=g) == "grant_ended"


def test_under_a_gate_that_asks_a_distinct_witness_the_grantor_is_no_witness_of_her_delegate():
    w, g = space()
    w, gid = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate=("approval", {"ana", "eli", "bo"}))
    assert code(S.witness, w, "ana", ("agent", "ana"), gid) == "not_distinct"
    assert code(S.witness, w, "eli", ELI, gid) == "not_distinct"
    w = S.witness(w, "bo", ("agent", "bo"), gid)
    assert w.gated[gid]["state"] == "passed" and check(w) == []


def test_a_gate_that_names_the_grantor_takes_her_yes_and_never_her_delegates():
    """A gate that names the grantor as its witness, marked `named`, takes her yes, and her delegate's never; an
    unmarked gate asks a distinct witness, which she is not; and a gate of a mode the plane does not know is refused
    when the act is made.

    Scenario: ana granted eli `send`. Eli, under the grant, sends `agent/run` a message gated on ana's approval, marked
    `named`; and another gated on ana's approval, unmarked. Ana, eli and bo each approve the first; ana approves the
    second. Eli then sends a third gated on ana's approval of the mode `grantor` (§5; §6.3: a rule that wants the
    grantor's own yes says so, and names the grantor as the witness).

    Expected behavior:
    - ana's approval of the first passes it, its `send` declaring last `[for, ana]`;
    - eli is refused `not_distinct` and bo `no_power` on the first;
    - ana is refused `not_distinct` on the second;
    - the third is refused `undeclared`, and records nothing.
    """
    w, g = space()
    w, named = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, gate=("approval", {"ana"}, "named"))
    w, plain = S.send(w, "eli", ELI, RUN, "again, for Ana", grant=g, gate=("approval", {"ana"}))
    assert [code(S.witness, w, "eli", ELI, named), code(S.witness, w, "bo", ("agent", "bo"), named)] == \
        ["not_distinct", "no_power"]
    passed = S.witness(w, "ana", ("agent", "ana"), named)
    sent = [e for e in passed.entries[len(w.entries):] if e["act"] == "send"]
    assert passed.gated[named]["state"] == "passed" and [e["declared"][-1] for e in sent] == [["for", "ana"]]
    assert code(S.witness, w, "ana", ("agent", "ana"), plain) == "not_distinct"
    with pytest.raises(Refused) as r:
        S.send(w, "eli", ELI, RUN, "a third", grant=g, gate=("approval", {"ana"}, "grantor"))
    assert (r.value.code, r.value.world is None or r.value.world.entries == w.entries) == ("undeclared", True)


def test_an_approval_of_an_act_under_a_grant_tells_whose_before_what_state():
    """An approval of an act made under a grant tells one that may not approve it so, whether the act waits or has
    passed; only one that may is told the act has closed.

    Scenario: ana granted eli `send`; eli, under the grant, sends `agent/run` a message gated on bo's approval, and a
    second one gated on the grantor's, named. bo approves the first and ana the second, so each passes. Before and
    after the passes: runtime, no witness, approves the first; eli and ana approve it; bo approves the second, which
    does not name him (§5: until it passes, only its author and its witnesses can see a gated act; §6.3; §8.1: whose
    before what).

    Expected behavior:
    - runtime is told `no_power`, eli and ana `not_distinct`, and bo `no_power`, before and after the passes;
    - after the passes, bo's approval of the first and ana's yes to the second are each refused `closed`.
    """
    w, g = space()
    w, first = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate=("approval", {"bo"}))
    w, second = S.send(w, "eli", ELI, RUN, "again, for Ana", grant=g, gate=("approval", {"ana"}, "named"))
    passed = S.witness(S.witness(w, "bo", ("agent", "bo"), first), "ana", ("agent", "ana"), second)
    seats = {"runtime": RUN, "eli": ELI, "ana": ("agent", "ana"), "bo": ("agent", "bo")}
    for at in (w, passed):
        assert [code(S.witness, at, p, seats[p], first) for p in ("runtime", "eli", "ana")] == \
            ["no_power"] + ["not_distinct"] * 2
        assert code(S.witness, at, "bo", seats["bo"], second) == "no_power"
    assert [code(S.witness, passed, "bo", seats["bo"], first), code(S.witness, passed, "ana", seats["ana"], second)] == \
        ["closed"] * 2


# ---- a plan under a grant, and for whom an entry is made (§1.1, §5, §10) ----
def test_a_plan_under_a_grant_is_read_again_at_its_pass_and_applied_in_the_grant():
    """A plan of a send under a grant keeps its grant: the grant is read again at its pass, and one revoked by then ends
    the plan `capacity_gone`; with the grant live, its apply is made in the grant and records for whom; and a plan to
    one seat under a grant expires at the deadline it states.

    Scenario: ana granted eli `send`; eli, as `agent/eli` under that grant, plans a send to `agent/run` and `agent/bo`.
    From that state ana revokes the grant and eli applies the plan, then applies it again; and, apart, eli applies it
    with the grant live. From the first state eli plans a send to `agent/run` alone under the grant, stating a deadline
    of 500 (§5: at the pass the plane reads again the capacity the act was made in, a hold or a grant, and one that has
    ended ends the act `capacity_gone`; an apply of a plan that no longer waits is refused `plan_ended`, saying how it
    stopped; its tasks open in its author's `send`, in that capacity; §1.1: an entry under a grant declares last for
    whom it is made; §10).

    Expected behavior:
    - applied after the revoke, the plan opens nothing, and records the plane's end of it, stating `capacity_gone`;
      applied again after that, it is refused `plan_ended`, stating how it stopped waiting, `capacity_gone`;
    - applied with the grant live, it records one entry, its `send`, by eli as `agent/eli` in the grant's capacity,
      declaring last `[for, ana]`;
    - the plan to `agent/run` alone reads as expiring at 500.
    """
    w, g = space()
    planned, plan = S.send(w, "eli", ELI, [RUN, ("agent", "bo")], "for Ana", plan=True, grant=g)
    (gid,) = planned.gated                               # the plan is the space's one gated act
    revoked = S.revoke(planned, "ana", g, as_seat=("agent", "ana"))
    ended, opened = S.apply(revoked, "eli", ELI, plan["plan"])
    assert (opened, [brief(e) for e in ended.entries[len(revoked.entries):]]) == (None, [("end", gid, "capacity_gone")])
    with pytest.raises(Refused) as again:
        S.apply(ended, "eli", ELI, plan["plan"])
    assert (again.value.code, again.value.details) == ("plan_ended", {"state": "capacity_gone"})
    applied, _ = S.apply(planned, "eli", ELI, plan["plan"])
    (sent,) = applied.entries[len(planned.entries):]
    assert (sent["act"], sent["author"], sent["declared"][-1]) == \
        ("send", dict(principal="eli", seat=ELI, capacity=g), ["for", "ana"])
    late, _ = S.send(w, "eli", ELI, RUN, "by 500", plan=True, grant=g, deadline=500)
    (one,) = late.gated
    assert S.read(late, {"gated": one})["expires"] == 500


@pytest.mark.parametrize("first, second", [("anas_grant", "none"), ("anas_grant", "bos_grant"),
                                           ("anas_grant", "anas_other_grant"), ("the_hold", "none")])
def test_a_plans_digest_holds_its_capacity_so_the_same_send_planned_in_another_capacity_is_another_plan(first, second):
    """The capacity a plan is made in, a hold or a grant, is part of its digest: the same send planned in one capacity
    and then in another, or in none, is two plans, and the first one's digest never applies the second.

    Scenario: ana granted eli `send`, then granted it `send` again, and bo granted eli `send`; `lock` is declared, and
    eli holds `lock/x` as `agent/eli`. Eli, as `agent/eli`, plans a send to `agent/run` under ana's first grant, or in
    the hold's capacity; that capacity ends (ana revokes the grant, or eli releases the hold), and eli applies the plan,
    which ends `capacity_gone`. Eli then plans the same send to `agent/run` again, in its own name, under bo's grant,
    or under ana's other grant. Eli applies the first digest, and then the second (§5: a plan waits for its author's
    own `apply` of the same digest, and its capacity, a hold or a grant, is read again at its pass; an apply of a plan
    that no longer waits is refused `plan_ended`, carrying how it stopped; §10).

    Expected behavior:
    - the second plan's digest is not the first's;
    - the first digest, applied again, is refused `plan_ended`, carrying `capacity_gone`, and opens nothing;
    - the second digest, applied, opens one task at `agent/run` in the second plan's capacity: in eli's own name with
      no `[for]`, and under a grant declaring last `[for, <its grantor>]`.
    """
    w, g = space()
    w, again = S.grant(w, "ana", "eli", {"send"}, as_seat=("agent", "ana"))
    w, by_bo = S.grant(w, "bo", "eli", {"send"}, as_seat=("agent", "bo"))
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ELI)
    capacity = {"anas_grant": dict(grant=g), "the_hold": dict(capacity=hold), "none": {},
                "bos_grant": dict(grant=by_bo), "anas_other_grant": dict(grant=again)}
    w, made = S.send(w, "eli", ELI, [RUN], "planned", plan=True, **capacity[first])
    if first == "anas_grant":
        w = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    else:
        w = S.release(w, "eli", hold, as_seat=ELI)
    w, _ = S.apply(w, "eli", ELI, made["plan"])
    w, remade = S.send(w, "eli", ELI, [RUN], "planned", plan=True, **capacity[second])
    assert remade["plan"] != made["plan"]
    with pytest.raises(Refused) as stale:
        S.apply(w, "eli", ELI, made["plan"])
    assert (stale.value.code, stale.value.details) == ("plan_ended", {"state": "capacity_gone"})
    applied, opened = S.apply(w, "eli", ELI, remade["plan"])
    (sent,) = applied.entries[len(w.entries):]
    fors = [d for d in sent["declared"] if isinstance(d, list) and d[:1] == ["for"]]
    grant = capacity[second].get("grant")
    assert (sent["act"], applied.tasks[opened]["to"], sent["author"]["capacity"], fors) == \
        ("send", RUN, grant, [["for", "bo" if second == "bos_grant" else "ana"]] if grant else [])


def test_a_plan_under_a_revoked_grant_or_one_not_given_for_it_is_refused_when_it_is_made():
    """A plan of a send under a grant is looked up when it is made, as the send made at once is: under a revoked grant it
    is refused `grant_ended`; under a grant given to another, or not given for `send`, `not_granted`; and it records
    nothing.

    Scenario: ana granted eli `send`. From that state: ana revokes it; ana grants bo `send`; ana grants eli `ask`. In
    each, eli, as `agent/eli`, plans a send to `agent/run` under the grant revoked, bo's, and the one for `ask`
    (§8.1: a plan of a send is refused at its first refusal among the checks made when it is made, its capacity among
    them; §10).

    Expected behavior:
    - the plans are refused `grant_ended`, `not_granted` and `not_granted`, each leaving no entry and no gated act.
    """
    w, g = space()
    revoked = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    to_bo, for_bo = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
    to_ask, for_ask = S.grant(w, "ana", "eli", {"ask"}, as_seat=("agent", "ana"))
    met = []
    for at, grant in ((revoked, g), (to_bo, for_bo), (to_ask, for_ask)):
        with pytest.raises(Refused) as r:
            S.send(at, "eli", ELI, [RUN], "for Ana", plan=True, grant=grant)
        met.append((r.value.code, (r.value.world or at).entries == at.entries, len((r.value.world or at).gated)))
    assert met == [("grant_ended", True, 0), ("not_granted", True, 0), ("not_granted", True, 0)]


def test_an_entry_declares_for_whom_exactly_when_its_capacity_is_a_grant():
    """An entry declares `[for, <grantor>]`, once and last, exactly when its capacity is a grant: the `send` at a gated
    act's pass, a plan's entry and its apply's `send` among them; an entry in a hold's capacity does not; and the law
    that says so finds an entry that breaks it either way.

    Scenario: ana granted eli `send`, and `lock` is declared, eli holding `lock/x` as `agent/eli`. From that state:
    eli, under the grant, sends `agent/run` a message gated on bo's approval, and bo approves it; eli, under the grant,
    plans a send to `agent/run` and applies it; eli, in the hold's capacity, plans a send to `agent/run` and applies it
    (§1.1: last, exactly when its capacity is a grant, `[for, <grantor>]`, and no other entry; §5; §10).

    Expected behavior:
    - the `send` at the gated act's pass, the plan's entry and the apply's `send` under the grant each declare last
      `[for, ana]`, and once;
    - the apply's `send` in the hold's capacity declares no `[for]`;
    - the law holds of each state; it fails where the apply's `[for]` is taken off the entry under the grant, where
      `[for, ana]` is put on the entry in the hold's capacity, where the plan's entry declares `[for, ana]` before its
      `[waits, apply]` and so not last, and where it declares `[for, bo]`, a grantor that is not the grant's.
    """
    w, g = space()
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ELI)
    gated, gid = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, gate=("approval", {"bo"}))
    passed = S.witness(gated, "bo", ("agent", "bo"), gid)
    planned, plan = S.send(w, "eli", ELI, [RUN], "planned for Ana", plan=True, grant=g)
    applied, _ = S.apply(planned, "eli", ELI, plan["plan"])
    in_hold, held = S.send(w, "eli", ELI, [RUN], "from the lock", plan=True, capacity=hold)
    in_hold, _ = S.apply(in_hold, "eli", ELI, held["plan"])
    made = [e for e in passed.entries[len(gated.entries):] if e["act"] == "send"] + [planned.entries[-1]] + \
        applied.entries[len(planned.entries):]
    assert [(e["act"], e["declared"][-1], sum(d[0] == "for" for d in e["declared"] if isinstance(d, list)))
            for e in made] == [("send", ["for", "ana"], 1)] * 3
    assert [d for d in in_hold.entries[-1]["declared"] if isinstance(d, list) and d[:1] == ["for"]] == []
    assert [for_whom(x) for x in (passed, applied, in_hold)] == [[], [], []]
    not_last, wrong = copy.deepcopy(planned), copy.deepcopy(planned)
    declared = not_last.entries[-1]["declared"]
    declared.insert(-2, declared.pop())                  # `[for, ana]` before `[waits, apply]`
    wrong.entries[-1]["declared"][-1] = ["for", "bo"]
    applied.entries[-1]["declared"].pop()
    in_hold.entries[-1]["declared"].append(["for", "ana"])
    assert [len(for_whom(x)) for x in (applied, in_hold, not_last, wrong)] == [1, 1, 1, 1]


# ---- a grant's source, its power, and its end (§2, §6.1, §9 clause 9) ----
ANA, BO = ("agent", "ana"), ("agent", "bo")


def lands(lease=None, carries=(), term=None, **lines):
    """eli, runtime, ana and bo attend their agents' seats, under the lines given; `agent` carries `carries`, and its
    holds a lease where one is given, kept alive by a heartbeat, and a term where one is given."""
    w = S.space(**lines)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=tuple(carries),
               **({"lease": lease, "keepalive": True} if lease else {}), **({"term": term} if term else {}))
    for p, k in (("eli", "eli"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return w


def beat(w, *who):
    """Each of `who` renews its registration."""
    for p in who:
        w = H.heartbeat(w, p, next(b for b, x in w.bindings.items() if x["holder"] == p and x["live"]))
    return w


def told(fn, w, *a, **kw):
    """What a refused act leaves: its code, and the words of each entry it recorded on its way."""
    with pytest.raises(Refused) as r:
        fn(w, *a, **kw)
    kept = r.value.world if r.value.world is not None else w
    return r.value.code, tuple(brief(e) for e in kept.entries[len(w.entries):])


def test_a_grant_ends_with_the_hold_it_was_made_in_recorded_or_not_and_a_new_start_keeps_it():
    """A grant's source is the hold by which its grantor attends the seat it was made as, across that hold's
    generations: once that hold ends, released, lapsed or past its term, the grant confers nothing, whether or not the
    end is recorded yet; a new registration does not revive it, and a new start of the same one keeps it.

    Scenario: ana granted eli `send` as `agent/ana`, her registration with a lease of 100. From that state: ana releases
    her registration; at 500, with eli's renewed and hers not, nothing recorded; ana takes her seat again after that
    lapse; and ana's runtime starts again, presenting no incarnation. Apart, with a term of 300 and no lease, eli registers
    again at 200, and the clock passes 300. In each, eli sends `agent/run` under the grant
    (§2; §3.3, rule 4; §9, clause 9: a fact whose source has ended confers nothing, whether or not the cascade has
    reached it; §12: a grant ends with its source).

    Expected behavior:
    - after the release, the release records the plane's `end` of the grant, stating `source`; the grant reads not
      live; eli's send is refused `grant_ended`;
    - after the lapse, eli's send is refused `grant_ended`, and records nothing: ana's lapse is not eli's to record
      (§8.1, "Whose before what": a refused act records what fell due on its author's own facts alone);
    - after ana takes her seat again, eli is still refused `grant_ended`;
    - after the new start, eli's send is admitted;
    - past the term, eli's send is refused `grant_ended`.
    """
    w = lands(lease=100)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == "ana")
    released = S.release(w, "ana", hold, as_seat=ANA)
    assert ("end", g, "source") in [brief(e) for e in released.entries[len(w.entries):]]
    assert S.read(released, {"grant": g}) == {"live": False}
    assert code(S.send, released, "eli", ELI, RUN, "for Ana", grant=g) == "grant_ended"
    lapsed = beat(H.tick(w, 500), "eli")
    assert told(S.send, lapsed, "eli", ELI, RUN, "for Ana", grant=g) == ("grant_ended", ())
    again, _ = H.take(lapsed, "ana", "agent", "ana")
    assert code(S.send, again, "eli", ELI, RUN, "for Ana", grant=g) == "grant_ended"
    restarted, same = H.take(w, "ana", "agent", "ana")
    assert same == hold
    restarted, t = S.send(restarted, "eli", ELI, RUN, "for Ana", grant=g)
    assert t in restarted.tasks
    w = lands(term=300)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    mine = next(b for b, x in w.bindings.items() if x["holder"] == "eli")
    w, _ = H.take(S.release(H.tick(w, 200), "eli", mine, as_seat=ELI), "eli", "agent", "eli")
    assert code(S.send, H.tick(w, 101), "eli", ELI, RUN, "for Ana", grant=g) == "grant_ended"


@pytest.mark.parametrize("passes", ["an approval", "a set's close", "a plan's apply"])
def test_a_gated_act_under_a_grant_whose_source_ended_ends_capacity_gone_at_its_pass(passes):
    """At a gated act's pass the grant it was made under is read again, its source brought up to date first: one whose
    source ended by then, recorded or not, ends the act `capacity_gone`, with no `pass`, and its author is told.

    Scenario: ana granted eli `send` as `agent/ana`, her registration with a lease of 100. Eli, under the grant, makes
    an act that waits: a send gated on bo's approval; a send gated after an ask of bo, which bo answers; or a plan of a
    send to `agent/run`. At 500 ana's lease has run out, unrecorded, and eli's and bo's are renewed; then bo approves,
    bo answers the ask, or eli applies the plan (§5: one whose capacity, a hold or a grant, has ended by then ends
    `capacity_gone`; §9, clause 9).

    Expected behavior:
    - the act ends `capacity_gone`, after ana's lapse and the grant's end, with no `pass`, and eli's seat is served
      its `ending`.
    """
    w = lands(lease=100)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    if passes == "an approval":
        w, gid = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, gate=("approval", {"bo"}))
    elif passes == "a set's close":
        w, asked = S.ask(w, "eli", ELI, BO, "agree?", expected=[BO], line={"n": 1}, deadline=10 ** 6)
        w, gid = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, gate=("set", asked), expires=10 ** 6)
    else:
        w, plan = S.send(w, "eli", ELI, [RUN], "for Ana", plan=True, grant=g, expires=10 ** 6)
        (gid,) = w.gated
    w = beat(H.tick(w, 500), "eli", "bo", "runtime")
    after = {"an approval": lambda: S.witness(w, "bo", BO, gid),
             "a set's close": lambda: S.answer(w, "bo", asked, as_seat=BO),
             "a plan's apply": lambda: S.apply(w, "eli", ELI, plan["plan"])[0]}[passes]()
    made = [brief(e) for e in after.entries[len(w.entries):]]
    assert ("end", g, "source") in made and made[-1] == ("end", gid, "capacity_gone") and ("pass", gid) not in made
    assert ("ending", gid) in after.heads[ELI]


def test_a_grant_never_carries_an_act_its_source_does_not_empower_nor_grant_nor_revoke():
    """A grant is refused when it is made for the first act, in the order of names, that its source does not empower:
    `witness` where the grantor's role does not carry it, and never `grant`, `revoke` or `assign`; the owner, acting as
    no seat, may grant any other; a grant made in a hold's capacity has that hold as its source; and a grant or a
    revoke by a grantor whose registration lapsed is refused `not_holder`, recording that lapse.

    Scenario: `agent` carries nothing, and `review`, a role of two places, carries `witness`; ana holds a place of
    `review/space` as `agent/ana`, and bo another as `agent/bo`. Ana, as `agent/ana`, grants eli `witness`; the owner,
    as no seat, grants eli `witness`; ana grants it in her review hold's capacity, and in bo's; ana grants eli
    `assign`, `grant`, `revoke`, and `grant` with `send`; ana grants `ask`; ana grants eli `send`, and eli, in that
    grant's capacity, grants bo `send`; bo, a stranger to it, as `agent/bo`, grants eli `send` in that grant's capacity,
    and in that of `gr99`, an id that names nothing, and ana, as `agent/ana`, grants bo `send` in those two capacities;
    ana grants eli `sned`, `redrive` (no act a grant may name) and nothing. Apart, with a lease of 100, ana grants
    eli `send`, and at 500, her registration lapsed unrecorded and eli's renewed, she grants eli `send` again and
    revokes the first (§6.1, law 2: what is passed on can only be narrower; §8.1, steps 3 and 4; §10: no grant chains
    for now).

    Expected behavior:
    - ana's `witness` as `agent/ana` is refused `no_power`, naming `witness`;
    - the owner's is admitted, and so is ana's in her review hold, whose release then ends it, stating `source`;
    - in bo's hold, `capacity_ended`;
    - `assign`, `grant` and `revoke` are each refused `no_power`, naming the act, and `grant` with `send` names
      `grant`;
    - `ask` is admitted;
    - eli's grant in the capacity of a grant made to him is refused `no_power`, naming `grant`: no grant carries it;
    - bo's, in the capacity of a grant made to another, is refused `capacity_ended`, with what bo's in the capacity of
      `gr99` gets and records: he learns nothing of another's grant (§8.1, "Whose before what"); and so is ana's in
      the capacity of her own grant to eli, whose grantee she is not, with what hers in the capacity of `gr99` gets;
    - `sned` is refused `undeclared` with the nearest act a grant may name, `send`; `redrive` `undeclared`; and a
      grant of nothing `no_change`;
    - the lapsed grantor's grant and revoke are each refused `not_holder`, recording her lapse and the end of the grant
      made in that hold, her own facts.
    """
    w = lands()
    w = S.rule(w, "owner", "role", "review", eligible="any", places=2, carries=("witness",))
    w, mine = S.take(w, "ana", "review", "space", as_seat=ANA)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    theirs = next(b for b, x in w.bindings.items() if x["holder"] == BO)
    with pytest.raises(Refused) as r:
        S.grant(w, "ana", "eli", {"witness"}, as_seat=ANA)
    assert (r.value.code, r.value.details) == ("no_power", {"power": "witness"})
    w2, _ = S.grant(w, "owner", "eli", {"witness"})
    w3, held = S.grant(w, "ana", "eli", {"witness"}, as_seat=ANA, capacity=mine)
    released = S.release(w3, "ana", mine, as_seat=ANA)
    assert ("end", held, "source") in [brief(e) for e in released.entries[len(w3.entries):]]
    assert code(S.grant, w, "ana", "eli", {"witness"}, as_seat=ANA, capacity=theirs) == "capacity_ended"
    refused = []
    for acts in ({"assign"}, {"grant"}, {"revoke"}, {"grant", "send"}):
        with pytest.raises(Refused) as r:
            S.grant(w, "ana", "eli", acts, as_seat=ANA)
        refused.append((r.value.code, r.value.details["power"]))
    assert refused == [("no_power", "assign"), ("no_power", "grant"), ("no_power", "revoke"), ("no_power", "grant")]
    S.grant(w, "ana", "eli", {"ask"}, as_seat=ANA)
    w4, granted = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    with pytest.raises(Refused) as r:
        S.grant(w4, "eli", "bo", {"send"}, as_seat=ELI, capacity=granted)
    assert (r.value.code, r.value.details) == ("no_power", {"power": "grant"})
    strangers = []
    for author, seat, grantee in (("bo", BO, "eli"), ("ana", ANA, "bo")):
        for named in (granted, "gr99"):
            with pytest.raises(Refused) as r:
                S.grant(w4, author, grantee, {"send"}, as_seat=seat, capacity=named)
            kept = r.value.world if r.value.world is not None else w4
            strangers.append((r.value.code, r.value.details, [brief(e) for e in kept.entries[len(w4.entries):]]))
    assert strangers == [("capacity_ended", {}, [])] * 4
    with pytest.raises(Refused) as r:
        S.grant(w, "ana", "eli", {"sned"}, as_seat=ANA)
    assert (r.value.code, r.value.details) == ("undeclared", {"name": "sned", "candidates": ["send"]})
    assert [code(S.grant, w, "ana", "eli", {"redrive"}, as_seat=ANA), code(S.grant, w, "ana", "eli", set(), as_seat=ANA)] \
        == ["undeclared", "no_change"]
    w = lands(lease=100)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == "ana")
    w = beat(H.tick(w, 500), "eli")
    lapse = ("not_holder", (("end", hold, "lapsed"), ("end", g, "source")))
    assert [told(S.grant, w, "ana", "eli", {"send"}, as_seat=ANA), told(S.revoke, w, "ana", g, as_seat=ANA)] == [lapse] * 2


def test_a_restore_ends_every_grant_made_in_a_hold_and_keeps_the_owners():
    """A restore ends every hold that was live at its backup, so every grant made in a hold ends with it, recorded as
    the plane's end of the grant; only the owner's grants, made as no seat, survive.

    Scenario: the owner, as no seat, grants eli `send`; ana, as `agent/ana`, grants eli `send`. The space is backed up
    and restored, and eli and runtime take their seats again. Eli sends `agent/run` under each grant (§9, clause 4:
    a restore ends every live hold; §2: a grant's source is the hold it was made in; §12: a grant ends with its source).

    Expected behavior:
    - the restore records the end of ana's grant, stating `source`, and of no other grant;
    - eli's send under the owner's grant is admitted, and under ana's refused `grant_ended`.
    """
    w = lands()
    w, owners = S.grant(w, "owner", "eli", {"send"})
    w, anas = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    restored = S.restore(S.backup(w))
    ends = [brief(e) for e in restored.entries if brief(e)[0] == "end" and brief(e)[1] in (owners, anas)]
    assert ends == [("end", anas, "source")]
    restored, _ = H.take(restored, "eli", "agent", "eli")
    restored, _ = H.take(restored, "runtime", "agent", "run")
    restored, t = S.send(restored, "eli", ELI, RUN, "for the owner", grant=owners)
    assert t in restored.tasks
    assert code(S.send, restored, "eli", ELI, RUN, "for Ana", grant=anas) == "grant_ended"


def test_a_revoke_of_its_grantors_or_its_grantees_principal_ends_a_grant_revoked_in_its_step():
    """A revoke of a principal ends every grant it gave or was given, each by the plane's `end <grant> revoked`, in
    the revoke's own step.

    Scenario: ana granted eli `send` as `agent/ana`. From that state, the owner revokes ana's principal; and, apart,
    the owner revokes eli's (§10: the plane records a grant's end, stating `revoked`, in the step of a revoke of its
    grantor's or its grantee's principal).

    Expected behavior:
    - each revoke records the plane's `end` of the grant, stating `revoked`, among its own entries;
    - after each, the grant reads not live.
    """
    w = lands()
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    for principal in ("ana", "eli"):
        revoked = S.revoke(w, "owner", principal)
        assert ("end", g, "revoked") in [brief(e) for e in revoked.entries[len(w.entries):]]
        assert S.read(revoked, {"grant": g}) == {"live": False}


def test_a_grant_named_by_one_it_was_not_given_to_tells_nothing_of_its_state():
    """An act under a grant that was not given to its author, or under an id that names no grant, is refused
    `not_granted`, whatever the grant's state, and brings nothing of it up to date: whose before what.

    Scenario: ana granted eli `send` as `agent/ana`, her registration with a lease of 100. Bo, as `agent/bo`, sends
    `agent/run` under that grant while it lives; at 500, ana's lease run out unrecorded and bo's renewed; and under
    `gr99`, which names nothing (§8.1, "Whose before what").

    Expected behavior:
    - each is refused `not_granted`, and records nothing.
    """
    w = lands(lease=100)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    lapsed = beat(H.tick(w, 500), "bo")
    assert {told(S.send, at, "bo", BO, RUN, "for Ana", grant=x) for at, x in ((w, g), (lapsed, g), (w, "gr99"))} == \
        {("not_granted", ())}


def test_an_act_made_for_its_grantor_counts_against_the_grantors_rate():
    """A guard that counts a principal's sends counts a send made for it under a grant too, as well as its author's.

    Scenario: a rate of one send an hour; ana granted eli `send`. Ana sends `agent/run` once; then she sends again;
    eli, under the grant, sends; and eli, in his own name, sends. Apart, eli sends for her first, and ana then sends.
    Apart, with a rate of two, eli sends for her, then posts to `agent/run` in his own name, and ana then sends (§6.7:
    the rate; §10: an act under a grant is made for its grantor).

    Expected behavior:
    - ana's second send and eli's for her are refused `rate`; eli's own is admitted;
    - after eli's send for her, ana's own is refused `rate`: his act was counted against her when it was admitted;
    - under a rate of two, ana's send after eli's for her and his own post is admitted: his own act counts against him
      alone.
    """
    w = lands(rate=(1, 3600), burst=None)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    one, _ = S.send(w, "ana", ANA, RUN, "one")
    assert [code(S.send, one, "ana", ANA, BO, "two"), code(S.send, one, "eli", ELI, BO, "two", grant=g)] == ["rate"] * 2
    own, t = S.send(one, "eli", ELI, BO, "two")
    assert t in own.tasks
    first, _ = S.send(w, "eli", ELI, BO, "for Ana", grant=g)
    assert code(S.send, first, "ana", ANA, RUN, "one") == "rate"
    w = lands(rate=(2, 3600), burst=None)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    w, _ = S.send(w, "eli", ELI, BO, "for Ana", grant=g)
    w, _ = S.post(w, "eli", ELI, [RUN], "his own")
    w, t = S.send(w, "ana", ANA, RUN, "hers")
    assert t in w.tasks


def test_an_act_made_for_its_grantor_counts_her_as_herself_under_an_attribute():
    """Where the charter names an attribute of identity, an act a delegate makes for its grantor counts against the
    grantor as herself, the principal with no value: nothing is asserted for her on another's act.

    Scenario: a rate of one send an hour, the charter counting by `run`; ana granted eli `send`. Ana sends `agent/run`
    once, asserting no value, and eli then sends under the grant, asserting nothing or the run `r1`; apart, ana sends
    once asserting `r1`, and eli then sends under the grant, asserting nothing or `r1` (§6.7: a principal for which no
    value is asserted counts as itself; §10).

    Expected behavior:
    - after ana's send with no value, eli's for her is refused `rate`, whatever eli asserts;
    - after ana's send for `r1`, eli's for her is admitted, whatever eli asserts: ana for `r1` and ana herself are
      counted apart, and what eli asserts is never counted as ana's.
    """
    w = lands(rate=(1, 3600), burst=None)
    w = S.rule(w, "owner", "count_by", "run")
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    bare, _ = S.send(w, "ana", ANA, RUN, "one")
    run, _ = S.send(w, "ana", ANA, RUN, "one", asserted={"run": "r1"})
    assert [code(S.send, bare, "eli", ELI, BO, "two", grant=g),
            code(S.send, bare, "eli", ELI, BO, "two", grant=g, asserted={"run": "r1"})] == ["rate"] * 2
    for asserted in (None, {"run": "r1"}):
        after, t = S.send(run, "eli", ELI, BO, "two", grant=g, asserted=asserted)
        assert t in after.tasks


def test_a_task_opened_for_its_grantor_counts_against_her_share_in_every_path():
    """A task that an act under a grant opens counts against its grantor's share of the caps, as herself, as well as
    against its author's: whichever comes first, her own task or her delegate's for her, the other is held at her full
    share; one held starts only once her share has room; a send for her that waits on an approval is counted at its
    pass, and so are a selection and a plan's apply; and where the charter names an attribute, her own task for a value
    is counted apart.

    Scenario: a seat may have two tasks unattended and two gated, with a share of one half; ana granted eli `send`.
    Ana sends `agent/bo` a task, and eli then sends him one for her; a courier passes; ana cancels her task, and a
    courier passes again. Apart, eli sends `agent/bo` one for her first, and ana then sends him one. Apart, eli sends
    `agent/bo` one for her gated on the runtime's approval, ana sends him one, and the runtime approves. Apart, ana sends
    `agent/bo` a task, and eli then sends `agent/bo` and `agent/run` one each for her, as a selection, and, as a plan of
    one to `agent/bo` made before ana's, applies it after. Apart, the charter counting by `run`, ana sends `agent/bo` a
    task asserting `r1`, and eli then one for her (§6.7: a task counts, until it ends, as the act that opened it was
    counted, and each principal has a share; §10: the guards that count a principal's sends count an act made for its
    grantor for both).

    Expected behavior:
    - eli's task for her, after hers, is held at the share, and his `send`, not the plane's entry that holds it,
      declares for whom; a courier leaves it held while hers is open, and starts it once she has cancelled hers;
    - ana's, after eli's for her, is held at the share;
    - the approval's pass opens eli's task for her held at the share;
    - eli's selection for her opens its task at `agent/bo` held at the share, and its other not; his plan's apply opens
      its task held at the share;
    - ana's task for `r1` and eli's for her are both unattended: ana for `r1` and ana herself have shares apart.
    """
    w = lands(rate=None, burst=None, pair=None, unattended_cap=2, gated_cap=2, share=0.5)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    hers, mine = S.send(w, "ana", ANA, BO, "hers")
    both, his = S.send(hers, "eli", ELI, BO, "for Ana", grant=g)
    assert (both.tasks[mine]["gated"], both.tasks[his]["gated"]) == (None, "share") and check(both) == []
    passed = H.courier(both)
    assert passed.tasks[his]["gated"] == "share"
    started = H.courier(S.cancel(passed, "ana", mine, as_seat=ANA))
    assert started.tasks[his]["gated"] is None
    first, his = S.send(w, "eli", ELI, BO, "for Ana", grant=g)
    first, mine = S.send(first, "ana", ANA, BO, "hers")
    assert (first.tasks[his]["gated"], first.tasks[mine]["gated"]) == (None, "share")
    waiting, gid = S.send(w, "eli", ELI, BO, "for Ana", grant=g, gate=("approval", {"runtime"}))
    waiting, mine = S.send(waiting, "ana", ANA, BO, "hers")
    approved = S.witness(waiting, "runtime", RUN, gid)
    (his,) = set(approved.tasks) - {mine}
    assert (approved.tasks[mine]["gated"], approved.tasks[his]["gated"]) == (None, "share")
    planned, plan = S.send(w, "eli", ELI, [BO], "planned for Ana", plan=True, grant=g)
    for before in (w, planned):
        hers, mine = S.send(before, "ana", ANA, BO, "hers")
        if before is w:
            sent, _ = S.send(hers, "eli", ELI, [BO, RUN], "to two, for Ana", grant=g)
        else:
            sent, _ = S.apply(hers, "eli", ELI, plan["plan"])
        assert sorted((t["to"], t["gated"]) for k, t in sent.tasks.items() if k != mine) == \
            sorted([(BO, "share")] + ([(RUN, None)] if before is w else []))
    w = S.rule(w, "owner", "count_by", "run")
    run, mine = S.send(w, "ana", ANA, BO, "for r1", asserted={"run": "r1"})
    run, his = S.send(run, "eli", ELI, BO, "for Ana", grant=g)
    assert (run.tasks[mine]["gated"], run.tasks[his]["gated"]) == (None, None)


def test_a_task_opened_for_its_grantor_leaves_both_shares_once_it_ends_or_is_taken_on():
    """A task opened for a grantor stops counting against her share, and its author's, once it ends or its seat has
    taken it on, so that what each share held back starts.

    Scenario: a seat may have two tasks unattended and two gated, with a share of one half; ana granted eli `send`. Eli
    sends `agent/bo` a task for ana, ana then sends him one, and eli one in his own name; a courier passes; eli cancels
    the task he sent for ana, and a courier passes again. Apart, eli sends `agent/bo` a task for ana and ana then one;
    bo takes eli's on and reports it, and a courier passes (§6.7: a task counts against the cap and its shares while it
    is open, not gated, and its seat has not taken it on; §10).

    Expected behavior:
    - ana's task and eli's own are held at the share, and stay held after the first courier;
    - once eli has cancelled the task for ana, the courier starts both, ana's first, in the order they opened;
    - once bo has taken eli's task for ana on, the courier starts ana's.
    """
    w = lands(rate=None, burst=None, pair=None, unattended_cap=2, gated_cap=2, share=0.5)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    w1, his = S.send(w, "eli", ELI, BO, "for Ana", grant=g)
    held, hers = S.send(w1, "ana", ANA, BO, "hers")
    held, own = S.send(held, "eli", ELI, BO, "his own")
    held = H.courier(held)
    assert (held.tasks[hers]["gated"], held.tasks[own]["gated"]) == ("share", "share")
    freed = H.courier(S.cancel(held, "eli", his, as_seat=ELI))
    starts = [brief(e)[1] for e in freed.entries[len(held.entries):] if brief(e)[0] == "pass"]
    assert (freed.tasks[hers]["gated"], freed.tasks[own]["gated"], starts) == (None, None, [hers, own])
    taken, hers = S.send(w1, "ana", ANA, BO, "hers")
    taken, _ = S.take(taken, "bo", his, as_seat=BO, task=True)
    taken = H.courier(S.report(taken, "bo", his, as_seat=BO))
    assert taken.tasks[hers]["gated"] is None


def test_a_task_opened_for_its_grantor_counts_against_its_authors_share_her_gated_share_and_each_copy():
    """A task opened for a grantor also counts against its author's share, so that one held there starts only once his
    has room, whatever hers; past her share of gated tasks, a send for her, to one address or to several, is refused
    `share`, naming her, and a gated act for her ends `share` at its pass; and of several copies an act opens, each
    counts with those before it.

    Scenario: a seat may have two tasks unattended and two gated, with a share of one half; ana granted eli `send`. Eli
    sends `agent/bo` a task in his own name, then one for ana; a courier passes; eli cancels his own, and a courier
    passes again. Apart, ana sends `agent/bo` two tasks, and eli then sends him one for her, one for her to him and
    `agent/run` as a selection, and one in his own name.
    Apart, eli sends `agent/bo` one for her gated on the runtime's approval, ana then sends him two, and the runtime
    approves. Apart, `desk/front` has four places, with four tasks unattended and four gated; ana sends it a task, and
    eli sends it two copies for her (§6.7: each principal's share of each half of the caps; §10).

    Expected behavior:
    - eli's task for ana is held at his share, stays held after a courier though hers has room, and starts once his
      own has been cancelled;
    - with ana's second task held, eli's for her and his selection for her are refused `share`, naming ana, and his
      own is admitted;
    - the approval's pass ends the act `share`, and opens nothing;
    - the first copy for ana starts and the second is held at her share.
    """
    w = lands(rate=None, burst=None, pair=None, unattended_cap=2, gated_cap=2, share=0.5)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)
    own_first, own = S.send(w, "eli", ELI, BO, "his own")
    held, his = S.send(own_first, "eli", ELI, BO, "for Ana", grant=g)
    held = H.courier(held)
    assert held.tasks[his]["gated"] == "share"
    assert H.courier(S.cancel(held, "eli", own, as_seat=ELI)).tasks[his]["gated"] is None
    two, _ = S.send(w, "ana", ANA, BO, "one")
    two, second = S.send(two, "ana", ANA, BO, "two")
    assert two.tasks[second]["gated"] == "share"
    for to in (BO, [BO, RUN]):
        with pytest.raises(Refused) as r:
            S.send(two, "eli", ELI, to, "for Ana", grant=g)
        assert (r.value.code, r.value.details["sender"]) == ("share", "ana")
    mine, t = S.send(two, "eli", ELI, BO, "his own")
    assert mine.tasks[t]["gated"] is None
    waiting, gid = S.send(w, "eli", ELI, BO, "for Ana", grant=g, gate=("approval", {"runtime"}))
    waiting, _ = S.send(waiting, "ana", ANA, BO, "one")
    waiting, _ = S.send(waiting, "ana", ANA, BO, "two")
    approved = S.witness(waiting, "runtime", RUN, gid)
    assert (approved.gated[gid]["state"], approved.tasks.keys() == waiting.tasks.keys()) == ("ended", True)
    assert ("end", gid, "share") in [brief(e) for e in approved.entries[len(waiting.entries):]]
    desk = lands(rate=None, burst=None, pair=None, unattended_cap=4, gated_cap=4, share=0.5)
    desk = S.rule(desk, "owner", "role", "desk", eligible="any", places=4)
    desk, g = S.grant(desk, "ana", "eli", {"send"}, as_seat=ANA)
    desk, hers = S.send(desk, "ana", ANA, ("desk", "front"), "hers")
    desk, _ = S.send(desk, "eli", ELI, ("desk", "front"), "two for Ana", grant=g, copies=2)
    assert sorted(str(t["gated"]) for k, t in desk.tasks.items() if k != hers) == ["None", "share"]


def test_a_wake_asked_for_its_grantor_counts_against_her_share_of_wakes():
    """A wake that a send under a grant asks for counts against its grantor's share of wakes, as herself, as well as
    against its author's, at once or at a gated send's pass; where the charter names an attribute, her own wake for a
    value is counted apart.

    Scenario: two wakes a day at a seat, with a share of one half; bo's registration may be woken; ana granted eli
    `send`. Each send asks a wake, a fold apart. Ana sends `agent/bo`, then eli for her; apart, eli for her, then ana;
    apart, eli for her, then eli in his own name; apart, eli sends for her gated on the runtime's approval, ana sends,
    and the runtime approves; apart, the charter counting by `run`, ana sends asserting `r1`, then eli for her, asserting
    `r1` too (§6.7: a wake counts as the send that asked for it was counted, and each principal has a share; §10: the
    grantor counts as herself).

    Expected behavior:
    - in each of the first three, the second wake is deferred for the share, and the first granted;
    - the approval's pass defers the wake for the share;
    - ana's wake for `r1` and eli's for her are both granted: ana for `r1` and ana herself have shares apart, and
      what eli asserts is not asserted for her.
    """
    w = lands(rate=None, burst=None, pair=None, wakes=2)
    bo = next(b for b, x in w.bindings.items() if x["holder"] == "bo" and x["live"])
    w = D.open_door(S.card(w, "bo", bo, wakeable=True), "bo", bo)
    w, g = S.grant(w, "ana", "eli", {"send"}, as_seat=ANA)

    def wake(w, who, **kw):
        w, ref = S.send(w, who, ANA if who == "ana" else ELI, BO, "wake %d" % len(w.entries), wake=True, **kw)
        w = D.wake_reply(D.react(w), bo, ref, "ok")
        return H.tick(w, 901), w.receipts[ref]["wake"]["decision"], w.receipts[ref]["wake"]["why"]

    for first, second in ((("ana", {}), ("eli", {"grant": g})), (("eli", {"grant": g}), ("ana", {})),
                          (("eli", {"grant": g}), ("eli", {}))):
        after, *one = wake(w, first[0], **first[1])
        _, *two = wake(after, second[0], **second[1])
        assert (one, two) == (["granted", None], ["deferred", "share"])
    waiting, gid = S.send(w, "eli", ELI, BO, "wake", wake=True, grant=g, gate=("approval", {"runtime"}))
    waiting, *hers = wake(waiting, "ana")
    approved = S.witness(waiting, "runtime", RUN, gid)
    (his,) = set(approved.tasks) - set(waiting.tasks)
    assert (hers, approved.receipts[his]["wake"]["why"]) == (["granted", None], "share")
    run = S.rule(w, "owner", "count_by", "run")
    run, *hers = wake(run, "ana", asserted={"run": "r1"})
    _, *his = wake(run, "eli", grant=g, asserted={"run": "r1"})
    assert (hers, his) == (["granted", None], ["granted", None])


def test_a_retry_of_a_send_under_a_grant_records_nothing_and_marks_no_entry():
    """A send under a grant retried under its id is answered with what was recorded, records nothing, and marks no
    entry for whom, its own or another's: an entry never changes.

    Scenario: ana granted eli `send`. Eli sends `agent/run` for ana under the id `k1`, and retries it at once; then bo
    sends `agent/run` in his own name, and eli retries again (§1.1: an entry never changes, and an entry made under a
    grant declares for whom last, once; §8.1, step 2; §9, clause 3).

    Expected behavior:
    - each retry answers the task the send opened, and records no entry;
    - eli's `send` declares `[for, ana]` once, bo's declares none, and the law for whom holds after each.
    """
    w, g = space()
    w, t = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, id="k1")
    again, same = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, id="k1")
    w, _ = S.send(again, "bo", ("agent", "bo"), RUN, "his own")
    later, also = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, id="k1")
    assert (same, also, len(again.entries), len(later.entries)) == (t, t, len(again.entries), len(w.entries))
    marked = [e["declared"].count(["for", "ana"]) for e in later.entries if e["act"] == "send"]
    assert marked == [1, 0] and for_whom(again) == [] and for_whom(later) == []


def test_the_acts_a_grant_may_carry_and_never_carries_are_the_texts():
    """The model's acts that a grant may carry, and those it never carries, are the ones §10 lists, so that the text
    and the model cannot drift apart.

    Scenario: the sentence of §10 that lists the acts a grant may carry, and the one that lists those it never carries;
    the model's two lists (§10).

    Expected behavior:
    - the acts the text lists as those a grant may carry are the model's, each once;
    - the acts the text lists as those a grant never carries are the model's.
    """
    import re
    import spec
    from kernel import grants as GR
    text = spec.text()
    carry = re.search(r"The acts a grant may carry are (.+?)\. ", text).group(1)
    never = re.search(r"A grant never carries (.+?), which are", text).group(1)
    listed = re.findall(r"`([a-z_]+)`", carry)
    assert (sorted(listed), len(listed)) == (sorted(GR.GRANTABLE), len(set(listed)))
    assert set(re.findall(r"`([a-z_]+)`", never)) == GR.NEVER


def test_no_witness_lets_a_plan_or_a_condition_pass_and_a_lapsed_witness_is_no_holder():
    """An approval of a plan, or of an act that waits on a set's close, is refused `no_power` and changes nothing, under
    a grant as in its author's own name; the plan still passes by its author's apply; and a named witness whose
    registration lapsed, unrecorded, is refused `not_holder`, recording its lapse and nothing of the act.

    Scenario: ana granted eli `send`. Eli, under the grant, plans a send to `agent/run`, and sends `agent/run` a message
    gated after an ask of bo; the owner approves each. Eli applies the plan. Apart, with a lease of 100, eli sends a
    message gated on bo's approval; at 500 bo's lease has run out, unrecorded, and bo approves (§5: for `--after`
    nobody's record, for `--plan` its author by `apply`; §8.1, steps 3 and 4).

    Expected behavior:
    - the owner's approvals are each refused `no_power`, recording nothing;
    - eli's apply opens a task at `agent/run`;
    - bo's approval is refused `not_holder`, recording its lapse alone.
    """
    w, g = space()
    w, plan = S.send(w, "eli", ELI, [RUN], "planned for Ana", plan=True, grant=g)
    (planned,) = w.gated
    w, asked = S.ask(w, "eli", ELI, ("agent", "bo"), "agree?", expected=[("agent", "bo")], line={"n": 1})
    w, after = S.send(w, "eli", ELI, RUN, "after the ask", grant=g, gate=("set", asked))
    assert [told(S.witness, w, "owner", None, x) for x in (planned, after)] == [("no_power", ())] * 2
    applied, t = S.apply(w, "eli", ELI, plan["plan"])
    assert applied.tasks[t]["to"] == RUN
    w = lands(lease=100)
    w, gid = S.send(w, "eli", ELI, RUN, "x", gate=("approval", {"bo"}), expires=10 ** 6)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == "bo")
    w = beat(H.tick(w, 500), "eli", "runtime")
    assert told(S.witness, w, "bo", BO, gid) == ("not_holder", (("end", hold, "lapsed"),))
