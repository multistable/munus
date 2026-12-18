# SPDX-License-Identifier: Apache-2.0
"""A retry sent again is an act that may have landed: an earlier call of it, by this client or
another, may have been recorded. So an answer that says nothing of its id leaves it unsure, never
refused as not recorded: a second 401, as of a token that has lapsed; a refusal of 429; and a token
too long to send."""

from __future__ import annotations

import json

import pytest
from proxy import Proxy

from munus_client import LONGEST_TOKEN, Client, Retry, Unsure


def lost(server, ana: str, seats: tuple[str, str, str], proxy: Proxy) -> Retry:
    """The retry of ana's send to bo through `proxy`, which loses every answer until the client's
    deadline though the server took the act; the proxy then passes answers again."""
    _, from_, to = seats
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=0.5, pause=0.01, longest=0.1)
    with pytest.raises(Unsure) as unsure:
        client.send(from_, to, "status?")
    proxy.lose = 0
    return unsure.value.retry


def limited() -> bytes:
    """A whole answer of 429 with a problem whose code is `refused`, as a limit in front of the
    server may give."""
    body = json.dumps({"status": 429, "code": "refused", "reason": "rate"}).encode()
    head = (
        "HTTP/1.1 429 Too Many Requests\r\ncontent-type: application/problem+json\r\n"
        f"content-length: {len(body)}\r\nconnection: close\r\n\r\n"
    )
    return head.encode() + body


def test_a_retry_answered_401_twice_is_unsure(server, seats):
    """A retry whose token the server does not take, read twice, is unsure, not unauthenticated.

    Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
    again with an issuer that mints only tokens the server never issued.

    Expected behavior:
    - `again` raises `Unsure` with the same retry, after two attempts;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        passed = len(proxy.bodies)
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: "dev_" + "0" * 32, principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry
    assert len(proxy.bodies) == passed + 2
    assert server.unattended(to) == "1"


def test_a_retry_refused_429_is_unsure(server, seats):
    """A retry answered 429, a refusal that says nothing of its id, is unsure, not refused.

    Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
    again through the same proxy, which now answers every call 429, `rate`, of the code `refused`.

    Expected behavior:
    - `again` raises `Unsure` with the same retry, naming `rate`;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        proxy.lose, proxy.instead = 1_000, limited()
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: server.token, principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry and "`rate`" in raised.value.why
    assert server.unattended(to) == "1"


def test_a_retry_whose_token_is_too_long_to_send_is_unsure(server, seats):
    """A retry whose token is past `LONGEST_TOKEN` bytes is unsure, not refused as unsent: nothing
    of this call is sent, but an earlier one may have landed.

    Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
    again with an issuer that mints a token a byte past `LONGEST_TOKEN`.

    Expected behavior:
    - `again` raises `Unsure` with the same retry, naming the bound and nothing of the token;
    - the proxy passed no call of it;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        passed = len(proxy.bodies)
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: "q" * (LONGEST_TOKEN + 1), principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry and str(LONGEST_TOKEN) in raised.value.why
    assert "qq" not in str(raised.value)
    assert len(proxy.bodies) == passed
    assert server.unattended(to) == "1"
