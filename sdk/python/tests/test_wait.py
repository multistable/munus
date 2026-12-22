# SPDX-License-Identifier: Apache-2.0
"""The sender's wait, against a server on the system's clock: held until the task ends, past the
client's own timeout, and answered `ended`, with what the answer says; answered at once,
`not_ended`, for no seconds; `asked` once its task asks, where it waits for that too; and `nothing`
for what its waiter cannot see. A runtime's wait on its own seat, answered `waiting` once a task
waits there, and refused `not_holder` to another."""

from __future__ import annotations

import json
import math
import socket
import threading
import time
from urllib.parse import parse_qs, urlsplit

import pytest
from proxy import Proxy

from munus_client import Client
from munus_client.errors import NotTheShape, Refused, Unauthenticated, Unreachable


def test_a_wait_held_past_the_client_s_timeout_answers_ended_once_its_task_ends(server, seats):
    """A wait is held by the server until its task ends, however long past the client's timeout.

    Scenario: ana sends bo a task, and bo takes it; ana waits on it for up to ten seconds, through
    a proxy that loses nothing, her client's timeout half a second; a second after, bo answers it.

    Expected behavior:
    - the wait answers `ended`, seeing the task closed, completed by its answer, and beside it
      that message: bo's, `done`;
    - it answered after bo's answer, a second on, and well before its ten seconds;
    - it took one attempt, and the read of the answer one more: the proxy passed two calls, the
      second of the message the task names.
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
    assert (waited["answer"]["author"], waited["answer"]["text"]) == (to, "done")
    assert 1.0 <= took < 10
    assert [json.loads(body)["of"] for body in proxy.bodies] == [{"task": task}, {"message": seen["answer"]}]


def answer(status: int, kind: str, body: bytes) -> bytes:
    """A whole HTTP answer of `status`, its body `body`, of the type `kind`."""
    head = f"HTTP/1.1 {status} A\r\ncontent-type: {kind}\r\ncontent-length: {len(body)}\r\n\r\n"
    return head.encode() + body


#: A refusal that no later call undoes, as the server's problem says it.
NOT_BUILT = {"status": 501, "code": "generic", "reason": "not_built", "title": "Not built."}

#: The read of an answer that fails for good: what the proxy answers it, and what reading it raises.
FAILED_FOR_GOOD = {
    "refused": (answer(501, "application/problem+json", json.dumps(NOT_BUILT).encode()), Refused),
    "not let in": (answer(401, "text/plain", b""), Unauthenticated),
    "of no shape": (answer(404, "text/plain", b"no such page"), NotTheShape),
}


@pytest.mark.parametrize("instead, raised", FAILED_FOR_GOOD.values(), ids=FAILED_FOR_GOOD)
def test_a_wait_whose_answer_cannot_be_read_for_good_gives_the_ending(server, seats, instead, raised):
    """A wait whose answer cannot be read for good gives the ending alone, and the read says why.

    Scenario: bo answers the task ana sent him; she waits on it through a proxy that passes the
    wait on and answers each call after it in the server's place: a refusal that stays, a 401, or
    a page that is no answer. Then she reads the message the task names as its answer.

    Expected behavior:
    - the wait answers `ended`, the task completed by an answer it names, with no `answer` beside;
    - the read of that message raises what the proxy answered.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    bo = server.client(to.removeprefix("agent/"))
    bo.take(to, task)
    bo.answer(to, task, "done")
    proxy = Proxy(server.api, lose=4)
    proxy.passing, proxy.instead = 1, instead
    waiter = Client(proxy.url, lambda: server.token, principal=ana)

    try:
        waited = waiter.wait_task(from_, task, seconds=0)
        seen = waited["seen"][0]["task"]
        with pytest.raises(raised):
            waiter.read_message(from_, seen["answer"])
    finally:
        proxy.close()

    assert (waited["waited"], seen["ending"], seen["detail"]) == ("ended", "completed", "answer")
    assert "answer" not in waited


def test_a_wait_whose_read_of_the_answer_is_lost_raises_and_is_safe_to_make_again(server, seats):
    """A read of the answer that comes to no answer raises, since the same wait answers it whole.

    Scenario: bo answers the task ana sent him; she waits on it through a proxy that passes the
    wait on and loses the one attempt her client's deadline leaves for the read; then again.

    Expected behavior:
    - the first wait raises `Unreachable`;
    - the second gives the ending, and beside it the answer, `done`.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    bo = server.client(to.removeprefix("agent/"))
    bo.take(to, task)
    bo.answer(to, task, "done")
    proxy = Proxy(server.api, lose=1)
    proxy.passing = 1
    waiter = Client(proxy.url, lambda: server.token, principal=ana, deadline=0)

    try:
        with pytest.raises(Unreachable):
            waiter.wait_task(from_, task, seconds=0)
        waited = waiter.wait_task(from_, task, seconds=0)
    finally:
        proxy.close()

    assert (waited["waited"], waited["answer"]["text"]) == ("ended", "done")


def test_a_wait_on_a_task_no_answer_ended_gives_none(server, seats):
    """A wait on a task that ended otherwise gives the ending alone, and makes no second read.

    Scenario: ana sends bo a task, which he refuses; and another, which she cancels; she waits on
    each for 0 seconds, through a proxy that loses nothing.

    Expected behavior:
    - the first wait answers `ended`, the task refused, its reason `declined`; the second, canceled;
    - neither gives an `answer`, and the proxy passed the two waits alone.
    """
    ana, from_, to = seats
    asker, bo = server.client(ana), server.client(to.removeprefix("agent/"))
    refused, canceled = [asker.send(from_, to, f"{n}?")["opened"][0]["fact"] for n in range(2)]
    bo.refuse(to, refused, reason="declined")
    asker.act({"act": "cancel", "as": {"seat": from_}, "declared": [["task", canceled]]})
    proxy = Proxy(server.api, lose=0)
    waiter = Client(proxy.url, lambda: server.token, principal=ana)

    try:
        waits = [waiter.wait_task(from_, task, seconds=0) for task in (refused, canceled)]
    finally:
        proxy.close()

    endings = [(wait["waited"], wait["seen"][0]["task"]["ending"]) for wait in waits]
    assert endings == [("ended", "refused"), ("ended", "canceled")]
    assert waits[0]["seen"][0]["task"]["detail"] == "declined"
    assert [wait.get("answer") for wait in waits] == [None, None]
    assert len(proxy.bodies) == 2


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


def test_a_wait_until_asked_answers_asked_once_its_task_asks_and_ended_once_it_ends(server, seats):
    """A wait until asked is held until its task asks its sender a question, or ends.

    Scenario: ana sends bo a task, and bo takes it; ana waits on it until asked for up to ten
    seconds; a second after, bo asks her a question, a message about the task with a time to reply
    by. Then she waits until asked on a task bo answered.

    Expected behavior:
    - the first wait answers `asked`, after bo's question and well before its ten seconds, seeing
      the task `input_required`, with no `answer`;
    - a wait until the end on the same task, for no seconds, answers `not_ended`;
    - the wait until asked on the answered task answers `ended`, with what the answer says.
    """
    ana, from_, to = seats
    asker = server.client(ana)
    task, answered = [asker.send(from_, to, f"{n}?")["opened"][0]["fact"] for n in range(2)]
    bo = server.client(to.removeprefix("agent/"))
    for taken in (task, answered):
        bo.take(to, taken)
    bo.answer(to, answered, "done")
    due = int(asker.read_task(from_, task)["task"]["opened_at"]) + 3600
    asking = threading.Timer(1.0, lambda: bo.send(to, from_, "which?", about=task, reply_by=due))

    started = time.monotonic()
    asking.start()
    try:
        waited = asker.wait_task(from_, task, seconds=10, until="asked")
    finally:
        asking.join()
    took = time.monotonic() - started
    at_the_end = asker.wait_task(from_, task, seconds=0)
    ended = asker.wait_task(from_, answered, seconds=0, until="asked")

    assert (waited["waited"], waited["seen"][0]["task"]["position"]) == ("asked", "input_required")
    assert "answer" not in waited
    assert 1.0 <= took < 10
    assert at_the_end["waited"] == "not_ended"
    assert (ended["waited"], ended["answer"]["text"]) == ("ended", "done")



def test_a_wait_on_a_seat_answers_waiting_once_a_task_waits_there(server, seats):
    """A runtime's wait on its own seat is held until a task waits there for a holder.

    Scenario: bo waits on his own seat for up to ten seconds; a second after, ana sends him a task.
    Then ana waits on bo's seat as bo's.

    Expected behavior:
    - bo's wait answers `waiting` after ana's send and well before its ten seconds, seeing his seat
      with that task waiting;
    - ana's wait is refused `not_holder`.
    """
    ana, from_, to = seats
    bo = server.client(to.removeprefix("agent/"))
    opened: list[str] = []
    sending = threading.Timer(1.0, lambda: opened.append(server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]))

    started = time.monotonic()
    sending.start()
    try:
        waited = bo.wait_seat(to, seconds=10)
    finally:
        sending.join()
    took = time.monotonic() - started

    assert (waited["waited"], waited["seen"][0]["seat"]["waiting"]) == ("waiting", opened)
    assert 1.0 <= took < 10
    with pytest.raises(Refused) as refused:
        server.client(ana).wait_seat(to, seconds=0)
    assert refused.value.reason == "not_holder"


def test_a_runtime_that_starts_again_reads_what_its_seat_still_holds(server, seats):
    """A runtime that starts again at its seat reads there, in `held`, the tasks the one before it
    took and left open, which a wait on the seat does not name, and pulls them to be shown them.

    Scenario: ana sends bo a task, which he takes; a new client of bo's takes his seat again, as a
    new start does, waits on it for no time, reads it, and pulls what it holds.

    Expected behavior:
    - the wait answers `not_ended`, with nothing waiting and nothing held;
    - the read names the task as held, and the pull shows it, with what ana said.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    server.client(to.removeprefix("agent/")).take(to, task)

    bo = server.client(to.removeprefix("agent/"))
    bo.register(to)
    waited = bo.wait_seat(to, seconds=0)
    held = bo.read(to, {"seat": to})["seat"]["held"]
    shown = bo.turn(to).pull(held)["shown"]

    seen = waited["seen"][0]["seat"]
    assert (waited["waited"], seen["waiting"], seen["held"]) == ("not_ended", [], [])
    assert held == [task]
    assert [(one["task"], one["message"]["text"]) for one in shown] == [(task, "status?")]


def test_a_holder_s_wait_on_its_task_is_answered_changed_by_a_reply(server, seats):
    """A holder's wait on its task for a change is answered `changed` once the sender replies, and
    at once where the reply came before the wait.

    Scenario: ana sends bo a task, which bo takes; bo asks on it with a time to reply by; bo waits
    past one joined message and `input_required` for ten seconds while, a second in, ana replies;
    then bo waits past one message again, after the reply.

    Expected behavior:
    - the first wait answers `changed`, the task with two joined messages, after the reply;
    - the second answers `changed` at once, well within its ten seconds.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    bo = server.client(to.removeprefix("agent/"))
    bo.take(to, task)
    bo.send(to, from_, "which?", about=task, reply_by=9_999_999_999)
    replying = threading.Timer(1.0, lambda: server.client(ana).send(from_, to, "this", about=task))

    replying.start()
    try:
        first = bo.wait_changed(to, task, joined=1, position="input_required", seconds=10)
    finally:
        replying.join()
    started = time.monotonic()
    again = bo.wait_changed(to, task, joined=1, position="input_required", seconds=10)
    took = time.monotonic() - started

    assert (first["waited"], len(first["seen"][0]["task"]["joined_messages"])) == ("changed", 2)
    assert again["waited"] == "changed"
    assert took < 5


def asked(route: str) -> int:
    """The seconds a wait's `route` asks for."""
    return int(parse_qs(urlsplit(route).query)["seconds"][0])


def test_a_wait_dropped_part_way_asks_again_for_the_seconds_left(server, seats):
    """A wait whose connection drops part-way asks again for the whole seconds left of it, never
    for its whole length again, so that it ends within its own time.

    Scenario: bo waits on his own seat for three seconds through a proxy that holds the first call
    1.2 s and drops it with no answer; nothing waits at the seat.

    Expected behavior:
    - the wait answers `not_ended`;
    - the first call asks three seconds, the second at most one, and no fewer than the three less
      what had passed by the time the proxy took it, floored.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    proxy.held, proxy.stall = 1, 1.2
    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"), pause=0.01, longest=0.01)
    began = time.monotonic()
    try:
        waited = bo.wait_seat(to, seconds=3)
    finally:
        proxy.close()

    first, second = (asked(route) for route in proxy.routes)
    assert waited["waited"] == "not_ended"
    assert first == 3
    assert math.floor(3 - (proxy.times[1] - began)) <= second <= 1, (proxy.routes, proxy.times, began)


def test_a_wait_of_no_seconds_asks_sixty_then_no_more_than_is_left(server, seats):
    """A wait that states no seconds is a wait of the server's sixty, stated on every attempt, the
    first too; dropped, it asks again for what is left of the sixty.

    Scenario: ana sends bo a task, which waits at his seat; bo waits on his seat, stating no
    seconds, through a proxy that holds the first call 1.2 s and drops it with no answer.

    Expected behavior:
    - the wait answers `waiting`, with ana's task;
    - the first call asks sixty seconds; the second at most fifty-eight, and no fewer than sixty
      less what had passed by the time the proxy took it, floored.
    """
    ana, from_, to = seats
    task = server.client(ana).send(from_, to, "status?")["opened"][0]["fact"]
    proxy = Proxy(server.api, lose=0)
    proxy.held, proxy.stall = 1, 1.2
    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"), pause=0.01, longest=0.01)
    began = time.monotonic()
    try:
        waited = bo.wait_seat(to)
    finally:
        proxy.close()

    first, second = (asked(route) for route in proxy.routes)
    assert (waited["waited"], waited["seen"][0]["seat"]["waiting"]) == ("waiting", [task])
    assert first == 60
    assert math.floor(60 - (proxy.times[1] - began)) <= second <= 58, (proxy.routes, proxy.times, began)


def test_an_act_and_a_read_not_held_send_the_same_route_and_bytes_at_every_attempt(server, seats):
    """Only a held call's route changes between its attempts: an act and a read that is not held
    send the same route and the same bytes at every attempt.

    Scenario: ana registers again at her seat, then reads it, each through a proxy that loses the
    first answer of each.

    Expected behavior:
    - each is answered;
    - each made two calls, of one route and one body.
    """
    ana, from_, _ = seats
    proxy = Proxy(server.api, lose=1)
    client = Client(proxy.url, lambda: server.token, principal=ana, pause=0.01, longest=0.01)
    try:
        receipt = client.register(from_)
        proxy.lose = 1
        seen = client.read(from_, {"seat": from_})
    finally:
        proxy.close()

    assert isinstance(receipt["id"], str) and "seat" in seen
    assert proxy.routes[0] == proxy.routes[1] and proxy.bodies[0] == proxy.bodies[1]
    assert proxy.routes[2] == proxy.routes[3] and proxy.bodies[2] == proxy.bodies[3]
    assert len(proxy.routes) == 4


@pytest.mark.parametrize("seconds", [-1, 1.5, 301, True, "5"])
def test_a_wait_given_seconds_the_wire_does_not_take_raises_before_anything_is_sent(server, seats, seconds):
    """A wait's `seconds` is a whole number from 0 to 300 or none: any other is the caller's
    mistake, refused before the token is read or anything is sent, never rewritten into another
    wait.

    Scenario: bo waits on his seat, and on a task for a change, each given `seconds` of -1, 1.5,
    301, `True` or `"5"`, through a proxy, his issuer counting its reads.

    Expected behavior:
    - each raises `ValueError`, naming `seconds` and the value;
    - the issuer was never read, and the proxy took no call.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    read: list[str] = []
    bo = Client(proxy.url, lambda: read.append(server.token) or server.token, principal=to.removeprefix("agent/"))
    try:
        with pytest.raises(ValueError) as on_seat:
            bo.wait_seat(to, seconds=seconds)
        with pytest.raises(ValueError) as on_task:
            bo.wait_changed(to, "t-1", joined=0, position="open", seconds=seconds)
    finally:
        proxy.close()

    assert all("`seconds`" in str(each.value) and repr(seconds) in str(each.value) for each in (on_seat, on_task))
    assert (read, proxy.routes) == ([], [])


def test_a_wait_for_a_change_sends_its_position_encoded(server, seats):
    """A wait for a change puts the position it is given into its route encoded, so that no text
    of it is read as another parameter.

    Scenario: bo waits on a task for a change past a position of `open&until=ended`, through a
    proxy; the server refuses what it cannot read.

    Expected behavior:
    - the route the proxy took carries the position encoded, whatever the server answers.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"), deadline=1.0)
    try:
        with pytest.raises((Refused, NotTheShape, Unreachable)):
            bo.wait_changed(to, "t-1", joined=0, position="open&until=ended", seconds=0)
    finally:
        proxy.close()

    assert proxy.routes[0].endswith("&position=open%26until%3Dended"), proxy.routes


class Whole:
    """A whole number that is not an `int`, as a NumPy integer is: one second."""

    def __index__(self) -> int:
        return 1


def test_a_wait_given_a_whole_number_that_is_not_an_int_sends_it_as_its_number(server, seats):
    """A wait takes any whole number Python reads as one, not an `int` alone.

    Scenario: bo waits on his seat through a proxy, given `seconds` of an object whose `__index__`
    is 1; nothing waits there.

    Expected behavior:
    - the wait answers `not_ended`, its one call asking one second.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"))
    try:
        waited = bo.wait_seat(to, seconds=Whole())  # type: ignore[arg-type]
    finally:
        proxy.close()

    assert waited["waited"] == "not_ended"
    assert [asked(route) for route in proxy.routes] == [1]


def test_a_wait_of_no_seconds_dropped_at_once_asks_none_again_never_fewer(server, seats):
    """What is left of a wait never goes below none: an attempt made once its seconds have passed
    asks 0, which the server answers at once, never a negative number it would refuse.

    Scenario: bo waits on his seat for no seconds through a proxy that drops the first call at
    once with no answer; nothing waits there.

    Expected behavior:
    - the wait answers `not_ended`;
    - both calls ask 0 seconds.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    proxy.held = 1
    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"), pause=0.01, longest=0.01)
    try:
        waited = bo.wait_seat(to, seconds=0)
    finally:
        proxy.close()

    assert waited["waited"] == "not_ended"
    assert [asked(route) for route in proxy.routes] == [0, 0]


def test_each_attempt_of_a_wait_is_given_its_timeout_and_the_seconds_it_asks(server, seats, monkeypatch):
    """An attempt in flight is bounded by its socket's timeout alone, since the call checks its end
    only between attempts: each attempt of a wait is given the client's timeout and the seconds its
    route asks, never the whole wait again.

    Scenario: bo waits on his seat for three seconds through a proxy that drops the first call at
    once with no answer, each socket his client opens recording the timeouts it is given; nothing
    waits there.

    Expected behavior:
    - the wait answers `not_ended`;
    - for each call, the last timeout its socket was given is the client's timeout and the seconds
      that call asked.
    """
    _, _, to = seats
    proxy = Proxy(server.api, lose=0)
    proxy.held = 1
    port = int(proxy.url.rsplit(":", 1)[1])
    given: list[list[float]] = []

    class Recording(socket.socket):
        def connect(self, address: object) -> None:
            if address == ("127.0.0.1", port):
                self.given: list[float] = []
                given.append(self.given)
            super().connect(address)  # type: ignore[arg-type]

        def settimeout(self, value: float | None) -> None:
            if hasattr(self, "given") and value is not None:
                self.given.append(value)
            super().settimeout(value)

    bo = Client(proxy.url, lambda: server.token, principal=to.removeprefix("agent/"), pause=0.01, longest=0.01)
    monkeypatch.setattr(socket, "socket", Recording)
    try:
        waited = bo.wait_seat(to, seconds=3)
    finally:
        monkeypatch.undo()
        proxy.close()

    assert waited["waited"] == "not_ended"
    assert [timeouts[-1] for timeouts in given] == [bo.timeout + asked(route) for route in proxy.routes]
