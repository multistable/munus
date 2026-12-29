# SPDX-License-Identifier: Apache-2.0
"""What an act's receipt names (§4.7, §13): one id. A send that opens one task names the task, and one under a line
its set; a send that opens several copies with no line, at one seat, across a selection or at a plan's apply, names
their message, their root. A retry under its id is answered with it, and another act under that id is refused naming
it (§8.1 step 2, §9 clause 3). An apply whose pass failed opened and holds nothing: its retry is answered as it was
first, and another act under its id is refused naming nothing."""
import pytest

from kernel import surface as S
from kernel import wakes as W
from kernel.entry import brief
from kernel.world import Refused
from record import driver
from record.driver import receipt

ANA, BO, CY, DI, ED = (("agent", p) for p in ("ana", "bo", "cy", "di", "ed"))
DESK = ("review", "space")


def base():
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "cy", "di", "ed"):
        w, _ = S.take(w, p, "agent", p)
    return w


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


def message_of(w, tasks):
    """The one message every task of `tasks` carries."""
    (message,) = {w.tasks[t]["message"] for t in tasks}
    return message


def test_a_send_to_three_seats_names_its_message():
    """A send to a selection of three seats names its message, the root of the three copies it opened.

    Scenario: ana, bo, di and ed attend their agent's seats; ana sends `agent/bo`, `agent/di` and `agent/ed` the words
    "to three" (§4.7: a message with several copies is their root, and the receipt of the send that opened them names
    the message; §13).

    Expected behavior:
    - the send opens three tasks that carry one message;
    - its receipt names that message, with no outcome.
    """
    w, opened = S.send(base(), "ana", ANA, [BO, DI, ED], "to three")
    assert (len(opened), receipt(w, opened)) == (3, {"ref": message_of(w, opened)})


def test_a_retry_of_a_send_to_three_seats_under_its_id_answers_its_message():
    """A retry under its id of a send to three seats is answered with the message it opened, and records nothing.

    Scenario: ana sends `agent/bo`, `agent/di` and `agent/ed` the words "to three" under the id `s1`, then sends the
    same under `s1` again (§8.1 step 2: a retry under an id is answered with what was recorded; §4.7).

    Expected behavior:
    - the retry's receipt is the first's, the message;
    - it leaves no entry.
    """
    w, opened = S.send(base(), "ana", ANA, [BO, DI, ED], "to three", id="s1")
    again, answer = S.send(w, "ana", ANA, [BO, DI, ED], "to three", id="s1")
    assert (receipt(again, answer), again.entries == w.entries) == ({"ref": message_of(w, opened)}, True)


def test_another_act_under_the_id_of_a_send_to_three_seats_is_refused_naming_its_message():
    """Another act under the id of a send to three seats is refused `id_conflict`, and the refusal names the message
    that send opened.

    Scenario: ana sends `agent/bo`, `agent/di` and `agent/ed` the words "to three" under the id `s1`, then sends
    `agent/bo` and `agent/di` other words under `s1` (§8.1 step 2: another act under an id is refused, naming what the
    act under it recorded; §4.7).

    Expected behavior:
    - the second send is refused `id_conflict`, recording the first send's message.
    """
    w, opened = S.send(base(), "ana", ANA, [BO, DI, ED], "to three", id="s1")
    r = refused(S.send, w, "ana", ANA, [BO, DI], "other words", id="s1")
    assert (r.code, r.details["recorded"]) == ("id_conflict", message_of(w, opened))


def test_a_retry_of_three_copies_at_one_seat_under_its_id_answers_their_message():
    """Three copies sent to one seat with no line are named by their message, and a retry under the send's id is
    answered with it.

    Scenario: `review`, a role of three places, declared; bo, di and ed each hold `review/space` as their agent's seat;
    ana sends `review/space` three copies of "thrice" under the id `c1`, then sends the same under `c1` again (§4.7:
    copies of one message at one seat; §8.1 step 2).

    Expected behavior:
    - the send opens three tasks at `review/space` that carry one message, and its receipt names the message;
    - the retry's receipt is the same, and it leaves no entry.
    """
    w = S.rule(base(), "owner", "role", "review", places=3)
    for p in ("bo", "di", "ed"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    w, opened = S.send(w, "ana", ANA, DESK, "thrice", copies=3, id="c1")
    again, answer = S.send(w, "ana", ANA, DESK, "thrice", copies=3, id="c1")
    named = {"ref": message_of(w, opened)}
    assert (len(opened), receipt(w, opened), receipt(again, answer), again.entries == w.entries) == (
        3, named, named, True)


def test_another_act_under_the_id_of_three_copies_at_one_seat_is_refused_naming_their_message():
    """Another act under the id of three copies sent to one seat is refused `id_conflict`, and the refusal names their
    message, as the send's receipt does.

    Scenario: `review`, a role of three places, declared; bo, di and ed each hold `review/space` as their agent's seat;
    ana sends `review/space` three copies of "thrice" under the id `c1`, then two copies of other words under `c1`
    (§4.7: copies of one message at one seat; §8.1 step 2: another act under an id is refused, naming what the act under
    it recorded).

    Expected behavior:
    - the second send is refused `id_conflict`, recording the first send's message.
    """
    w = S.rule(base(), "owner", "role", "review", places=3)
    for p in ("bo", "di", "ed"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    w, opened = S.send(w, "ana", ANA, DESK, "thrice", copies=3, id="c1")
    r = refused(S.send, w, "ana", ANA, DESK, "other words", copies=2, id="c1")
    assert (r.code, r.details["recorded"]) == ("id_conflict", message_of(w, opened))


def test_an_apply_of_a_plan_to_three_seats_names_its_message():
    """The apply of a plan of a send to three seats names the message its pass opened, the root of its three copies.

    Scenario: ana plans a send of "planned" to `agent/bo`, `agent/di` and `agent/ed`, and applies it (§5: an apply
    opens what the plan holds, as its author's send; §4.7).

    Expected behavior:
    - the apply opens three tasks that carry one message;
    - its receipt names that message.
    """
    w, plan = S.send(base(), "ana", ANA, [BO, DI, ED], "planned", plan=True)
    w, opened = S.apply(w, "ana", ANA, plan["plan"])
    assert (len(opened), receipt(w, opened)) == (3, {"ref": message_of(w, opened)})


def test_another_act_under_the_id_of_an_apply_is_refused_naming_the_message_its_pass_opened():
    """Another act under the id of the apply of a plan to three seats is refused `id_conflict`, and the refusal names
    the message the apply's pass opened, as the apply's receipt does.

    Scenario: ana plans a send of "planned" to `agent/bo`, `agent/di` and `agent/ed`, and applies it under the id `a1`;
    she then sends `agent/bo` and `agent/di` other words under `a1` (§5: an apply opens what the plan holds, as its
    author's send; §4.7; §8.1 step 2).

    Expected behavior:
    - the send is refused `id_conflict`, recording the message the apply opened.
    """
    w, plan = S.send(base(), "ana", ANA, [BO, DI, ED], "planned", plan=True)
    w, opened = S.apply(w, "ana", ANA, plan["plan"], id="a1")
    r = refused(S.send, w, "ana", ANA, [BO, DI], "other words", id="a1")
    assert (r.code, r.details["recorded"]) == ("id_conflict", message_of(w, opened))


def judged(w):
    """`w` where a send waits for a judged record of kind `safe` by cy, as `judge/space`."""
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w, _ = S.take(w, "cy", "judge", "space", as_seat=CY)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w = S.witness(w, "cy", CY, kind="safe", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "cy", CY, kind="safe", digest="d0", belief=0.1, by="m1")
    return S.rule(w, "owner", "enforce", "c")


def test_a_retry_of_a_gated_selection_after_its_pass_answers_its_message_gated_and_a_copys_take_reads_no_outcome():
    """A retry under its id of a send to a selection that waited as a gated act, after its pass, is answered with the
    message the pass opened, which carries `gated`; a take of one of its copies names the task, with no outcome.

    Scenario: a judged clause covers every send; ana sends `agent/bo`, `agent/di` and `agent/ed` the words "to three"
    under the id `j1`, which waits as a gated act; cy's record judges it safe, and it passes; bo, di and ed each take
    their copy; ana sends the same under `j1` again (§13, the receipt's outcome: of a selection only where it waits as
    a gated act; after its pass, the task, or the root, the pass opened, which carries `gated` too; a take names the
    task it took; §8.1 step 2).

    Expected behavior:
    - the send's receipt names the gated act, `gated`;
    - each take's receipt names its copy, with no outcome;
    - the retry's receipt names the message the pass opened, `gated`, and it leaves no entry.
    """
    w, gid = S.send(judged(base()), "ana", ANA, [BO, DI, ED], "to three", id="j1")
    sent = receipt(w, gid)
    w = S.witness(w, "cy", CY, kind="safe", digest=w.judged["waits"][gid]["digest"], belief=0.9, by="m1")
    opened = sorted(t for t, task in w.tasks.items() if task["to"] in (BO, DI, ED))
    takes = []
    for t in opened:
        who = w.tasks[t]["to"][1]
        w, taken = S.take(w, who, t, as_seat=("agent", who))
        takes.append(receipt(w, taken))
    again, answer = S.send(w, "ana", ANA, [BO, DI, ED], "to three", id="j1")
    assert (sent, takes) == ({"ref": gid, "outcome": "gated"}, [{"ref": t} for t in opened])
    assert (receipt(again, answer), again.entries == w.entries) == (
        {"ref": message_of(w, opened), "outcome": "gated"}, True)


def test_a_take_of_a_task_whose_send_owed_a_wake_answers_with_no_wake():
    """A wake's decision is on the receipt of the send that owed it, and on no other act's.

    Scenario: bo's card at `agent/bo` says what runs there may be woken; ana sends him "one", asking for a wake; bo
    takes the task (§8.4, rule 7: the send's receipt reports what the wake comes to).

    Expected behavior:
    - the send's receipt names the task, and says its wake is granted;
    - the take's receipt names the task, and says no wake.
    """
    w = base()
    (b,) = (hold for hold, held in w.bindings.items() if held["principal"] == "bo")
    w = W.card(w, "bo", b, wakeable=True)
    w, sent = driver.step(w, {"do": "act", "act": "send", "by": "ana", "as": "agent/ana", "to": "agent/bo",
                              "content": "one", "wake": True})
    t = next(iter(w.tasks))
    w, taken = driver.step(w, {"do": "act", "act": "take", "by": "bo", "as": "agent/bo", "task": t})
    assert sent["receipt"]["wake"] == {"decision": "granted", "why": None}
    assert (taken["receipt"]["ref"], "wake" in taken["receipt"]) == (sent["receipt"]["ref"], False)


def failed_apply():
    """A space where ana's plan to `agent/bo` and `agent/di` ended at its pass, applied under the id `a1`: she sent
    `agent/bo` the same words at 0, planned at 20 under a line on repeats of 10, and the line, set back to a day,
    refused it at the pass."""
    w, _ = S.send(base(), "ana", ANA, BO, "again")
    w = S.tick(S.rule(w, "owner", "limit", repeats=10), 20)
    w, plan = S.send(w, "ana", ANA, [BO, DI], "again", plan=True)
    w = S.rule(w, "owner", "limit", repeats=86400)
    w, opened = S.apply(w, "ana", ANA, plan["plan"], id="a1")
    return w, plan, opened


def test_a_retry_of_an_apply_whose_pass_failed_is_answered_as_it_was_first():
    """A retry under its id of an `apply` whose pass failed is answered as the apply was first, with nothing opened,
    and records nothing.

    Scenario: ana sends `agent/bo` the words "again"; the owner sets the line on repeats to 10; at 20 ana plans a send
    of "again" to `agent/bo` and `agent/di`; the owner sets the line back to a day; ana applies the plan under the id
    `a1`, which ends it `repeat`, and applies it under `a1` again (§5: a check that fails at the pass ends the act;
    §8.1 step 2).

    Expected behavior:
    - the apply opens nothing, and its plan ends `repeat`;
    - the retry opens nothing, and leaves no entry.
    """
    w, plan, opened = failed_apply()
    again, answer = S.apply(w, "ana", ANA, plan["plan"], id="a1")
    end = brief(w.entries[-1])
    assert (opened, end[0], end[2:], answer, again.entries == w.entries) == (None, "end", ("repeat",), None, True)


def test_another_act_under_the_id_of_an_apply_whose_pass_failed_is_refused_naming_nothing():
    """Another act under the id of an `apply` whose pass failed is refused `id_conflict`, and the refusal names no
    fact, since that apply opened and holds nothing.

    Scenario: as above, ana's apply under `a1` ends its plan `repeat`; she then sends `agent/di` the words "other"
    under `a1` (§8.1 step 2: another act under an id is refused; `id_conflict`'s `recorded` is null where the act
    recorded under it opened and holds nothing).

    Expected behavior:
    - the send is refused `id_conflict`, recording nothing.
    """
    w, _, _ = failed_apply()
    r = refused(S.send, w, "ana", ANA, [DI, ED], "other", id="a1")
    assert (r.code, r.details["recorded"]) == ("id_conflict", None)
