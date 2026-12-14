# SPDX-License-Identifier: Apache-2.0
"""A turn's duty before it attends, against a server whose clock is held, its calls read through
a proxy: a turn whose pull went unanswered, or that took again a task it fetched, a take whose
answer was lost counting, pulls again before it attends; a task those pulls list that its caller
was never shown is handed back, with no cursor and no attend; each task no longer held is given
up a task at a time; and a turn past its line is told."""

from __future__ import annotations

import pytest
from turns import calls, sent, through

from munus_client import UnseenTasks, Unreachable, Unsure
from munus_client.reasons import TurnEnded


def test_a_task_an_unanswered_pull_fetched_is_handed_back_before_any_cursor_or_attend(held):
    """A task the duty's pull lists that the caller was never shown is handed back, and ends only
    once the caller has handled it.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer, so the pull
    raises `Unreachable`; the proxy then passes answers; the turn ends, then answers what it was
    handed, and ends again.

    Expected behavior:
    - the first end pulls the task again and hands it back, with ana's message, making no cursor
      and no attend;
    - after the answer, the second end reports the cursor through it and attends, handing back
      nothing.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        turn = bo.turn(at)
        with pytest.raises(Unreachable):
            turn.pull([task])
        proxy.lose = 0
        mark = len(proxy.bodies)
        handed = turn.end()
        between = len(proxy.bodies)
        turn.answer(task, "done")
        again = turn.end()
    finally:
        proxy.close()

    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(task, "first")]
    assert calls(proxy.bodies[mark:between]) == [("pull", [task])]
    assert again == []
    assert calls(proxy.bodies[between:]) == [("answer", [task]), ("cursor", [task]), ("attend", [turn.name])]


def test_a_turn_as_a_context_raises_unseen_tasks_and_stays_open(held):
    """A turn whose context closes on tasks its caller was never shown raises `UnseenTasks`, the
    turn still open.

    Scenario: bo's turn, as a context, pulls the first task through a proxy that loses every
    answer; the proxy then passes answers, and the body returns.

    Expected behavior:
    - the close raises `UnseenTasks`, carrying the task and the turn;
    - a pull in that turn is still answered.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        with pytest.raises(UnseenTasks) as unseen:
            with bo.turn(at) as turn:
                with pytest.raises(Unreachable):
                    turn.pull([task])
                proxy.lose = 0
    finally:
        proxy.close()

    assert [shown["task"] for shown in unseen.value.tasks] == [task]
    assert unseen.value.turn is turn and not turn.ended
    assert held.client(at.removeprefix("agent/")).pull(at, turn.name, [task])["turn"] == turn.name


def test_a_turn_that_took_again_a_task_it_fetched_pulls_it_again_before_it_attends(held):
    """A turn that gave back a task it fetched and took it again names it in a pull before
    `attend`.

    Scenario: bo's turn, through a proxy that loses nothing, pulls the first task, releases it,
    takes it again, and returns.

    Expected behavior:
    - the calls are the pull, the release, the take, a pull of that task again, the cursor through
      it, and the attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            turn.release(task)
            turn.take(task)
    finally:
        proxy.close()

    assert calls(proxy.bodies) == [
        ("pull", [task]),
        ("release", [task]),
        ("take", [task]),
        ("pull", [task]),
        ("cursor", [task]),
        ("attend", [turn.name]),
    ]


def test_a_take_again_whose_answer_was_lost_is_owed_to_the_duty(held):
    """A take of a fetched task whose answer was lost counts as held, and is pulled again before
    `attend`.

    Scenario: bo's turn pulls the first task and releases it; its take of it again goes through a
    proxy that loses every answer, so the take raises `Unsure`; the proxy then passes answers, and
    the body returns.

    Expected behavior:
    - after the proxy passes answers, the calls are a pull of the task again, the cursor through
      it, and the attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            turn.release(task)
            proxy.lose = 1_000_000
            with pytest.raises(Unsure):
                turn.take(task)
            proxy.lose = 0
            mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [task]), ("cursor", [task]), ("attend", [turn.name])]


def test_the_duty_gives_up_each_task_no_longer_held_a_task_at_a_time(held):
    """A duty's pull refused `not_held` is made again a task at a time, giving up each refused.

    Scenario: bo's turn pulls both tasks through a proxy that loses every answer; ana then cancels
    the first; the proxy passes answers, and the turn ends.

    Expected behavior:
    - the end pulls both, refused; the first alone, refused; the second alone, answered;
    - it hands back the second, which the caller was never shown.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        turn = bo.turn(at)
        with pytest.raises(Unreachable):
            turn.pull([first, second])
        ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", first]]})
        proxy.lose = 0
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [first, second]), ("pull", [first]), ("pull", [second])]
    assert [shown["task"] for shown in handed] == [second]


def test_a_turn_past_its_line_with_a_pull_owed_is_told_turn_ended(held):
    """A turn past its line whose duty owed a pull raises `TurnEnded` as it closes, as one that
    owed nothing does.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
    then moves past the hour from that pull; the proxy passes answers, and the body returns.

    Expected behavior:
    - after the proxy passes answers, the calls are the pull again, refused, and the attend,
      refused;
    - the close raises `TurnEnded`, and the turn says it has ended.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        with pytest.raises(TurnEnded):
            with bo.turn(at) as turn:
                with pytest.raises(Unreachable):
                    turn.pull([task])
                held.moved(held.now() + 3_601)
                proxy.lose = 0
                mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [task]), ("attend", [turn.name])]
    assert turn.ended
