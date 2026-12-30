# SPDX-License-Identifier: Apache-2.0
"""The parent a send names, one of the tasks its turn fetched (§10), against a server whose clock
is held: by `Client.send`, beside the turn it names, and refused as the plane refuses it; and by a
turn's own `send`, which names the turn by itself once a pull of it has been answered, and says
`turn: none` until then."""

from __future__ import annotations

import json
from typing import Any

import pytest
from turns import sent, through

from munus_client import Unreachable
from munus_client.reasons import NotFetched, ParentUnnamed, ParentWithoutTurn
from munus_client.turn import Turn


def stated(bodies: list[bytes]) -> list[Any]:
    """What each `send` among the bodies a proxy passed states, in order."""
    shapes = [json.loads(body) for body in bodies]
    return [shape["declared"] for shape in shapes if shape.get("act") == "send"]


def test_a_send_names_as_its_parent_a_task_its_turn_fetched(held):
    """A send names the task it is for among those its turn fetched, to one seat or to a list, and
    the plane refuses one that names none, one the turn did not fetch, or one with no turn.

    Scenario: bo holds three tasks of ana's, and his turn `u` fetched the first two. He sends to a
    seat he has sent nothing, and to a list of it and another, each in `u` with the second task as
    its parent; then to the seat three times more: in `u` with no parent, in `u` with the third
    task, and with the first task and no turn.

    Expected behavior:
    - the send to the seat opens one task, and the one to the list one message;
    - the next three raise `ParentUnnamed`, `NotFetched` and `ParentWithoutTurn`.
    """
    _, _, at, tasks = sent(held, taken=3, texts=("first", "second", "third"))
    bo = held.client(at.removeprefix("agent/"))
    bo.pull(at, "u", tasks[:2])
    cy, dee = f"{at}-cy", f"{at}-dee"

    one = bo.send(at, cy, "one", turn="u", parent=tasks[1])
    both = bo.send(at, [cy, dee], "both", turn="u", parent=tasks[1])
    with pytest.raises(ParentUnnamed):
        bo.send(at, cy, "unnamed", turn="u")
    with pytest.raises(NotFetched):
        bo.send(at, cy, "unfetched", turn="u", parent=tasks[2])
    with pytest.raises(ParentWithoutTurn):
        bo.send(at, cy, "turnless", parent=tasks[0])

    kinds = [[fact["kind"] for fact in receipt["opened"]] for receipt in (one, both)]
    assert kinds == [["task"], ["message"]]


def test_a_turn_s_send_names_the_turn_by_itself_and_the_parent_it_is_given(held):
    """A turn's own `send` names the turn by itself, and takes what `Client.send` takes, the parent
    among it.

    Scenario: bo's turn, through a proxy that loses nothing, pulls both of his tasks; in it he
    sends to a seat he has sent nothing: with no parent, then with the second task as its parent;
    and then to ana about the first task, which she sent him, held to joining it.

    Expected behavior:
    - the first raises `ParentUnnamed`, the second opens a task, and the third one message;
    - each states the turn's name as its turn, and the second the parent, as a task by its id.
    """
    _, seat, at, (task, other) = sent(held)
    cy = f"{at}-cy"
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task, other])
            with pytest.raises(ParentUnnamed):
                turn.send(cy, "unnamed")
            named = turn.send(cy, "named", parent=other)
            joined = turn.send(seat, "which one?", about=task, joins=True)
    finally:
        proxy.close()

    kinds = [[fact["kind"] for fact in receipt["opened"]] for receipt in (named, joined)]
    assert kinds == [["task"], ["message"]]
    assert stated(proxy.bodies) == [
        [cy, ["turn", turn.name]],
        [cy, ["parent", ["task", other]], ["turn", turn.name]],
        [seat, ["about", ["task", task]], ["joins", True], ["turn", turn.name]],
    ]


def test_a_turn_sends_under_no_turn_until_a_pull_of_it_is_answered(held):
    """A turn that no answered pull has opened cannot be named, so its `send` says `turn: none`.

    Scenario: bo's turn sends to a seat before any pull; pulls the first task through a proxy that
    loses every answer, so the pull raises `Unreachable`; sends again once the proxy passes
    answers; pulls the task again, which is answered; and sends once more.

    Expected behavior:
    - the first two sends state `none` as their turn, and the third the turn's name;
    - each opens a task.
    """
    _, _, at, (task, _) = sent(held)
    cy = f"{at}-cy"
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            receipts = [turn.send(cy, "before")]
            proxy.lose = 1_000_000
            with pytest.raises(Unreachable):
                turn.pull([task])
            proxy.lose = 0
            receipts.append(turn.send(cy, "unanswered"))
            turn.pull([task])
            receipts.append(turn.send(cy, "opened"))
    finally:
        proxy.close()

    turns = ["none", "none", turn.name]
    assert stated(proxy.bodies) == [[cy, ["turn", named]] for named in turns]
    kinds = [[fact["kind"] for fact in receipt["opened"]] for receipt in receipts]
    assert kinds == [["task"]] * 3


class Kept:
    """A client that keeps what its `send` is given, and sends nothing."""

    def send(self, *given: Any, **named: Any) -> None:
        self.given, self.named = given, named


def test_a_turn_s_send_hands_on_each_argument_it_takes():
    """A turn's `send` hands `Client.send` each argument it takes, as it was given.

    Scenario: a turn that has pulled nothing sends to a seat with every argument its `send` takes,
    through a client that keeps what it is given.

    Expected behavior:
    - the client is given the turn's seat, the address and the content, each argument as it was
      given, and `none` as its turn.
    """
    client: Any = Kept()
    named: dict[str, Any] = {
        "about": "task-1",
        "reply_by": 1,
        "joins": True,
        "thread": "message-1",
        "context": "trip",
        "deadline": 2,
        "parent": "task-2",
        "wake": True,
        "plan": True,
        "expires": 3,
        "id": "a1",
    }

    Turn(client, "agent/bo").send("agent/cy", "status?", **named)

    assert client.given == ("agent/bo", "agent/cy", "status?")
    assert client.named == {**named, "turn": "none"}
