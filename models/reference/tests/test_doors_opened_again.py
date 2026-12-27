# SPDX-License-Identifier: Apache-2.0
"""A door its registration opens again (§8.4, rules 1, 2, 4 and 8): the opening sets the door's settings, and the door
keeps its hands, its attempts, the keys it said `gone` at and whether it reads `unreached`."""
import pytest

from kernel import surface as S
from kernel.props import check

ANA = ("agent", "ana")
A, B, C = ("fleet", "run/a"), ("fleet", "run/b"), ("fleet", "run/c")


def fleet(**settings):
    """A space where ana sends, and one registration serves every key under `run`, its door opened with the settings."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "fleet", scope="key", match="prefix", eligible="any")
    w, _ = S.take(w, "ana", "agent", "ana")
    w, b = S.take(w, "runtime", "fleet", "run")
    return S.door(w, "runtime", b, **settings), b


def sent(w, *keys):
    """The space after one task from ana to each of the keys, in their order, and the tasks."""
    tasks = []
    for n, key in enumerate(keys):
        w, t = S.send(w, "ana", ANA, key, "work %d of %s" % (n, key[1]))
        tasks.append(t)
    return w, tasks


def passed(w, *steps):
    """The space after a pass of the courier at the end of each step of time."""
    for seconds in steps:
        w = S.courier(S.tick(w, seconds) if seconds else w)
    return w


def rung(w, b, since=None):
    """Every bell the door was rung with, or only those that went after an earlier state, told apart by the hand each
    names: its task, its attempt, and the time by which a reply counts."""
    old = {c.get("hand") for c in since.doors[b]["calls"]} if since else ()
    return [(c["task"], c["attempt"], c["reply_by"]) for c in w.doors[b]["calls"]
            if c["call"] == "hand" and c["hand"] not in old]


def door(w, b):
    """What a read of the door says."""
    return S.read(w, {"door": b})


# ---- the hands out stay out, and only what the new number leaves free is handed (§8.4, rules 2 and 4) ----
def test_a_door_opened_again_with_the_same_settings_rings_no_task_whose_bell_is_out():
    """A door opened again while a bell is out does not ring that bell again.

    Scenario: a door that takes two hands at once has the bell of ana's task at `run/a` out, and a second task waits at
    that key; the runtime opens the door again with the same settings, and the courier passes.

    Expected behavior:
    - the pass rings nothing, and the door still reads that one hand, at attempt 1;
    - no property is broken.
    """
    w, b = fleet(at_once=2)
    w, (first, _) = sent(w, A, A)
    w = passed(w, 0)
    again = passed(S.door(w, "runtime", b, at_once=2), 0)
    assert rung(again, b, since=w) == []
    assert door(again, b)["outstanding"] == [[first, 1]] and check(again) == []


def test_a_door_opened_again_with_more_hands_at_once_rings_only_what_waits():
    """A door opened again with more hands at once rings the next key, and leaves the bell that is out.

    Scenario: a door that takes one hand at once has the bell at `run/a` out, and a task waits at `run/b`; the runtime
    opens the door again with two at once, and the courier passes.

    Expected behavior:
    - the pass rings the task at `run/b` alone, and the door reads both hands, each at attempt 1.
    """
    w, b = fleet()
    w, (first, second) = sent(w, A, B)
    w = passed(w, 0)
    again = passed(S.door(w, "runtime", b, at_once=2), 0)
    assert rung(again, b, since=w) == [(second, 1, 30)]
    assert door(again, b)["outstanding"] == [[first, 1], [second, 1]] and check(again) == []


def test_a_task_sent_after_a_door_is_opened_again_with_more_hands_at_once_is_rung_at_once():
    """A door opened again with more hands at once has that room for a task sent afterwards.

    Scenario: a door that takes one hand at once has the bell at `run/a` out; the runtime opens it again with two at
    once, and ana then sends a task to `run/b`; the courier passes in the same second.

    Expected behavior:
    - the pass rings the task at `run/b` alone.
    """
    w, b = fleet()
    w, _ = sent(w, A)
    w = passed(w, 0)
    again, (second,) = sent(S.door(w, "runtime", b, at_once=2), B)
    again = passed(again, 0)
    assert rung(again, b, since=w) == [(second, 1, 30)] and check(again) == []


def test_a_door_opened_again_with_fewer_hands_at_once_keeps_every_bell_out_and_rings_once_there_is_room():
    """A door opened again with fewer hands at once keeps the bells that are out, and rings no other until they end.

    Scenario: a door that takes three hands at once has the bells at `run/a` and `run/b` out; the runtime opens it again
    with one at once, and ana sends a task to `run/c`; the courier passes at once, one second before the bells' time,
    and at it.

    Expected behavior:
    - at the first two passes nothing is rung, and the door reads both hands;
    - at the third both bells have run out, and the task at `run/c` alone is rung.
    """
    w, b = fleet(at_once=3)
    w, (first, second) = sent(w, A, B)
    w = passed(w, 0)
    again, (third,) = sent(S.door(w, "runtime", b, at_once=1), C)
    again = passed(again, 0, 29)
    assert rung(again, b, since=w) == [] and door(again, b)["outstanding"] == [[first, 1], [second, 1]]
    again = passed(again, 1)
    assert rung(again, b, since=w) == [(third, 1, 60)]
    assert door(again, b)["outstanding"] == [[third, 1]] and check(again) == []


@pytest.mark.parametrize("answer,position,ending,detail", [
    ("taken", "taken", None, None), ("refused", "closed", "refused", "declined"), ("gone", "closed", "refused", "gone")])
def test_a_reply_to_a_bell_rung_before_a_door_was_opened_again_counts(answer, position, ending, detail):
    """A reply within its time counts, though the door was opened again since the bell.

    Scenario: the bell of ana's task is out; the runtime opens its door again, and the door then answers that bell with
    `taken`, `refused` or `gone`, before any pass of the courier.

    Expected behavior:
    - `taken` puts the task in hand; `refused` ends it as `declined`, and `gone` as `gone`;
    - the door has no hand out.
    """
    w, b = fleet()
    w, (task,) = sent(w, A)
    w = S.reply(S.door(passed(w, 0), "runtime", b), b, task, answer)
    read = S.read(w, {"task": task})
    assert (read["position"], read["ending"], read["detail"]) == (position, ending, detail)
    assert door(w, b)["outstanding"] == [] and check(w) == []


# ---- a key that said `gone` stays retired, and the door stays `unreached`, across an opening (§8.4, rules 2 and 8) ----
def test_a_key_that_said_gone_is_rung_no_more_though_its_door_is_opened_again():
    """The plane hands nothing more at a key that said `gone`, for as long as the registration lasts.

    Scenario: the door says `gone` to the bell at `run/a`, and the runtime opens it again; ana then sends a task to
    `run/a` and one to `run/b`, and the courier passes twice, 31 seconds apart.

    Expected behavior:
    - only the task at `run/b` is rung, and the one at `run/a` waits.
    """
    w, b = fleet(at_once=2)
    w, (retired,) = sent(w, A)
    w = S.door(S.reply(passed(w, 0), b, retired, "gone"), "runtime", b, at_once=2)
    again, (waits, rings) = sent(w, A, B)
    again = passed(again, 0, 31)
    assert rung(again, b, since=w) == [(rings, 1, 30)]
    assert S.read(again, {"task": waits})["position"] == "waiting" and check(again) == []


def test_a_door_opened_again_reads_unreached_until_it_next_replies():
    """An opening is no reply, so a door that reads `unreached` reads so until its next reply.

    Scenario: nobody answers the bell of ana's task within its 30 seconds; the runtime opens the door again; the next
    bell goes at 90, and the door answers it with `taken`.

    Expected behavior:
    - the door reads `unreached` after the opening, and `present` after the reply.
    """
    w, b = fleet()
    w, (task,) = sent(w, A)
    w = S.door(passed(w, 0, 30), "runtime", b)
    assert door(w, b)["state"] == "unreached"
    w = S.reply(passed(w, 60), b, task, "taken")
    assert door(w, b)["state"] == "present" and check(w) == []


def test_an_attempt_goes_on_counting_across_an_opening():
    """A door opened again hands a task that nobody answered when its next attempt falls due, and counts on.

    Scenario: nobody answers any bell of ana's task, each of which waits 30 seconds; the runtime opens the door again
    after the first has run out, and again after the second has; the courier passes one second before each next
    attempt, and at it.

    Expected behavior:
    - the bells go at 0, 90 and 240, as attempts 1, 2 and 3, and none between.
    """
    w, b = fleet()
    w, (task,) = sent(w, A)
    w = S.door(passed(w, 0, 30), "runtime", b)
    w = S.door(passed(w, 0, 59, 1, 30), "runtime", b)
    w = passed(w, 0, 119, 1)
    assert rung(w, b) == [(task, 1, 30), (task, 2, 120), (task, 3, 270)] and check(w) == []


# ---- what an opening sets: the hands at once, the wait of the bells from then on, and a bell or a push (§8.4) ----
@pytest.mark.parametrize("wait", [10, 300])
def test_an_opening_with_another_wait_leaves_the_time_a_bell_out_has_named(wait):
    """The wait an opening states is that of the bells from then on: a bell already out keeps the time it named.

    Scenario: a door's bell goes at 0 with a wait of 30 seconds; at 5 the runtime opens the door again with a wait of
    10, or of 300; nobody answers, and the courier passes at 5, 15, 29, 30, 89 and 90.

    Expected behavior:
    - the door reads the new wait from the opening on;
    - the bell is out until 30, and at 30 the door reads `unreached`;
    - the next bell goes at 90, a minute after that time, and names the new wait.
    """
    w, b = fleet(wait=30)
    w, (task,) = sent(w, A)
    w = S.door(S.tick(passed(w, 0), 5), "runtime", b, wait=wait)
    w = passed(w, 0, 10, 14)
    before, w = door(w, b), passed(w, 1)
    assert (before["wait"], before["state"], before["outstanding"]) == (wait, "present", [[task, 1]])
    assert (door(w, b)["state"], door(w, b)["outstanding"]) == ("unreached", [])
    w = passed(w, 59, 1)
    assert rung(w, b) == [(task, 1, 30), (task, 2, 90 + wait)] and check(w) == []


def test_a_reply_is_judged_by_the_time_its_own_bell_named_though_its_door_waits_less_since():
    """A reply counts until the time its bell named, whatever wait the door was opened again with since.

    Scenario: a door's bell goes at 0 with a wait of 30 seconds; at 5 the runtime opens the door again with a wait of
    10; with no pass between, the door says `taken` at 20, after the new wait and within the bell's own.

    Expected behavior:
    - the task is in hand, and the door reads `present` with no hand out.
    """
    w, b = fleet(wait=30)
    w, (task,) = sent(w, A)
    w = S.door(S.tick(passed(w, 0), 5), "runtime", b, wait=10)
    w = S.reply(S.tick(w, 15), b, task, "taken")
    assert S.read(w, {"task": task})["position"] == "taken"
    assert (door(w, b)["state"], door(w, b)["outstanding"]) == ("present", []) and check(w) == []


@pytest.mark.parametrize("push", [False, True])
def test_a_setting_an_opening_leaves_out_goes_back_to_its_default(push):
    """A door opened again with no setting stated has the defaults, whatever it had before.

    Scenario: a door that takes two hands at once and waits 60 seconds, each hand a bell or a push, has said `taken` to a
    first task; the runtime opens it again and states nothing; ana sends a task to `run/b` and one to `run/c`, and the
    courier passes.

    Expected behavior:
    - one task alone is handed, by a bell with no content, which names a time 30 seconds on.
    """
    w, b = fleet(at_once=2, wait=60, push=push)
    w, (first,) = sent(w, A)
    w = S.door(S.reply(passed(w, 0), b, first, "taken"), "runtime", b)
    again, (second, _) = sent(w, B, C)
    again = passed(again, 0)
    assert rung(again, b, since=w) == [(second, 1, 30)] and door(again, b)["wait"] == 30
    assert "content" not in again.doors[b]["calls"][-1] and check(again) == []


def test_a_push_unanswered_between_two_answered_is_a_showing_though_the_door_was_opened_again():
    """What a push that got no answer waits on, the door's replies on both sides of it, is kept across an opening.

    Scenario: a door is pushed one task at each of three keys, one at a time; it answers the first with `taken`, not the
    second, and the runtime opens it again as it was; it then answers the third with `taken`.

    Expected behavior:
    - the second task counts one showing, and the other two none.
    """
    w, b = fleet(push=True)
    w, tasks = sent(w, A, B, C)
    w = passed(S.reply(passed(w, 0), b, tasks[0], "taken"), 0, 30)
    w = S.reply(S.door(w, "runtime", b, push=True), b, tasks[2], "taken")
    assert [S.read(w, {"task": t})["showings"] for t in tasks] == [0, 1, 0] and check(w) == []


def test_a_push_unanswered_between_two_answered_is_a_showing_though_the_door_was_opened_again_before_it():
    """An opening keeps whether the door answered the push before it, on which the next push that gets no answer rests.

    Scenario: a door is pushed one task at each of three keys, one at a time; it answers the first with `taken`, and the
    runtime opens it again as it was; it does not answer the second, and answers the third with `taken`.

    Expected behavior:
    - the second task counts one showing, and the other two none.
    """
    w, b = fleet(push=True)
    w, tasks = sent(w, A, B, C)
    w = S.door(S.reply(passed(w, 0), b, tasks[0], "taken"), "runtime", b, push=True)
    w = S.reply(passed(w, 0, 30), b, tasks[2], "taken")
    assert [S.read(w, {"task": t})["showings"] for t in tasks] == [0, 1, 0] and check(w) == []
