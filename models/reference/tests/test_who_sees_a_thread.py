# SPDX-License-Identifier: Apache-2.0
"""Who sees a fact (§8.3): as the seat an act is made as, a party sees a fact exactly when the plane would
let it, as that seat, act on the fact or read it. Each test names one party the plane lets act on a thread, and holds
that it sees the thread, by a message about it, an answer naming it or a record over it; and one it does not let, which
is refused as about an id that names nothing."""
import pytest

from kernel import surface as S
from kernel.entry import brief
from kernel.world import Refused, World

PIA, QUIN, RAE, UMA = ("agent", "pia"), ("agent", "quin"), ("agent", "rae"), ("agent", "uma")
FRONT = ("desk", "front")
OWN = ("agent", "own")


def space(**desk):
    """pia, quin, rae and uma, each at its own agent's seat; `desk`, a role whose seats parties hold, declared as
    given."""
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any", **desk)
    for p in ("pia", "quin", "rae", "uma"):
        w, _ = S.take(w, p, "agent", p)
    return w


def code(fn, *a, **kw):
    """The act's outcome: `admitted`, or the code it is refused with."""
    try:
        fn(*a, **kw)
    except Refused as r:
        return r.code
    return "admitted"


def told(fn, w, *a, **kw):
    """A refused act's code and the words of each entry it recorded on its way."""
    with pytest.raises(Refused) as r:
        fn(w, *a, **kw)
    kept = r.value.world if r.value.world is not None else w
    return r.value.code, [brief(e) for e in kept.entries[len(w.entries):]]


def test_a_hold_that_covers_a_tasks_seat_sees_the_task_as_it_may_take_it():
    """A seat that holds a region covering a task's seat sees the task, as it may take it.

    Scenario: `desk` matches by prefix; quin holds `desk/front` as `agent/quin`. pia sends `desk/front/a` a task. As
    `agent/quin`, quin sends uma a message about the task, and takes the task; rae, as `agent/rae`, sends uma a message
    about it (§3.1: a region covers the seats under it; §4.3; §8.3).

    Expected behavior:
    - quin's message is admitted, opening a task of its own, and quin's take is admitted;
    - rae's is refused `no_such_fact`.
    """
    w = space(match="prefix")
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, t = S.send(w, "pia", PIA, ("desk", "front/a"), "at a key under front")
    assert [code(S.send, w, "quin", QUIN, UMA, "about it", about=t), code(S.take, w, "quin", t, as_seat=QUIN, task=True),
            code(S.send, w, "rae", RAE, UMA, "about it", about=t)] == ["admitted", "admitted", "no_such_fact"]


def test_a_hold_past_its_term_is_ended_before_sight_rests_on_it():
    """A hold that sight would rest on is brought up to date first: one past its term has ended, so it lets nothing be
    seen, and its end, the author's own fact, is recorded.

    Scenario: `desk` holds for a term of 50, with two places; quin holds `desk/front` as `agent/quin`, and pia sends
    `desk/front` a task, and a selection of `desk/front` and `agent/uma` under the line `one`; at 40 uma takes
    `desk/front` as `agent/uma`, so that the seat stays held. At 60, as `agent/quin`, quin sends rae a message about
    the task, and answers the selection (§8.1, step 4: what is due comes first; "Whose before what").

    Expected behavior:
    - the message is refused `no_such_fact`, recording the end of quin's hold, `expired`, alone;
    - the answer is refused `not_custodian`, recording the same.
    """
    w = space(term=50, places=2)
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == QUIN)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, UMA], "either of you", line={"n": 1})
    w, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    w = S.tick(w, 20)
    assert told(S.send, w, "quin", QUIN, RAE, "re", about=t) == ("no_such_fact", [("end", hold, "expired")])
    assert told(S.answer, w, "quin", s, as_seat=QUIN) == ("not_custodian", [("end", hold, "expired")])


def test_a_copys_stakeholders_see_its_message():
    """A copy's stakeholders see its message: a holder of the copy's seat, its custodian, and a former custodian.

    Scenario: quin holds `desk/front` as `agent/quin`; pia sends `desk/front` a task. As `agent/quin`, quin sends rae a
    message about the task's message while it waits; again once quin has taken the task; and again once uma has taken
    `desk/front` as `agent/uma`, its second place, and quin has released the task and the hold. Before that, uma, as
    `agent/uma`, sends rae a message about it (§4.2: a copy's stakeholders may read its message; §8.3).

    Expected behavior:
    - quin's three are admitted;
    - uma's is refused `no_such_fact`.
    """
    w = space(places=2)
    w, hold = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    m = w.tasks[t]["message"]
    taken, _ = S.take(w, "quin", t, as_seat=QUIN)
    both, _ = S.take(taken, "uma", "desk", "front", as_seat=UMA)
    former = S.release(S.release(both, "quin", t, as_seat=QUIN), "quin", hold, as_seat=QUIN)
    assert [code(S.send, x, "quin", QUIN, RAE, "re", about=m) for x in (w, taken, former)] == ["admitted"] * 3
    assert code(S.send, w, "uma", UMA, RAE, "re", about=m) == "no_such_fact"


def test_a_former_custodian_sees_the_task_and_the_holders_of_a_copys_seat_see_its_set():
    """A former custodian sees the task it held, and its set; the holders of a copy's seat see the copy's set, and
    answer it on the copy.

    Scenario: quin holds `desk/front` as `agent/quin`; pia sends a selection of `desk/front` and `agent/uma` under the
    line `one`. As `agent/quin`, quin sends rae a message about the set, and answers the set; then quin takes the copy
    at `desk/front`, uma takes `desk/front` as `agent/uma`, its second place, quin releases the copy and the hold, and
    sends rae a message about the copy and about the set. Before that, rae, as `agent/rae`, sends uma a message about
    the set (§4.7; §8.3).

    Expected behavior:
    - quin's message about the set is admitted and its answer refused `answer_a_copy`, holder of the copy's seat;
    - once a former custodian, quin's messages about the copy and the set are admitted;
    - rae's is refused `no_such_fact`.
    """
    w = space(places=2)
    w, hold = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, s = S.send(w, "pia", PIA, [FRONT, UMA], "either of you", line={"n": 1})
    copy = next(c for c in w.sets[s]["copies"] if w.tasks[c]["to"] == FRONT)
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=s), code(S.answer, w, "quin", s, as_seat=QUIN)] == \
        ["admitted", "answer_a_copy"]
    held, _ = S.take(w, "quin", copy, as_seat=QUIN)
    held, _ = S.take(held, "uma", "desk", "front", as_seat=UMA)
    former = S.release(S.release(held, "quin", copy, as_seat=QUIN), "quin", hold, as_seat=QUIN)
    assert [code(S.send, former, "quin", QUIN, RAE, "re", about=x) for x in (copy, s)] == ["admitted"] * 2
    assert code(S.send, w, "rae", RAE, UMA, "re", about=s) == "no_such_fact"


def test_a_selections_addressee_sees_its_message():
    """Each addressee of a selection sees the selection's message, as it is one of the seats the message is to.

    Scenario: pia sends a selection of `agent/quin` and `agent/uma` under the line `one`. As `agent/quin`, quin sends
    rae a message about the selection's message; rae, as `agent/rae`, sends uma one (§4.2: a copy's addressee is one of
    its message's `to`; §8.3).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    w = space()
    w, s = S.send(w, "pia", PIA, [QUIN, UMA], "either of you", line={"n": 1})
    m = w.sets[s]["message"]
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=m), code(S.send, w, "rae", RAE, UMA, "re", about=m)] == \
        ["admitted", "no_such_fact"]


def test_a_selections_addressee_sees_its_message_once_its_copy_has_left_storage():
    """A selection's addressee sees its message as a seat it is to, and not only through its copy: once the copies
    have closed and left storage, it still sees the message.

    Scenario: pia sends a selection of `agent/quin` and `agent/uma` under the line `one`, and cancels it; both copies
    then leave storage (the model's own step; §4.2). As `agent/quin`, quin sends rae a message about the selection's
    message; rae, as `agent/rae`, sends uma one (§8.3: a message is seen by each seat it is to).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    from kernel import tasks as T
    w = space()
    w, s = S.send(w, "pia", PIA, [QUIN, UMA], "either of you", line={"n": 1})
    m, copies = w.sets[s]["message"], list(w.sets[s]["copies"])
    w = S.cancel(w, "pia", s, as_seat=PIA)
    for c in copies:
        w = T.retire(w, c)
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=m), code(S.send, w, "rae", RAE, UMA, "re", about=m)] == \
        ["admitted", "no_such_fact"]


@pytest.mark.parametrize("who", ["the seat it is served at", "a holder of a member seat"])
def test_the_seat_an_ask_is_served_at_and_a_holder_of_a_member_seat_see_the_ask(who):
    """An ask is seen as the seat it is served at and as a seat that holds a member seat, as it is in their head or
    their seat's: their answer is refused `not_asked`, the answer of one that sees it, and their message about it is
    admitted. Its message is to the seat it is served at alone, so a member sees the ask and not its message.

    Scenario: quin holds `desk/front` as `agent/quin`. pia asks `agent/quin`, expecting `agent/uma`; or asks
    `agent/uma`, expecting `desk/front`. As `agent/quin`, quin answers the ask, and sends rae a message about it and
    about its message (§4.7: it is served at the seat it is `to`; §8.3).

    Expected behavior:
    - the answer is refused `not_asked`, and the message about the ask is admitted;
    - the message about its message is admitted as the seat it is served at, and refused `no_such_fact` as the
      holder of a member seat.
    """
    w = space()
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    if who == "the seat it is served at":
        w, s = S.ask(w, "pia", PIA, QUIN, "agree?", expected=[UMA], line={"n": 1})
    else:
        w, s = S.ask(w, "pia", PIA, UMA, "agree?", expected=[FRONT], line={"n": 1})
    m = w.sets[s]["message"]
    assert [code(S.answer, w, "quin", s, as_seat=QUIN), code(S.send, w, "quin", QUIN, RAE, "re", about=s),
            code(S.send, w, "quin", QUIN, RAE, "re", about=m)] == \
        ["not_asked", "admitted", "admitted" if who == "the seat it is served at" else "no_such_fact"]


def test_a_posts_audience_sees_the_post():
    """A post is seen as a seat of its audience.

    Scenario: pia posts to the audience `agent/quin`. As `agent/quin`, quin sends rae a message about the post; rae,
    as `agent/rae`, sends uma one (§4.3; §8.3: a fact's audience).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    w = space()
    w, p = S.post(w, "pia", PIA, {QUIN}, "for quin to read")
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=p), code(S.send, w, "rae", RAE, UMA, "re", about=p)] == \
        ["admitted", "no_such_fact"]


def test_a_witness_of_a_task_it_may_not_see_is_refused_as_of_no_task_and_records_nothing():
    """The power to witness lets a seat act on any task, so a seat that holds it sees the task; a record by one that
    neither holds it nor sees the task, as the seat it is made as, is refused as one over an id that names no task,
    and records nothing; one that sees the task without the power is refused `no_power`.

    Scenario: `review`, a role of two places, carries `witness`, and rae holds `review/space` as `agent/rae`. pia sends
    `agent/quin` a task. rae witnesses it as `agent/rae`, in the capacity of her review hold; uma, as `agent/uma`,
    witnesses it, and witnesses `t99`, which names nothing; pia, as `agent/pia`, witnesses it (§6.3; §12: the power to
    witness; §8.1, "Whose before what").

    Expected behavior:
    - rae's is admitted;
    - uma's two are refused `no_such_fact`, alike, recording nothing;
    - pia's is refused `no_power`.
    """
    w = space()
    w = S.rule(w, "owner", "role", "review", eligible="any", places=2, carries=("witness",))
    w, review = S.take(w, "rae", "review", "space", as_seat=RAE)
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    assert code(S.witness, w, "rae", RAE, t, capacity=review) == "admitted"
    assert told(S.witness, w, "uma", UMA, t) == told(S.witness, w, "uma", UMA, "t99") == ("no_such_fact", [])
    assert code(S.witness, w, "pia", PIA, t) == "no_power"


def test_a_fact_that_is_no_thread_is_seen_as_the_seat_that_may_act_on_it():
    """A hold is seen as the seat that holds it or that it is a registration of, not as another seat of the same
    principal; a grant, by its grantor and its grantee as any seat they attend.

    Scenario: pia also registers `agent/pia2`; pia grants quin `send` as `agent/pia`. pia sends rae a message about her
    registration of `agent/pia`, as `agent/pia` and as `agent/pia2`; quin, as `agent/quin`, and uma, as `agent/uma`,
    send rae a message about the grant (§4.3: about a fact that is no thread, `not_a_thread`; §8.3).

    Expected behavior:
    - as `agent/pia`, `not_a_thread`; as `agent/pia2`, `no_such_fact`;
    - quin's `not_a_thread`, uma's `no_such_fact`.
    """
    w = space()
    w, _ = S.take(w, "pia", "agent", "pia2")
    mine = next(b for b, x in w.bindings.items() if x["holder"] == "pia" and (x["role"], x["region"]) == PIA)
    w, g = S.grant(w, "pia", "quin", {"send"}, as_seat=PIA)
    assert [code(S.send, w, "pia", PIA, RAE, "re", about=mine),
            code(S.send, w, "pia", ("agent", "pia2"), RAE, "re", about=mine)] == ["not_a_thread", "no_such_fact"]
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=g), code(S.send, w, "uma", UMA, RAE, "re", about=g)] == \
        ["not_a_thread", "no_such_fact"]


def test_a_send_about_a_task_its_author_does_not_see_looks_its_address_up_first():
    """The address's role is looked up before the fact a send is about: one about a task its author does not see, to a
    seat of a role not declared, is refused `undeclared`.

    Scenario: pia sends quin a task; rae, as `agent/rae`, sends a message about it to `nobody/x`, whose role is not
    declared, and one to `agent/quin` (§8.1, step 5: the lookups an act needs, the address's first; §8.3).

    Expected behavior:
    - the first is refused `undeclared`, and the second `no_such_fact`.
    """
    w, t = S.send(space(), "pia", PIA, QUIN, "x")
    assert [code(S.send, w, "rae", RAE, to, "re", about=t) for to in (("nobody", "x"), QUIN)] == \
        ["undeclared", "no_such_fact"]


def two_holds_of_one_seat():
    """`desk` matches by prefix, holds for a term of 50 and has two places. quin takes `desk/front` at 0 and
    `desk/front/a` at 40, both as `agent/quin`; pia sends `desk/front/a` a task, a selection of `desk/front/a` and
    `agent/uma` under the line `one`, and an ask of `agent/uma` expecting `desk/front/a`. Returns the space at 60, when
    the first hold has run out and the second has not, with the first hold and the facts by name."""
    w = space(match="prefix", places=2, term=50)
    w, first = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, _ = S.take(S.tick(w, 40), "quin", "desk", "front/a", as_seat=QUIN)
    at = ("desk", "front/a")
    w, t = S.send(w, "pia", PIA, at, "for the desk")
    w, s = S.send(w, "pia", PIA, [at, UMA], "either of you", line={"n": 1})
    w, ask = S.ask(w, "pia", PIA, UMA, "agree?", expected=[at], line={"n": "all"}, deadline=1000)
    return S.tick(w, 20), first, dict(task=t, selection=s, ask=ask)


HELD_ACTS = {
    "a message about the task": (lambda w, x: S.send(w, "quin", QUIN, RAE, "re", about=x["task"]), "admitted"),
    "an answer of the selection": (lambda w, x: S.answer(w, "quin", x["selection"], as_seat=QUIN), "answer_a_copy"),
    "an answer of the ask": (lambda w, x: S.answer(w, "quin", x["ask"], as_seat=QUIN), "not_asked"),
    "a message about the selection": (lambda w, x: S.send(w, "quin", QUIN, RAE, "re", about=x["selection"]),
                                      "admitted"),
}


@pytest.mark.parametrize("act", list(HELD_ACTS))
def test_a_seat_holds_another_while_any_of_its_holds_of_it_survives(act):
    """A seat holds another while any live hold of it that covers that seat survives what falls due: every such hold is
    brought up to date, and one that has run out takes nothing from another that has not.

    Scenario: as `two_holds_of_one_seat`. At 60, as `agent/quin`, quin makes one act (§3.1: a region covers the seats
    under it; §8.1, step 4; §8.3: a seat holds another where it holds a live hold that covers it). What varies is the
    act: a message to rae about the task, an answer of the selection, an answer of the ask, or a message to rae about
    the selection.

    Expected behavior:
    - the messages are admitted, each opening a task of its own; the answer of the selection is refused
      `answer_a_copy`, and the answer of the ask `not_asked`: quin sees each, holding `desk/front/a`;
    - each records first the end of quin's hold of `desk/front`, `expired`.
    """
    w, first, made = two_holds_of_one_seat()
    act_on, outcome = HELD_ACTS[act]
    try:
        out = act_on(w, made)
        after, got = (out[0] if isinstance(out, tuple) else out), "admitted"
    except Refused as r:
        after, got = r.world, r.code
    assert got == outcome
    assert brief(after.entries[len(w.entries)])[:3] == ("end", first, "expired")


@pytest.mark.parametrize("about", ["task", "selection"])
def test_a_message_about_a_thread_that_opens_a_task_records_first_what_its_sight_brought_due(about):
    """A message about a thread that opens a task of its own records first what sight of the thread brought up to date,
    as a refused one does.

    Scenario: `desk` holds for a term of 50, with two places; pia holds `desk/front` as `agent/pia`, and sends it a task,
    and a selection of `desk/front` and `agent/uma` under the line `one`; at 40 uma takes `desk/front` as `agent/uma`.
    At 60, as `agent/pia`, pia sends rae a message about one of them (§8.1, step 4: every hold sight may rest on is
    brought up to date first; §8.3). What varies is the thread: the task or the selection.

    Expected behavior:
    - the message is admitted, opening a task of its own;
    - its step records the end of pia's hold, `expired`, then the message's own entry.
    """
    w = space(term=50, places=2)
    w, hold = S.take(w, "pia", "desk", "front", as_seat=PIA)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, UMA], "either of you", line={"n": 1})
    w, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    w = S.tick(w, 20)
    after, _ = S.send(w, "pia", PIA, RAE, "re", about=t if about == "task" else s)
    assert [brief(e)[0] for e in after.entries[len(w.entries):]] == ["end", "send"]
    assert brief(after.entries[len(w.entries)])[:3] == ("end", hold, "expired")


def test_the_holds_sight_brings_due_end_in_the_order_of_their_takes():
    """The holds that sight of a thread rests on end in the order of the takes that began them, whatever the order of
    the seats the thread names.

    Scenario: `desk` holds for a term of 50, with two places; quin takes `desk/front`, then `desk/back`, as
    `agent/quin`; at 40 uma takes both as `agent/uma`. pia sends a selection of `desk/back` and `desk/front` under the
    line `one`. At 60, as `agent/quin`, quin sends rae a message about the selection (§8.1, step 4; §8.2: the order of
    the revisions that made the facts).

    Expected behavior:
    - the message is refused `no_such_fact`;
    - it records the end of quin's hold of `desk/front`, then of `desk/back`, each `expired`.
    """
    w = space(term=50, places=2)
    w, front = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, back = S.take(w, "quin", "desk", "back", as_seat=QUIN)
    w = S.tick(w, 40)
    for seat in ("front", "back"):
        w, _ = S.take(w, "uma", "desk", seat, as_seat=UMA)
    w, s = S.send(w, "pia", PIA, [("desk", "back"), FRONT], "either of you", line={"n": 1})
    w = S.tick(w, 20)
    assert told(S.send, w, "quin", QUIN, RAE, "re", about=s) == (
        "no_such_fact", [("end", front, "expired"), ("end", back, "expired")])


def test_a_capacity_that_carries_the_power_to_witness_gives_sight_on_a_send_as_on_a_record():
    """A seat that names, as the capacity of its act, a hold whose role carries the power to witness may act on every
    task, and so sees it, on a message about it as on a record over it.

    Scenario: `review` carries `witness`, and rae holds `review/space` as `agent/rae`; pia sends `agent/quin` a task.
    As `agent/rae`, rae sends uma a message about it in the capacity of her review hold, and again naming no capacity;
    and witnesses it in that capacity (§2: a power is used only where it is named; §6.3; §8.3).

    Expected behavior:
    - the message in the capacity is admitted, and so is the record;
    - the message in no capacity is refused `no_such_fact`.
    """
    w = space()
    w = S.rule(w, "owner", "role", "review", eligible="any", carries=("witness",))
    w, review = S.take(w, "rae", "review", "space", as_seat=RAE)
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    assert [code(S.send, w, "rae", RAE, UMA, "re", about=t, capacity=review),
            code(S.send, w, "rae", RAE, UMA, "re", about=t),
            code(S.witness, w, "rae", RAE, t, capacity=review)] == ["admitted", "no_such_fact", "admitted"]


def test_a_meters_recorder_sees_every_task_as_it_may_record_a_cost_on_it():
    """A principal a meter names as its recorder may record a cost on every task, and so sees every task, as any seat
    it attends; a cost naming an id that names no task is a lookup that missed.

    Scenario: the owner declares the meter `minutes`, naming rae its recorder; pia sends `agent/quin` a task. As
    `agent/rae`, rae sends uma a message about it, records a cost of 3 on it, and a cost on `t99`, which names nothing;
    uma, as `agent/uma`, sends rae a message about it (§1.5; §8.3).

    Expected behavior:
    - rae's message and cost are admitted, and the cost on `t99` refused `no_such_fact`;
    - uma's message is refused `no_such_fact`.
    """
    w = S.rule(space(), "owner", "meter", "minutes", recorders=("rae",))
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    assert [code(S.send, w, "rae", RAE, UMA, "re", about=t),
            code(S.witness, w, "rae", RAE, t, meter="minutes", amount=3),
            code(S.witness, w, "rae", RAE, "t99", meter="minutes", amount=3),
            code(S.send, w, "uma", UMA, RAE, "re", about=t)] == ["admitted", "admitted", "no_such_fact", "no_such_fact"]


def test_an_assign_naming_a_task_its_author_may_not_see_is_answered_as_one_naming_no_fact():
    """An `assign` names a task set aside, alone, or a role's seat, by its form. One naming a task its author may not
    see, as the seat it is made as, is answered as one naming an id that names no fact, as one naming nothing is: its
    author learns nothing of which ids name a task. The owner and the declarer of the role of its seat, who may assign it again once set aside,
    see it.

    Scenario: uma declares `bench` as `agent/uma`, and quin binds `bench/one` as `agent/quin`; pia sends `agent/quin` a
    task, and `bench/one` another. As
    `agent/rae`, rae assigns the first, and assigns `t99`, which names nothing; the owner assigns the first, and uma,
    as `agent/uma`, the second (§4.5; §8.1, "Whose before what"; §8.3).

    Expected behavior:
    - rae's two are refused `no_such_fact`, alike, recording nothing;
    - the owner's and uma's are refused `not_set_aside`: each sees its task, which is not set aside.
    """
    w = S.rule(space(), "uma", "role", "bench", as_seat=UMA, eligible="any")
    w, _ = S.take(w, "quin", "bench", "one", as_seat=QUIN)
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    w, bench = S.send(w, "pia", PIA, ("bench", "one"), "y")
    task = told(S.assign, w, "rae", t, as_seat=RAE)
    assert [code(S.assign, w, "owner", t), code(S.assign, w, "uma", bench, as_seat=UMA)] == ["not_set_aside"] * 2
    assert task == told(S.assign, w, "rae", "t99", as_seat=RAE) == ("no_such_fact", [])


def test_the_owner_and_the_declarer_of_a_tasks_seats_role_see_it_as_any_seat_they_act_as():
    """The scope's owner, and the principal that declared the role of a task's seat, may assign the task again once it
    is set aside, and so see it as any seat they act as: they may cite it, and answer a set of its copies as one that
    sees it.

    Scenario: uma declares `bench` as `agent/uma`, and quin binds `bench/one` as `agent/quin`; the owner takes
    `agent/own`. pia sends `bench/one` a task, a selection of `bench/one` and `agent/rae` under the line `one`, and
    `agent/quin` a task. As `agent/uma`, uma sends rae a message about the first task, answers the selection's set and
    sends rae a message about the set; as `agent/own`, the owner sends rae a message about quin's task, and one about
    the first task, at a seat of a role uma declared; as `agent/rae`, rae sends uma a message about the first task
    (§4.5, §12; §8.3).

    Expected behavior:
    - uma's messages are admitted, and her answer is refused `answer_a_copy`, as one that sees the set: it is no ask;
    - the owner's messages are admitted, each opening a task of its own;
    - rae's is refused `no_such_fact`.
    """
    w = S.rule(space(), "uma", "role", "bench", as_seat=UMA, eligible="any")
    w, _ = S.take(w, "quin", "bench", "one", as_seat=QUIN)
    w, _ = S.take(w, "owner", "agent", "own")
    w, bench = S.send(w, "pia", PIA, ("bench", "one"), "y")
    w, s = S.send(w, "pia", PIA, [("bench", "one"), RAE], "either of you", line={"n": 1})
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    assert [code(S.send, w, "uma", UMA, RAE, "re", about=bench), code(S.answer, w, "uma", s, as_seat=UMA),
            code(S.send, w, "uma", UMA, RAE, "re", about=s), code(S.send, w, "owner", OWN, RAE, "re", about=t),
            code(S.send, w, "owner", OWN, RAE, "re", about=bench), code(S.send, w, "rae", RAE, UMA, "re", about=bench)] == [
        "admitted", "answer_a_copy", "admitted", "admitted", "admitted", "no_such_fact"]


def a_hold_of_the_desk_past_its_term():
    """`desk` holds for a term of 50, with two places; quin holds `desk/front` as `agent/quin`, and pia sends `desk/front`
    a task; at 40 uma takes `desk/front` as `agent/uma`, so that the seat stays held, and the space's time moves to
    60. Returns the space before 40, the space at 60, quin's hold and the task."""
    w = space(term=50, places=2)
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == QUIN)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    later, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    return w, S.tick(later, 20), hold, t


def test_an_assign_by_a_seat_whose_hold_of_the_tasks_seat_ran_out_records_that_end_and_is_answered_as_no_fact():
    """An `assign` takes §8.1's step before it judges sight, as a message does: what is due on the holds sight of the
    task rests on is recorded first, and a hold past its term lets nothing be seen, so the `assign` is answered as one
    naming an id that names no fact, keeping that end, its author's own fact.

    Scenario: as `a_hold_of_the_desk_past_its_term`. quin, as `agent/quin`, assigns the task while its hold is live; at
    60, it assigns the task again, and sends rae a message about it (§8.1, step 4; §8.3).

    Expected behavior:
    - while the hold is live, the `assign` is refused `no_power`, recording nothing: quin sees the task;
    - at 60, the `assign` is refused `no_such_fact`, recording the hold's end, `expired`, alone;
    - the message at 60 is refused `no_such_fact`, recording the same end: one answer for sight.
    """
    w, later, hold, t = a_hold_of_the_desk_past_its_term()
    assert told(S.assign, w, "quin", t, as_seat=QUIN) == ("no_power", [])
    assert told(S.assign, later, "quin", t, as_seat=QUIN) == ("no_such_fact", [("end", hold, "expired")])
    assert told(S.send, later, "quin", QUIN, RAE, "re", about=t) == ("no_such_fact", [("end", hold, "expired")])


def test_an_assign_naming_nothing_by_a_seat_whose_hold_ran_out_records_that_end_as_one_naming_a_task_does():
    """An `assign` records what fell due on the holds of the seat it is made as whether or not its id names a task: an
    id that names nothing and one that names a task its author may not see are answered alike, with the same entries,
    so its author learns nothing of which ids name a task.

    Scenario: as `a_hold_of_the_desk_past_its_term`. At 60, quin, as `agent/quin`, assigns the task, and assigns
    `task-99`, which names nothing (§8.1, step 4 and "Whose before what"; §8.3).

    Expected behavior:
    - each is refused `no_such_fact`, recording the hold's end, `expired`, alone.
    """
    _, later, hold, t = a_hold_of_the_desk_past_its_term()
    assert told(S.assign, later, "quin", t, as_seat=QUIN) == ("no_such_fact", [("end", hold, "expired")])
    assert told(S.assign, later, "quin", "task-99", as_seat=QUIN) == ("no_such_fact", [("end", hold, "expired")])


def test_a_record_by_a_seat_whose_hold_of_the_tasks_seat_ran_out_records_that_end_and_is_refused_as_of_no_task():
    """A record over a task takes §8.1's step on the holds its sight of the task rests on before it judges sight: a hold
    past its term lets nothing be seen, so a record by a seat with no power to witness is refused as of no task, keeping
    that end, its author's own fact; while the hold is live, it is refused for the power it lacks.

    Scenario: as `a_hold_of_the_desk_past_its_term`; `agent` carries no power to witness. quin, as `agent/quin`, records
    over the task while its hold is live, and at 60 (§6.3; §8.1, step 4; §8.3).

    Expected behavior:
    - while the hold is live, the record is refused `no_power`, recording nothing;
    - at 60, it is refused `no_such_fact`, recording the hold's end, `expired`, alone.
    """
    w, later, hold, t = a_hold_of_the_desk_past_its_term()
    assert told(S.witness, w, "quin", QUIN, t) == ("no_power", [])
    assert told(S.witness, later, "quin", QUIN, t) == ("no_such_fact", [("end", hold, "expired")])


def test_the_owner_assigns_a_task_at_a_role_another_declared_as_no_seat_or_any():
    """The scope's owner may assign every task again once it is set aside, as no seat or as any seat it acts as, though
    another principal declared the role of the task's seat; a stranger's `assign` is answered as one naming no fact.

    Scenario: uma declares `bench` as `agent/uma`, and quin binds `bench/one` as `agent/quin`; the owner takes
    `agent/own`, and pia sends `bench/one` a task. The owner assigns it as no seat, then as `agent/own`; rae assigns it
    as `agent/rae` (§4.5, §12: the owner may assign every task again; §8.3).

    Expected behavior:
    - the owner's two are refused `not_set_aside`, as the task is open and not set aside, recording nothing;
    - rae's is refused `no_such_fact`, recording nothing.
    """
    w = S.rule(space(), "uma", "role", "bench", as_seat=UMA, eligible="any")
    w, _ = S.take(w, "quin", "bench", "one", as_seat=QUIN)
    w, _ = S.take(w, "owner", "agent", "own")
    w, t = S.send(w, "pia", PIA, ("bench", "one"), "y")
    assert [told(S.assign, w, "owner", t), told(S.assign, w, "owner", t, as_seat=OWN),
            told(S.assign, w, "rae", t, as_seat=RAE)] == [("not_set_aside", []), ("not_set_aside", []),
                                                          ("no_such_fact", [])]


def test_the_owner_and_the_declarer_bring_up_to_date_the_holds_sight_rests_on_as_anyone_does():
    """The owner and the declarer of a task's seat's role see every task they may assign, and an `assign` by either
    still takes §8.1's step on the holds its sight of the task rests on: made as a seat whose hold of the task's seat
    ran out, it records that end, its author's own fact, before it is judged.

    Scenario: `desk` holds for a term of 50, with two places; uma declares `bench` as `agent/uma`, with the same term and
    places. The owner takes `agent/own` and, as it, `desk/front`; uma binds `bench/one` as `agent/uma`; pia sends a task
    to each. At 40 quin takes both seats as `agent/quin`, so that they stay held; at 60 the owner, as `agent/own`,
    assigns the desk's task, and uma, as `agent/uma`, the bench's (§4.5, §12; §8.1, step 4: every act made as a seat;
    §8.3).

    Expected behavior:
    - each is refused `not_set_aside`, as its task is not set aside;
    - each records the end of its author's hold, `expired`, alone.
    """
    w = S.rule(space(term=50, places=2), "uma", "role", "bench", as_seat=UMA, eligible="any", term=50, places=2)
    w, _ = S.take(w, "owner", "agent", "own")
    w, owners = S.take(w, "owner", "desk", "front", as_seat=OWN)
    w, umas = S.take(w, "uma", "bench", "one", as_seat=UMA)
    w, desk = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, bench = S.send(w, "pia", PIA, ("bench", "one"), "for the bench")
    w, _ = S.take(S.tick(w, 40), "quin", "desk", "front", as_seat=QUIN)
    w, _ = S.take(w, "quin", "bench", "one", as_seat=QUIN)
    w = S.tick(w, 20)
    assert told(S.assign, w, "owner", desk, as_seat=OWN) == ("not_set_aside", [("end", owners, "expired")])
    assert told(S.assign, w, "uma", bench, as_seat=UMA) == ("not_set_aside", [("end", umas, "expired")])


BOT = ("bot", "q")


def a_registration_and_a_hold_ending_together(bot_term=50):
    """`desk` holds for a term of 50, with two places, and `bot`, a role whose seats are its keys, for a term of
    `bot_term`, 50 unless given, with two places. quin takes `bot/q`, and as it `desk/front`; pia sends `desk/front` a
    task, and a selection of `desk/front` and `agent/rae` under the line `one`; at 40 uma takes `desk/front` as
    `agent/uma`, and rae takes `bot/q`, so that both seats stay held. Returns the space at 60, when quin's hold has run
    out, and its registration too unless `bot_term` is longer, with them and the facts by name."""
    w = S.rule(space(term=50, places=2), "owner", "role", "bot", scope="key", eligible="any", term=bot_term, places=2)
    w, registration = S.take(w, "quin", "bot", "q")
    w, hold = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, RAE], "either of you", line={"n": 1})
    later, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    later, _ = S.take(later, "rae", "bot", "q")
    return S.tick(later, 20), registration, hold, dict(task=t, selection=s, message=w.tasks[t]["message"])


ENDED_ACTS = {
    "an assign of the task": lambda w, x: S.assign(w, "quin", x["task"], as_seat=BOT),
    "a message about the task": lambda w, x: S.send(w, "quin", BOT, RAE, "re", about=x["task"]),
    "a message about the selection": lambda w, x: S.send(w, "quin", BOT, RAE, "re", about=x["selection"]),
    "an answer of the selection": lambda w, x: S.answer(w, "quin", x["selection"], as_seat=BOT),
    "a message about the message": lambda w, x: S.send(w, "quin", BOT, RAE, "re", about=x["message"]),
}


@pytest.mark.parametrize("act", list(ENDED_ACTS))
def test_an_act_asking_sight_whose_registration_ends_on_its_way_records_the_holds_sight_rests_on_first(act):
    """The holds that sight of a thread rests on are step 4's, as its author's chain is: an act that asks sight, whose
    author's registration ends on its way, records their ends with the registration's before the seat is judged again,
    and is refused keeping them all, its author's own facts.

    Scenario: as `a_registration_and_a_hold_ending_together`. At 60, as `bot/q`, quin makes one act (§8.1, step 4: the
    seat again once what fell due on its way is recorded; §8.3). What varies is the act: an `assign` of the task, a
    message to rae about the task, the selection or the message that opened the task, or an answer of the selection.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, then of its hold of `desk/front`, `expired`, in the order
      of their takes, and nothing else.
    """
    w, registration, hold, made = a_registration_and_a_hold_ending_together()
    assert told(ENDED_ACTS[act], w, made) == ("not_holder", [("end", registration, "expired"),
                                                             ("end", hold, "expired")])


def a_registration_taken_again_after_its_seats_hold():
    """`desk` holds for a term of 100, with two places, and `bot`, a role whose seats are its keys, for a term of 50,
    with two places. quin takes `bot/q`, and as it `desk/front`; pia sends `desk/front` a task, and a selection of
    `desk/front` and `agent/rae` under the line `one`. At 60, its first registration run out, quin takes `bot/q`
    again, until 110, and uma takes `desk/front` as `agent/uma`; at 100 rae takes `bot/q`, so that both seats stay
    held. Returns the space at 115, when the hold of `desk/front`, taken first, and the second registration, taken
    after it, have both run out, with them and the facts by name."""
    w = S.rule(space(term=100, places=2), "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, hold = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, RAE], "either of you", line={"n": 1})
    later, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    later, _ = S.take(later, "uma", "desk", "front", as_seat=UMA)
    later, _ = S.take(S.tick(later, 40), "rae", "bot", "q")
    return S.tick(later, 15), registration, hold, dict(task=t, selection=s, message=w.tasks[t]["message"])


TAKEN_AGAIN_ACTS = dict(ENDED_ACTS, **{
    "a take of the task": lambda w, x: S.take(w, "quin", x["task"], as_seat=BOT, task=True),
    "an answer of the task": lambda w, x: S.answer(w, "quin", x["task"], as_seat=BOT),
    "a completion report of the task": lambda w, x: S.report(w, "quin", x["task"], completion=True, as_seat=BOT),
})


@pytest.mark.parametrize("act", list(TAKEN_AGAIN_ACTS))
def test_the_ends_on_an_acts_way_follow_the_order_of_the_takes_whichever_hold_is_the_registration(act):
    """Step 4 records the ends of every hold an act names in the order of the takes that began them, its author's
    registration among them by its own take: a registration taken again after the hold that sight rests on ends after
    that hold, though the registration is what the seat is judged by.

    Scenario: as `a_registration_taken_again_after_its_seats_hold`. At 115, as `bot/q`, quin makes one act (§8.1, step
    4; §8.2: within one kind, the order of the revisions that made the facts; §8.3). What varies is the act: an
    `assign` of the task, a message to rae about the task, the selection or the message that opened the task, an answer
    of the selection, a take of the task, an answer of it or a completion report on it.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's hold of `desk/front`, `expired`, then of its second registration, `expired`, and
      nothing else.
    """
    w, registration, hold, made = a_registration_taken_again_after_its_seats_hold()
    assert told(TAKEN_AGAIN_ACTS[act], w, made) == ("not_holder", [("end", hold, "expired"),
                                                                   ("end", registration, "expired")])


def a_presence_hold_older_than_its_seats_registration(term=None, first="quin"):
    """`desk`'s lease is broken by presence, with no silence, with two places, and held for `term` where given, a
    standby role (§3.2); `bot`, a role whose seats are its keys, holds for a term of 50, with two places. `first`, quin
    unless given, takes `bot/q`, and as it `desk/front`; pia sends `desk/front` a task, and a selection of `desk/front`
    and `agent/rae` under the line `one`. At 60, that registration run out, quin takes `bot/q`, until 110, after the
    hold; nobody else attends `bot/q`. Returns the space at 115, when quin's registration has run out, with it, the
    hold and the facts by name."""
    desk = dict(by_presence=True, places=2, **({"term": term} if term else {}))
    w = S.rule(space(**desk), "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, _ = S.take(w, first, "bot", "q")
    w, hold = S.take(w, first, "desk", "front", as_seat=BOT)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, RAE], "either of you", line={"n": 1})
    later, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    return S.tick(later, 55), registration, hold, dict(task=t, selection=s, message=w.tasks[t]["message"])


@pytest.mark.parametrize("act", list(TAKEN_AGAIN_ACTS))
def test_a_hold_whose_lease_presence_breaks_lapses_on_an_acts_way_once_its_seats_registration_ends(act):
    """Step 4 brings the holds an act names until none is left to end: a registration's end that leaves its seat
    unattended lapses a hold of that seat whose lease presence breaks, in the same step, though the hold was taken
    first and was brought while the registration stood.

    Scenario: as `a_presence_hold_older_than_its_seats_registration`. At 115, as `bot/q`, quin makes one act (§3.2:
    such a lease's silence runs from the last end of a registration of its seat, and here it has none; §8.1, step 4;
    §8.2: level-triggered). What varies is the act: an `assign` of the task, a message to rae about the task, the
    selection or the message that opened the task, an answer of the selection, a take of the task, an answer of it or
    a completion report on it.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, then of the hold of `desk/front`, `lapsed`, and nothing
      else.
    """
    w, registration, hold, made = a_presence_hold_older_than_its_seats_registration()
    assert told(TAKEN_AGAIN_ACTS[act], w, made) == ("not_holder", [("end", registration, "expired"),
                                                                   ("end", hold, "lapsed")])


PRESENCE_WORLDS = {
    "a standby role": dict(term=1000),
    "a hold another principal took": dict(first="rae"),
}


@pytest.mark.parametrize("world", list(PRESENCE_WORLDS))
@pytest.mark.parametrize("act", ["a message about the task", "a take of the task", "an answer of the task",
                                 "a completion report of the task"])
def test_a_hold_whose_lease_presence_breaks_lapses_on_an_acts_way_whatever_its_term_and_whoever_took_it(act, world):
    """As the test before: the hold lapses once the registration ends on the act's way, whether its role also holds
    for a term not yet run out, or another principal took the hold as the seat before quin's registration.

    Scenario: as `a_presence_hold_older_than_its_seats_registration`, with `desk` held for a term of 1000, or with rae
    taking `bot/q` at 0, and as it `desk/front`, before quin's registration at 60. At 115, as `bot/q`, quin makes one
    act (§3.2; §8.1, step 4; §8.2). What vary are the act, a message to rae about the task, a take of it, an answer of
    it or a completion report on it, and the space.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, then of the hold of `desk/front`, `lapsed`, and nothing
      else.
    """
    w, registration, hold, made = a_presence_hold_older_than_its_seats_registration(**PRESENCE_WORLDS[world])
    assert told(TAKEN_AGAIN_ACTS[act], w, made) == ("not_holder", [("end", registration, "expired"),
                                                                   ("end", hold, "lapsed")])


@pytest.mark.parametrize("act", ["a message about the selection", "an answer of the selection"])
def test_the_holds_a_registrations_end_lapses_on_an_acts_way_end_in_the_order_of_their_takes(act):
    """The ends that one end makes due on an act's way are recorded in the order of the takes that began them, as
    every end of step 4 is, after the end that made them due.

    Scenario: as `a_presence_hold_older_than_its_seats_registration`, with pia's selection sent to `desk/front` and
    `desk/back`, and quin, as `bot/q`, taking `desk/front` and then `desk/back` at 0, before its registration of 60. At
    115, as `bot/q`, quin sends rae a message about the selection, or answers it (§3.2; §8.1, step 4; §8.2: within one
    kind, the order of the revisions that made the facts). What varies is the act.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, then of its hold of `desk/front`, `lapsed`, then of its
      hold of `desk/back`, `lapsed`, and nothing else.
    """
    back = ("desk", "back")
    w = S.rule(space(by_presence=True, places=2), "owner", "role", "bot", scope="key", eligible="any", term=50,
               places=2)
    w, _ = S.take(w, "quin", "bot", "q")
    w, front_hold = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, back_hold = S.take(w, "quin", "desk", "back", as_seat=BOT)
    w, s = S.send(w, "pia", PIA, [FRONT, back], "either of you", line={"n": 1})
    w, registration = S.take(S.tick(w, 60), "quin", "bot", "q")
    w = S.tick(w, 55)
    assert told(TAKEN_AGAIN_ACTS[act], w, dict(selection=s)) == ("not_holder", [("end", registration, "expired"),
                                                                                ("end", front_hold, "lapsed"),
                                                                                ("end", back_hold, "lapsed")])


@pytest.mark.parametrize("about", ["task", "selection", "message"])
def test_a_message_to_a_role_not_declared_records_first_the_end_of_a_hold_its_sight_rests_on(about):
    """The holds that sight of a thread rests on are step 4's, and step 4 comes before the lookups: a message about a
    thread to a role that is not declared records the end of such a hold, then is refused for the lookup that missed.

    Scenario: as `a_registration_and_a_hold_ending_together`, with `bot` held for a term of 100, so that at 60 quin's
    registration stands and only its hold of `desk/front` has run out. As `bot/q`, quin sends `nobody/x`, of a role
    no one declared, a message about the task, the selection or the message that opened the task (§8.1, "Which
    refusal": the seat, then step 4, then the lookups; §8.3). What varies is the thread.

    Expected behavior:
    - each is refused `undeclared`;
    - each records the end of quin's hold of `desk/front`, `expired`, and nothing else.
    """
    w, _, hold, made = a_registration_and_a_hold_ending_together(bot_term=100)
    assert told(S.send, w, "quin", BOT, ("nobody", "x"), "re", about=made[about]) == ("undeclared",
                                                                                      [("end", hold, "expired")])


def test_a_late_answer_records_the_end_of_a_hold_its_sight_rests_on_before_the_sets_close():
    """The ends of holds come before the deadlines of sets (§8.2): an answer of an ask whose deadline has come, by a
    seat whose hold that sight of the ask rests on ran out on its way, records that hold's end, then the ask's close,
    then its own entry.

    Scenario: `desk` holds for a term of 50, with two places. quin holds `desk/front` as `agent/quin`; pia asks
    `desk/front`, expecting `agent/quin` and `agent/rae`, under the line `all`, with a deadline of 55; at 40 uma takes
    `desk/front` as `agent/uma`. At 60, as `agent/quin`, quin answers the ask (§8.1, step 4; §8.2; §8.3).

    Expected behavior:
    - the answer is admitted, late;
    - it records the end of quin's hold of `desk/front`, `expired`, then the ask's close, `expired`, then its own
      entry, stating `late`.
    """
    w = space(term=50, places=2)
    w, hold = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, ask = S.ask(w, "pia", PIA, FRONT, "agree?", expected=[QUIN, RAE], line={"n": "all"}, deadline=55)
    w, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    w = S.tick(w, 20)
    after = S.answer(w, "quin", ask, as_seat=QUIN)
    assert [brief(e)[:3] for e in after.entries[len(w.entries):]] == [("end", hold, "expired"),
                                                                     ("close", ask, "expired"), ("answer", ask, "late")]


def a_sender_whose_registration_and_hold_end_together():
    """As `a_registration_and_a_hold_ending_together`'s terms: quin takes `bot/q`, and as it `desk/front`; as `bot/q`,
    quin sends a selection of `desk/front` and `agent/rae` under the line `one`, and asks `agent/pia`, expecting
    `desk/front` and `agent/rae`, under the line `all`, with a deadline of 1000; at 40 uma takes `desk/front` as
    `agent/uma`, and rae takes `bot/q`. Returns the space at 60, when quin's registration and its hold have both run
    out, with them and the sets by name."""
    w = S.rule(space(term=50, places=2), "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, registration = S.take(w, "quin", "bot", "q")
    w, hold = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, s = S.send(w, "quin", BOT, [FRONT, RAE], "either of you", line={"n": 1})
    w, ask = S.ask(w, "quin", BOT, PIA, "agree?", expected=[FRONT, RAE], line={"n": "all"}, deadline=1000)
    later, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    later, _ = S.take(later, "rae", "bot", "q")
    return S.tick(later, 20), registration, hold, dict(selection=s, ask=ask)


UNSEEN_ACTS = {
    "a cancel of the selection": lambda w, x: S.cancel(w, "quin", x["selection"], as_seat=BOT),
    "a cancel of the ask": lambda w, x: S.cancel(w, "quin", x["ask"], as_seat=BOT),
    "an addition to the ask": lambda w, x: S.ask(w, "quin", BOT, add_to=x["ask"], members=[UMA]),
}


@pytest.mark.parametrize("act", list(UNSEEN_ACTS))
def test_a_cancel_or_an_addition_by_the_sender_asks_no_sight_and_records_no_end_of_a_hold_sight_would_rest_on(act):
    """A set's cancel and an ask's addition judge whose the set is by its sender, and ask no sight of it (§4.7; §8.3):
    by an author whose registration ends on its way, each records that end alone, and not the end of a hold that sight
    of the set would rest on.

    Scenario: as `a_sender_whose_registration_and_hold_end_together`. At 60, as `bot/q`, quin makes one act: it
    cancels the selection, cancels the ask, or adds `agent/uma` to the ask (§8.1, step 4: what the act names). What
    varies is the act.

    Expected behavior:
    - each is refused `not_holder`;
    - each records the end of quin's registration, `expired`, and nothing else, though its hold of `desk/front` ran out
      too.
    """
    w, registration, _, made = a_sender_whose_registration_and_hold_end_together()
    assert told(UNSEEN_ACTS[act], w, made) == ("not_holder", [("end", registration, "expired")])


def test_sight_of_a_message_that_joined_a_task_rests_on_the_holds_of_the_tasks_seat():
    """A message that joined a task is seen by any seat that sees the task (§4.3, §8.3), so the holds of the task's seat
    are among those its sight rests on: an act asking sight of the message, by an author whose registration ends on its
    way, records their ends with the registration's.

    Scenario: as `a_registration_and_a_hold_ending_together`'s terms: quin takes `bot/q`, and as it `desk/front`; pia
    sends `desk/front` a task. At 40 uma takes `desk/front` as `agent/uma`, takes the task, and sends pia a message
    about it, which joins it; rae takes `bot/q`. At 60, as `bot/q`, quin, whose registration and hold of `desk/front`
    have both run out, sends rae a message about uma's message (§8.1, step 4; §8.3).

    Expected behavior:
    - it is refused `not_holder`;
    - it records the end of quin's registration, `expired`, then of its hold of `desk/front`, `expired`, in the order
      of their takes, and nothing else.
    """
    w = S.rule(space(term=50, places=2), "owner", "role", "bot", scope="key", eligible="any", term=50, places=2)
    w, registration = S.take(w, "quin", "bot", "q")
    w, hold = S.take(w, "quin", "desk", "front", as_seat=BOT)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, _ = S.take(S.tick(w, 40), "uma", "desk", "front", as_seat=UMA)
    w, _ = S.take(w, "uma", t, as_seat=UMA, task=True)
    w, joined = S.send(w, "uma", UMA, PIA, "a question", about=t)
    w, _ = S.take(w, "rae", "bot", "q")
    w = S.tick(w, 20)
    assert joined in w.tasks[t]["joined"]
    assert told(S.send, w, "quin", BOT, RAE, "re", about=joined) == ("not_holder", [("end", registration, "expired"),
                                                                                  ("end", hold, "expired")])


# ---- a gated act, by its author's seat and the seats of a principal whose approval may pass it (§5, §8.3) ----
@pytest.mark.parametrize("stood", ["waiting", "passed", "ended"])
def test_a_plan_is_seen_by_its_author_alone_whether_it_waits_has_passed_or_has_ended(stood):
    """A plan passes by its author's `apply` alone, and no approval passes it: it is seen by its author's seat, the seat
    it was made as, and neither the scope's owner nor its author as another seat may tell that it exists, whether it
    waits, has passed or has ended.

    Scenario: `bot` declared beside `agent`, its seats keys; the owner takes `agent/own`, and pia `bot/pia`; pia takes
    `desk/front` as `agent/pia` and, in the capacity of that hold, plans a send to quin and rae as `agent/pia`. The plan
    waits; or pia applies it, and it passes; or pia releases her hold and then applies it, and it ends `capacity_gone`.
    The owner as `agent/own`, pia as `agent/pia` and pia as `bot/pia` each send uma a message about the plan (§4.3:
    about a fact that is no thread, `not_a_thread`; §5; §8.3). What varies is how the plan stands.

    Expected behavior:
    - the plan reads as it stands: `waiting`, `passed` or `ended`;
    - the owner's message is refused `no_such_fact`, as one about an id that names nothing;
    - pia's as `agent/pia` is refused `not_a_thread`;
    - pia's as `bot/pia` is refused `no_such_fact`, as the owner's is.
    """
    w = S.rule(space(), "owner", "role", "bot", scope="key", eligible="any")
    w, _ = S.take(w, "owner", "agent", "own")
    w, _ = S.take(w, "pia", "bot", "pia")
    w, hold = S.take(w, "pia", "desk", "front", as_seat=PIA)
    w, plan = S.send(w, "pia", PIA, [QUIN, RAE], "planned", plan=True, capacity=hold)
    (planned,) = w.gated
    if stood == "ended":
        w = S.release(w, "pia", hold, as_seat=PIA)
    if stood != "waiting":
        w, _ = S.apply(w, "pia", PIA, plan["plan"])

    assert S.read(w, {"gated": planned})["state"] == stood
    assert [code(S.send, w, "owner", OWN, UMA, "re", about=planned), code(S.send, w, "pia", PIA, UMA, "re", about=planned),
            code(S.send, w, "pia", ("bot", "pia"), UMA, "re", about=planned)] \
        == ["no_such_fact", "not_a_thread", "no_such_fact"]


@pytest.mark.parametrize("stood", ["waiting", "passed", "expired"])
def test_an_act_after_a_set_is_seen_by_its_author_alone_whether_it_waits_has_passed_or_has_expired(stood):
    """An act that waits after a set passes at the set's close, and no approval passes it: it is seen by its author's
    seat, and the scope's owner may not tell that it exists, whether it waits, has passed or has expired.

    Scenario: the owner takes `agent/own`; pia sends quin and rae a selection under the line `one`, and then, as
    `agent/pia`, sends uma a message that waits after the selection's set and expires at 50. The act waits; or quin
    answers its copy, and the set's close passes it; or the clock reaches 50 and the courier passes, and it
    expires. The owner as `agent/own`, and pia as `agent/pia`, each send rae a message about that gated act (§4.3;
    §4.7; §5; §8.3). What varies is how the act stands.

    Expected behavior:
    - the act reads as it stands: `waiting`, `passed` or `expired`;
    - the owner's message is refused `no_such_fact`;
    - pia's is refused `not_a_thread`.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, s = S.send(w, "pia", PIA, [QUIN, RAE], "either of you", line={"n": 1})
    w, gated = S.send(w, "pia", PIA, UMA, "once one has", gate=("set", s), expires=50)
    if stood == "passed":
        (quins,) = [t for t in w.sets[s]["copies"] if w.tasks[t]["to"] == QUIN]
        w = S.answer(w, "quin", quins, as_seat=QUIN)
    if stood == "expired":
        w = S.courier(S.tick(w, 50))

    assert S.read(w, {"gated": gated})["state"] == stood
    assert [code(S.send, w, "owner", OWN, RAE, "re", about=gated),
            code(S.send, w, "pia", PIA, RAE, "re", about=gated)] == ["no_such_fact", "not_a_thread"]


def test_an_act_that_waits_on_a_judged_clause_is_seen_by_its_author_and_by_the_scopes_owner():
    """An act that waits on a judged clause is seen by its author's seat and by the scope's owner, as any seat it acts
    as; and not by another party.

    Scenario: `judge` declared beside `agent`; the owner takes `agent/own`, and jo takes `judge/desk` as `agent/jo`; a
    judged kind `safe` and a judged clause `c` over sends, raised to `enforce` once jo has recorded both planted cases;
    pia sends quin a message as `agent/pia`, which waits on `c`. The owner as `agent/own`, pia as `agent/pia` and uma as
    `agent/uma` each send rae a message about that gated act (§4.3; §5; §6.4; §8.3).

    Expected behavior:
    - the act waits;
    - the owner's message and pia's are refused `not_a_thread`;
    - uma's is refused `no_such_fact`.
    """
    jo = ("agent", "jo")
    w = S.rule(space(), "owner", "role", "judge", eligible="any")
    w, _ = S.take(w, "owner", "agent", "own")
    w, _ = S.take(w, "jo", "agent", "jo")
    w, _ = S.take(w, "jo", "judge", "desk", as_seat=jo)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w = S.witness(w, "jo", jo, kind="safe", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "jo", jo, kind="safe", digest="d0", belief=0.1, by="m1")
    w = S.rule(w, "owner", "enforce", "c")
    w, gated = S.send(w, "pia", PIA, QUIN, "not yet judged")

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.send, w, "owner", OWN, RAE, "re", about=gated), code(S.send, w, "pia", PIA, RAE, "re", about=gated),
            code(S.send, w, "uma", UMA, RAE, "re", about=gated)] == ["not_a_thread", "not_a_thread", "no_such_fact"]


def test_an_act_gated_on_a_bare_approval_is_seen_by_the_scopes_owner():
    """A bare approval, a gate of `approval` alone, is the scope's owner's to give: an act gated on it is seen by the
    owner, as any seat it acts as, besides its author's seat; and not by another party.

    Scenario: the owner takes `agent/own`; pia sends quin a message gated on a bare approval, as `agent/pia`. The owner
    as `agent/own`, pia as `agent/pia` and uma as `agent/uma` each send rae a message about that gated act (§4.3; §5;
    §8.3).

    Expected behavior:
    - the act waits;
    - the owner's message and pia's are refused `not_a_thread`;
    - uma's is refused `no_such_fact`.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, gated = S.send(w, "pia", PIA, QUIN, "needs approval", gate="approval")

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.send, w, "owner", OWN, RAE, "re", about=gated), code(S.send, w, "pia", PIA, RAE, "re", about=gated),
            code(S.send, w, "uma", UMA, RAE, "re", about=gated)] == ["not_a_thread", "not_a_thread", "no_such_fact"]


def test_an_act_gated_on_an_approval_that_names_a_principal_is_seen_by_that_principal_and_not_the_scopes_owner():
    """An approval that names a principal is that principal's to give: an act gated on it is seen by that principal, as
    any seat it attends, besides its author's seat; and not by the scope's owner, nor by another party.

    Scenario: the owner takes `agent/own`; pia sends quin a message gated on an approval that names uma, as
    `agent/pia`. The owner as `agent/own`, pia as `agent/pia` and uma as `agent/uma` each send rae a message about that
    gated act, and rae as `agent/rae` sends uma one (§4.3; §5; §8.3).

    Expected behavior:
    - the act waits;
    - pia's message and uma's are refused `not_a_thread`;
    - the owner's and rae's are refused `no_such_fact`.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, gated = S.send(w, "pia", PIA, QUIN, "needs uma's approval", gate=("approval", {"uma"}))

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.send, w, "owner", OWN, RAE, "re", about=gated), code(S.send, w, "pia", PIA, RAE, "re", about=gated),
            code(S.send, w, "uma", UMA, RAE, "re", about=gated), code(S.send, w, "rae", RAE, UMA, "re", about=gated)] \
        == ["no_such_fact", "not_a_thread", "not_a_thread", "no_such_fact"]


def test_an_act_gated_on_an_approval_that_names_no_one_is_seen_by_its_author_and_the_scopes_owner():
    """An approval gate that names no one, `("approval", set())` as the wire's `{"approval": []}` reads, is the scope's
    owner's to give: the act is seen by its author's seat and by the owner, as any seat it acts as, and not by another
    party.

    Scenario: the owner takes `agent/own`; pia sends quin a message gated on an approval that names no one, as
    `agent/pia`. Pia as `agent/pia`, its author, the owner as `agent/own` and uma as `agent/uma`, another party, each
    send rae a message about that gated act (§4.3; §5; §6.3; §8.3).

    Expected behavior:
    - the act waits;
    - pia's message and the owner's are refused `not_a_thread`, and uma's `no_such_fact`.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, gated = S.send(w, "pia", PIA, QUIN, "needs someone's approval", gate=("approval", set()))

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.send, w, "pia", PIA, RAE, "re", about=gated), code(S.send, w, "owner", OWN, RAE, "re", about=gated),
            code(S.send, w, "uma", UMA, RAE, "re", about=gated)] == ["not_a_thread", "not_a_thread", "no_such_fact"]


@pytest.mark.parametrize("approver", ["author", "owner", "another"])
def test_an_act_gated_on_an_approval_that_names_no_one_is_passed_by_the_scopes_owner_alone(approver):
    """An approval gate that names no one is the scope's owner's to give, as a bare approval is: the owner's approval
    passes the act, and neither its author's nor another party's does.

    Scenario: the owner takes `agent/own`; pia sends quin a message gated on an approval that names no one, as
    `agent/pia`. One approver, then, approves it: pia as `agent/pia`, its author; the owner as `agent/own`; or uma as
    `agent/uma`, another party (§5; §6.3). What varies is the approver.

    Expected behavior:
    - the act waits;
    - pia's approval is refused `not_distinct`, and uma's `no_power`, and the act still waits;
    - the owner's approval passes the act.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, gated = S.send(w, "pia", PIA, QUIN, "needs someone's approval", gate=("approval", set()))
    principal, seat = {"author": ("pia", PIA), "owner": ("owner", OWN), "another": ("uma", UMA)}[approver]
    waiting = S.read(w, {"gated": gated})["state"]

    try:
        after = S.read(S.witness(w, principal, seat, gated), {"gated": gated})["state"]
    except Refused as refused:
        after = (refused.code, S.read(w, {"gated": gated})["state"])

    assert waiting == "waiting"
    assert after == {"author": ("not_distinct", "waiting"), "owner": "passed",
                     "another": ("no_power", "waiting")}[approver]


def test_an_act_the_owner_gates_on_an_approval_that_names_no_one_is_seen_by_its_seat_alone():
    """Where the scope's owner is the author of an act gated on an approval that names no one, only its author's seat
    sees it: the owner as another of its seats does not, nor does another party (§5, §6.3).

    Scenario: the owner takes `agent/own` and `agent/boss`; as `agent/own` it sends quin a message gated on an approval
    that names no one. The owner as `agent/own`, the owner as `agent/boss` and uma as `agent/uma` each send rae a message
    about that gated act (§4.3; §5; §6.3; §8.3).

    Expected behavior:
    - the act waits;
    - the owner's message as `agent/own` is refused `not_a_thread`, and as `agent/boss` `no_such_fact`, as uma's is.
    """
    boss = ("agent", "boss")
    w, _ = S.take(space(), "owner", "agent", "own")
    w, _ = S.take(w, "owner", "agent", "boss")
    w, gated = S.send(w, "owner", OWN, QUIN, "needs someone's approval", gate=("approval", set()))

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.send, w, "owner", OWN, RAE, "re", about=gated), code(S.send, w, "owner", boss, RAE, "re", about=gated),
            code(S.send, w, "uma", UMA, RAE, "re", about=gated)] == ["not_a_thread", "no_such_fact", "no_such_fact"]


def test_an_act_the_owner_gates_on_an_approval_that_names_no_one_is_passed_by_no_one():
    """Where the scope's owner is the author of an act gated on an approval that names no one, the gate is the owner's to
    give and never the act's author's principal's (§5, §6.3): no one's approval passes it.

    Scenario: the owner takes `agent/own`; as `agent/own` it sends quin a message gated on an approval that names no
    one. The owner as `agent/own` and uma as `agent/uma` each approve it (§5; §6.3).

    Expected behavior:
    - the act waits;
    - the owner's approval is refused `not_distinct`, and uma's `no_power`, and the act still waits.
    """
    w, _ = S.take(space(), "owner", "agent", "own")
    w, gated = S.send(w, "owner", OWN, QUIN, "needs someone's approval", gate=("approval", set()))

    assert S.read(w, {"gated": gated})["state"] == "waiting"
    assert [code(S.witness, w, "owner", OWN, gated), code(S.witness, w, "uma", UMA, gated)] \
        == ["not_distinct", "no_power"]
    assert S.read(w, {"gated": gated})["state"] == "waiting"
