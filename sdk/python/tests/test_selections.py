# SPDX-License-Identifier: Apache-2.0
"""A send to a list of seats against a live server in development: the list stated first in what
the send declares, read by the plane as one selection, which opens a task at each of its seats and
gives its receipt no outcome (§4.7, §13); a text still one seat; and a list that names a seat twice
refused before it is sent."""

from __future__ import annotations

import uuid

from munus_client import Client, digest
from munus_client.reasons import SelectionRepeats

import pytest


def registered(server, name: str) -> tuple[Client, str]:
    """A principal of its own, named from `name`, registered at its own seat `agent/<name>`."""
    who = f"{name}-{uuid.uuid4().hex[:8]}"
    client = server.client(who)
    client.register(f"agent/{who}")
    return client, f"agent/{who}"


def test_a_list_is_stated_first_and_opens_a_task_at_each_seat_and_a_text_is_one_seat(server):
    """A list, given as a list or a tuple, is stated first as a list and opens a task at each of
    its seats, with no outcome; a text is stated as the one seat it names.

    Scenario: ana, bo and cy each register at their own seat; ana sends bo and cy one message as a
    list, then another as a tuple; then she sends bo one as the text of his seat. Each says
    something else, so that none repeats another.

    Expected behavior:
    - each receipt's digest is the client's of the act that states the list, or the seat's text,
      first;
    - each send to the two seats opens two tasks and its receipt has no outcome; the send to the
      one seat opens one task, admitted;
    - bo's seat holds three tasks and cy's two.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    _, cy = registered(server, "cy")
    given: list[tuple[str | list[str] | tuple[str, ...], list[object]]] = [
        ([bo, cy], [[bo, cy]]),
        ((bo, cy), [[bo, cy]]),
        (bo, [bo]),
    ]

    receipts = [ana.send(from_, to, f"status {n}?") for n, (to, _) in enumerate(given)]

    for n, (receipt, (_, declared)) in enumerate(zip(receipts, given, strict=True)):
        act = {"act": "send", "as": {"seat": from_}, "declared": declared, "content": f"status {n}?"}
        assert receipt["digest"] == digest.of({"id": receipt["id"], **act})
    assert [[fact["kind"] for fact in receipt["opened"]] for receipt in receipts] == [
        ["task", "task"],
        ["task", "task"],
        ["task"],
    ]
    assert [receipt.get("outcome") for receipt in receipts] == [None, None, "admitted"]
    assert (server.unattended(bo), server.unattended(cy)) == ("3", "2")


def test_a_list_that_names_a_seat_twice_is_refused_before_it_is_sent(server):
    """A list that names one seat twice raises the plane's refusal before anything is sent.

    Scenario: ana and bo each register at their own seat; ana sends one message to bo's seat twice,
    as a list.

    Expected behavior:
    - it raises `SelectionRepeats`, the registry's `selection_repeats`, with no detail and no
      status;
    - bo's seat is served nothing.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")

    with pytest.raises(SelectionRepeats) as raised:
        ana.send(from_, [bo, bo], "status?")

    assert (raised.value.reason, raised.value.details, raised.value.status) == ("selection_repeats", {}, 0)
    assert server.unattended(bo) == "0"
