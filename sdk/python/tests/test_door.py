# SPDX-License-Identifier: Apache-2.0
"""A door's side of a bell and of a wake's call, against a server whose clock is held: a bell that
passes the door's checks is answered with a reply, which munus reads; one that fails a check is
answered with the refusal's status, which munus reads as no reply; each check refuses what it is
for; and a wake's call, made where the runtime's card says it may be woken, passes the same checks
and is answered `ok`; and a door whose clock gives no finite number raises, where a finite float
reads a bell's time as a whole number does."""

from __future__ import annotations

import base64
import hashlib
import json
import time
import uuid

import pytest
from doorway import Doorway

from munus_client import (
    BellAltered,
    BellMalformed,
    BellRefused,
    BellStale,
    BellUnsigned,
    CallAltered,
    CallStale,
    CallUnsigned,
    Client,
    Door,
    DoorRefused,
    called,
    reply,
)


def laptop(token: str | None) -> bool:
    """A development door's check: a server on a laptop rings with no token."""
    return token is None


def answering(door: Door, word: str):
    """A doorway's handler: the door's checks of each bell, then `word` as its reply, or the
    refusal's status where a check refuses it."""

    def handler(headers: dict[str, str], body: bytes) -> tuple[int, bytes]:
        try:
            door.bell(headers, body)
        except BellRefused as refused:
            return refused.status, b"{}"
        return 200, reply(word)  # type: ignore[arg-type]

    return handler


def opened(held, doorway: Doorway) -> tuple[Client, str]:
    """A runtime's registration of a region of `review` of its own, its door at `doorway`: the
    runtime's client and the region."""
    name = uuid.uuid4().hex[:8]
    runtime = held.client(f"runtime-{name}")
    region = f"review/r-{name}"
    hold = runtime.register(region)["opened"][0]["fact"]
    runtime.door(hold, doorway.url)
    return runtime, region


def sender(held) -> tuple[Client, str]:
    """Ana, registered at her own seat: her client and her seat."""
    name = f"ana-{uuid.uuid4().hex[:8]}"
    held.client(name).register(f"agent/{name}")
    return held.client(name), f"agent/{name}"


def taken(ana: Client, seat: str, task: str) -> None:
    """Returns once ana's `task` reads `taken`, within ten seconds: munus records a door's
    `taken` once the door has answered, so a pull made as the answer goes can come before it."""
    deadline = time.monotonic() + 10
    while ana.read_task(seat, task)["task"]["position"] != "taken":
        if time.monotonic() > deadline:
            raise AssertionError(f"the task does not read taken: {task}")
        time.sleep(0.01)


def test_a_bell_that_passes_the_checks_answered_taken_hands_the_task_to_the_runtime_s_turn(held):
    """A bell that passes the door's checks and is answered `taken` gives the runtime the task,
    which its turn pulls and answers, and the sender's wait sees it end.

    Scenario: a runtime registers a region and opens its door; ana sends a task to a key of it;
    the clock moves a second on, and the door checks the bell and answers `taken`; once the task
    reads `taken`, the runtime's turn at the key pulls it and answers it; ana waits on the task.

    Expected behavior:
    - the door got one bell, of the task at the key, its first attempt, answered 200;
    - the turn's pull showed ana's message;
    - ana's wait answers `ended`, the task closed, completed by its answer.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    doorway = Doorway(answering(Door(laptop, lambda: moment), "taken"))
    try:
        runtime, region = opened(held, doorway)
        task = ana.send(seat, f"{region}/k1", "status?")["opened"][0]["fact"]
        held.moved(moment)
        [(_, body)] = doorway.bells(1)
        taken(ana, seat, task)
        with runtime.turn(f"{region}/k1") as turn:
            shown = turn.pull([task])["shown"]
            turn.answer(task, "done")
        waited = ana.wait_task(seat, task, seconds=0)
    finally:
        doorway.close()

    bell = json.loads(body)
    assert (bell["task"], bell["address"], bell["attempt"]) == (task, f"{region}/k1", "1")
    assert doorway.answered == [200]
    assert shown[0]["message"]["text"] == "status?"
    seen = waited["seen"][0]["task"]
    assert (waited["waited"], seen["ending"], seen["detail"]) == ("ended", "completed", "answer")


def test_each_check_refuses_what_it_is_for_in_a_bell_munus_rang(held):
    """Each of the door's checks refuses a bell munus rang, changed in what that check is for.

    Scenario: a bell is rung at a door that takes it; then the door's checks read it again, as it
    came and changed: its body altered; its digest left out; a check that wants a token; an
    `authorization` that is not a bearer token, or bears none, to a check that lets no token in; a
    body of another shape with its own digest; and the door's clock at and past `counts_until`.

    Expected behavior:
    - as it came, and at `counts_until`, it passes, the bell's fields read back;
    - altered, and with no digest, `BellAltered`;
    - to the check that wants a token, `BellUnsigned`, whose status is 401;
    - with an `authorization` that bears no token, `BellUnsigned` though the check lets none in;
    - of another shape, `BellMalformed`;
    - past `counts_until`, `BellStale`, whose status is 409.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    doorway = Doorway(answering(Door(laptop, lambda: moment), "taken"))
    try:
        _, region = opened(held, doorway)
        task = ana.send(seat, f"{region}/k1", "status?")["opened"][0]["fact"]
        held.moved(moment)
        [(headers, body)] = doorway.bells(1)
    finally:
        doorway.close()
    until = int(json.loads(body)["counts_until"])
    other = b'{"hand":"h","task":"t"}'
    signed = {**headers, "content-digest": f"sha-256=:{base64.b64encode(hashlib.sha256(other).digest()).decode()}:"}
    undigested = {name: value for name, value in headers.items() if name.lower() != "content-digest"}

    def at(now: int, verified=laptop) -> Door:
        return Door(verified, lambda: now)

    assert at(moment).bell(headers, body)["task"] == task
    assert at(until).bell(headers, body)["counts_until"] == str(until)
    with pytest.raises(BellAltered):
        at(moment).bell(headers, body.replace(task.encode(), b"task-0"))
    with pytest.raises(BellAltered):
        at(moment).bell(undigested, body)
    with pytest.raises(BellUnsigned) as unsigned:
        at(moment, lambda token: token == "the-plane").bell(headers, body)
    for authorization in ("Basic " + "x" * 8, "Bearer "):
        with pytest.raises(BellUnsigned):
            at(moment).bell({**headers, "authorization": authorization}, body)
    with pytest.raises(BellMalformed):
        at(moment).bell(signed, other)
    with pytest.raises(BellStale) as stale:
        at(until + 1).bell(headers, body)
    assert (unsigned.value.status, stale.value.status) == (401, 409)


def test_a_bell_past_the_time_its_reply_counts_is_refused_and_the_task_stays_untaken(held):
    """A door whose clock has passed a bell's `counts_until` refuses it, and munus reads no reply.

    Scenario: a runtime's door whose clock reads 31 seconds past the hand's time, beyond the
    door's wait of 30; ana sends a task to a key of it, and the clock moves a second on.

    Expected behavior:
    - the door answered the bell 409, its `counts_until` before the door's clock;
    - the task reads `waiting`: nothing took it.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    doorway = Doorway(answering(Door(laptop, lambda: moment + 31), "taken"))
    try:
        _, region = opened(held, doorway)
        task = ana.send(seat, f"{region}/k1", "status?")["opened"][0]["fact"]
        held.moved(moment)
        [(_, body)] = doorway.bells(1)
        seen = ana.read_task(seat, task)["task"]
    finally:
        doorway.close()

    assert doorway.answered == [409]
    assert int(json.loads(body)["counts_until"]) < moment + 31
    assert seen["position"] == "waiting"


def test_a_reply_of_refused_or_gone_ends_the_task_refused_with_that_reason(held):
    """A door's reply `refused` ends the task refused `declined`, and `gone` refused `gone`.

    Scenario: a runtime's door that answers `refused` for the key `k1` and `gone` for `k2`; ana
    sends a task to each, and the clock moves a second on.

    Expected behavior:
    - each task reads closed, refused: `declined` at `k1`, `gone` at `k2`.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    door = Door(laptop, lambda: moment)

    def handler(headers: dict[str, str], body: bytes) -> tuple[int, bytes]:
        bell = door.bell(headers, body)
        return 200, reply("refused" if bell["address"].endswith("/k1") else "gone")

    doorway = Doorway(handler)
    try:
        _, region = opened(held, doorway)
        tasks = [ana.send(seat, f"{region}/{key}", "status?")["opened"][0]["fact"] for key in ("k1", "k2")]
        held.moved(moment)
        doorway.bells(2)
        ended = [ana.wait_task(seat, task, seconds=5)["seen"][0]["task"] for task in tasks]
    finally:
        doorway.close()

    assert [(seen["ending"], seen["detail"]) for seen in ended] == [("refused", "declined"), ("refused", "gone")]


def waking(door: Door) -> tuple[list[dict[str, str]], object]:
    """The calls a doorway's handler took, and the handler: each wake's call checked and answered
    `ok`, each bell checked and answered `taken`, and a refused one answered its status."""
    calls: list[dict[str, str]] = []

    def handler(headers: dict[str, str], body: bytes) -> tuple[int, bytes]:
        try:
            if "wake" in json.loads(body):
                calls.append(door.call(headers, body))
                return 200, called()
            door.bell(headers, body)
        except DoorRefused as refused:
            return refused.status, b"{}"
        return 200, reply("taken")

    return calls, handler


def woken(held, doorway: Doorway) -> tuple[Client, str]:
    """A runtime's registration of a region of `review` of its own, its card saying what runs there
    may be woken when a send asks, its door at `doorway`: the runtime's client and the region."""
    name = uuid.uuid4().hex[:8]
    runtime = held.client(f"runtime-{name}")
    region = f"review/r-{name}"
    hold = runtime.register(region)["opened"][0]["fact"]
    runtime.card(hold, wakeable=True)
    runtime.door(hold, doorway.url)
    return runtime, region


def test_a_send_that_asks_for_a_wake_is_granted_one_and_the_door_answers_its_call_ok(held):
    """A send that asks for a wake where the runtime's card says it may be woken is granted one,
    which munus calls at the door; the door checks the call and answers `ok`.

    Scenario: a runtime registers a region, says on its card that it may be woken, and opens its
    door; ana sends a task to the region's own seat asking for a wake; the clock moves a second on,
    and the door answers the bell `taken` and the call `ok` (§8.4, rule 7).

    Expected behavior:
    - the receipt says the wake was granted, with no reason;
    - the door got a bell and a call, both answered 200;
    - the call names the task as the wake, the region as its address, attempt 1, and an answer
      counting until the door's wait of 30 seconds has run out from the pass that called it: the
      send's own, or the one at the clock moved on, whichever came first.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    calls, handler = waking(Door(laptop, lambda: moment))
    doorway = Doorway(handler)  # type: ignore[arg-type]
    try:
        _, region = woken(held, doorway)
        sent = ana.send(seat, region, "wake up", wake=True)
        held.moved(moment)
        doorway.bells(2)
    finally:
        doorway.close()

    task = sent["opened"][0]["fact"]
    assert sent["wake"] == {"decision": "granted"}
    assert doorway.answered == [200, 200]
    [call] = calls
    assert (call["wake"], call["address"], call["attempt"]) == (task, region, "1")
    assert moment - 1 + 30 <= int(call["counts_until"]) <= moment + 30


def test_each_check_refuses_what_it_is_for_in_a_call_munus_made(held):
    """Each of the door's checks refuses a wake's call munus made, changed in what that check is
    for, with the call's own refusal; and a call is no bell.

    Scenario: a call is made at a door that answers it `ok`; then the door's checks read it again,
    as it came and changed: its body altered; a check that wants a token; read as a bell; and the
    door's clock past `counts_until`.

    Expected behavior:
    - as it came, it passes, the call's fields read back;
    - altered, `CallAltered`; to the check that wants a token, `CallUnsigned`;
    - read as a bell, `BellMalformed`: a door that answers bells alone answers no call;
    - past `counts_until`, `CallStale`.
    """
    ana, seat = sender(held)
    moment = held.now() + 1
    door = Door(laptop, lambda: moment)
    _, handler = waking(door)
    doorway = Doorway(handler)  # type: ignore[arg-type]
    try:
        _, region = woken(held, doorway)
        task = ana.send(seat, region, "wake up", wake=True)["opened"][0]["fact"]
        held.moved(moment)
        rung = doorway.bells(2)
    finally:
        doorway.close()
    [(headers, body)] = [(headers, body) for headers, body in rung if b'"wake"' in body]
    until = int(json.loads(body)["counts_until"])

    def at(now: int, verified=laptop) -> Door:
        return Door(verified, lambda: now)

    assert at(moment).call(headers, body)["wake"] == task
    with pytest.raises(CallAltered):
        at(moment).call(headers, body.replace(task.encode(), b"task-0"))
    with pytest.raises(CallUnsigned):
        at(moment, lambda token: token == "the-plane").call(headers, body)
    with pytest.raises(BellMalformed):
        at(moment).bell(headers, body)
    with pytest.raises(CallStale):
        at(until + 1).call(headers, body)


def rung(fields: dict[str, str]) -> tuple[dict[str, str], bytes]:
    """The headers and body of a bell or a call of `fields`, as a server on a laptop rings it: no
    token, and its body's digest."""
    body = json.dumps(fields).encode()
    digest = base64.b64encode(hashlib.sha256(body).digest()).decode()
    return {"content-type": "application/json", "content-digest": f"sha-256=:{digest}:"}, body


#: A bell and a wake's call, each counting until 1000 by the store's seconds, and how a door reads
#: each.
CAME = {
    "bell": (
        rung({"hand": "h1", "task": "task-1", "address": "review/k1", "attempt": "1", "counts_until": "1000"}),
        Door.bell,
    ),
    "call": (
        rung({"wake": "task-1", "address": "review/k1", "attempt": "1", "counts_until": "1000"}),
        Door.call,
    ),
}


#: Each way a door reads its clock: a bell and a call each by its own reader, and each through
#: `came`, as a door that serves both at one URL reads them.
CLOCKED = {
    **CAME,
    "came-bell": (CAME["bell"][0], Door.came),
    "came-call": (CAME["call"][0], Door.came),
}


@pytest.mark.parametrize("now", [float("nan"), float("inf"), float("-inf")], ids=["nan", "inf", "-inf"])
@pytest.mark.parametrize(("came", "read"), CLOCKED.values(), ids=CLOCKED)
def test_a_door_whose_clock_gives_no_finite_number_raises_naming_it(came, read, now):
    """A door's clock that gives no finite number is the caller's fault, not what came: the door
    raises `ValueError` naming `now`, rather than read every bell as fresh, or every one stale.

    Scenario: a door whose clock gives NaN, infinity or minus infinity reads a bell, then a wake's
    call, each counting until 1000 and passing every other check, by its own reader and through
    `came`.

    Expected behavior:
    - each read raises `ValueError`, its text naming `now` and what it gave, and no refusal of
      the door.
    """
    headers, body = came

    with pytest.raises(ValueError, match=r"`now` gave (nan|inf|-inf)") as raised:
        read(Door(laptop, lambda: now), headers, body)

    assert not isinstance(raised.value, DoorRefused)


@pytest.mark.parametrize(("came", "read"), CAME.values(), ids=CAME)
def test_a_door_whose_clock_gives_a_finite_float_admits_a_fresh_bell_and_refuses_a_stale_one(came, read):
    """A clock that gives the time as a float, as `time.time` does, is a door's clock as a whole
    number is.

    Scenario: a door reads a bell, then a wake's call, each counting until 1000, its clock giving
    999.5, then 1000.5.

    Expected behavior:
    - at 999.5 it passes, its `counts_until` read back;
    - at 1000.5 it is stale: `BellStale` for the bell, `CallStale` for the call.
    """
    headers, body = came

    fresh = read(Door(laptop, lambda: 999.5), headers, body)
    with pytest.raises((BellStale, CallStale)) as stale:
        read(Door(laptop, lambda: 1000.5), headers, body)

    assert fresh["counts_until"] == "1000"
    assert isinstance(stale.value, BellStale if read is Door.bell else CallStale)
