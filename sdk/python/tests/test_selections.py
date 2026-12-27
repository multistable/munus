# SPDX-License-Identifier: Apache-2.0
"""A send to a list of seats against a live server in development: the list stated first in what
the send declares, read by the plane as one selection, which opens a task at each of its seats and
whose receipt names their message, the root of the copies, with no outcome (§4.7, §13); a text still one seat; each
seat nobody holds, named in the receipt; a list of no seat, or that names a
seat twice, refused before it is sent; and a list about a task refused by the plane."""

from __future__ import annotations

import uuid

from munus_client import Client, digest
from munus_client.reasons import AboutOnASelection, EmptySelection, SelectionRepeats

import pytest


def registered(server, name: str) -> tuple[Client, str]:
    """A principal of its own, named from `name`, registered at its own seat `agent/<name>`."""
    who = f"{name}-{uuid.uuid4().hex[:8]}"
    client = server.client(who)
    client.register(f"agent/{who}")
    return client, f"agent/{who}"


def test_a_list_is_stated_first_and_opens_a_task_at_each_seat_and_a_text_is_one_seat(server):
    """A list, given as a list or a tuple, is stated first as a list and opens a task at each of
    its seats, its receipt naming their message with no outcome; a text is stated as the one seat
    it names.

    Scenario: ana, bo and cy each register at their own seat; ana sends bo and cy one message as a
    list, then another as a tuple; then she sends bo one as the text of his seat. Each says
    something else, so that none repeats another.

    Expected behavior:
    - each receipt's digest is the client's of the act that states the list, or the seat's text,
      first;
    - each send to the two seats is answered with one message, the root of its two copies, and no
      outcome; the send to the one seat opens one task, admitted;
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
        ["message"],
        ["message"],
        ["task"],
    ]
    assert [receipt.get("outcome") for receipt in receipts] == [None, None, "admitted"]
    assert (server.unattended(bo), server.unattended(cy)) == ("3", "2")


def test_a_send_s_receipt_names_each_seat_nobody_holds_as_it_stands_when_it_is_answered(server):
    """A receipt names in `unheld` each seat of the send that nobody holds, and says nothing of one
    that somebody holds; the same send made again names them as they stand then.

    Scenario: ana and bo each register at their own seat; ana sends one message to a list of a seat
    nobody holds, bo's and another nobody holds; then the same send again under its id, once the
    first of them is registered at; then she sends bo one.

    Expected behavior:
    - the first receipt's `unheld` is the two seats nobody holds, in the list's order;
    - the second's is the other alone;
    - the last has none.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    cy, dee = f"cy-{uuid.uuid4().hex[:8]}", f"agent/dee-{uuid.uuid4().hex[:8]}"
    to = [f"agent/{cy}", bo, dee]

    first = ana.send(from_, to, "status?")
    server.client(cy).register(f"agent/{cy}")
    again = ana.send(from_, to, "status?", id=first["id"])
    held = ana.send(from_, bo, "and you?")

    assert first.get("unheld") == [f"agent/{cy}", dee]
    assert (again["opened"], again.get("unheld")) == (first["opened"], [dee])
    assert "unheld" not in held


def test_a_list_of_no_seat_or_that_names_a_seat_twice_is_refused_before_it_is_sent(server):
    """A list that names no seat, and one that names a seat twice, each raise the plane's refusal
    before anything is sent.

    Scenario: ana, bo and cy each register at their own seat; ana sends one message to an empty
    list, then another to bo's seat twice, then one to the list of bo, cy, cy and bo.

    Expected behavior:
    - the first raises `EmptySelection`, the registry's `empty_selection`, with no detail, and the
      others `SelectionRepeats`, its `selection_repeats`, whose `address` is the seat whose second
      mention comes first, bo's then cy's; none has a status;
    - bo's seat and cy's are served nothing.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    _, cy = registered(server, "cy")

    with pytest.raises(EmptySelection) as empty:
        ana.send(from_, [], "status?")
    with pytest.raises(SelectionRepeats) as twice:
        ana.send(from_, [bo, bo], "status?")
    with pytest.raises(SelectionRepeats) as later:
        ana.send(from_, [bo, cy, cy, bo], "status?")

    raised = [(error.value.reason, error.value.details, error.value.status) for error in (empty, twice, later)]
    assert raised == [
        ("empty_selection", {}, 0),
        ("selection_repeats", {"address": bo}, 0),
        ("selection_repeats", {"address": cy}, 0),
    ]
    assert (server.unattended(bo), server.unattended(cy)) == ("0", "0")


def test_a_list_about_a_task_is_refused_by_the_plane(server):
    """A list beside the task it is about is sent, and the plane refuses it.

    Scenario: ana, bo and cy each register at their own seat; ana sends one message to bo and cy,
    as a list, about the task `task-9`.

    Expected behavior:
    - it raises `AboutOnASelection`, the registry's `about_on_a_selection`, with the status 409 of
      an act the plane refused;
    - neither seat is served anything.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    _, cy = registered(server, "cy")

    with pytest.raises(AboutOnASelection) as raised:
        ana.send(from_, [bo, cy], "status?", about="task-9")

    assert (raised.value.reason, raised.value.status) == ("about_on_a_selection", 409)
    assert (server.unattended(bo), server.unattended(cy)) == ("0", "0")
