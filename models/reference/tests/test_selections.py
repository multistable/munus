# SPDX-License-Identifier: Apache-2.0
"""A send to a selection (§4.7): an explicit list of seats, each once, frozen by digest, applied as exactly
that list, under a cap (§6.7)."""
import pytest

from kernel import holds as H, surface as S, tasks as T
from kernel.entry import brief, stated
from kernel.props import check
from kernel.world import Refused, World

ASKER = ("agent", "eli")


def fleet(n=5, **sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def fleet_of_three(n=3):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "eli", "agent", "eli")
    for i in range(1, n + 1):
        w, _ = H.take(w, "p%d" % i, "agent", "k%d" % i)
    return w


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


# ---- a selection is applied as exactly its list, and its digest is recorded (§4.7) ----
def test_a_selection_is_applied_as_exactly_the_list_and_its_digest_is_recorded():
    w = fleet()
    seats = [("agent", "k1"), ("agent", "k3"), ("agent", "k4")]
    w, tids = T.send_each(w, "eli", ASKER, seats, "the notice")
    assert [w.tasks[t]["to"] for t in tids] == seats
    e = [e for e in w.entries if e["act"] == "send"][-1]
    assert stated(e)["selection"] == T.selection_digest(seats) and check(w) == []


# ---- a selection is a set of seats, each named once (§2, §4.7) ----
def test_a_seat_named_twice_is_refused_because_a_selection_is_a_set():
    w = fleet()
    r = refused(T.send_each, w, "eli", ASKER, [("agent", "k1"), ("agent", "k1")], "the notice")
    assert r.code == "selection_repeats"


def test_a_seat_named_twice_in_a_selection_is_refused():
    w = fleet_of_three()
    with pytest.raises(Refused):
        T.send_each(w, "eli", ASKER, [("agent", "k1"), ("agent", "k1")], "twice")


# ---- past its cap a selection is refused whole (§6.7) ----
def test_a_selection_past_its_cap_is_refused_whole():
    w = fleet()
    w = S.rule(w, "owner", "limit", **{'selections': 3})                                     # an owner's line, under the published ceiling
    seats = [("agent", "k%d" % i) for i in range(1, 5)]
    r = refused(T.send_each, w, "eli", ASKER, seats, "the notice")
    assert r.code == "selection_cap" and r.details["cap"] == 3 and r.details["size"] == 4
    assert not w.tasks                                                 # nothing was sent


# ---- a selection of no seats, copies on a selection, and a selection in a capacity or about a fact (§2, §4.7) ----
def test_a_send_to_a_selection_of_no_seats_is_refused():
    """A send to a selection that names no seat is refused, and opens nothing.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends to a selection of no seats (§4.7:
    a send opens one task at each address it names, and a selection of no seats is refused).

    Expected behavior:
    - the send is refused `empty_selection`;
    - the refusal leaves no entry.
    """
    w = fleet(n=3)
    r = refused(S.send, w, "eli", ASKER, [], "to nobody")
    assert r.code == "empty_selection"
    assert (r.world or w).entries == w.entries


def test_a_selection_that_states_copies_is_refused():
    """A send to a selection that states copies, above one or none, is refused, since copies are for a send to a single
    seat.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends to `agent/k1` and `agent/k2`
    stating two copies, and again stating none (§4.7: copies above one are for a send to a single seat).

    Expected behavior:
    - each send is refused `copies_on_a_selection`;
    - neither refusal leaves an entry.
    """
    w = fleet(n=3)
    left = []
    for copies in (2, 0):
        r = refused(S.send, w, "eli", ASKER, [("agent", "k1"), ("agent", "k2")], "copies", copies=copies)
        left.append((r.code, (r.world or w).entries == w.entries))
    assert left == [("copies_on_a_selection", True), ("copies_on_a_selection", True)]


def test_a_plan_of_a_selection_that_states_copies_or_what_it_is_about_ends_at_its_pass_for_its_shape():
    """A plan of a send to a selection that states copies other than one, or what it is about, is admitted when made,
    and ends at its pass for that shape, as the selection sent at once would be refused, opening nothing.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends `agent/k1` a task; then eli plans
    sends to `agent/k1` and `agent/k2` stating two copies, stating none, and about that task, and applies each plan
    (§4.7: a selection states no copies but one and is about no fact; §5 and §8.1: a plan's shape is checked at its
    pass, and a check that fails there ends it).

    Expected behavior:
    - each plan is admitted, counting two tasks;
    - each apply records the plane's end of the plan, stating `copies_on_a_selection`, `copies_on_a_selection` and
      `about_on_a_selection`;
    - no apply opens a task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, t = S.send(w, "eli", ASKER, k1, "a task")
    ended = []
    for stated in ({"copies": 2}, {"copies": 0}, {"about": t}):
        planned, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, **stated)
        assert plan["count"] == 2
        applied, opened = S.apply(planned, "eli", ASKER, plan["plan"])
        ended.append((opened, [brief(e)[2:] for e in applied.entries[len(planned.entries):]]))
    assert ended == [(None, [("copies_on_a_selection",)]), (None, [("copies_on_a_selection",)]),
                     (None, [("about_on_a_selection",)])]


def test_a_plan_of_a_selection_that_states_a_line_ends_at_its_pass_as_the_send_at_once_is_refused():
    """A plan of a send to a selection keeps the line it states: one that a send made at once would be refused for is
    admitted when made, and ends at its pass for it, opening nothing.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats. Two sends, each made at once and then
    made as a plan that eli applies: to `agent/k1` alone under a line of one; and to `agent/k1` and `agent/k2` under a
    line of three (§4.7: a line over a single copy, a selection of one seat included, and a line whose number is above
    the selection are refused; §5 and §8.1: a plan's shape is checked at its pass, and a check that fails there ends
    it).

    Expected behavior:
    - the sends made at once are refused `line_over_one_copy` and `line_past_copies`;
    - each plan is admitted, counting one task for each seat it names;
    - each apply records the plane's end of the plan, stating the code its send made at once was refused with;
    - no apply opens a task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    cases = (([k1], {"line": {"n": 1}}), ([k1, k2], {"line": {"n": 3}}))
    at_once = [refused(S.send, w, "eli", ASKER, seats, "planned", **stated).code for seats, stated in cases]
    assert at_once == ["line_over_one_copy", "line_past_copies"]
    ended = []
    for seats, stated in cases:
        planned, plan = S.send(w, "eli", ASKER, seats, "planned", plan=True, **stated)
        applied, opened = S.apply(planned, "eli", ASKER, plan["plan"])
        ended.append((plan["count"], opened, [brief(e)[2:] for e in applied.entries[len(planned.entries):]]))
    assert ended == [(1, None, [("line_over_one_copy",)]), (2, None, [("line_past_copies",)])]


def test_two_plans_that_differ_only_in_what_else_they_state_are_two_plans():
    """Two plans of one selection and one content are one plan where they state the same, a default stated being nothing
    stated, and two plans where they differ in anything else they state; and each passes as what it stated.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; from one state eli plans a send of one
    content to `agent/k1` and `agent/k2` four times, and applies each plan: stating nothing more; stating one copy;
    stating a line of one and a deadline of 500; and stating that line and `rest: detach` (§4.7; §5: a plan waits for
    its author's own apply of the same digest, and its shape is decided when it passes).

    Expected behavior:
    - the plan that states one copy has the digest of the plan that states nothing;
    - each plan that states a line has a digest of its own, neither that one nor the other's;
    - the applies of the first two each open a task at each seat, in no set;
    - the apply of the third opens a set under the line of one, due at 500, whose copies are a task at each seat and
      whose close cancels the rest;
    - the apply of the fourth opens such a set whose close detaches the rest.
    """
    def opened(planned, plan):
        w, ref = S.apply(planned, "eli", ASKER, plan["plan"])
        if isinstance(ref, list):
            return [(S.read(w, {"task": t})["to"], S.read(w, {"task": t})["set"]) for t in ref]
        held = S.read(w, {"set": ref})
        return held["line"], held["rest"], held["deadline"] == 500, [S.read(w, {"task": t})["to"] for t in held["copies"]]
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    made = [S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, **stated)
            for stated in ({}, {"copies": 1}, {"line": {"n": 1}, "deadline": 500}, {"line": {"n": 1}, "rest": "detach"})]
    plain, one_copy, lined, detached = [plan["plan"] for _, plan in made]
    assert one_copy == plain
    assert len({plain, lined, detached}) == 3
    assert [opened(*each) for each in made] == [
        [(k1, None), (k2, None)], [(k1, None), (k2, None)],
        ({"n": 1}, "cancel", True, [k1, k2]), ({"n": 1}, "detach", False, [k1, k2])]


def test_a_plan_keeps_each_word_a_selection_takes_and_no_other():
    """What a plan of a send to a selection keeps of the words it is made with: each word a selection takes whose value
    is not the one a selection has where it says nothing, and no word a selection does not take.

    Scenario: the words of one plan: a line of one; one copy and `rest: cancel`, each the value a selection has where
    it says nothing; and a gate of approval and a time to reply by, two words a send to one seat takes and a send to a
    selection does not (§4.7; the text does not say what a selection that states one of those two is answered, and
    this holds only that a plan made with one is the plan made without it).

    Expected behavior:
    - of the five words the plan keeps the line alone.
    """
    assert T._stated(dict(line={"n": 1}, copies=1, rest="cancel", gate="approval", reply_by=30)) == {"line": {"n": 1}}


def test_a_plan_in_a_capacity_that_names_no_live_hold_of_its_seat_is_refused_when_it_is_made():
    """A plan of a send to a selection in a capacity that names no live hold of the seat it is made as is refused when
    it is made, as the send made at once is, and leaves no entry.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats; eli took `lock/x` as
    `agent/eli` and released it, and p1 holds `lock/y` as `agent/k1`. As `agent/eli`, eli sends to `agent/k1` and
    `agent/k2`, at once and then as a plan, in each of three capacities: `b99`, an id that names nothing; the hold eli
    released; and p1's hold, which is another seat's (§2: a capacity is another seat that the seat acted as holds,
    which must be live; §8.1, "Which refusal": a capacity is among an act's lookups, after its seat, and a plan of a
    send checks its capacity when it is made).

    Expected behavior:
    - each send made at once is refused `capacity_ended`, and leaves no entry;
    - each plan is refused `capacity_ended`, and leaves no entry.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, released = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w = S.release(w, "eli", released, as_seat=ASKER)
    w, another = S.take(w, "p1", "lock", "y", as_seat=k1)
    at_once, planned = [], []
    for capacity in ("b99", released, another):
        for met, how in ((at_once, {}), (planned, {"plan": True})):
            r = refused(S.send, w, "eli", ASKER, [k1, k2], "from the lock", capacity=capacity, **how)
            met.append((r.code, (r.world or w).entries == w.entries))
    assert at_once == [("capacity_ended", True)] * 3
    assert planned == [("capacity_ended", True)] * 3


def test_a_plan_made_in_a_capacity_whose_lease_has_run_out_records_the_lapse_and_is_refused_as_a_gated_send_is():
    """A plan of a send to a selection made in a capacity whose hold's lease has run out, its end not yet recorded,
    records that end first and is refused, as a send gated on approval made in that capacity is.

    Scenario: under no line of §6.7, `lock` declared with a lease of 100 that work renews; eli and p1 to p3 attend
    their own seats, and at 0 eli takes `lock/x` as `agent/eli`; at 300, with no pass of the courier since, two acts
    are made from that one state, each by eli in the capacity of that hold: a plan of a send to `agent/k1` and
    `agent/k2`, and a send to `agent/k1` gated on approval (§8.1, step 4: for every fact the act names, any end that
    has passed is recorded first; §2: a capacity must be live; §1.1: ends recorded on the way to a refusal stay).

    Expected behavior:
    - the plan is refused `capacity_ended`, and the hold's lapse, due at 100, is recorded on its way;
    - the gated send is refused `capacity_ended`, and the hold's lapse, due at 100, is recorded on its way.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100, keepalive=False)
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    late = S.tick(w, 300)
    met = []
    for to, how in (([k1, k2], {"plan": True}), (k1, {"gate": "approval"})):
        r = refused(S.send, late, "eli", ASKER, to, "from the lock", capacity=hold, **how)
        met.append((r.code, [(brief(e), e["due"]) for e in r.world.entries[len(late.entries):]]))
    assert met == [("capacity_ended", [(("end", hold, "lapsed"), 100)])] * 2


def test_a_plan_whose_capacity_has_ended_by_its_pass_ends_there_as_a_send_gated_on_approval_does():
    """A plan of a send to a selection in a capacity whose hold has ended by its pass ends there, the plane's end stating
    `capacity_gone`, as a send gated on approval in that capacity does at its pass, and opens nothing; and the plan has
    ended, whatever the seat holds afterwards.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats, and eli holds `lock/x` as
    `agent/eli`. In the capacity of that hold, as `agent/eli`, eli plans a send to `agent/k1` and `agent/k2`, and sends
    `agent/k1` a message gated on approval; eli releases the hold; then eli applies the plan, and the scope's owner
    approves the gated send; then eli applies the plan's digest again, and once more after taking `lock/x` anew as
    `agent/eli` (§5: at the pass the plane reads again the capacity the act was made in, and an act whose capacity has
    ended by then ends `capacity_gone` with no `pass` entry, its author told; a check that fails at a plan's pass ends
    the plan and releases what it held; an `apply` of a plan that no longer waits is refused `plan_ended`, carrying how
    it stopped waiting; §1.1: the plane's `end` of a gated act states `capacity_gone`).

    Expected behavior:
    - the apply opens nothing, and records one entry: the plane's end of the plan, stating `capacity_gone`;
    - the approval records the owner's `witness`, and then the plane's end of the gated send, stating `capacity_gone`;
    - both acts read `ended`, and eli's seat is served the ending of the plan, then that of the gated send;
    - each later apply of the plan's digest is refused `plan_ended`, carrying `capacity_gone`, eli's seat holding the
      capacity anew or not, and leaves no entry;
    - the space holds no task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, capacity=hold)
    (planned,) = w.gated                                 # the plan is the space's one gated act so far
    w, gated = S.send(w, "eli", ASKER, k1, "needs approval", gate="approval", capacity=hold)
    w = S.release(w, "eli", hold, as_seat=ASKER)
    applied, opened = S.apply(w, "eli", ASKER, plan["plan"])
    assert (opened, [(brief(e), e["author"]) for e in applied.entries[len(w.entries):]]) == \
        (None, [(("end", planned, "capacity_gone"), "plane")])
    approved = S.witness(applied, "owner", None, gated)
    assert [brief(e) for e in approved.entries[len(applied.entries):]] == \
        [("witness", gated, "approved"), ("end", gated, "capacity_gone")]
    assert [S.read(approved, {"gated": g})["state"] for g in (planned, gated)] == ["ended", "ended"]
    assert [it["fact"] for it in S.read(approved, {"head": ASKER}) if it["word"] == "ending"] == [planned, gated]
    again = refused(S.apply, approved, "eli", ASKER, plan["plan"])
    anew, _ = S.take(approved, "eli", "lock", "x", as_seat=ASKER)
    once_more = refused(S.apply, anew, "eli", ASKER, plan["plan"])
    assert [(r.code, r.details.get("state"), (r.world or at).entries == at.entries)
            for r, at in ((again, approved), (once_more, anew))] == \
        [("plan_ended", "capacity_gone", True), ("plan_ended", "capacity_gone", True)]
    assert not anew.tasks


def test_a_plan_in_a_live_capacity_opens_its_tasks_under_it():
    """A plan of a send to a selection in a capacity whose hold is live at its pass opens its tasks under that hold: its
    apply is work under it.

    Scenario: under no line of §6.7, `lock` declared with a lease of 100 that work renews; eli and p1 to p3 attend
    their own seats, and at 0 eli takes `lock/x` as `agent/eli`; in the capacity of that hold eli plans a send to
    `agent/k1` and `agent/k2`, and applies the plan at 60; the courier passes at 120 (§1.1: an entry's author is the
    principal, the seat it acted as and the capacity it named, and a plan's apply records the plan's taking effect;
    §2: an act may name a capacity; §3.2: work under a hold renews its lease; §5: at the pass the plane reads again
    the capacity the act was made in, and the tasks open in its author's `send`).

    Expected behavior:
    - the plan is admitted, its entry made by eli as `agent/eli` in the capacity of the hold;
    - the apply records one entry, the plan's `send`, made by eli as `agent/eli` in the capacity of the hold;
    - it opens a task at each address, each waiting there;
    - at 120 the hold is still live, its lease renewed by the apply; where the plan is not applied, the hold has lapsed
      by then.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100, keepalive=False)
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    planned, plan = S.send(w, "eli", ASKER, [k1, k2], "from the lock", plan=True, capacity=hold)
    assert planned.entries[-1]["author"] == dict(principal="eli", seat=ASKER, capacity=hold)
    applied, tasks = S.apply(S.tick(planned, 60), "eli", ASKER, plan["plan"])
    assert [(e["act"], e["author"]) for e in applied.entries[len(planned.entries):]] == \
        [("send", dict(principal="eli", seat=ASKER, capacity=hold))]
    assert [(S.read(applied, {"task": t})["to"], S.read(applied, {"task": t})["position"]) for t in tasks] == \
        [(k1, "waiting"), (k2, "waiting")]
    assert [S.read(S.courier(S.tick(at, 60)), {"hold": hold})["live"] for at in (applied, S.tick(planned, 60))] == \
        [True, False]


def test_a_plan_expires_as_a_gated_act_does_and_an_apply_after_that_finds_it_ended():
    """A plan of a send to a selection expires as any gated act does: at the time its author stated as its expiry, or
    else at the deadline it states for what it would open, or else after 24 hours; and an apply after that time finds
    the plan ended.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; at 0 eli plans three sends: to `agent/k1`
    and `agent/k2`, stating a deadline of 500; to `agent/k1` alone, stating that deadline and an expiry of 200; and to
    `agent/k2` alone, stating neither; at 600, with no pass of the courier since, eli applies the first (§5: a gated
    act expires at the time its author stated as its expiry, or else at the deadline its author stated for what it
    would open, or else after 24 hours; an `apply` of a plan that no longer waits is refused `plan_ended`, carrying
    how it stopped waiting; §8.1, step 4: an act brings up to date what it names; "Whose before what": a refused act
    commits only what fell due on its author's own facts, and a plan's expiry is the plane's own step).

    Expected behavior:
    - the three plans read as expiring at 500, at 200 and at 86400;
    - the apply at 600 is refused `plan_ended`, carrying `expired`, and records nothing;
    - the courier's next pass records the plan's expiry, due at 500; the plan reads `expired`, and the space holds no
      task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "due", plan=True, deadline=500)
    (due,) = w.gated                                     # the first plan is the space's one gated act so far
    w, _ = S.send(w, "eli", ASKER, [k1], "sooner", plan=True, deadline=500, expires=200)
    w, _ = S.send(w, "eli", ASKER, [k2], "plain", plan=True)
    assert [S.read(w, {"gated": g})["expires"] for g in w.gated] == [500, 200, 86400]
    late = S.tick(w, 600)
    r = refused(S.apply, late, "eli", ASKER, plan["plan"])
    assert (r.code, r.details["state"], r.world) == ("plan_ended", "expired", None)
    passed = S.courier(late)
    assert (brief(passed.entries[len(late.entries)]), passed.entries[len(late.entries)]["due"]) == \
        (("end", due, "expired"), 500)
    assert (S.read(passed, {"gated": due})["state"], passed.tasks) == ("expired", {})


def test_a_send_to_a_selection_in_a_capacity_is_admitted_in_that_capacity():
    """A send to a selection that names a capacity is admitted as a send to one seat is: its entry is made in that
    capacity, it is work under that hold, what has fallen due on the hold is applied first, and an ended hold is no
    capacity.

    Scenario: under no line of §6.7, `lock` declared with one place and a lease of 100 that work renews; eli attends
    `agent/eli` and holds `lock/x` as that seat; at 60 eli sends as `agent/eli`, in the capacity of that hold, to
    `agent/k1` and `agent/k2`; the courier passes at 120; at 300, with no pass of the courier since, eli sends in the
    hold again (§2: an act may name a capacity, another seat that the seat it acts as holds, which must be live; §3.2:
    work renews a lease; §4.7; §8.1, step 4: an act applies first what is due on the facts it names).

    Expected behavior:
    - the send is admitted, and its one entry names its message and a task at each address, its author eli as
      `agent/eli` in the capacity of the hold;
    - each task waits at its address;
    - at 120 the hold is still live, its lease renewed by the send;
    - the send at 300 is refused `capacity_ended`, and the hold's lapse at 160 is recorded on its way.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any", lease=100, keepalive=False)
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w = S.tick(w, 60)
    before = len(w.entries)
    w, tasks = S.send(w, "eli", ASKER, [k1, k2], "from the lock", capacity=hold)
    assert [(brief(e)[:4], e["author"]) for e in w.entries[before:]] == [
        (("send", w.tasks[tasks[0]]["message"], *tasks), dict(principal="eli", seat=ASKER, capacity=hold))]
    assert [(S.read(w, {"task": t})["to"], S.read(w, {"task": t})["position"]) for t in tasks] == \
        [(k1, "waiting"), (k2, "waiting")]
    w = S.courier(S.tick(w, 60))
    assert S.read(w, {"hold": hold})["live"]
    r = refused(S.send, S.tick(w, 180), "eli", ASKER, [k1, k2], "again", capacity=hold)
    assert (r.code, [(brief(e), e["due"]) for e in r.world.entries[len(w.entries):]]) == \
        ("capacity_ended", [(("end", hold, "lapsed"), 160)])


def test_a_send_to_a_selection_about_a_fact_is_refused():
    """A send to a selection that is about a fact is refused, since a joined message joins one task and a selection
    opens many.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli sends p1 a task, then sends to
    `agent/k1` and `agent/k2` about that task, and again about an id that names nothing (§4.3: a message about an open
    task, by one of its two parties, to the other, joins it; §4.7).

    Expected behavior:
    - each of the two sends is refused `about_on_a_selection`, the second with no lookup of what it is about;
    - the task has no joined message.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, t = S.send(w, "eli", ASKER, k1, "a task")
    codes = [refused(S.send, w, "eli", ASKER, [k1, k2], "about it", about=about).code for about in (t, "t99")]
    assert codes == ["about_on_a_selection", "about_on_a_selection"]
    assert S.read(w, {"task": t})["joined"] == 0


# ---- a plan to one seat, how a plan stopped waiting, and the order at its pass (§5) ----
def test_a_plan_to_one_seat_is_made_and_passes_in_the_capacity_it_names():
    """A plan of a send to one seat names the capacity it is made in, as a plan of a selection does: it is looked up
    when the plan is made, read again at its pass, and its apply is made in it.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats; eli took `lock/x` as
    `agent/eli` and released it, and holds `lock/y` as that seat. As `agent/eli`, eli plans a send to `agent/k1` in the
    capacity of the released hold, and then in that of the live one; from that state eli releases the live hold and
    applies the plan, and, apart, applies it with the hold live (§5: a plan of a send to one seat is a plan of a
    selection of that seat; at the pass the plane reads again the capacity the act was made in, and one that has ended
    by then ends the act `capacity_gone`; its tasks open in its author's `send`, in that capacity; §8.1: a plan checks
    its capacity when it is made).

    Expected behavior:
    - the plan in the released hold's capacity is refused `capacity_ended`, and leaves no entry;
    - the plan in the live hold's capacity is admitted;
    - applied after the hold's release, it opens nothing, and records the plane's end of the plan, stating
      `capacity_gone`;
    - applied with the hold live, it records one entry, its `send`, made by eli as `agent/eli` in the capacity of the
      hold, and opens a task at `agent/k1`.
    """
    k1 = ("agent", "k1")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, released = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w = S.release(w, "eli", released, as_seat=ASKER)
    w, hold = S.take(w, "eli", "lock", "y", as_seat=ASKER)
    r = refused(S.send, w, "eli", ASKER, k1, "from the lock", plan=True, capacity=released)
    assert (r.code, (r.world or w).entries == w.entries) == ("capacity_ended", True)
    planned, plan = S.send(w, "eli", ASKER, k1, "from the lock", plan=True, capacity=hold)
    (gid,) = planned.gated                               # the plan is the space's one gated act
    gone = S.release(planned, "eli", hold, as_seat=ASKER)
    ended, opened = S.apply(gone, "eli", ASKER, plan["plan"])
    assert (opened, [brief(e) for e in ended.entries[len(gone.entries):]]) == (None, [("end", gid, "capacity_gone")])
    applied, task = S.apply(planned, "eli", ASKER, plan["plan"])
    assert [(e["act"], e["author"]) for e in applied.entries[len(planned.entries):]] == \
        [("send", dict(principal="eli", seat=ASKER, capacity=hold))]
    assert S.read(applied, {"task": task})["to"] == k1


def test_a_plan_to_one_seat_that_states_a_deadline_expires_at_it_and_its_task_carries_it():
    """A plan of a send to one seat that states a deadline expires at that deadline, not after 24 hours, and the task it
    opens carries the deadline.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; at 0 eli plans a send to `agent/k1`
    stating a deadline of 500; from that state eli applies the plan at 100, and, apart, at 600 with no pass of the
    courier since (§5: a gated act expires at the time its author stated as its expiry, or else at the deadline it
    stated for what it would open; a plan of a send to one seat keeps what a selection's plan does; §4.2).

    Expected behavior:
    - the plan reads as expiring at 500;
    - applied at 100, it opens a task at `agent/k1` due at 500;
    - applied at 600, it is refused `plan_ended`, carrying `expired`.
    """
    k1 = ("agent", "k1")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, k1, "due", plan=True, deadline=500)
    (gid,) = w.gated
    applied, t = S.apply(S.tick(w, 100), "eli", ASKER, plan["plan"])
    r = refused(S.apply, S.tick(w, 600), "eli", ASKER, plan["plan"])
    assert (S.read(w, {"gated": gid})["expires"], S.read(applied, {"task": t})["deadline"]) == (500, 500)
    assert (r.code, r.details["state"]) == ("plan_ended", "expired")


def test_an_apply_of_a_plan_that_passed_is_refused_plan_ended_and_carries_passed():
    """An `apply` of a plan that has passed is refused `plan_ended`, carrying `passed`, and records nothing.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli plans a send to `agent/k1` and
    `agent/k2`, applies it, and applies it again (§5: an `apply` of a plan that no longer waits, a plan that passed
    included, is refused `plan_ended`, and the refusal carries how the plan stopped waiting).

    Expected behavior:
    - the first apply opens a task at each address;
    - the second is refused `plan_ended`, carrying `passed`, and leaves no entry and no other task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True)
    w, tasks = S.apply(w, "eli", ASKER, plan["plan"])
    r = refused(S.apply, w, "eli", ASKER, plan["plan"])
    assert (len(tasks), r.code, r.details["state"], (r.world or w).entries == w.entries, len(w.tasks)) == \
        (2, "plan_ended", "passed", True, 2)


def test_an_apply_of_a_plan_that_ended_at_its_pass_carries_the_code_it_ended_with():
    """An `apply` of a plan that ended at its pass, for its shape, is refused `plan_ended`, carrying the code the plan
    ended with; the plan's gated act reads `ended`.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli plans a send to `agent/k1` and
    `agent/k2` stating two copies, applies it, and applies it again (§5: a check that fails at the pass ends the plan;
    an `apply` of a plan that no longer waits is refused `plan_ended`, carrying the code it ended with; §4.7).

    Expected behavior:
    - the first apply records the plane's end of the plan, stating `copies_on_a_selection`;
    - the second is refused `plan_ended`, carrying `copies_on_a_selection`;
    - the plan reads `ended`.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, copies=2)
    (gid,) = w.gated
    ended, opened = S.apply(w, "eli", ASKER, plan["plan"])
    r = refused(S.apply, ended, "eli", ASKER, plan["plan"])
    assert (opened, [brief(e) for e in ended.entries[len(w.entries):]]) == \
        (None, [("end", gid, "copies_on_a_selection")])
    assert (r.code, r.details["state"], S.read(ended, {"gated": gid})["state"]) == \
        ("plan_ended", "copies_on_a_selection", "ended")


def test_two_plans_of_one_author_that_end_for_different_reasons_each_carry_their_own_code():
    """Two plans of one author that end for different reasons each keep the code they ended with: an `apply` of each
    is refused `plan_ended`, carrying its own.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats, and eli holds `lock/x` as
    `agent/eli`. As `agent/eli`, eli plans a send to `agent/k1` and `agent/k2` stating two copies, and in the capacity
    of that hold plans a send to `agent/k2` and `agent/k3`; eli applies the first plan; eli releases the hold and applies
    the second; then eli applies each plan's digest again (§5: a check that fails at the pass ends the plan; an act
    whose capacity has ended by its pass ends `capacity_gone`; an `apply` of a plan that no longer waits is refused
    `plan_ended`, carrying the code it ended with; §4.7).

    Expected behavior:
    - the first apply records the plane's end of the first plan, stating `copies_on_a_selection`;
    - the second apply records the plane's end of the second plan, stating `capacity_gone`;
    - the first plan's apply again is refused `plan_ended`, carrying `copies_on_a_selection`, and the second plan's is
      refused `plan_ended`, carrying `capacity_gone`.
    """
    k1, k2, k3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w, copies = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, copies=2)
    w, gone = S.send(w, "eli", ASKER, [k2, k3], "from the lock", plan=True, capacity=hold)
    first, second = w.gated
    copied, _ = S.apply(w, "eli", ASKER, copies["plan"])
    released = S.release(copied, "eli", hold, as_seat=ASKER)
    ended, _ = S.apply(released, "eli", ASKER, gone["plan"])
    assert [brief(e) for e in copied.entries[len(w.entries):] + ended.entries[len(released.entries):]] == \
        [("end", first, "copies_on_a_selection"), ("end", second, "capacity_gone")]
    again = [refused(S.apply, ended, "eli", ASKER, plan["plan"]) for plan in (copies, gone)]
    assert [(r.code, r.details["state"]) for r in again] == \
        [("plan_ended", "copies_on_a_selection"), ("plan_ended", "capacity_gone")]


def test_a_plan_made_again_after_its_digest_stopped_waiting_is_a_plan_like_any_other():
    """A plan made again, with the digest of a plan that no longer waits, is a plan like any other: its apply passes.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; at 0 eli plans a send to `agent/k1` and
    `agent/k2` stating an expiry of 200; the courier passes at 300; eli plans the same send again, with no expiry, and
    applies the digest (§5: a plan waits for its author's own `apply` of the same digest, and expires as any gated act
    does).

    Expected behavior:
    - the plan made again has the first plan's digest;
    - its apply opens a task at `agent/k1` and at `agent/k2`.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True, expires=200)
    w = S.courier(S.tick(w, 300))
    w, again = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True)
    w, tasks = S.apply(w, "eli", ASKER, again["plan"])
    assert (again["plan"], [S.read(w, {"task": t})["to"] for t in tasks]) == (plan["plan"], [k1, k2])


def test_a_retry_of_an_apply_that_passed_under_its_id_is_answered_with_its_first_answer():
    """A retry of an `apply` that passed, under the same id, is answered with what the first recorded, and records
    nothing; the plan's having passed is not read for it.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli plans a send to `agent/k1` and
    `agent/k2`, applies it under the id `apply-1`, and applies it again under that id (§8.1 step 2: a retry under an id
    is answered with what was recorded, decided before anything else).

    Expected behavior:
    - the retry answers the message the first apply opened, the root of its two tasks (§4.7), and leaves no entry.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True)
    w, tasks = S.apply(w, "eli", ASKER, plan["plan"], id="apply-1")
    again, answer = S.apply(w, "eli", ASKER, plan["plan"], id="apply-1")
    assert (answer, again.entries == w.entries) == (w.tasks[tasks[0]]["message"], True)
    assert {w.tasks[t]["message"] for t in tasks} == {answer}


def test_at_a_plans_pass_its_capacity_comes_before_its_shape_and_its_shape_before_the_repeats_guard():
    """At a plan's pass the order is its capacity, then its shape, then the guard on repeats, all before anything opens:
    a plan that fails more than one ends with the first's code.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats, and eli holds `lock/x` as
    `agent/eli`; at 0 eli sends `agent/k1` the words "again"; the owner sets the repeats line to 10; at 20, from that
    one state, eli plans three sends of "again" to `agent/k1` and `agent/k2`: in the hold's capacity stating two
    copies; stating two copies; stating nothing more. For each, the owner sets the repeats line back to 86400, eli
    releases the hold for the first, and eli applies the plan (§5: at a plan's pass the order is its capacity, then its
    shape, then the guard on repeats; §6.7: the repeats guard; §4.7).

    Expected behavior:
    - the first plan ends `capacity_gone`, the second `copies_on_a_selection`, the third `repeat`;
    - no apply opens a task.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w, _ = S.send(w, "eli", ASKER, k1, "again")
    w = S.tick(S.rule(w, "owner", "limit", repeats=10), 20)
    ended = []
    for stated in ({"capacity": hold, "copies": 2}, {"copies": 2}, {}):
        planned, plan = S.send(w, "eli", ASKER, [k1, k2], "again", plan=True, **stated)
        planned = S.rule(planned, "owner", "limit", repeats=86400)
        if "capacity" in stated:
            planned = S.release(planned, "eli", hold, as_seat=ASKER)
        applied, opened = S.apply(planned, "eli", ASKER, plan["plan"])
        ended.append((opened, [brief(e)[2:] for e in applied.entries[len(planned.entries):]]))
    assert ended == [(None, [("capacity_gone",)]), (None, [("copies_on_a_selection",)]), (None, [("repeat",)])]


def test_a_plan_to_one_seat_is_a_plan_of_a_selection_of_that_seat_whole():
    """A plan of a send to one seat keeps and digests what a plan of a selection of that seat does: copies, what it is
    about or a line that it states end it at its pass with a selection's codes, and its digest is that of the plan of
    the selection of that one seat stating the same.

    Scenario: under no line of §6.7, `lock` declared; eli and p1 to p3 attend their own seats, and eli holds `lock/x` as
    `agent/eli`; eli sends `agent/k2` a task. From that state eli plans sends to `agent/k1` stating two copies, about
    that task, and a line of one, and applies each; and plans sends of one content to `agent/k1` and to the selection
    of `agent/k1` alone, stating nothing more, the hold's capacity, and a deadline of 500 (§5: a plan of a send to one
    seat is a plan of a selection of that seat, whole; §4.7).

    Expected behavior:
    - the applies end the plans with `copies_on_a_selection`, `about_on_a_selection` and `line_over_one_copy`, opening
      nothing;
    - the three plans to `agent/k1` have three digests, and each is the digest of the plan to the selection of
      `agent/k1` stating the same.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ASKER)
    w, t = S.send(w, "eli", ASKER, k2, "a task")
    ended = []
    for stated in ({"copies": 2}, {"about": t}, {"line": {"n": 1}}):
        planned, plan = S.send(w, "eli", ASKER, k1, "planned", plan=True, **stated)
        applied, opened = S.apply(planned, "eli", ASKER, plan["plan"])
        ended.append((opened, [brief(e)[2:] for e in applied.entries[len(planned.entries):]]))
    assert ended == [(None, [("copies_on_a_selection",)]), (None, [("about_on_a_selection",)]),
                     (None, [("line_over_one_copy",)])]

    def digest(to, **stated):
        return S.send(w, "eli", ASKER, to, "planned", plan=True, **stated)[1]["plan"]
    each = ({}, {"capacity": hold}, {"deadline": 500})
    one = [digest(k1, **stated) for stated in each]
    assert (len(set(one)), one) == (3, [digest([k1], **stated) for stated in each])


def test_an_apply_declares_the_plan_it_applies():
    """The `send` of a plan's apply declares the plan's digest, among its pairs by name.

    Scenario: under no line of §6.7, eli and p1 to p3 attend their own seats; eli plans a send to `agent/k1` and
    `agent/k2`, and applies it (§1.1: an entry declares what its act stated, the pairs in the order of their names;
    §5: a plan's apply records the plan's taking effect).

    Expected behavior:
    - the apply records one entry, its `send`, whose pairs are `[plan, <digest>]` and then `[selection, <digest>]`.
    """
    k1, k2 = ("agent", "k1"), ("agent", "k2")
    w = fleet(n=3)
    w, plan = S.send(w, "eli", ASKER, [k1, k2], "planned", plan=True)
    applied, _ = S.apply(w, "eli", ASKER, plan["plan"])
    (sent,) = applied.entries[len(w.entries):]
    assert (sent["act"], list(stated(sent).items())) == \
        ("send", [("plan", plan["plan"]), ("selection", plan["selection"])])
