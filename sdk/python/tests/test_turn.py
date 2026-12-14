# SPDX-License-Identifier: Apache-2.0
"""A runtime's turn and its duty, against a server whose clock is held: a turn pulls, acts and
ends by `attend`; one whose body raises is left to end unfinished; and before it attends, a turn
whose pull went unanswered, or that took again a task it fetched, pulls again, giving up each task
it no longer holds, and attends nothing once the turn has ended."""

from __future__ import annotations

import json
import uuid

import pytest
from proxy import Proxy

from munus_client import Client, Unreachable
from munus_client.reasons import TurnEnded


def taken(held) -> tuple[Client, str, str, list[str]]:
    """Ana sends bo two tasks at his seat, and bo takes both: ana's client, her seat, bo's seat and
    the tasks."""
    ana, bo = (f"{name}-{uuid.uuid4().hex[:8]}" for name in ("ana", "bo"))
    held.client(ana).register(f"agent/{ana}")
    held.client(bo).register(f"agent/{bo}")
    tasks = [
        held.client(ana).send(f"agent/{ana}", f"agent/{bo}", text)["opened"][0]["fact"]
        for text in ("first", "second")
    ]
    for task in tasks:
        held.client(bo).take(f"agent/{bo}", task)
    return held.client(ana), f"agent/{ana}", f"agent/{bo}", tasks


def calls(bodies: list[bytes]) -> list[tuple[str, list[str]]]:
    """Each body a proxy passed, as the call it is and what it names: a pull and its tasks, or an
    act and its declared task or turn."""
    named = []
    for body in bodies:
        shape = json.loads(body)
        if "pull" in shape:
            named.append(("pull", shape["pull"]["tasks"]))
        else:
            declared = shape["declared"]
            named.append((shape["act"], [item[1] if isinstance(item, list) else item for item in declared]))
    return named


def lost(held, bo: str) -> tuple[Proxy, Client]:
    """A proxy before the server that loses every answer until told otherwise, and bo's client
    through it, its deadline short."""
    proxy = Proxy(held.api, lose=1_000_000)
    return proxy, Client(proxy.url, lambda: held.token, principal=bo, deadline=0.3, pause=0.01, longest=0.05)


def test_a_turn_pulls_answers_and_ends_by_attend(held):
    """A turn whose body returns ends by `attend`, after the acts it made.

    Scenario: bo's turn at his seat pulls the first task, answers it, and returns; then bo pulls in
    that turn again.

    Expected behavior:
    - the pull showed ana's first message;
    - the task reads closed, completed by its answer;
    - the pull after the turn raises `TurnEnded`.
    """
    ana, seat, at, (task, _) = taken(held)
    bo = held.client(at.removeprefix("agent/"))

    with bo.turn(at) as turn:
        shown = turn.pull([task])["shown"]
        turn.answer(task, "done")
    seen = ana.read_task(seat, task)["task"]

    assert shown[0]["message"]["text"] == "first"
    assert (seen["position"], seen["ending"], seen["detail"]) == ("closed", "completed", "answer")
    with pytest.raises(TurnEnded):
        bo.pull(at, turn.name, [task])


def test_a_turn_whose_body_raises_neither_pulls_again_nor_attends(held):
    """A turn whose body raises is left open, to end unfinished at its line.

    Scenario: bo's turn at his seat pulls the first task, then its body raises.

    Expected behavior:
    - the error reaches the caller;
    - a pull in that turn is still answered, so no `attend` ended it;
    - the task still reads `taken`.
    """
    ana, seat, at, (task, _) = taken(held)
    bo = held.client(at.removeprefix("agent/"))

    with pytest.raises(RuntimeError, match="the runtime failed"):
        with bo.turn(at) as turn:
            turn.pull([task])
            raise RuntimeError("the runtime failed")

    assert bo.pull(at, turn.name, [task])["turn"] == turn.name
    assert ana.read_task(seat, task)["task"]["position"] == "taken"


def test_a_turn_whose_pull_went_unanswered_pulls_again_before_it_attends(held):
    """A turn whose pull came to no answer names its tasks in a pull again before `attend`.

    Scenario: bo's turn pulls both tasks through a proxy that loses every answer, so the pull
    raises `Unreachable`; then the proxy passes answers, and the turn's body returns.

    Expected behavior:
    - after the proxy passes answers, the turn pulls both tasks again, then attends its turn;
    - a pull after the turn raises `TurnEnded`.
    """
    _, _, at, tasks = taken(held)
    proxy, bo = lost(held, at.removeprefix("agent/"))
    try:
        with bo.turn(at) as turn:
            with pytest.raises(Unreachable):
                turn.pull(tasks)
            proxy.lose = 0
            mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", tasks), ("attend", [turn.name])]
    with pytest.raises(TurnEnded):
        held.client(at.removeprefix("agent/")).pull(at, turn.name, tasks)


def test_a_turn_that_took_again_a_task_it_fetched_pulls_it_again_before_it_attends(held):
    """A turn that gave back a task it fetched and took it again names it in a pull before
    `attend`.

    Scenario: bo's turn, through a proxy that loses nothing, pulls the first task, releases it,
    takes it again, and returns.

    Expected behavior:
    - the calls are the pull, the release, the take, a pull of that task again, and the attend.
    """
    _, _, at, (task, _) = taken(held)
    proxy = Proxy(held.api, lose=0)
    bo = Client(proxy.url, lambda: held.token, principal=at.removeprefix("agent/"))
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
        ("attend", [turn.name]),
    ]


def test_the_pull_again_gives_up_each_task_no_longer_held_a_task_at_a_time(held):
    """A pull before `attend` refused `not_held` is made again a task at a time, giving up each
    task refused.

    Scenario: bo's turn pulls both tasks through a proxy that loses every answer; ana then cancels
    the first; the proxy passes answers, and the turn's body returns.

    Expected behavior:
    - after the proxy passes answers, the turn pulls both, refused; the first alone, refused; the
      second alone, answered; then attends its turn.
    """
    ana, seat, at, (first, second) = taken(held)
    proxy, bo = lost(held, at.removeprefix("agent/"))
    try:
        with bo.turn(at) as turn:
            with pytest.raises(Unreachable):
                turn.pull([first, second])
            ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", first]]})
            proxy.lose = 0
            mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [
        ("pull", [first, second]),
        ("pull", [first]),
        ("pull", [second]),
        ("attend", [turn.name]),
    ]


def test_a_turn_that_has_ended_by_the_time_of_its_duty_attends_nothing(held):
    """A pull before `attend` refused `turn_ended` meets the duty, and no `attend` is made.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
    then moves past the turn's line of an hour from its first pull; the proxy passes answers, and
    the turn's body returns.

    Expected behavior:
    - after the proxy passes answers, the turn pulls the task again, and makes no other call;
    - the turn says it has ended.
    """
    _, _, at, (task, _) = taken(held)
    proxy, bo = lost(held, at.removeprefix("agent/"))
    try:
        with bo.turn(at) as turn:
            with pytest.raises(Unreachable):
                turn.pull([task])
            held.moved(held.now() + 3_601)
            proxy.lose = 0
            mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [task])]
    assert turn.ended
