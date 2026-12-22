# SPDX-License-Identifier: Apache-2.0
"""An act's id kept across its attempts: an act whose answer is lost is sent again, the same bytes
under the same id, and lands once; an act whose every answer is lost hands back its retry, which
sent again lands once; and a retry kept as JSON is the retry it was. A call answered `busy` is
tried again no sooner than its `Retry-After` asks, and fails at once where that is past its
deadline."""

from __future__ import annotations

import json
import time

import pytest
from proxy import Proxy

from munus_client import Client, Retry, Unreachable, Unsure


def test_an_act_whose_answer_is_lost_is_sent_again_under_its_id_and_lands_once(server, seats):
    """An act whose first answer is lost is sent again, the same bytes under the same id, and lands
    once.

    Scenario: ana sends bo a task through a proxy that loses the first answer, after the server
    took the act; the client sends it again, and its answer comes.

    Expected behavior:
    - the call answers the act's receipt, opening one task;
    - the proxy passed two calls, of the same bytes, naming the receipt's id;
    - one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1)
    try:
        receipt = Client(proxy.url, lambda: server.token, principal=ana).send(
            from_, to, "status?"
        )
    finally:
        proxy.close()

    first, second = proxy.bodies
    assert first == second
    assert json.loads(first)["id"] == receipt["id"]
    assert len(receipt["opened"]) == 1
    assert server.unattended(to) == "1"


def test_an_act_whose_every_answer_is_lost_hands_back_its_retry_which_lands_once(server, seats):
    """An act whose every answer is lost by the client's deadline hands back its retry, which sent
    again lands once.

    Scenario: ana sends bo a task through a proxy that loses every answer, the client's deadline a
    second; then the proxy passes answers again, and the retry is sent again through it.

    Expected behavior:
    - the call raises `Unsure`, whose retry holds the bytes the proxy passed, every attempt the
      same;
    - the retry sent again answers the receipt of its id;
    - one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1_000)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=1.0, pause=0.01, longest=0.1)
    try:
        with pytest.raises(Unsure) as unsure:
            client.send(from_, to, "status?")
        proxy.lose = 0
        retry = unsure.value.retry
        receipt = client.again(retry)
    finally:
        proxy.close()

    assert len(set(proxy.bodies)) == 1 and proxy.bodies[0] == retry.body
    assert receipt["id"] == retry.id
    assert server.unattended(to) == "1"


def test_a_retry_kept_as_json_is_the_retry_it_was():
    """A retry written as JSON reads back as the retry it was, its bytes whole.

    Scenario: a retry of an act with content, written by `to_json`, read by `from_json`.

    Expected behavior:
    - the retry read back equals the retry written.
    """
    retry = Retry("http://127.0.0.1:1", "dev", "ana", "a1", "sha256:" + "0" * 64, b'{"id":"a1"}')

    assert Retry.from_json(retry.to_json()) == retry


def busy(seconds: int | str) -> bytes:
    """A whole answer `busy`, 503, of the code `transient`, that asks for a pause of `seconds`,
    its head written as Latin-1, as `http.client` reads it."""
    body = json.dumps({"status": 503, "code": "transient", "reason": "busy"}).encode()
    head = (
        "HTTP/1.1 503 Service Unavailable\r\ncontent-type: application/problem+json\r\n"
        f"retry-after: {seconds}\r\ncontent-length: {len(body)}\r\nconnection: close\r\n\r\n"
    )
    return head.encode("latin-1") + body


def test_a_busy_answer_is_tried_again_no_sooner_than_its_retry_after_asks(server, seats):
    """A call answered `busy` with `Retry-After: 1` is tried again no sooner than a second later,
    though the client's own pause is a hundredth of a second, at most a tenth.

    Scenario: ana reads her seat through a proxy that answers the first call `busy`, asking for a
    pause of a second, and passes the next to the server; the client's pause starts at 0.01 s and
    grows to 0.1 s at most, its deadline five seconds.

    Expected behavior:
    - the read is answered her seat;
    - the proxy heard two calls, the second at least a second after the first.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1)
    proxy.instead = busy(1)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=5.0, pause=0.01, longest=0.1)
    try:
        seen = client.read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert "seat" in seen, seen
    assert len(proxy.times) == 2
    assert proxy.times[1] - proxy.times[0] >= 1.0, proxy.times


def test_a_retry_after_of_a_digit_that_is_not_ascii_asks_no_pause_and_the_act_comes_to_its_receipt(server, seats):
    """A `Retry-After` that is not whole seconds written in ASCII digits asks for no pause, as one
    written as a date does, and never raises: an act answered so is tried again and comes to its
    receipt.

    Scenario: ana registers again at her seat through a proxy that passes the act on and answers
    it `busy`, its `Retry-After` a superscript two, a digit to Python that is no number to it.

    Expected behavior:
    - the act comes to its receipt, the one the first attempt landed;
    - the proxy heard the act twice.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1)
    proxy.instead = busy("\xb2")
    client = Client(proxy.url, lambda: server.token, principal=ana, pause=0.01, longest=0.01)
    try:
        receipt = client.register(from_)
    finally:
        proxy.close()

    assert isinstance(receipt["id"], str), receipt
    assert len(proxy.bodies) == 2 and proxy.bodies[0] == proxy.bodies[1]


def test_a_pause_asked_past_the_deadline_is_not_waited(server, seats):
    """A call answered `busy` with a pause past its deadline fails at once, and is not tried again.

    Scenario: ana reads her seat through a proxy that answers every call `busy`, asking for a
    pause of a minute; the client's deadline is a second.

    Expected behavior:
    - the read raises `Unreachable`, well within the second;
    - the proxy heard one call.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1_000)
    proxy.instead = busy(60)
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=1.0, pause=0.01, longest=0.1)
    began = time.monotonic()
    try:
        with pytest.raises(Unreachable):
            client.read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert time.monotonic() - began < 0.5
    assert len(proxy.times) == 1
