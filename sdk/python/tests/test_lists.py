# SPDX-License-Identifier: Apache-2.0
"""The lists of a read and of a wait, against a live server in development: the client asks for no
page of them, so its caller is given each one whole, however long."""

from __future__ import annotations

#: The lines that let one agent send another more tasks than a page of a list holds.
RAISED = ["limit", [["burst", "1000/1m"], ["rate", "1000/1h"], ["limit for a pair", "1000/24h"], ["unattended", "1000"]]]


def test_a_read_and_a_wait_of_a_seat_give_every_task_of_a_long_list(server, seats):
    """A read of a seat, a read of its head and a wait on it give each list whole.

    Scenario: the owner raises the limits on what one agent sends another; ana sends bo 101 tasks,
    one more than the most a page holds; bo reads his seat and its head, and waits on his seat for
    no seconds.

    Expected behavior:
    - the seat's `waiting`, the head's items and the wait's `waiting` each hold the 101, in the
      order their sends opened them, the wait's in the order of their ids;
    - none carries `more`.
    """
    ana, from_, to = seats
    server.client("owner").act({"act": "rule", "as": "owner", "declared": [RAISED]})
    sender, bo = server.client(ana), server.client(to.removeprefix("agent/"))
    sent = [sender.send(from_, to, f"task {n}")["opened"][0]["fact"] for n in range(101)]

    seat = bo.read(to, {"seat": to})["seat"]
    head = bo.read(to, {"head": to})["head"]
    waited = bo.wait_seat(to, seconds=0)

    assert seat["waiting"] == sent
    assert [item["fact"] for item in head["items"] if item["word"] == "task"] == sent
    assert waited["seen"][0]["seat"]["waiting"] == sorted(sent)
    assert [answer for answer in (seat, head, waited, waited["seen"][0]["seat"]) if "more" in answer] == []
