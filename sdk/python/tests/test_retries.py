# SPDX-License-Identifier: Apache-2.0
"""An act's id kept across its attempts: an act whose answer is lost is sent again, the same bytes
under the same id, and lands once; an act whose every answer is lost hands back its retry, which
sent again lands once; and a retry kept as JSON is the retry it was."""

from __future__ import annotations

import json

import pytest
from proxy import Proxy

from munus_client import Client, Retry, Unsure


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
