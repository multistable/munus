# SPDX-License-Identifier: Apache-2.0
"""A turn's duty before it attends, against a server whose clock is held, its calls read through
a proxy: a turn whose pull went unanswered, or failed after an attempt that may have reached the
plane, a refusal on a later attempt among them, or that took again a task it fetched, a take whose
answer was lost counting, pulls again before it attends, and one whose pull sent nothing owes
nothing; a task those pulls list that its caller
was never shown is handed back, with no cursor and no attend, even by an end after one that
raised; each task no longer held is given up a task at a time; and a turn past its line is
told."""

from __future__ import annotations

import http.client
import json
from collections.abc import Callable

import pytest
from proxy import Proxy
from turns import beside, calls, sent, through

from munus_client import NotTheShape, Unauthenticated, UnseenTasks, Unreachable, Unsure
from munus_client.reasons import NotHeld, TurnEnded


def test_a_task_an_unanswered_pull_fetched_is_handed_back_before_any_cursor_or_attend(held):
    """A task the duty's pull lists that the caller was never shown is handed back, and ends only
    once the caller has handled it.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer, so the pull
    raises `Unreachable`; the proxy then passes answers; the turn ends, then answers what it was
    handed, and ends again.

    Expected behavior:
    - the first end pulls the task again and hands it back, with ana's message, making no cursor
      and no attend;
    - after the answer, the second end attends, reporting no cursor, and hands back nothing.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        turn = bo.turn(at)
        with pytest.raises(Unreachable):
            turn.pull([task])
        proxy.lose = 0
        mark = len(proxy.bodies)
        handed = turn.end()
        between = len(proxy.bodies)
        turn.answer(task, "done")
        again = turn.end()
    finally:
        proxy.close()

    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(task, "first")]
    assert calls(proxy.bodies[mark:between]) == [("pull", [task])]
    assert again == []
    assert calls(proxy.bodies[between:]) == [("answer", [task]), ("attend", [turn.name])]


def test_a_turn_as_a_context_raises_unseen_tasks_and_stays_open(held):
    """A turn whose context closes on tasks its caller was never shown raises `UnseenTasks`, the
    turn still open.

    Scenario: bo's turn, as a context, pulls the first task through a proxy that loses every
    answer; the proxy then passes answers, and the body returns.

    Expected behavior:
    - the close raises `UnseenTasks`, carrying the task and the turn;
    - a pull in that turn is still answered.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        with pytest.raises(UnseenTasks) as unseen:
            with bo.turn(at) as turn:
                with pytest.raises(Unreachable):
                    turn.pull([task])
                proxy.lose = 0
    finally:
        proxy.close()

    assert [shown["task"] for shown in unseen.value.tasks] == [task]
    assert unseen.value.turn is turn and not turn.ended
    assert held.client(at.removeprefix("agent/")).pull(at, turn.name, [task])["turn"] == turn.name


def test_a_turn_that_took_again_a_task_it_fetched_pulls_it_again_before_it_attends(held):
    """A turn that gave back a task it fetched and took it again names it in a pull before
    `attend`.

    Scenario: bo's turn, through a proxy that loses nothing, pulls the first task, releases it,
    takes it again, and returns.

    Expected behavior:
    - the calls are the pull, the release, the take, a pull of that task again, the cursor through
      it, and the attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            turn.release(task)
            turn.take(task)
    finally:
        proxy.close()

    assert calls(proxy.bodies) == [
        ("pull", [task]),
        ("release", [task]),
        ("take", [task]),
        ("pull", [task]),
        ("cursor", [task]),
        ("attend", [turn.name]),
    ]


def test_a_take_again_whose_answer_was_lost_is_owed_to_the_duty(held):
    """A take of a fetched task whose answer was lost counts as held, and is pulled again before
    `attend`; given back before that take, it is reported by no cursor, as the take may not have
    landed.

    Scenario: bo's turn pulls the first task and releases it; its take of it again goes through a
    proxy that loses every answer, so the take raises `Unsure`; the proxy then passes answers, and
    the body returns.

    Expected behavior:
    - after the proxy passes answers, the calls are a pull of the task again and the attend: no
      cursor of the task.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([task])
            turn.release(task)
            proxy.lose = 1_000_000
            with pytest.raises(Unsure):
                turn.take(task)
            proxy.lose = 0
            mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [task]), ("attend", [turn.name])]


def test_the_duty_gives_up_each_task_no_longer_held_a_task_at_a_time(held):
    """A duty's pull refused `not_held` is made again a task at a time, giving up each refused.

    Scenario: bo's turn pulls both tasks through a proxy that loses every answer; ana then cancels
    the first; the proxy passes answers, and the turn ends.

    Expected behavior:
    - the end pulls both, refused; the first alone, refused; the second alone, answered;
    - it hands back the second, which the caller was never shown.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        turn = bo.turn(at)
        with pytest.raises(Unreachable):
            turn.pull([first, second])
        ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", first]]})
        proxy.lose = 0
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [first, second]), ("pull", [first]), ("pull", [second])]
    assert [shown["task"] for shown in handed] == [second]


def test_what_a_duty_listed_before_a_pull_that_raised_is_handed_back_by_the_next_end(held):
    """What a duty's answered pull lists stays on the turn when a later pull of the same duty comes
    to no answer, so the next end hands it back and ends nothing unseen.

    Scenario: ana sends bo three tasks, and he takes them; his turn, through a proxy, pulls the
    third, answered, then the first and the second, whose answer is lost; ana cancels the second;
    the turn ends, the proxy answering the duty's pull of both, refused, and its pull of the first
    alone, then losing every answer, so that its pull of the second alone raises; the proxy then
    passes answers, and the turn ends again.

    Expected behavior:
    - the first end raises `Unreachable`;
    - the second end pulls only the second task, refused, making no cursor and no attend, and
      hands back the first, with ana's message, the turn still open;
    - the first still reads `taken`.
    """
    ana, seat, at, (first, second, third) = sent(held, taken=3, texts=("first", "second", "third"))
    proxy, bo = through(held, at)
    try:
        turn = bo.turn(at)
        turn.pull([third])
        proxy.lose = 1_000_000
        with pytest.raises(Unreachable):
            turn.pull([first, second])
        ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", second]]})
        proxy.passing = 2
        with pytest.raises(Unreachable):
            turn.end()
        proxy.lose = 0
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert {(name, tuple(named)) for name, named in calls(proxy.bodies[mark:])} == {("pull", (second,))}
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(first, "first")]
    assert not turn.ended
    assert ana.read_task(seat, first)["task"]["position"] == "taken"


def test_a_turn_past_its_line_after_an_end_that_raised_is_told_turn_ended(held):
    """A turn whose duty learns it has ended raises `TurnEnded`, though an earlier end that raised
    left something listed to hand back.

    Scenario: ana sends bo three tasks, and he takes them; his turn pulls all three through a proxy
    that loses every answer; ana cancels the second; the turn ends, the proxy answering the duty's
    pull of all three, refused, and its pull of the first alone, then losing every answer, so that
    its pull of the second alone raises; the clock moves past the hour from the first pull; the
    proxy passes answers, and the turn ends again.

    Expected behavior:
    - the first end raises `Unreachable`;
    - the second raises `TurnEnded`, its last call the attend, and the turn says it has ended.
    """
    ana, seat, at, (first, second, third) = sent(held, taken=3, texts=("first", "second", "third"))
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        turn = bo.turn(at)
        with pytest.raises(Unreachable):
            turn.pull([first, second, third])
        ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", second]]})
        proxy.passing = 2
        with pytest.raises(Unreachable):
            turn.end()
        held.moved(held.now() + 3_601)
        proxy.lose = 0
        mark = len(proxy.bodies)
        with pytest.raises(TurnEnded):
            turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:])[-1] == ("attend", [turn.name])
    assert turn.ended


def test_a_turn_past_its_line_with_a_pull_owed_is_told_turn_ended(held):
    """A turn past its line whose duty owed a pull raises `TurnEnded` as it closes, as one that
    owed nothing does.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
    then moves past the hour from that pull; the proxy passes answers, and the body returns.

    Expected behavior:
    - after the proxy passes answers, the calls are the pull again, refused, and the attend,
      refused;
    - the close raises `TurnEnded`, and the turn says it has ended.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=1_000_000)
    try:
        with pytest.raises(TurnEnded):
            with bo.turn(at) as turn:
                with pytest.raises(Unreachable):
                    turn.pull([task])
                held.moved(held.now() + 3_601)
                proxy.lose = 0
                mark = len(proxy.bodies)
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [task]), ("attend", [turn.name])]
    assert turn.ended


def minting(held, failing: dict[int, BaseException | str]) -> Callable[[], str]:
    """An issuer that, at each read numbered in `failing` from 1, raises what it holds there or
    gives the text it holds, and otherwise gives the server's own token."""
    reads: list[int] = []

    def mint() -> str:
        reads.append(1)
        given = failing.get(len(reads), held.token)
        if isinstance(given, BaseException):
            raise given
        return given

    return mint


def test_a_pull_whose_answer_was_lost_then_whose_issuer_raises_is_owed_to_the_duty(held):
    """An attempt of a pull that reached the plane may have fetched what it named, so the pull owes
    it, though a later attempt of the same call failed another way.

    Scenario: bo's turn pulls the first task through a proxy that loses the first answer; the
    issuer raises at the next read; the caller catches it, and ends the turn.

    Expected behavior:
    - the pull raises the issuer's error;
    - the end pulls the task again and hands it back, with ana's message, making no cursor and no
      attend, the turn still open.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    down = ConnectionError("the issuer is down")
    bo = beside(held, proxy, at, minting(held, {2: down}))
    try:
        turn = bo.turn(at)
        with pytest.raises(ConnectionError) as raised:
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert raised.value is down
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(task, "first")]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]
    assert not turn.ended


def test_a_pull_whose_answer_was_lost_then_interrupted_is_owed_to_the_duty(held):
    """An interrupt ends a call as any error does: a pull whose earlier attempt may have reached the
    plane owes what it named, though an interrupt ended it.

    Scenario: bo's turn pulls the first task through a proxy that loses the first answer; the
    issuer raises `KeyboardInterrupt` at the next read; the caller catches it, and ends the turn.

    Expected behavior:
    - the pull raises that very interrupt;
    - the end pulls the task again and hands it back, making no cursor and no attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    stopped = KeyboardInterrupt()
    bo = beside(held, proxy, at, minting(held, {2: stopped}))
    try:
        turn = bo.turn(at)
        with pytest.raises(KeyboardInterrupt) as raised:
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert raised.value is stopped
    assert [shown["task"] for shown in handed] == [task]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def test_a_pull_interrupted_while_its_answer_is_read_is_owed_to_the_duty(held, monkeypatch):
    """An interrupt that comes while the client reads an attempt's answer ends a pull whose request
    reached the plane, so the pull owes what it named, though its first attempt was its only one.

    Scenario: bo's turn pulls the first task through a proxy that passes the call on; the server
    fetches the task and answers; the library's reading of that answer raises `KeyboardInterrupt`,
    once; the caller catches it, and ends the turn.

    Expected behavior:
    - the pull raises that very interrupt;
    - the end pulls the task again and hands it back, making no cursor and no attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=0)
    bo = beside(held, proxy, at)
    stopped = KeyboardInterrupt()
    reading = http.client.HTTPConnection.getresponse
    interrupted: list[KeyboardInterrupt] = []

    def interrupting(connection: http.client.HTTPConnection) -> http.client.HTTPResponse:
        answered = reading(connection)
        if not interrupted:
            interrupted.append(stopped)
            answered.close()
            raise stopped
        return answered

    monkeypatch.setattr(http.client.HTTPConnection, "getresponse", interrupting)
    try:
        turn = bo.turn(at)
        with pytest.raises(KeyboardInterrupt) as raised:
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert raised.value is stopped
    assert calls(proxy.bodies[:mark]) == [("pull", [task])]
    assert [shown["task"] for shown in handed] == [task]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def answering(status: str, kind: str, body: bytes) -> bytes:
    """A whole HTTP answer of `status`, its body `body` of the type `kind`."""
    head = f"HTTP/1.1 {status}\r\ncontent-type: {kind}\r\ncontent-length: {len(body)}\r\nconnection: close\r\n\r\n"
    return head.encode() + body


#: What the proxy answers in place of an answer to a call it passed on, the issuer's reads that
#: raise, and what the pull raises: a 200 holding no `pull`, a 200 that is a number and no object,
#: and a redirect, each ending the call;
#: a 503 problem of code `transient`, tried again at a read of the issuer that raises.
DOWN = ConnectionError("the issuer is down")
INSTEAD = [
    pytest.param(answering("200 OK", "application/json", b"{}"), {}, NotTheShape, id="200-no-pull"),
    pytest.param(answering("200 OK", "application/json", b"5"), {}, NotTheShape, id="200-a-number"),
    pytest.param(answering("302 Found", "text/plain", b""), {}, NotTheShape, id="302"),
    pytest.param(
        answering(
            "503 Service Unavailable",
            "application/problem+json",
            json.dumps({"status": 503, "code": "transient", "reason": "busy"}).encode(),
        ),
        {2: DOWN},
        ConnectionError,
        id="503-transient",
    ),
]


@pytest.mark.parametrize(("instead", "failing", "raising"), INSTEAD)
def test_a_pull_answered_not_its_answer_after_the_call_was_passed_on_is_owed_to_the_duty(
    held, instead, failing, raising
):
    """An attempt answered with anything but a refusal or a 401 was sent and may have reached the
    plane, so the pull owes what it named, whatever then ended it.

    Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
    in its place a 200 holding no `pull`, a 200 of `5`, a redirect, or a 503 problem of code
    `transient`, after which the issuer raises at its next read; the caller catches what the pull
    raises, and ends the turn.

    Expected behavior:
    - the pull raises `NotTheShape` (for the 200s and the redirect), or the issuer's error;
    - the end pulls the task again and hands it back, making no cursor and no attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    proxy.instead = instead
    bo = beside(held, proxy, at, minting(held, failing))
    try:
        turn = bo.turn(at)
        with pytest.raises(raising):
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[:mark]) == [("pull", [task])]
    assert [shown["task"] for shown in handed] == [task]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def test_a_pull_answered_200_with_a_pull_that_shows_nothing_is_owed_to_the_duty(held):
    """A 200 whose `pull` shows nothing the client can read ends a pull the plane answered, so the
    pull owes what it named, as one answered with no `pull` does.

    Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
    in its place a 200 of `{"pull": {}}`; the caller catches what the pull raises, and ends the
    turn.

    Expected behavior:
    - the pull raises `NotTheShape`;
    - the end pulls the task again and hands it back, making no cursor and no attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    proxy.instead = answering("200 OK", "application/json", b'{"pull": {}}')
    bo = beside(held, proxy, at)
    try:
        turn = bo.turn(at)
        with pytest.raises(NotTheShape):
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[:mark]) == [("pull", [task])]
    assert [shown["task"] for shown in handed] == [task]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def test_a_duty_s_pull_answered_200_whose_pull_shows_no_list_is_not_the_shape(held):
    """The duty's pull reads the list its answer shows, as a turn's pull does: a 200 whose `pull`
    holds no list there raises `NotTheShape`, never a bare error.

    Scenario: bo's turn pulls the first task through a proxy that passes each call on, then
    answers in its place a 200 of `{"pull": {"shown": 5}}`; the caller catches what the pull
    raises, and ends the turn, whose duty pulls the task again.

    Expected behavior:
    - the pull and the end each raise `NotTheShape`, of status 200 and that object;
    - the end's one call is the duty's pull of the task.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=2)
    body = b'{"pull": {"shown": 5}}'
    proxy.instead = answering("200 OK", "application/json", body)
    bo = beside(held, proxy, at)
    try:
        turn = bo.turn(at)
        with pytest.raises(NotTheShape) as pulled:
            turn.pull([task])
        mark = len(proxy.bodies)
        with pytest.raises(NotTheShape) as ended:
            turn.end()
    finally:
        proxy.close()

    shapes = [(raised.value.status, json.loads(raised.value.body)) for raised in (pulled, ended)]
    assert shapes == [(200, json.loads(body))] * 2
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def test_a_pull_answered_a_pull_that_shows_an_empty_list_shows_nothing(held):
    """An empty list is a list: a turn's pull answered a 200 whose `pull` shows no task reads as
    nothing shown, and raises nothing.

    Scenario: bo's turn pulls the first task through a proxy that passes the call on, then answers
    in its place a 200 of `{"pull": {"turn": "t", "shown": []}}`.

    Expected behavior:
    - the pull answers that `pull`, its `shown` empty;
    - the turn has shown nothing.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    proxy.instead = answering("200 OK", "application/json", b'{"pull": {"turn": "t", "shown": []}}')
    bo = beside(held, proxy, at)
    try:
        turn = bo.turn(at)
        kept = turn.pull([task])
    finally:
        proxy.close()

    assert (kept, turn.shown) == ({"turn": "t", "shown": []}, [])


def test_a_duty_s_pull_answered_a_pull_that_shows_an_empty_list_goes_on_to_attend(held):
    """The duty's pull reads an empty list as nothing listed: the turn goes on from it to its
    attend, as one whose pull showed nothing does.

    Scenario: bo's turn pulls the first task through a proxy that passes each call on, answers the
    pull in its place a 200 of `{}`, so the pull raises and owes the task, then answers every later
    call a 200 of `{"pull": {"turn": "t", "shown": []}}`; the caller ends the turn, whose duty pulls
    the task again.

    Expected behavior:
    - the end raises `Unsure`, the attend it made answered no receipt, never `NotTheShape`;
    - the end's first call is the duty's pull of the task, and its next the turn's attend: the
      duty's pull raised nothing.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=10**6)
    proxy.instead = answering("200 OK", "application/json", b"{}")
    empty = answering("200 OK", "application/json", b'{"pull": {"turn": "t", "shown": []}}')
    proxy.before[2] = lambda: setattr(proxy, "instead", empty)
    bo = beside(held, proxy, at)
    try:
        turn = bo.turn(at)
        with pytest.raises(NotTheShape):
            turn.pull([task])
        mark = len(proxy.bodies)
        with pytest.raises(Unsure):
            turn.end()
    finally:
        proxy.close()

    assert [name for name, _ in calls(proxy.bodies[mark:])][:2] == ["pull", "attend"]


def test_a_pull_whose_answer_was_lost_then_answered_401_twice_is_owed_to_the_duty(held):
    """A pull owes what it named once an attempt of it may have reached the plane, whatever then
    ended the call: so too a second 401.

    Scenario: bo's issuer gives the server's own token, then twice one the server never issued,
    then its own again; his turn pulls the first task through a proxy that loses the first answer,
    and ends.

    Expected behavior:
    - the pull raises `Unauthenticated`;
    - the end pulls the task again and hands it back, making no cursor and no attend.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=1)
    unissued = "dev_" + "0" * 32
    bo = beside(held, proxy, at, minting(held, {2: unissued, 3: unissued}))
    try:
        turn = bo.turn(at)
        with pytest.raises(Unauthenticated):
            turn.pull([task])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert [shown["task"] for shown in handed] == [task]
    assert calls(proxy.bodies[mark:]) == [("pull", [task])]


def test_a_pull_refused_after_an_attempt_whose_answer_was_lost_is_owed_to_the_duty(held):
    """A refusal says only that its own attempt fetched nothing: an earlier attempt of the same
    call, whose answer was lost, may have fetched what it named.

    Scenario: bo's turn pulls both tasks through a proxy that loses the first answer; ana cancels
    the second before the next attempt, which is refused `not_held`; the turn ends.

    Expected behavior:
    - the pull raises `NotHeld`;
    - the end pulls both, refused; the first alone, answered; the second alone, refused, and given
      up; it hands back the first, with ana's message.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy = Proxy(held.api, lose=1)
    proxy.before[2] = lambda: ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", second]]})
    bo = beside(held, proxy, at)
    try:
        turn = bo.turn(at)
        with pytest.raises(NotHeld):
            turn.pull([first, second])
        mark = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("pull", [first, second]), ("pull", [first]), ("pull", [second])]
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(first, "first")]


@pytest.mark.parametrize("down", [ConnectionError("the issuer is down"), KeyboardInterrupt()])
def test_a_pull_whose_issuer_raises_before_anything_is_sent_owes_nothing(held, down):
    """A pull that sent nothing fetched nothing, and owes nothing, an interrupt as any error.

    Scenario: bo's issuer raises a `ConnectionError`, or a `KeyboardInterrupt`, at its first read,
    then gives the server's own token; his turn pulls the first task through a proxy, and ends.

    Expected behavior:
    - the pull raises that very error, and the proxy passed no call;
    - the end makes the attend alone, and the turn has ended.
    """
    _, _, at, (task, _) = sent(held)
    proxy = Proxy(held.api, lose=0)
    bo = beside(held, proxy, at, minting(held, {1: down}))
    try:
        turn = bo.turn(at)
        with pytest.raises(type(down)) as raised:
            turn.pull([task])
        passed = len(proxy.bodies)
        handed = turn.end()
    finally:
        proxy.close()

    assert raised.value is down and passed == 0
    assert handed == []
    assert calls(proxy.bodies) == [("attend", [turn.name])]
    assert turn.ended
