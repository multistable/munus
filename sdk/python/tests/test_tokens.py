# SPDX-License-Identifier: Apache-2.0
"""The bearer token read from the caller's callable at every attempt: an act sent again after a
lost answer carries the token read for that attempt, and a call answered 401 reads the token again
and is sent once more, a second 401 raising `Unauthenticated`."""

from __future__ import annotations

from collections.abc import Callable

import pytest
from proxy import Proxy

from munus_client import Client, Unauthenticated


def issuer(tokens: list[str]) -> Callable[[], str]:
    """A caller's issuer that mints `tokens` in turn, the last again once they run out, and keeps
    in `tokens` those not yet minted."""

    def mint() -> str:
        return tokens.pop(0) if len(tokens) > 1 else tokens[0]

    return mint


def unissued() -> str:
    """A token of the development form that the server never issued."""
    return "dev_" + "0" * 32


def test_an_act_sent_again_after_a_lost_answer_carries_the_token_read_for_that_attempt(server, seats):
    """Each attempt reads the token again, so an act sent again carries the token minted for it.

    Scenario: ana's issuer mints `minted-1`, then `minted-2`; she sends bo a task through a proxy
    that loses the first answer, and that passes each call on with the server's own token.

    Expected behavior:
    - the proxy took the first attempt with `minted-1` and the second with `minted-2`;
    - the act lands once: one task waits at bo's seat.
    """
    ana, from_, to = seats
    proxy = Proxy(server.api, lose=1, token=server.token)
    try:
        Client(proxy.url, issuer(["minted-1", "minted-2"]), principal=ana).send(from_, to, "status?")
    finally:
        proxy.close()

    assert proxy.tokens == ["minted-1", "minted-2"]
    assert server.unattended(to) == "1"


def test_a_call_answered_401_reads_the_token_again_and_is_sent_once_more(server, seats):
    """A token that lapsed between its minting and its arrival is minted again, once.

    Scenario: ana's issuer mints a token the server never issued, then the server's own; she sends
    bo a task, then reads her seat, each with a fresh issuer.

    Expected behavior:
    - the act lands once: one task waits at bo's seat, and the issuer minted both tokens;
    - the read answers her seat, and the issuer minted both tokens.
    """
    ana, from_, to = seats
    sent = [unissued(), server.token]
    read = [unissued(), server.token]

    Client(server.api, issuer(sent), principal=ana).send(from_, to, "status?")
    seen = Client(server.api, issuer(read), principal=ana).read(from_, {"seat": from_})

    assert server.unattended(to) == "1" and sent == [server.token]
    assert "seat" in seen and read == [server.token]


def test_a_second_401_raises_unauthenticated_after_two_attempts(server, seats):
    """A call answered 401 twice raises `Unauthenticated`, having read the token twice and no more.

    Scenario: ana's issuer mints only tokens the server never issued; she sends bo a task, then
    reads her seat.

    Expected behavior:
    - each raises `Unauthenticated`;
    - the issuer was read twice for each, once for its first attempt and once for the one after
      the first 401;
    - no task waits at bo's seat.
    """
    ana, from_, to = seats
    minted: list[str] = []

    def mint() -> str:
        minted.append(unissued())
        return minted[-1]

    client = Client(server.api, mint, principal=ana)

    with pytest.raises(Unauthenticated):
        client.send(from_, to, "status?")
    after_send = len(minted)
    with pytest.raises(Unauthenticated):
        client.read(from_, {"seat": from_})

    assert (after_send, len(minted)) == (2, 4)
    assert server.unattended(to) == "0"
