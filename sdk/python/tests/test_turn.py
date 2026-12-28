# SPDX-License-Identifier: Apache-2.0
"""How a runtime's turn ends, against a server whose clock is held: it reports a cursor for each
task its caller was shown, then attends, so that a task shown and left unanswered is completed by
attention, whatever the order it was shown in and whatever became of the one shown last, and one
never shown is not; a task a refused pull named is never fetched by the
end; a turn whose body raises is left to end unfinished; and a turn past its line is told."""

from __future__ import annotations

import pytest
from turns import calls, sent, through

from munus_client.reasons import NotHeld, TurnEnded


def test_a_turn_pulls_answers_and_ends_by_its_cursor_and_attend(held):
    """A turn whose body returns reports a cursor for what it showed, then attends.

    Scenario: bo's turn at his seat, through a proxy that loses nothing, pulls the first task,
    answers it, and returns; then bo pulls in that turn again.

    Expected behavior:
    - the calls are the pull, the answer, the task's cursor, and the attend;
    - the pull showed ana's first message, and the task reads completed by its answer;
    - the pull after the turn raises `TurnEnded`.
    """
    ana, seat, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            shown = turn.pull([task])["shown"]
            turn.answer(task, "done")
    finally:
        proxy.close()
    seen = ana.read_task(seat, task)["task"]

    assert calls(proxy.bodies) == [("pull", [task]), ("answer", [task]), ("cursor", [task]), ("attend", [turn.name])]
    assert shown[0]["message"]["text"] == "first"
    assert (seen["ending"], seen["detail"]) == ("completed", "answer")
    with pytest.raises(TurnEnded):
        held.client(at.removeprefix("agent/")).pull(at, turn.name, [task])


def test_a_task_a_turn_showed_and_left_unanswered_is_completed_by_attention(held):
    """A task a turn showed its caller and that nothing else ended is completed by the attend.

    Scenario: bo's turn at his seat pulls the first task and returns, answering nothing; ana waits
    on each task for no seconds.

    Expected behavior:
    - the first task has ended, completed by attention;
    - the second, which no pull fetched, is still `taken`.
    """
    ana, seat, at, (first, second) = sent(held)
    bo = held.client(at.removeprefix("agent/"))

    with bo.turn(at) as turn:
        turn.pull([first])
    waited = [ana.wait_task(seat, task, seconds=0) for task in (first, second)]

    seen = [each["seen"][0]["task"] for each in waited]
    assert (waited[0]["waited"], seen[0]["ending"], seen[0]["detail"]) == ("ended", "completed", "attention")
    assert (waited[1]["waited"], seen[1]["position"]) == ("not_ended", "taken")


@pytest.mark.parametrize(
    ("shows", "ends", "position"),
    [
        ([[1], [0]], None, "closed"),
        ([[0, 1]], "answer", "closed"),
        ([[0, 1]], "refuse", "closed"),
        ([[0, 1]], "release", "waiting"),
        ([[0, 1]], "cancel", "closed"),
    ],
    ids=["out of the head's order", "last answered", "last refused", "last released", "last cancelled"],
)
def test_each_task_a_turn_showed_and_left_unanswered_ends_with_it(
    held, shows: list[list[int]], ends: str | None, position: str
):
    """A task a turn showed is completed by its attend whatever the order it was shown in, and
    whatever became of the task shown last.

    Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy that loses
    nothing, pulls the second, then the first; or pulls both, and the second is then answered,
    refused or given back by the turn, or cancelled by ana; and the turn returns.

    Expected behavior:
    - the turn ends by a cursor for each task, in the order shown, then its attend;
    - the first reads completed by attention, and the second closed, or, given back, `waiting`;
    - the turn carries nothing.
    """
    ana, seat, at, tasks = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            for named in shows:
                turn.pull([tasks[place] for place in named])
            if ends == "answer":
                turn.answer(tasks[1], "done")
            elif ends == "refuse":
                turn.refuse(tasks[1], reason="declined")
            elif ends == "release":
                turn.release(tasks[1])
            elif ends == "cancel":
                ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", tasks[1]]]})
            mark = len(proxy.bodies)
        ending = proxy.bodies[mark:]
        carry = turn.carried()
    finally:
        proxy.close()
    first, second = (ana.read_task(seat, task)["task"] for task in tasks)

    shown = [tasks[place] for named in shows for place in named]
    assert (first["position"], first.get("ending"), first.get("detail")) == ("closed", "completed", "attention")
    assert second["position"] == position
    assert calls(ending) == [*(("cursor", [task]) for task in shown), ("attend", [turn.name])]
    assert carry == []


def test_a_task_a_refused_pull_named_then_taken_is_never_fetched_by_the_end(held):
    """A pull refused `not_held` fetched nothing, so a task it named and the turn then took is not
    taken again, and the end neither pulls nor ends it.

    Scenario: bo holds the first task, not the second; his turn, through a proxy that loses
    nothing, pulls both and is refused `not_held`; it takes the second to keep for later, pulls the
    first, and returns.

    Expected behavior:
    - the calls are the refused pull, the take, the pull of the first, its cursor, and the attend:
      no pull of the second;
    - the first reads completed by attention; the second is still `taken`.
    """
    ana, seat, at, (first, second) = sent(held, taken=1)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            with pytest.raises(NotHeld):
                turn.pull([first, second])
            turn.take(second)
            turn.pull([first])
    finally:
        proxy.close()
    ended, kept = (ana.read_task(seat, task)["task"] for task in (first, second))

    assert calls(proxy.bodies) == [
        ("pull", [first, second]),
        ("take", [second]),
        ("pull", [first]),
        ("cursor", [first]),
        ("attend", [turn.name]),
    ]
    assert (ended["ending"], ended["detail"]) == ("completed", "attention")
    assert kept["position"] == "taken"


def test_a_turn_whose_body_raises_neither_pulls_again_nor_attends(held):
    """A turn whose body raises is left open, to end unfinished at its line.

    Scenario: bo's turn at his seat pulls the first task, then its body raises.

    Expected behavior:
    - the error reaches the caller;
    - a pull in that turn is still answered, so no `attend` ended it;
    - the task still reads `taken`.
    """
    ana, seat, at, (task, _) = sent(held)
    bo = held.client(at.removeprefix("agent/"))

    with pytest.raises(RuntimeError, match="the runtime failed"):
        with bo.turn(at) as turn:
            turn.pull([task])
            raise RuntimeError("the runtime failed")

    assert bo.pull(at, turn.name, [task])["turn"] == turn.name
    assert ana.read_task(seat, task)["task"]["position"] == "taken"


def test_a_turn_past_its_line_with_nothing_owed_is_told_turn_ended(held):
    """A turn whose body ran past its line of an hour, owing nothing, raises `TurnEnded` as it
    closes, as one that owed a pull does.

    Scenario: bo's turn at his seat pulls the first task; the clock moves past the hour from that
    pull; the body returns.

    Expected behavior:
    - the turn's close raises `TurnEnded`, and the turn says it has ended.
    """
    _, _, at, (task, _) = sent(held)
    bo = held.client(at.removeprefix("agent/"))

    with pytest.raises(TurnEnded):
        with bo.turn(at) as turn:
            turn.pull([task])
            held.moved(held.now() + 3_601)

    assert turn.ended
