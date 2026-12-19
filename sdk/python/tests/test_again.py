# SPDX-License-Identifier: Apache-2.0
"""A retry sent again is an act that may have landed: an earlier call of it, by this client or
another, may have been recorded. So an answer that says nothing of its id leaves it unsure, never
refused as not recorded: a second 401, as of a token that has lapsed; a refusal of 429, a 409
that is not the wire's, as a proxy's, or one for a reason the client does not know; and a token too
long to send. The plane's own refusal, 409, is
its decision on the act's id, which it reads first: it is raised as itself, whether the act is sent
again or an attempt of it was lost. A take that `again` settles keeps the hold it began."""

from __future__ import annotations

import json

import pytest
from proxy import Proxy

from munus_client import LONGEST_TOKEN, Client, Retry, Unsure
from munus_client.reasons import Superseded


def lost(server, ana: str, seats: tuple[str, str, str], proxy: Proxy) -> Retry:
    """The retry of ana's send to bo through `proxy`, which loses every answer until the client's
    deadline though the server took the act; the proxy then passes answers again."""
    _, from_, to = seats
    client = Client(proxy.url, lambda: server.token, principal=ana, deadline=0.5, pause=0.01, longest=0.1)
    with pytest.raises(Unsure) as unsure:
        client.send(from_, to, "status?")
    proxy.lose = 0
    return unsure.value.retry


def answered(line: str, problem: dict[str, object]) -> bytes:
    """A whole answer whose status line is `line`, with `problem` as its body, of the type of RFC
    9457's problem."""
    body = json.dumps(problem).encode()
    head = (
        f"HTTP/1.1 {line}\r\ncontent-type: application/problem+json\r\n"
        f"content-length: {len(body)}\r\nconnection: close\r\n\r\n"
    )
    return head.encode() + body


def limited() -> bytes:
    """A whole answer of 429 with a problem whose code is `refused`, as a limit in front of the
    server may give."""
    return answered("429 Too Many Requests", {"status": 429, "code": "refused", "reason": "rate"})


def conflict() -> bytes:
    """A whole answer of 409 with RFC 9457's bare problem, which is not the wire's refusal, as
    something in front of the server may give."""
    return answered("409 Conflict", {"type": "about:blank", "title": "Conflict", "status": 409})


def unknown() -> bytes:
    """A whole answer of 409 with the wire's refusal, each of its fields given, whose reason this
    client's registry does not know, as a newer server's may be."""
    problem = {
        "type": "https://example.org/reasons/unheard",
        "status": 409,
        "title": "A reason this client does not know.",
        "code": "refused",
        "reason": "unheard",
        "details": {},
        "fix": "Read the server's reasons.",
    }
    return answered("409 Conflict", problem)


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
    again through the same proxy, which now passes no call on and answers every call 429, `rate`,
    of the code `refused`.

    Expected behavior:
    - `again` raises `Unsure` with the same retry, naming `rate`;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        proxy.held, proxy.instead = 1_000, limited()
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: server.token, principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry and "`rate`" in raised.value.why
    assert server.unattended(to) == "1"


def test_a_retry_refused_409_by_a_proxy_is_unsure(server, seats):
    """A retry answered 409 with a problem that is not the wire's refusal, which something in front
    of the server gave having read no id, is unsure, not refused.

    Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
    again through the same proxy, which now passes no call on and answers every call 409 with RFC
    9457's bare problem, `about:blank`, `Conflict`, which names no reason.

    Expected behavior:
    - `again` raises `Unsure` with the same retry;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        proxy.held, proxy.instead = 1_000, conflict()
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: server.token, principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry
    assert server.unattended(to) == "1"


def test_a_retry_refused_409_for_a_reason_the_client_does_not_know_is_unsure(server, seats):
    """A retry answered 409 with the wire's refusal for a reason this client's registry does not
    know is unsure, not refused: the client cannot tell it from a body something in front of the
    server wrote.

    Scenario: ana's send to bo lands, every answer lost, and hands back its retry; she sends it
    again through the same proxy, which now passes no call on and answers every call 409 with a
    problem that gives each of the wire's fields, of the reason `unheard`, which the registry does
    not name.

    Expected behavior:
    - `again` raises `Unsure` with the same retry;
    - one task waits at bo's seat.
    """
    ana, _, to = seats
    proxy = Proxy(server.api, lose=1_000)
    try:
        retry = lost(server, ana, seats, proxy)
        proxy.held, proxy.instead = 1_000, unknown()
        with pytest.raises(Unsure) as raised:
            Client(proxy.url, lambda: server.token, principal=ana).again(retry)
    finally:
        proxy.close()

    assert raised.value.retry == retry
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


def replaced(server, seats: tuple[str, str, str], proxy: Proxy) -> Client:
    """Bo's client through `proxy`, short of deadline, registered at his seat, and then replaced
    there by a start anew of another client of his."""
    _, _, at = seats
    bo = at.removeprefix("agent/")
    client = Client(proxy.url, lambda: server.token, principal=bo, deadline=1.0, pause=0.01, longest=0.1)
    client.register(at)
    server.client(bo).register(at)
    return client


def test_a_retry_refused_superseded_raises_superseded(server, seats):
    """A retry the plane refuses `superseded` raises `Superseded`, its decision on the act's id,
    though an earlier call of it may have landed.

    Scenario: bo's client registers at his seat through a proxy, and another client of his starts
    anew there; the proxy then passes no call on and answers none, and bo sends ana a task, which
    hands back its retry; with the proxy passing calls again, he sends the retry again.

    Expected behavior:
    - the send raises `Unsure`, and `again` raises `Superseded`;
    - nothing waits at ana's seat.
    """
    _, to, at = seats
    proxy = Proxy(server.api, lose=0)
    try:
        bo = replaced(server, seats, proxy)
        proxy.held = 1_000
        with pytest.raises(Unsure) as unsure:
            bo.send(at, to, "status?")
        proxy.held = 0
        with pytest.raises(Superseded):
            bo.again(unsure.value.retry)
    finally:
        proxy.close()

    assert server.unattended(to) == "0"


def test_an_act_whose_first_attempt_was_lost_raises_the_plane_s_refusal(server, seats):
    """An act whose first attempt was lost, which may have landed, and whose next the plane
    refuses, raises that refusal, not `Unsure`.

    Scenario: bo's client registers at his seat through a proxy, and another client of his starts
    anew there; the proxy passes the next call on to nothing and answers none, and bo sends ana a
    task, its second attempt passed on.

    Expected behavior:
    - the send raises `Superseded`, after two attempts of the same bytes;
    - nothing waits at ana's seat.
    """
    _, to, at = seats
    proxy = Proxy(server.api, lose=0)
    try:
        bo = replaced(server, seats, proxy)
        passed = len(proxy.bodies)
        proxy.held = 1
        with pytest.raises(Superseded):
            bo.send(at, to, "status?")
    finally:
        proxy.close()

    first, second = proxy.bodies[passed:]
    assert first == second
    assert server.unattended(to) == "0"


def test_a_take_settled_by_again_keeps_the_hold_it_began(server, seats):
    """A take of a seat whose answer was lost, which `again` settles, keeps the hold it began: the
    client's later acts as the seat are made under it, so that a newer start fences them.

    Scenario: bo's client registers at his seat through a proxy that loses every answer until the
    client's deadline, though the server took the take, which hands back its retry; with the proxy
    passing answers again, he sends the retry again. Another client of his then starts anew at his
    seat, and bo's first client sends ana a task.

    Expected behavior:
    - `again` answers the take's receipt, which opened its hold;
    - the send raises `Superseded`;
    - nothing waits at ana's seat.
    """
    _, to, at = seats
    bo = at.removeprefix("agent/")
    proxy = Proxy(server.api, lose=1_000)
    try:
        client = Client(proxy.url, lambda: server.token, principal=bo, deadline=0.5, pause=0.01, longest=0.1)
        with pytest.raises(Unsure) as unsure:
            client.register(at)
        proxy.lose = 0
        receipt = client.again(unsure.value.retry)
        server.client(bo).register(at)
        with pytest.raises(Superseded):
            client.send(at, to, "status?")
    finally:
        proxy.close()

    assert receipt["id"] == unsure.value.retry.id and len(receipt["opened"]) == 1
    assert server.unattended(to) == "0"
