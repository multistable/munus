# SPDX-License-Identifier: Apache-2.0
"""A connection that is not made: a host with no address, or no route to it, is said at once; a
name server's "try again" is tried again until the deadline; and an address that answers no
attempt to connect is waited on for the client's timeout alone, never for what a wait holds."""

from __future__ import annotations

import errno
import socket
import time
from collections.abc import Iterator

import pytest

from munus_client import Client, Unreachable, Unsure


def failing(monkeypatch: pytest.MonkeyPatch, error: OSError) -> list[str]:
    """Makes every lookup of a name fail with `error`, and returns the names looked up."""
    looked: list[str] = []

    def lookup(host: str, *_: object, **__: object) -> list[object]:
        looked.append(host)
        raise error

    monkeypatch.setattr(socket, "getaddrinfo", lookup)
    return looked


def client(server: str = "http://munus.invalid:7117", **timing: float) -> Client:
    """A client of `server` that pauses at most 10 ms between attempts."""
    return Client(server, lambda: "dev_0123", principal="ana", pause=0.01, longest=0.01, **timing)


@pytest.mark.parametrize(
    "error",
    [
        socket.gaierror(socket.EAI_NONAME, "nodename nor servname provided, or not known"),
        OSError(errno.EHOSTUNREACH, "No route to host"),
        OSError(errno.ENETUNREACH, "Network is unreachable"),
    ],
)
def test_a_host_with_no_address_or_no_route_is_said_at_once(monkeypatch, error):
    """A host whose name has no address, or to which no route leads, is said at once, and never
    tried again.

    Scenario: every lookup fails with `error`: a name with no address, no route to the host, or
    none to its network; a client whose deadline is 5 s reads a seat, then sends an act.

    Expected behavior:
    - the read raises `Unreachable`, and the act `Unsure`, its retry handed back, each within a
      second;
    - each call made one attempt.
    """
    looked = failing(monkeypatch, error)
    made = client(deadline=5.0)
    began = time.monotonic()

    with pytest.raises(Unreachable):
        made.read("agent/ana", {"seat": "agent/ana"})
    with pytest.raises(Unsure) as unsure:
        made.act({"act": "attend", "as": {"seat": "agent/ana"}, "declared": []})

    assert time.monotonic() - began < 1.0
    assert unsure.value.retry is not None
    assert looked == ["munus.invalid", "munus.invalid"]


def test_a_name_server_s_try_again_is_tried_again_until_the_deadline(monkeypatch):
    """A name server that answers "try again" is asked again until the call's deadline.

    Scenario: every lookup fails with `EAI_AGAIN`; a client whose deadline is 300 ms reads a seat.

    Expected behavior:
    - the read raises `Unreachable` once a next pause would pass its deadline: after 250 ms at
      least;
    - the name was looked up more than once.
    """
    looked = failing(monkeypatch, socket.gaierror(socket.EAI_AGAIN, "Temporary failure in name resolution"))
    began = time.monotonic()

    with pytest.raises(Unreachable):
        client(deadline=0.3).read("agent/ana", {"seat": "agent/ana"})

    assert time.monotonic() - began >= 0.25
    assert len(looked) > 1


@pytest.fixture
def swallowing() -> Iterator[str]:
    """The URL of an address on the loopback that answers no attempt to connect: a listener that
    never accepts, its queue full of connections made to it, so that the system drops what a next
    one sends."""
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen(1)
    address = listener.getsockname()
    queued: list[socket.socket] = []
    try:
        while len(queued) < 64:
            try:
                queued.append(socket.create_connection(address, timeout=0.2))
            except TimeoutError:
                yield f"http://127.0.0.1:{address[1]}"
                return
        raise AssertionError("the listener's queue took 64 connections and was never full")
    finally:
        for one in queued:
            one.close()
        listener.close()


def test_an_address_that_answers_no_attempt_to_connect_is_waited_on_for_the_timeout_alone(swallowing):
    """An attempt to connect is waited on for the client's timeout, not for what a wait holds, and
    the call says that no connection was made, not that no answer came.

    Scenario: an address that answers no attempt to connect; a client whose timeout and deadline
    are 200 ms waits 2 s on a seat.

    Expected behavior:
    - the wait raises `Unreachable`, saying that no connection was made within 0.2 s;
    - it raises within 3 s: the call is tried again until its deadline and the seconds it holds.
    """
    began = time.monotonic()

    with pytest.raises(Unreachable) as failed:
        client(swallowing, timeout=0.2, deadline=0.2).wait_seat("agent/ana", seconds=2)

    assert "no connection within 0.2 s" in str(failed.value)
    assert time.monotonic() - began < 3.0
