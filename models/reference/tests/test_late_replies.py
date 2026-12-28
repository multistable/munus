# SPDX-License-Identifier: Apache-2.0
"""A door's reply once its task or its registration has moved on (§8.4, rules 2 and 3): it ends its hand and moves no
task, and the plane records what the door said; and an act that takes the task ends the hand before any reply."""
import pytest

from kernel import surface as S
from kernel.props import check
from kernel.world import Refused

ANA, RUN = ("agent", "ana"), ("agent", "run")
REPLIES = ["taken", "refused", "gone"]


def space(**declared):
    """A space where ana sends, and the runtime's registration has its door open; and that registration."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", **declared)
    w, _ = S.take(w, "ana", "agent", "ana")
    w, b = S.take(w, "runtime", *RUN)
    return S.door(w, "runtime", b), b


def rung(w, content="work", to=RUN, **stated):
    """The space once ana's task has gone to the seat and a pass of the courier has rung its door, and the task."""
    w, t = S.send(w, "ana", ANA, to, content, **stated)
    return S.courier(w), t


def replied(w, b, t, answer):
    """The space after the door's reply, and the code its take was refused with, or none."""
    try:
        return S.reply(w, b, t, answer), None
    except Refused as r:
        return r.world, r.code


def said(w, since):
    """What each entry after an earlier state states: its act, what it is on, and its first word, if any."""
    return [(e["act"], e["effects"][0]["id"], *e["declared"][:1]) for e in w.entries[len(since.entries):]]


def door(w, b):
    """What the door reads: its state and its hands out."""
    d = S.read(w, {"door": b})
    return d["state"], d["outstanding"]


def position(w, t):
    """Where the task stands, and how it ended, if it has."""
    r = S.read(w, {"task": t})
    return r["position"], r.get("ending")


# ---- the task has ended, or its deadline has come ----
@pytest.mark.parametrize("answer", REPLIES)
def test_a_reply_for_a_task_its_sender_canceled_ends_its_hand_alone(answer):
    """A door's reply for a task that its sender canceled ends the hand, and the plane records what the door said.

    Scenario: the runtime's door is rung ana's task at 0; ana cancels it at 2, and the door replies at 3 with `taken`,
    `refused` or `gone`; ana sends another task to the same seat, and the courier passes (§8.4, rule 2).

    Expected behavior:
    - the reply records the plane's `hand` alone, which states the reply; `taken` is refused `closed`;
    - the door reads `present` with no hand out, and the task stays `canceled`;
    - after `taken` and `refused` the next task is rung in that pass, as attempt 1; after `gone`, which retires the
      key, it is not rung.
    """
    w, b = space()
    w, t = rung(w)
    w = S.tick(S.cancel(S.tick(w, 2), "ana", t, as_seat=ANA), 1)
    after, code = replied(w, b, t, answer)
    assert code == ("closed" if answer == "taken" else None)
    assert said(after, w) == [("hand", t, answer)]
    assert door(after, b) == ("present", []) and position(after, t) == ("closed", "canceled")
    after, following = rung(after, "the next")
    assert door(after, b) == ("present", [] if answer == "gone" else [[following, 1]]) and check(after) == []


@pytest.mark.parametrize("answer", REPLIES)
@pytest.mark.parametrize("passed", [False, True])
def test_a_reply_for_a_task_past_its_deadline_ends_its_hand_alone(answer, passed):
    """A task whose deadline has come waits for no door, whether or not the courier has recorded its end.

    Scenario: the runtime's door is rung at 0 a task due at 10; at 12, with a pass of the courier since the deadline or
    with none, the door replies; the courier then passes (§8.1, step 4; §8.4, rule 2).

    Expected behavior:
    - the reply records the plane's `hand` alone, and not the task's end, which is the courier's; `taken` is refused
      `closed`;
    - the door has no hand out, and after the pass the task has ended `expired`.
    """
    w, b = space()
    w, t = rung(w, deadline=10)
    w = S.tick(w, 12)
    w = S.courier(w) if passed else w
    after, code = replied(w, b, t, answer)
    assert code == ("closed" if answer == "taken" else None)
    assert said(after, w) == [("hand", t, answer)] and door(after, b) == ("present", [])
    after = S.courier(after)
    assert position(after, t) == ("closed", "expired") and check(after) == []


@pytest.mark.parametrize("answer", REPLIES)
def test_a_reply_for_a_copy_past_the_deadline_of_its_set_ends_its_hand_alone(answer):
    """A copy whose set's deadline has come waits for no door: the deadline of a copy under a line is its set's.

    Scenario: ana sends two copies under a line of one, due at 10, to a seat whose runtime's door is rung the first at
    0; at 12, with no pass since, the door replies, and the courier then passes (§4.7; §8.4, rule 2).

    Expected behavior:
    - the reply records the plane's `hand` alone; `taken` is refused `closed`;
    - after the pass both copies have ended.
    """
    w, b = space(places=2)
    w, s = S.send(w, "ana", ANA, RUN, "work", copies=2, line={"n": 1}, deadline=10)
    w = S.courier(w)
    (t, _), = S.read(w, {"door": b})["outstanding"]
    w = S.tick(w, 12)
    after, code = replied(w, b, t, answer)
    assert code == ("closed" if answer == "taken" else None)
    assert said(after, w) == [("hand", t, answer)] and door(after, b) == ("present", [])
    after = S.courier(after)
    assert {position(after, copy)[0] for copy in S.read(after, {"set": s})["copies"]} == {"closed"}
    assert check(after) == []


@pytest.mark.parametrize("answer", REPLIES)
def test_a_reply_for_a_canceled_task_shows_an_unreached_door_present_again(answer):
    """A reply that moves no task still shows that the door answers.

    Scenario: the runtime's door leaves ana's first bell unanswered and reads `unreached`; it is rung again at 90, ana
    cancels the task, and the door replies at 92 (§8.4, rules 2 and 8).

    Expected behavior:
    - the reply records the plane's `change status` to `present`, then its `hand` stating the reply;
    - the door reads `present`, with no hand out.
    """
    w, b = space()
    w, t = rung(w)
    w = S.courier(S.tick(S.courier(S.tick(w, 30)), 60))
    assert door(w, b) == ("unreached", [[t, 2]])
    w = S.tick(S.cancel(w, "ana", t, as_seat=ANA), 2)
    after, code = replied(w, b, t, answer)
    assert code == ("closed" if answer == "taken" else None)
    assert said(after, w) == [("change status", b, "present"), ("hand", t, answer)]
    assert door(after, b) == ("present", []) and check(after) == []


@pytest.mark.parametrize("now,where", [(120, "closed"), (170, "waiting")])
def test_a_reply_is_measured_by_the_deadline_a_question_moved(now, where):
    """A question that stopped a task's clock moves its deadline, and a reply counts the deadline so moved.

    Scenario: the runtime's door, which waits 300 seconds and serves every seat under `agent/run`, is rung at 0 a task
    to `agent/run/a` due at 100; bo registers that seat, takes the task, asks ana about it at 10, to be answered by 80,
    and releases it; the door says `refused` at 120, or at 170, with no pass since (§4.3, §5; §8.4, rule 2).

    Expected behavior:
    - at 120 the reply ends the task;
    - at 170, the deadline it has then, the reply ends its hand alone.
    """
    w, b = space(match="prefix", places=2)
    w = S.door(S.card(w, "runtime", b, wait=300), "runtime", b)
    place = ("agent", "run/a")
    w, t = rung(w, to=place, deadline=100)
    w, _ = S.take(w, "bo", *place)
    w, _ = S.take(w, "bo", t, as_seat=place)
    w, _ = S.send(S.tick(w, 10), "bo", place, ANA, "which?", about=t, reply_by=80)
    w = S.tick(S.release(w, "bo", t, as_seat=place), now - 10)
    after = S.reply(w, b, t, "refused")
    assert ("closed" if position(after, t)[1] else "waiting") == where
    assert (said(after, w)[-1] == ("hand", t, "refused")) == (where == "waiting") and check(after) == []


# ---- the door's registration has ended ----
@pytest.mark.parametrize("answer", REPLIES)
@pytest.mark.parametrize("following", ["another", "runtime", None])
def test_a_reply_from_an_ended_registration_s_door_leaves_the_task_to_the_next_door(answer, following):
    """A door whose registration has ended ends no task and takes none: the task waits at its seat for the next door,
    whoever registers there.

    Scenario: the runtime's door is rung ana's task at 0, and its registration is released at 2; another principal, the
    runtime itself, or nobody yet registers the seat and opens a door, which the courier rings; the former door then
    replies. Where nobody had, another registers after the reply. The new door says `taken` (§8.4, rule 2).

    Expected behavior:
    - the reply records the plane's `hand` alone, and the task waits; `taken` is refused `not_holder`;
    - the new door is rung the task, and its `taken` takes it.
    """
    w, b = space()
    w, t = rung(w)
    w = S.release(S.tick(w, 2), "runtime", b, as_seat=RUN)

    def registered(w, who):
        w, new = S.take(w, who, *RUN)
        return S.courier(S.door(w, who, new)), new
    if following is not None:
        w, new = registered(w, following)
    after, code = replied(w, b, t, answer)
    assert code == ("not_holder" if answer == "taken" else None)
    assert said(after, w) == [("hand", t, answer)] and position(after, t) == ("waiting", None)
    if following is None:
        after, new = registered(after, "another")
    assert door(after, new) == ("present", [[t, 1]])
    after = S.reply(after, new, t, "taken")
    assert position(after, t)[0] == "taken" and check(after) == []


# ---- the runtime has acted on the task ----
def reported(w, t):
    """The runtime reports on the task."""
    return S.report(w, "runtime", t, as_seat=RUN)


def taken(w, t):
    """The runtime takes the task by its own `take`."""
    return S.take(w, "runtime", t, as_seat=RUN)[0]


def declined(w, t):
    """The runtime refuses the task by an act."""
    return S.refuse(w, "runtime", t, as_seat=RUN)


@pytest.mark.parametrize("answer", REPLIES)
@pytest.mark.parametrize("act,where", [(reported, "working"), (taken, "taken"), (declined, "closed")])
def test_an_act_that_takes_a_task_ends_its_hand_and_a_later_reply_decides_nothing(act, where, answer):
    """An act that takes a task under the door's registration ends the hand out for it, as a reply does.

    Scenario: the runtime's door is rung the first of ana's two tasks at one seat; before any reply the runtime reports
    on it, takes it or refuses it; the courier passes, and the door's reply to the first bell then comes (§8.4, rules 2
    and 3).

    Expected behavior:
    - that pass rings the second task, as attempt 1;
    - the reply records nothing, and leaves the first task and the second's hand as they are.
    """
    w, b = space()
    w, t = rung(w)
    w, second = S.send(w, "ana", ANA, RUN, "second")
    w = S.courier(act(S.tick(w, 2), t))
    assert door(w, b) == ("present", [[second, 1]]) and position(w, t)[0] == where
    after, code = replied(w, b, t, answer)
    assert (code, said(after, w)) == (None, [])
    assert door(after, b) == ("present", [[second, 1]]) and position(after, t) == position(w, t)
    assert check(after) == []


def test_an_act_that_takes_a_task_ends_the_attempt_and_leaves_the_door_unreached():
    """An act that takes a task ends its hand's attempt, and is no reply: the door reads `unreached` until it replies.

    Scenario: the runtime's door leaves the bell of ana's first task unanswered, and is rung again at 90, a second task
    waiting at the seat; the runtime reports on the first, and the courier passes; the door says `taken` for the second
    (§8.4, rules 2, 3, 4 and 8).

    Expected behavior:
    - the second task is rung in that pass as attempt 1, and the door still reads `unreached`;
    - its `taken` shows the door `present`.
    """
    w, b = space()
    w, t = rung(w)
    w, second = S.send(w, "ana", ANA, RUN, "second")
    w = S.courier(S.tick(S.courier(S.tick(w, 30)), 60))
    assert door(w, b) == ("unreached", [[t, 2]])
    w = S.courier(reported(w, t))
    assert door(w, b) == ("unreached", [[second, 1]])
    w = S.reply(w, b, second, "taken")
    assert door(w, b) == ("present", []) and check(w) == []


@pytest.mark.parametrize("answer", REPLIES)
def test_a_reply_for_a_task_its_runtime_took_under_another_registration_ends_its_hand_alone(answer):
    """A task taken under a registration other than the door's leaves the hand out, and its reply finds the task taken.

    Scenario: the runtime registers every seat under `agent/run`, and its door is rung a task to `agent/run/a`; it then
    registers `agent/run/a` itself, under which it reports on the task; the first door replies (§3.1; §8.4, rules 2
    and 3).

    Expected behavior:
    - the hand is out until the reply, which records the plane's `hand` alone; `taken` is refused `taken`;
    - the task is still in the runtime's hands.
    """
    w, b = space(match="prefix", places=2)
    w, t = rung(w, to=("agent", "run/a"))
    w, _ = S.take(w, "runtime", "agent", "run/a")
    w = S.report(w, "runtime", t, as_seat=("agent", "run/a"))
    assert door(w, b) == ("present", [[t, 1]])
    after, code = replied(w, b, t, answer)
    assert code == ("taken" if answer == "taken" else None)
    assert said(after, w) == [("hand", t, answer)] and door(after, b) == ("present", [])
    assert position(after, t)[0] == "working" and check(after) == []


def test_a_take_of_a_task_handed_on_ends_the_hand_at_the_door_it_is_taken_under():
    """A take that lands a transfer is an act that takes the task, so it ends the hand out for it at its door.

    Scenario: the runtime registers every seat under `agent/run`, and its door is rung a task to `agent/run/a`; bo
    registers `agent/run/a`, takes the task and hands it to the runtime, which takes it (§3.3, rule 1; §8.4, rule 2).

    Expected behavior:
    - the hand is out until the runtime's take, which ends it; a late `refused` records nothing.
    """
    w, b = space(match="prefix", places=2)
    place = ("agent", "run/a")
    w, t = rung(w, to=place)
    w, _ = S.take(w, "bo", *place)
    w, _ = S.take(w, "bo", t, as_seat=place)
    w = S.transfer(w, "bo", t, "runtime", as_seat=place)
    assert door(w, b) == ("present", [[t, 1]])
    w, _ = S.take(w, "runtime", t, as_seat=RUN)
    assert door(w, b) == ("present", [])
    after, code = replied(w, b, t, "refused")
    assert (code, said(after, w)) == (None, []) and position(after, t)[0] == "taken" and check(after) == []


def test_a_taken_for_a_task_another_has_and_offers_to_the_runtime_ends_its_hand_alone():
    """A door's `taken` lands no transfer: a task that somebody has waits for no door, whoever it is offered to.

    Scenario: the runtime registers every seat under `agent/run`, and its door is rung a task to `agent/run/a`; bo
    registers `agent/run/a`, takes the task and hands it to the runtime; the door then says `taken`, and the runtime
    takes the task by an act (§3.3, rule 1; §8.4, rule 2).

    Expected behavior:
    - the reply records the plane's `hand` alone, which states it, and is refused `taken`; the door has no hand out;
    - the task is as it was, in bo's hands, and still offered: the runtime's own take lands it.
    """
    w, b = space(match="prefix", places=2)
    place = ("agent", "run/a")
    w, t = rung(w, to=place)
    w, _ = S.take(w, "bo", *place)
    w, _ = S.take(w, "bo", t, as_seat=place)
    w = S.transfer(w, "bo", t, "runtime", as_seat=place)
    before = S.read(w, {"task": t})
    after, code = replied(w, b, t, "taken")
    assert said(after, w) == [("hand", t, "taken")] and code == "taken"
    assert door(after, b) == ("present", []) and S.read(after, {"task": t}) == before
    landed, _ = S.take(after, "runtime", t, as_seat=RUN)
    assert S.read(landed, {"task": t}) != before and check(landed) == []
