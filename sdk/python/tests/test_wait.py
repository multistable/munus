# SPDX-License-Identifier: Apache-2.0
"""The sender's wait, against a server on the system's clock: held until the task ends, past the
client's own timeout, and answered `ended`; answered at once, `not_ended`, for no seconds; and
`nothing` for what its waiter cannot see."""

from __future__ import annotations

import threading
import time

from proxy import Proxy

from munus_client import Client


def test_a_wait_held_past_the_client_s_timeout_answers_ended_once_its_task_ends(server, seats):
    """A wait is held by the server until its task ends, however long past the client's timeout.

    Scenario: ana sends bo a task, and bo takes it; ana waits on it for up to ten seconds, through
    a proxy that loses nothing, her client's timeout half a second; a second after, bo answers it.

    Expected behavior:
    - the wait answers `ended`, seeing the task closed, completed by its answer;
    - it answered after bo's answer, a second on, and well before its ten seconds;
    - it took one attempt: the proxy passed one call.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    bo = server.client(to.removeprefix("agent/"))
    bo.take(to, task)
    answering = threading.Timer(1.0, lambda: bo.answer(to, task, "done"))
    proxy = Proxy(server.api, lose=0)
    waiter = Client(proxy.url, lambda: server.token, principal=ana, timeout=0.5)

    started = time.monotonic()
    answering.start()
    try:
        waited = waiter.wait_task(from_, task, seconds=10)
    finally:
        answering.join()
        proxy.close()
    took = time.monotonic() - started

    seen = waited["seen"][0]["task"]
    assert (waited["waited"], seen["ending"], seen["detail"]) == ("ended", "completed", "answer")
    assert 1.0 <= took < 10
    assert len(proxy.bodies) == 1


def test_a_wait_of_no_seconds_answers_at_once_not_ended(server, seats):
    """A wait of 0 seconds on a task that is open answers at once.

    Scenario: ana sends bo a task, and waits on it for 0 seconds.

    Expected behavior:
    - the wait answers `not_ended`, seeing the task waiting.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]

    waited = server.client(ana).wait_task(from_, task, seconds=0)

    assert (waited["waited"], waited["seen"][0]["task"]["position"]) == ("not_ended", "waiting")


def test_a_wait_on_what_its_waiter_cannot_see_answers_nothing(server, seats):
    """A wait on a task its waiter sees nothing of answers `nothing`, seeing nothing.

    Scenario: ana waits for 0 seconds on a task that does not exist.

    Expected behavior:
    - the wait answers `nothing`, with nothing seen.
    """
    ana, from_, _ = seats

    waited = server.client(ana).wait_task(from_, "task-0", seconds=0)

    assert (waited["waited"], waited["seen"]) == ("nothing", [])
