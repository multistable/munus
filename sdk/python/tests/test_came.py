# SPDX-License-Identifier: Apache-2.0
"""A door that serves bells and wakes' calls at one URL reads what came with one call, `Door.came`,
against a server whose clock is held: a bell and a call munus made come back as their case; the
token and the digest are judged before the body is read, so a body from a sender the door does not
let in changes nothing it is told and is neither read nor hashed; the body's kind is told by the
rule of §8.4, read literally; and a body the reader cannot read, or a digest that is no text of
base64, is its kind's refusal, never another exception."""

from __future__ import annotations

import base64
import hashlib
import json
from dataclasses import dataclass, field
from types import SimpleNamespace

import pytest
from doorway import Doorway
from test_door import laptop, sender, woken

from munus_client import (
    BellAltered,
    BellCame,
    BellMalformed,
    BellStale,
    BellUnsigned,
    CallAltered,
    CallCame,
    CallMalformed,
    CallStale,
    Door,
    DoorRefused,
    called,
    reply,
)

#: A body nested deeper than Python's reader of JSON takes, on 3.11 as on 3.15, whose reader takes
#: 100,000 levels where the main thread's stack is large; the test that sends it checks it first.
NESTED = b"[" * 1_000_000 + b"]" * 1_000_000


@dataclass
class Reads:
    """What the door did with the bodies it was given: each call of its reader of JSON, `loads`, and
    of its hash, `sha256`, in order."""

    seen: list[str] = field(default_factory=list)


@pytest.fixture
def reads(monkeypatch) -> Reads:
    """The two names by which `door.py` reads a body, `json.loads` and `hashlib.sha256`, replaced
    where it uses them by ones that record each call and then do as the originals do."""
    recorded = Reads()

    def loads(body, *args, **kwargs):
        recorded.seen.append("loads")
        return json.loads(body, *args, **kwargs)

    def sha256(body=b"", *args, **kwargs):
        recorded.seen.append("sha256")
        return hashlib.sha256(body, *args, **kwargs)

    monkeypatch.setattr("munus_client.door.json", SimpleNamespace(loads=loads, dumps=json.dumps))
    monkeypatch.setattr("munus_client.door.hashlib", SimpleNamespace(sha256=sha256))
    return recorded


@dataclass(frozen=True)
class Rung:
    """A bell and a wake's call munus made at a door, each as it came, and what they name."""

    bell: tuple[dict[str, str], bytes]
    call: tuple[dict[str, str], bytes]
    moment: int
    task: str
    region: str


@pytest.fixture(scope="module")
def rung(held) -> Rung:
    """A bell and a call munus made at a door that reads each with `Door.came`, answering the bell
    `taken` and the call `ok`: a send to a region whose card says it may be woken, asking a wake,
    the clock moved a second on."""
    ana, seat = sender(held)
    moment = held.now() + 1
    door = Door(laptop, lambda: moment)

    def handler(headers: dict[str, str], body: bytes) -> tuple[int, bytes]:
        try:
            came = door.came(headers, body)
        except DoorRefused as refused:
            return refused.status, b"{}"
        match came:
            case BellCame():
                return 200, reply("taken")
            case CallCame():
                return 200, called()

    doorway = Doorway(handler)  # type: ignore[arg-type]
    try:
        _, region = woken(held, doorway)
        task = ana.send(seat, region, "wake up", wake=True)["opened"][0]["fact"]
        held.moved(moment)
        came = doorway.bells(2)
    finally:
        doorway.close()
    assert doorway.answered == [200, 200]
    [call] = [(headers, body) for headers, body in came if b'"wake"' in body]
    [bell] = [(headers, body) for headers, body in came if b'"wake"' not in body]
    return Rung(bell, call, moment, task, region)


def digested(headers: dict[str, str], body: bytes) -> tuple[dict[str, str], bytes]:
    """`headers` with the digest of `body`, and `body`: what a sender the door lets in would send."""
    digest = base64.b64encode(hashlib.sha256(body).digest()).decode()
    return {**headers, "content-digest": f"sha-256=:{digest}:"}, body


def refused(door: Door, came: tuple[dict[str, str], bytes]) -> DoorRefused:
    """The refusal `door.came` raises of what came; an error where it passes."""
    with pytest.raises(DoorRefused) as raised:
        door.came(*came)
    return raised.value


def test_a_bell_and_a_call_munus_made_come_back_as_their_case_with_every_field(rung):
    """A bell and a call that munus made at one door, each well made and admitted, come back from
    `Door.came` as their case of the sum, with every field.

    Scenario: the bell and the call munus made ([`rung`]), read again with `Door.came` by the
    door's clock at the moment they came.

    Expected behavior:
    - the bell is a `BellCame`, its `hand`, `task`, `address`, `attempt` and `counts_until` its
      body's, the task the one sent and the address the region's;
    - the call is a `CallCame`, its `wake`, `address`, `attempt` and `counts_until` its body's, the
      wake the task and the address the region.
    """
    door = Door(laptop, lambda: rung.moment)

    bell = door.came(*rung.bell)
    call = door.came(*rung.call)

    assert isinstance(bell, BellCame) and isinstance(call, CallCame)
    assert bell.bell == json.loads(rung.bell[1])
    assert set(bell.bell) == {"hand", "task", "address", "attempt", "counts_until"}
    assert (bell.bell["task"], bell.bell["address"]) == (rung.task, rung.region)
    assert call.call == json.loads(rung.call[1])
    assert (call.call["wake"], call.call["address"], call.call["attempt"]) == (rung.task, rung.region, "1")


def test_the_token_is_judged_before_the_body_is_read(rung, reads):
    """A sender the door does not let in is told the same, whatever body it sends, and the door does
    no work on that body.

    Scenario: a door whose check wants a token reads, from a sender with none, a body that is no
    JSON, one nested deeper than the reader takes, and the call munus made; each body with its own
    digest, so that only the token fails; the door's reader of JSON and its hash are recorded
    ([`reads`]).

    Expected behavior:
    - each is refused `BellUnsigned`, with status 401;
    - the three refusals' status and `why` are one: the body changes nothing the sender is told;
    - the door neither read nor hashed any of the three bodies.
    """
    door = Door(lambda token: token == "the-plane", lambda: rung.moment)
    headers = rung.call[0]
    sent = [digested(headers, body) for body in (b"not json", NESTED, rung.call[1])]
    reads.seen.clear()

    told = [refused(door, came) for came in sent]

    assert {type(one) for one in told} == {BellUnsigned}
    assert {(one.status, one.why) for one in told} == {
        (401, "the bell's or call's bearer token is not one this door lets in")
    }
    assert reads.seen == []


def test_a_wrong_digest_is_refused_before_the_body_s_kind_is_read(rung, reads):
    """A body whose digest is not its own is refused as altered, whichever kind it is, and the door
    hashes it and never reads it.

    Scenario: the call's body and the bell's body, each sent with the other's digest, and a body
    that is no JSON sent with the bell's; the door's reader of JSON and its hash are recorded
    ([`reads`]).

    Expected behavior:
    - each is refused `BellAltered`, with the same status and `why`;
    - the door hashed each body once and read none of them.
    """
    door = Door(laptop, lambda: rung.moment)
    call = (rung.bell[0], rung.call[1])
    bell = (rung.call[0], rung.bell[1])
    unreadable = (rung.bell[0], b"not json")

    told = [refused(door, came) for came in (call, bell, unreadable)]

    assert {type(one) for one in told} == {BellAltered}
    assert {(one.status, one.why) for one in told} == {
        (400, "the bell's or call's `content-digest` is missing or is not its body's")
    }
    assert reads.seen == ["sha256"] * 3


def test_an_admitted_bell_and_call_are_each_hashed_once_then_read_once(rung, reads):
    """What the door records of a body it lets in: one hash, then one read, so that the record the
    token and digest tests hold empty is one the door's code still writes to.

    Scenario: the bell and the call munus made, each admitted and well made, read with `Door.came`;
    the door's reader of JSON and its hash are recorded ([`reads`]).

    Expected behavior:
    - the bell comes back a `BellCame` and the call a `CallCame`;
    - the door hashed each body once and then read it once, in that order: `sha256`, `loads`,
      `sha256`, `loads`.
    """
    door = Door(laptop, lambda: rung.moment)

    came = [door.came(*rung.bell), door.came(*rung.call)]

    assert [type(one) for one in came] == [BellCame, CallCame]
    assert reads.seen == ["sha256", "loads", "sha256", "loads"]


def test_a_body_is_a_call_where_it_names_wake_and_no_hand_and_else_is_checked_as_a_bell(rung):
    """A body's kind is told by the rule of §8.4 read literally: a call names `wake` and no `hand`;
    anything else is checked as a bell, which names `hand` and `task` and no `wake`.

    Scenario: from a sender the door lets in, each with its own digest: a body that is a list; one
    that names both `wake` and `hand`, the bell's fields and the call's all given; one that names
    neither; and one that names `wake` and no `hand` but lacks the call's `attempt`.

    Expected behavior:
    - the list, the one naming both and the one naming neither are refused `BellMalformed`;
    - the one naming `wake` alone is refused `CallMalformed`, for its `attempt`.
    """
    door = Door(laptop, lambda: rung.moment)
    both = json.dumps({**json.loads(rung.bell[1]), **json.loads(rung.call[1])}).encode()
    lacking = json.dumps({**json.loads(rung.call[1]), "attempt": ""}).encode()

    told = [
        refused(door, digested(rung.bell[0], body))
        for body in (b"[1, 2]", both, b'{"task": "t", "address": "a"}', lacking)
    ]

    assert [type(one) for one in told] == [BellMalformed, BellMalformed, BellMalformed, CallMalformed]
    assert "`wake`" in told[1].why and "`attempt`" in told[3].why


def test_an_admitted_body_the_reader_cannot_read_is_malformed_from_each_reader(rung):
    """A body from a sender the door lets in that the reader cannot read is the malformed refusal
    of `bell`, of `call` and of `came`, never another exception.

    Scenario: each with its own digest, a body nested deeper than the reader takes, read by each of
    the three; the bell and then the call munus made, its `counts_until` given more digits than the
    reader reads, each read by its kind's reader and by `came`.

    Expected behavior:
    - the nested body is refused `BellMalformed` by `bell` and `came`, `CallMalformed` by `call`;
    - the long bell is refused `BellMalformed` by `bell` and `came`, the long call `CallMalformed` by
      `call` and `came`, each for its `counts_until`.
    """
    with pytest.raises(RecursionError):
        json.loads(NESTED)
    door = Door(laptop, lambda: rung.moment)
    nested = digested(rung.bell[0], NESTED)

    def long(came: tuple[dict[str, str], bytes]) -> tuple[dict[str, str], bytes]:
        return digested(came[0], json.dumps({**json.loads(came[1]), "counts_until": "9" * 5000}).encode())

    cases = [
        (door.bell, nested, BellMalformed),
        (door.call, nested, CallMalformed),
        (door.came, nested, BellMalformed),
        (door.bell, long(rung.bell), BellMalformed),
        (door.came, long(rung.bell), BellMalformed),
        (door.call, long(rung.call), CallMalformed),
        (door.came, long(rung.call), CallMalformed),
    ]

    for read, came, malformed in cases:
        with pytest.raises(malformed) as raised:
            read(*came)
        assert came is nested or "`counts_until`" in raised.value.why


def test_a_reader_that_gives_up_for_depth_is_its_kind_s_malformed_refusal(rung, monkeypatch):
    """The reader of JSON giving up for depth is the body's kind's malformed refusal, whatever the
    interpreter takes, so the depth is held on every interpreter the client supports.

    Scenario: the door's reader of JSON made to raise `RecursionError`, as Python's raises for a
    body nested past its depth; the bell and the call munus made, each read by its kind's reader
    and by `came`.

    Expected behavior:
    - the bell is refused `BellMalformed` by `bell` and by `came`, the call `CallMalformed` by
      `call` and `BellMalformed` by `came`, whose kind is not yet read;
    - each `why` says that the body cannot be read as JSON.
    """

    def deep(body, *args, **kwargs):
        raise RecursionError("maximum recursion depth exceeded while decoding a JSON array")

    monkeypatch.setattr("munus_client.door.json", SimpleNamespace(loads=deep, dumps=json.dumps))
    door = Door(laptop, lambda: rung.moment)
    cases = [
        (door.bell, rung.bell, BellMalformed),
        (door.came, rung.bell, BellMalformed),
        (door.call, rung.call, CallMalformed),
        (door.came, rung.call, BellMalformed),
    ]

    for read, came, malformed in cases:
        with pytest.raises(malformed) as raised:
            read(*came)
        assert "cannot be read as JSON" in raised.value.why


def test_a_digest_that_is_no_ascii_text_is_refused_as_altered(rung):
    """A `content-digest` whose value holds a character that is not ASCII is no digest of the body,
    so the bell or call is refused as altered, never another exception.

    Scenario: the bell and the call munus made, each with its `content-digest` replaced by
    `sha-256=:é:`; read by its kind's reader and by `came`.

    Expected behavior:
    - the bell is refused `BellAltered` by `bell` and by `came`; the call `CallAltered` by `call`
      and `BellAltered` by `came`; each with status 400.
    """
    door = Door(laptop, lambda: rung.moment)

    def accented(came: tuple[dict[str, str], bytes]) -> tuple[dict[str, str], bytes]:
        return {**came[0], "content-digest": "sha-256=:é:"}, came[1]

    cases = [
        (door.bell, rung.bell, BellAltered),
        (door.came, rung.bell, BellAltered),
        (door.call, rung.call, CallAltered),
        (door.came, rung.call, BellAltered),
    ]

    for read, came, altered in cases:
        with pytest.raises(altered) as raised:
            read(*accented(came))
        assert raised.value.status == 400


def test_a_stale_bell_and_a_stale_call_are_each_refused_by_their_own_refusal(rung):
    """A bell and a call read after their `counts_until` are each refused as stale, by their kind.

    Scenario: the bell and the call munus made, read with `Door.came` by a clock a second past each
    one's `counts_until`.

    Expected behavior:
    - the bell is refused `BellStale`, the call `CallStale`, each with status 409.
    """
    def past(body: bytes) -> Door:
        until = int(json.loads(body)["counts_until"])
        return Door(laptop, lambda: until + 1)

    told = [refused(past(body), (headers, body)) for headers, body in (rung.bell, rung.call)]

    assert [type(one) for one in told] == [BellStale, CallStale]
    assert [one.status for one in told] == [409, 409]


def test_bell_given_a_call_and_call_given_a_bell_answer_as_before(rung):
    """`Door.bell` and `Door.call` read one kind, as before `Door.came`.

    Scenario: the call munus made read by `bell`, and the bell by `call`.

    Expected behavior:
    - `bell` refuses the call `BellMalformed`, for its `hand`; `call` refuses the bell
      `CallMalformed`, for its `wake`.
    """
    door = Door(laptop, lambda: rung.moment)

    with pytest.raises(BellMalformed) as bell:
        door.bell(*rung.call)
    with pytest.raises(CallMalformed) as call:
        door.call(*rung.bell)

    assert (bell.value.why, call.value.why) == ("the bell has no `hand`", "the call has no `wake`")
