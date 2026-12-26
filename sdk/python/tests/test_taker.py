# SPDX-License-Identifier: Apache-2.0
"""The suite's own listeners: the thread that takes a listener's connections ends with it, so that it
takes none of the next listener's."""

from __future__ import annotations

import socket
import threading
from collections.abc import Callable

import pytest
from proxy import Proxy
from relay import Relay
from taker import Taker

#: An address where nothing listens.
NOWHERE = "http://127.0.0.1:9"


@pytest.mark.parametrize(
    "opened",
    [lambda: Taker(socket.socket.close), lambda: Proxy(NOWHERE, lose=0).taker, lambda: Relay(NOWHERE, None).taker],
    ids=["taker", "proxy", "relay"],
)
def test_a_closed_listener_leaves_no_thread_to_take_the_next_ones_connection(opened: Callable[[], Taker]) -> None:
    """A close ends the thread that takes the connections, and only then frees the listener's number.

    Scenario: a listener of each kind, closed while its thread waits for a connection, and closed
    again; another opened at once, and a connection made to it.

    Expected behavior:
    - once the first close returns, its thread has ended;
    - the next listener takes the connection made to it.
    """
    taker = opened()
    taker.close()
    alive = taker.thread.is_alive()
    taker.close()

    with socket.create_server(("127.0.0.1", 0)) as following:
        following.settimeout(5)
        with socket.create_connection(following.getsockname()) as made:
            taken, came = following.accept()
            with taken:
                assert came == made.getsockname()

    assert not alive


def test_a_close_hands_on_each_connection_made_before_it() -> None:
    """A connection made before the close is handed on, however late the thread comes to it.

    Scenario: three connections made to a listener whose thread is held at the first until the
    third is made; then its close.

    Expected behavior:
    - the three are handed on, in the order made.
    """
    going, taken = threading.Event(), []

    def take(caller: socket.socket) -> None:
        going.wait(5)
        taken.append(caller.getpeername())
        caller.close()

    with Taker(take) as taker:
        made = [socket.create_connection(("127.0.0.1", taker.port)) for _ in range(3)]
        going.set()

    assert taken == [one.getsockname() for one in made]
    for one in made:
        one.close()


def test_a_close_that_cannot_end_its_thread_says_so(monkeypatch: pytest.MonkeyPatch) -> None:
    """A close whose thread stays in what it hands a connection to waits its longest and fails.

    Scenario: a connection whose taking does not end; the longest wait a second.

    Expected behavior:
    - the close raises `AssertionError`, naming the thread, and the listener is closed;
    - the thread ends once the taking does.
    """
    monkeypatch.setattr("taker.ENDS", 1.0)
    going, inside = threading.Event(), threading.Event()

    def take(caller: socket.socket) -> None:
        inside.set()
        going.wait(30)
        caller.close()

    taker = Taker(take)
    with socket.create_connection(("127.0.0.1", taker.port)):
        assert inside.wait(5)
        with pytest.raises(AssertionError, match=f"the taker at port {taker.port} still runs 1 seconds after its close"):
            taker.close()
        assert taker.listener.fileno() == -1
        going.set()
        taker.thread.join(5)

    assert not taker.thread.is_alive()
