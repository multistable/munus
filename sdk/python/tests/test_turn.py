# SPDX-License-Identifier: Apache-2.0
"""How a runtime's turn ends, against a server whose clock is held: it reports a cursor for each
task its caller was shown, but for one it answered, refused or gave back itself, or may have, then
attends, so that a task shown and left unanswered is completed by attention, whatever the order it
was shown in and whatever became of the one shown last, and one never shown, or given back and taken
by another, is not; a task a refused pull named is never fetched by the end; a turn whose body
raises is left to end unfinished; and a turn past its line is told."""

from __future__ import annotations

import pytest
from turns import calls, sent, through

from munus_client import Unsure
from munus_client.reasons import NotHeld, TurnEnded


def test_a_turn_pulls_answers_and_ends_by_its_cursor_and_attend(held):
    """A turn whose body returns reports a cursor for what it showed and did not answer, then
    attends.

    Scenario: bo's turn at his seat, through a proxy that loses nothing, pulls both tasks, answers
    the first, and returns; then bo pulls in that turn again.

    Expected behavior:
    - the calls are the pull, the answer, the second task's cursor, and the attend;
    - the pull showed ana's first message, and the first task reads completed by its answer;
    - the pull after the turn raises `TurnEnded`.
    """
    ana, seat, at, (task, other) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            shown = turn.pull([task, other])["shown"]
            turn.answer(task, "done")
    finally:
        proxy.close()
    seen = ana.read_task(seat, task)["task"]

    assert calls(proxy.bodies) == [
        ("pull", [task, other]),
        ("answer", [task]),
        ("cursor", [other]),
        ("attend", [turn.name]),
    ]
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
    - the turn ends by a cursor for each task, in the order shown, but for one it answered, refused
      or gave back itself, then its attend;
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

    itself = ends in ("answer", "refuse", "release")
    shown = [tasks[place] for named in shows for place in named if not (itself and place == 1)]
    assert (first["position"], first.get("ending"), first.get("detail")) == ("closed", "completed", "attention")
    assert second["position"] == position
    assert calls(ending) == [*(("cursor", [task]) for task in shown), ("attend", [turn.name])]
    assert carry == []


def test_a_task_a_turn_gave_back_and_a_replica_took_stays_the_replica_s(held):
    """A task a turn gave back is not ended by its attend, so the answer of the replica that took it
    since reaches its sender.

    Scenario: ana sends bo two tasks, and he takes them; his turn pulls both, gives the first back
    and answers the second; a replica of his joins, presenting incarnation 1, takes the first and
    pulls it into a turn of its own; bo's turn returns; the replica then answers the first, and ana
    waits on it.

    Expected behavior:
    - after bo's turn, the first still reads `taken`;
    - ana's wait has ended, with the replica's answer.
    """
    ana, seat, at, (first, second) = sent(held)
    bo, replica = (held.client(at.removeprefix("agent/")) for _ in range(2))
    replica.register(at, incarnation=1)
    other = replica.turn(at)

    with bo.turn(at) as turn:
        turn.pull([first, second])
        turn.release(first)
        turn.answer(second, "done")
        other.take(first)
        other.pull([first])
    found = ana.read_task(seat, first)["task"]["position"]
    if found == "taken":
        other.answer(first, "the real answer")
    waited = ana.wait_task(seat, first, seconds=0)

    assert found == "taken"
    assert (waited["waited"], waited["answer"]["text"]) == ("ended", "the real answer")


@pytest.mark.parametrize("again", [False, True])
def test_a_task_a_turn_may_have_given_back_stays_the_replica_s_that_took_it(held, again):
    """A task whose give-back by the turn came to no answer is not ended by its attend, so the
    answer of the replica that took it since reaches its sender.

    Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy that loses every
    answer of the give-back, pulls both and gives the first back; a replica of his joins, presenting
    incarnation 1, takes the first and pulls it into a turn of its own; where `again` is true, bo's
    turn then tries to take the first again, the proxy losing every answer of that too; it answers
    the second and returns; the replica then answers the first, and ana waits on it.

    Expected behavior:
    - the give-back, and the take where it is made, raise `Unsure`;
    - after bo's turn, the first still reads `taken`;
    - ana's wait has ended, with the replica's answer.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    replica = held.client(at.removeprefix("agent/"))
    replica.register(at, incarnation=1)
    other = replica.turn(at)
    try:
        with bo.turn(at) as turn:
            turn.pull([first, second])
            proxy.lose = 1_000_000
            with pytest.raises(Unsure):
                turn.release(first)
            other.take(first)
            other.pull([first])
            if again:
                with pytest.raises(Unsure):
                    turn.take(first)
            proxy.lose = 0
            turn.answer(second, "done")
    finally:
        proxy.close()
    found = ana.read_task(seat, first)["task"]["position"]
    if found == "taken":
        other.answer(first, "the real answer")
    waited = ana.wait_task(seat, first, seconds=0)

    assert found == "taken"
    assert (waited["waited"], waited["answer"]["text"]) == ("ended", "the real answer")


def test_a_task_a_turn_gave_back_stays_the_replica_s_where_its_take_again_is_lost(held):
    """A task the turn gave back, and whose take again came to no answer, is not ended by its
    attend, so the answer of the replica that took it since reaches its sender.

    Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy that loses
    nothing yet, pulls both and gives the first back; a replica of his joins, presenting
    incarnation 1, takes the first and pulls it into a turn of its own; bo's turn then tries to
    take the first again, the proxy losing every answer of that; it answers the second and
    returns; the replica then answers the first, and ana waits on it.

    Expected behavior:
    - the take raises `Unsure`;
    - after bo's turn, the first still reads `taken`;
    - ana's wait has ended, with the replica's answer.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    replica = held.client(at.removeprefix("agent/"))
    replica.register(at, incarnation=1)
    other = replica.turn(at)
    try:
        with bo.turn(at) as turn:
            turn.pull([first, second])
            turn.release(first)
            other.take(first)
            other.pull([first])
            proxy.lose = 1_000_000
            with pytest.raises(Unsure):
                turn.take(first)
            proxy.lose = 0
            turn.answer(second, "done")
    finally:
        proxy.close()
    found = ana.read_task(seat, first)["task"]["position"]
    if found == "taken":
        other.answer(first, "the real answer")
    waited = ana.wait_task(seat, first, seconds=0)

    assert found == "taken"
    assert (waited["waited"], waited["answer"]["text"]) == ("ended", "the real answer")


class Alarm(Exception):
    """The caller's own interrupt of a call: no failure of the client's."""


def test_a_give_back_the_caller_s_alarm_cut_short_stays_the_replica_s_that_took_it(
    held, monkeypatch
):
    """A task whose give-back landed, its call ended by an exception that is not the client's
    own, is not ended by the turn's attend, so the answer of the replica that took it since
    reaches its sender.

    Scenario: ana sends bo two tasks, and he takes them; his turn pulls both and gives the first
    back, by a call that lands and that the caller's own alarm then ends, which the body catches;
    a replica of his joins, presenting incarnation 1, takes the first and pulls it into a turn of
    its own; bo's turn answers the second and returns; the replica then answers the first, and
    ana waits on it.

    Expected behavior:
    - the give-back raises the alarm;
    - after bo's turn, the first still reads `taken`;
    - ana's wait has ended, with the replica's answer.
    """
    ana, seat, at, (first, second) = sent(held)
    bo, replica = (held.client(at.removeprefix("agent/")) for _ in range(2))
    replica.register(at, incarnation=1)
    other = replica.turn(at)
    release = bo.release

    def cut_short(*args, **kwargs):
        release(*args, **kwargs)
        raise Alarm

    with bo.turn(at) as turn:
        turn.pull([first, second])
        monkeypatch.setattr(bo, "release", cut_short)
        with pytest.raises(Alarm):
            turn.release(first)
        other.take(first)
        other.pull([first])
        turn.answer(second, "done")
    found = ana.read_task(seat, first)["task"]["position"]
    if found == "taken":
        other.answer(first, "the real answer")
    waited = ana.wait_task(seat, first, seconds=0)

    assert found == "taken"
    assert (waited["waited"], waited["answer"]["text"]) == ("ended", "the real answer")


def test_a_task_whose_take_again_the_caller_s_alarm_cut_short_is_carried(held, monkeypatch):
    """A task given back whose take again landed, its call ended by an exception that is not the
    client's own, is still held once the turn has ended, and is carried to the next turn.

    Scenario: ana sends bo a task, and he takes it; his turn pulls it, gives it back and takes it
    again, by a call that lands and that the caller's own alarm then ends, which the body catches;
    the turn returns.

    Expected behavior:
    - the take raises the alarm;
    - after the turn, the task reads `taken`, and is what the turn carries.
    """
    ana, seat, at, (task, _) = sent(held)
    bo = held.client(at.removeprefix("agent/"))
    take = bo.take

    def cut_short(*args, **kwargs):
        take(*args, **kwargs)
        raise Alarm

    with bo.turn(at) as turn:
        turn.pull([task])
        turn.release(task)
        monkeypatch.setattr(bo, "take", cut_short)
        with pytest.raises(Alarm):
            turn.take(task)
    found = ana.read_task(seat, task)["task"]["position"]

    assert (found, turn.carried()) == ("taken", [task])


def test_an_answer_that_never_arrived_still_lands_after_its_turn(held):
    """A task whose answer came to no answer is not ended for attention by the turn's attend, so
    that answer, sent again, still completes it.

    Scenario: ana sends bo a task, and he takes it; his turn, through a proxy that closes the
    connection of each call carrying his answer, passed on to nothing, pulls the task, answers it
    and returns; the proxy then passes every call, and bo sends the answer again under its id.

    Expected behavior:
    - the answer raises `Unsure`, and after the turn the task still reads `taken`, and is carried;
    - sent again, the answer completes it.
    """
    ana, seat, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            proxy.refuses = ("the real answer",)
            with pytest.raises(Unsure) as lost:
                turn.answer(task, "the real answer")
        carried = turn.carried()
        found = ana.read_task(seat, task)["task"]["position"]
        proxy.refuses = ()
        if found == "taken":
            bo.again(lost.value.retry)
    finally:
        proxy.close()
    seen = ana.read_task(seat, task)["task"]

    assert (found, carried) == ("taken", [task])
    assert (seen["ending"], seen["detail"]) == ("completed", "answer")


def test_a_task_taken_again_after_a_lost_give_back_ends_with_its_turn(held):
    """A task whose give-back came to no answer is the turn's again once it takes it again, and is
    reported.

    Scenario: ana sends bo a task, and he takes it; his turn, through a proxy that loses every
    answer of the give-back, pulls the task, gives it back, takes it again and returns.

    Expected behavior:
    - after the turn, the task has completed, for attention.
    """
    ana, seat, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            proxy.lose = 1_000_000
            with pytest.raises(Unsure):
                turn.release(task)
            proxy.lose = 0
            turn.take(task)
    finally:
        proxy.close()
    seen = ana.read_task(seat, task)["task"]

    assert (seen["ending"], seen["detail"]) == ("completed", "attention")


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
