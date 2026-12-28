# SPDX-License-Identifier: Apache-2.0
"""A turn's carry across turns, against a server whose clock is held, its calls read through a
proxy: a task shown whose report came to no answer, or that the seat took on, stays held when its
turn ends, and the next turn, taking the carry, shows it again before its attend; a carried task
that has since ended, or was given back, is given up with nothing raised. A turn whose attend's
answers were lost ends by that attend alone, settled through its client's `again`, whatever an
earlier one raised, or at its next end where another client settled it, and then carries as after a
clean end, its client keeping nothing of it; and only a turn no pull opened ends quietly where the
plane does not know it. A task still owed when its turn ends is carried, and a task whose read is
refused stays."""

from __future__ import annotations

import json
import uuid

import pytest
from turns import beside, calls, sent, through

from munus_client.errors import Unreachable, Unsure
from munus_client.reasons import NoSuchTurn, TurnEnded

#: More answers than a test's calls, for a proxy to lose every one.
EVERY = 10**6


def test_a_task_whose_report_got_no_answer_is_carried_and_ends_at_the_next_turn_s_close(held):
    """A turn's end stops reporting at the first report that comes to no answer, and attends: what
    it did not report stays held, never ended unreported, and the next turn, taking the carry, hands
    it back shown before its cursors and attend end it.

    Scenario: ana sends bo three tasks, and he takes them; his first turn, through a proxy that
    closes the connection of each cursor of the second, pulls the three, and returns, answering
    nothing; the proxy then passes every call, and a second turn at his seat takes the first's
    carry, ends, then ends again.

    Expected behavior:
    - the first turn ends by the first's cursor, the second's, tried until the client's deadline,
      and its attend: no cursor of the third;
    - after it, the first task reads completed by attention, the others `taken`, and the carry names
      the two;
    - the second turn's first end pulls the two and hands them back, with ana's messages, making
      no cursor and no attend, and the turn, still open, carries nothing;
    - its second end reports a cursor for each and attends; the two read completed by attention, and
      that turn carries nothing.
    """
    ana, seat, at, (first, second, third) = sent(held, taken=3, texts=("first", "second", "third"))
    proxy, bo = through(held, at)
    proxy.refuses = ('"cursor"', f'"{second}"')
    try:
        with bo.turn(at) as before:
            before.pull([first, second, third])
            mark = len(proxy.bodies)
        ending = calls(proxy.bodies[mark:])
        proxy.refuses = ()
        found = [ana.read_task(seat, task)["task"] for task in (first, second, third)]
        carry = before.carried()
        after = bo.turn(at, carry=carry)
        mark = len(proxy.bodies)
        handed = after.end()
        between = len(proxy.bodies)
        unended = after.carried()
        again = after.end()
        last = len(proxy.bodies)
        left = after.carried()
    finally:
        proxy.close()
    ended = [ana.read_task(seat, task)["task"] for task in (second, third)]

    assert (ending[0], ending[-1]) == (("cursor", [first]), ("attend", [before.name]))
    assert set(map(str, ending[1:-1])) == {str(("cursor", [second]))}
    assert (found[0]["ending"], found[0]["detail"]) == ("completed", "attention")
    assert [task["position"] for task in found[1:]] == ["taken", "taken"]
    assert carry == [second, third]
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(second, "second"), (third, "third")]
    assert calls(proxy.bodies[mark:between]) == [("pull", [second, third])]
    assert unended == []
    assert again == []
    assert calls(proxy.bodies[between:last]) == [
        ("cursor", [second]),
        ("cursor", [third]),
        ("attend", [after.name]),
    ]
    assert left == []
    assert [(task["ending"], task["detail"]) for task in ended] == [("completed", "attention")] * 2


def test_a_carried_task_that_has_ended_or_was_given_back_is_given_up_quietly(held):
    """A carried task no longer held, ended or given back since, is refused and given up, and the
    turn ends with nothing raised and nothing carried.

    Scenario: ana sends bo three tasks, and he takes them; his first turn, through a proxy that
    loses nothing, pulls the three, takes the second and the third on by a report of work on each,
    and returns; ana then cancels the second, and bo gives the third back to his seat; a second turn takes the
    first's carry, and returns.

    Expected behavior:
    - the carry names the second and the third;
    - the second turn's close raises nothing: it pulls both, refused, then each alone, refused, and
      its attend finds a turn the plane never opened;
    - the second turn carries nothing; the third waits for a holder.
    """
    ana, seat, at, (first, second, third) = sent(held, taken=3, texts=("first", "second", "third"))
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as before:
            before.pull([first, second, third])
            for task in (second, third):
                bo.act({"act": "report", "as": {"seat": at}, "declared": [["task", task]]})
        carry = before.carried()
        ana.act({"act": "cancel", "as": {"seat": seat}, "declared": [["task", second]]})
        bo.release(at, task=third)
        mark = len(proxy.bodies)
        with bo.turn(at, carry=carry) as after:
            pass
        last = len(proxy.bodies)
        left = after.carried()
    finally:
        proxy.close()

    assert carry == [second, third]
    assert calls(proxy.bodies[mark:last]) == [
        ("pull", [second, third]),
        ("pull", [second]),
        ("pull", [third]),
        ("attend", [after.name]),
    ]
    assert after.ended
    assert left == []
    assert ana.read_task(seat, third)["task"]["position"] == "waiting"


def test_a_turn_whose_attend_was_settled_through_again_carries_and_the_next_turn_ends_it_seen(held):
    """An opened turn whose attend lands but whose answers are lost past the deadline counts as
    ended once `Client.again` has settled that attend, and carries what stays held; a further end
    answers from that record, and the next turn shows the carried task before its attend ends it.

    Scenario: ana sends bo two tasks, and he takes them; his first turn pulls the two, and ends
    through a proxy that loses every answer past the client's deadline, the first's cursor's among
    them, so that the second's is never sent; with answers passing again, he sends the attend's
    retry again through his client, reads the turn's carry, and ends the turn once more; a second
    turn at his seat takes the carry, ends, then ends again.

    Expected behavior:
    - the first end raises `Unsure`, and `again` answers the receipt of that attend's own id;
    - the first task reads completed by attention, and the carry names the second alone;
    - the further end answers nothing and sends nothing;
    - the second turn's first end hands the second back, with ana's message; its second end ends
      it, completed by attention, and that turn carries nothing.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        before = bo.turn(at)
        before.pull([first, second])
        proxy.lose = EVERY
        with pytest.raises(Unsure) as unsure:
            before.end()
        proxy.lose = 0
        receipt = bo.again(unsure.value.retry)
        carry = before.carried()
        mark = len(proxy.bodies)
        settled = before.end()
        between = len(proxy.bodies)
        after = bo.turn(at, carry=carry)
        handed = after.end()
        again = after.end()
        left = after.carried()
    finally:
        proxy.close()
    ended, held_on = (ana.read_task(seat, task)["task"] for task in (first, second))

    assert receipt["id"] == unsure.value.retry.id
    assert (ended["ending"], ended["detail"]) == ("completed", "attention")
    assert carry == [second]
    assert settled == []
    assert proxy.bodies[mark:between] == []
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(second, "second")]
    assert again == []
    assert left == []
    assert (held_on["ending"], held_on["detail"]) == ("completed", "attention")


def test_an_attend_settled_by_its_client_after_an_again_refused_counts_the_turn_ended(held):
    """An attend left unsure that the turn's client settles counts the turn as ended even where an
    earlier `again` of it raised: the client watches it until a receipt comes.

    Scenario: ana sends bo two tasks, and he takes them; his turn pulls the two, and ends through a
    proxy that loses every answer past the client's deadline, the first's cursor's among them, so
    that the second's is never sent; with answers passing again, but each call passed on with a
    token the server did not issue, he sends the attend's retry again through his client; with his
    own token passing again, he sends it again; he reads the turn's carry, and ends the turn once
    more.

    Expected behavior:
    - the first `again` raises `Unsure`, as a retry may have landed before, and the second answers
      the receipt of the attend's own id;
    - the turn has ended, and the carry names the second alone;
    - the further end answers nothing and sends nothing.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        before = bo.turn(at)
        before.pull([first, second])
        proxy.lose = EVERY
        with pytest.raises(Unsure) as unsure:
            before.end()
        proxy.lose = 0
        retry = unsure.value.retry
        proxy.token = "not-issued-by-this-server"
        with pytest.raises(Unsure):
            bo.again(retry)
        proxy.token = None
        receipt = bo.again(retry)
        ended = before.settled()
        carry = before.carried()
        mark = len(proxy.bodies)
        settled = before.end()
        between = len(proxy.bodies)
    finally:
        proxy.close()

    assert (receipt["id"], receipt["digest"]) == (retry.id, retry.digest)
    assert ended is True
    assert carry == [second]
    assert settled == []
    assert proxy.bodies[mark:between] == []


def test_an_attend_another_client_settled_ends_the_turn_at_its_next_end_sent_once_more(held):
    """An attend left unsure that another client sends again is not in the turn's client's record:
    the turn counts as ended at its next end, which sends the attend once more, and then carries.

    Scenario: ana sends bo two tasks, and he takes them; his turn pulls the two, and ends through a
    proxy that loses every answer past the client's deadline, the first's cursor's among them, so
    that the second's is never sent; with answers passing again, another client of his, through the
    same proxy, sends the attend's retry again; he reads the turn's carry, ends the turn once more,
    and reads its carry again.

    Expected behavior:
    - the other client's `again` answers the receipt of the attend's own id;
    - before the further end, the turn has not ended and carries nothing;
    - the further end answers nothing and sends the retry's bytes once, and no new attend;
    - the turn has ended, the carry names the second alone, and the first reads completed by
      attention.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    other = beside(held, proxy, at)
    try:
        before = bo.turn(at)
        before.pull([first, second])
        proxy.lose = EVERY
        with pytest.raises(Unsure) as unsure:
            before.end()
        proxy.lose = 0
        retry = unsure.value.retry
        receipt = other.again(retry)
        ended = before.settled()
        unended = before.carried()
        mark = len(proxy.bodies)
        settled = before.end()
        between = len(proxy.bodies)
        carry = before.carried()
    finally:
        proxy.close()
    found = ana.read_task(seat, first)["task"]

    assert (receipt["id"], receipt["digest"]) == (retry.id, retry.digest)
    assert ended is False
    assert unended == []
    assert settled == []
    assert proxy.bodies[mark:between] == [retry.body]
    assert before.ended
    assert carry == [second]
    assert (found["ending"], found["detail"]) == ("completed", "attention")


def test_a_client_keeps_nothing_of_a_turn_that_has_ended_nor_of_an_act_no_turn_watches(held):
    """The client's record of an attend left unsure lasts until its turn has ended, and holds only
    what a turn watches: an act left unsure outside a turn leaves nothing in it.

    Scenario: ana sends bo three tasks, and he takes them; one turn of his pulls the first, and
    another the second, each ending through a proxy that loses every answer past the client's
    deadline; then he answers the third, its answers lost too. With answers passing again, he sends
    the first turn's attend again through his client and reads that turn's carry; ends the second
    turn once more; and sends the answer's retry again. Then he sends each attend's retry again
    once more.

    Expected behavior:
    - the answer raises `Unsure`, and its `again` answers the receipt of its own id;
    - both turns have ended;
    - the client holds no receipt of either attend, nor of the answer, even after each attend is
      sent again once more.
    """
    ana, seat, at, (first, second, third) = sent(held, taken=3, texts=("first", "second", "third"))
    proxy, bo = through(held, at)
    try:
        turns, retries = [], []
        for task in (first, second):
            turn = bo.turn(at)
            turn.pull([task])
            proxy.lose = EVERY
            with pytest.raises(Unsure) as unsure:
                turn.end()
            proxy.lose = 0
            turns.append(turn)
            retries.append(unsure.value.retry)
        proxy.lose = EVERY
        with pytest.raises(Unsure) as unsure:
            bo.answer(at, third, "lost")
        proxy.lose = 0
        answered = unsure.value.retry
        bo.again(retries[0])
        turns[0].carried()
        turns[1].end()
        receipt = bo.again(answered)
        kept = [bo.settled(retry.id) for retry in (*retries, answered)]
        for retry in retries:
            bo.again(retry)
        kept_after = [bo.settled(retry.id) for retry in retries]
    finally:
        proxy.close()

    assert receipt["id"] == answered.id
    assert [turn.ended for turn in turns] == [True, True]
    assert kept == [None, None, None]
    assert kept_after == [None, None]


def test_an_attend_left_unsure_is_sent_again_by_a_further_end_and_never_once_settled(held):
    """A turn whose attend was left unsure ends by that attend alone: a further end sends its retry
    again, byte for byte, where nothing has settled it, and sends nothing where `Client.again`
    has.

    Scenario: ana sends bo two tasks, and he takes them; one turn of his pulls the first, and
    another the second, each ending through a proxy that loses every answer past the client's
    deadline; with answers passing again, the first turn's attend is sent again through his
    client, and each turn is ended once more.

    Expected behavior:
    - each first end raises `Unsure`;
    - the first turn's further end sends nothing; the second's sends its attend's retry, the same
      bytes, and no new attend;
    - both turns have ended, and both tasks read completed by attention.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        turns, retries = [], []
        for task in (first, second):
            turn = bo.turn(at)
            turn.pull([task])
            proxy.lose = EVERY
            with pytest.raises(Unsure) as unsure:
                turn.end()
            proxy.lose = 0
            turns.append(turn)
            retries.append(unsure.value.retry)
        bo.again(retries[0])
        sent_by = []
        for turn in turns:
            mark = len(proxy.bodies)
            turn.end()
            sent_by.append(proxy.bodies[mark:])
    finally:
        proxy.close()

    assert sent_by == [[], [retries[1].body]]
    assert [turn.ended for turn in turns] == [True, True]
    for task in (first, second):
        found = ana.read_task(seat, task)["task"]
        assert (found["ending"], found["detail"]) == ("completed", "attention")


def test_an_opened_turn_the_plane_does_not_know_raises_and_one_never_opened_ends_quietly(held):
    """`no_such_turn` ends quietly only a turn that no pull opened, which the plane cannot know: an
    opened turn the plane no longer knows raises it, its end left undone.

    Scenario: ana sends bo two tasks, and he takes them; two turns of his share one name, the
    first pulling the first task and the second the second; the first ends; then the second ends.
    A third turn, which pulls nothing, ends.

    Expected behavior:
    - the second turn's end raises `NoSuchTurn`, the turn opened and not ended;
    - the third's end answers nothing and raises nothing, the turn never opened and ended.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        name = "t-" + uuid.uuid4().hex
        one, other = bo.turn(at, name=name), bo.turn(at, name=name)
        one.pull([first])
        other.pull([second])
        one.end()
        with pytest.raises(NoSuchTurn):
            other.end()
        never = bo.turn(at)
        quiet = never.end()
    finally:
        proxy.close()

    assert (other.opened, other.ended) == (True, False)
    assert quiet == []
    assert (never.opened, never.ended) == (False, True)


def test_a_task_still_owed_when_its_turn_ends_is_carried(held):
    """A task a failed pull owed is carried when the turn ends before the duty could pull it again,
    as a task shown is.

    Scenario: bo's turn pulls the first task through a proxy that loses every answer; the clock
    then moves past the hour from that pull; the proxy passes answers, and the turn ends, its duty
    refused `turn_ended`; bo reads the turn's carry.

    Expected behavior:
    - the end raises `TurnEnded`, and the turn says it has ended;
    - the carry names the first task.
    """
    _, _, at, (task, _) = sent(held)
    proxy, bo = through(held, at, lose=EVERY)
    turn = bo.turn(at)
    try:
        with pytest.raises(Unreachable):
            turn.pull([task])
        held.moved(held.now() + 3_601)
        proxy.lose = 0
        with pytest.raises(TurnEnded):
            turn.end()
        carry = turn.carried()
    finally:
        proxy.close()

    assert turn.ended
    assert carry == [task]


#: The wire's refusal `not_held`, as a problem's body.
NOT_HELD = json.dumps(
    {
        "type": "https://w3id.org/munus/reasons/not_held",
        "status": 409,
        "title": "A refusal.",
        "code": "refused",
        "reason": "not_held",
        "details": {},
        "fix": "Read the server's reasons.",
    }
).encode()


def test_a_carried_task_whose_read_is_refused_stays_in_the_carry(held):
    """A carried task whose read is refused stays in the carry: the refusal says nothing of where
    the task is.

    Scenario: ana sends bo two tasks, and he takes them; his turn, through a proxy, pulls the
    second, then the first, and returns, answering nothing; the proxy then answers the next call
    in its place with the wire's refusal `not_held`, and bo reads the turn's carry.

    Expected behavior:
    - the carry reads the second, refused, then the first, which has ended;
    - the carry names the second.
    """
    _, _, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as turn:
            turn.pull([second])
            turn.pull([first])
        proxy.instead = (
            b"HTTP/1.1 409 Conflict\r\ncontent-type: application/problem+json\r\n"
            + f"content-length: {len(NOT_HELD)}\r\n\r\n".encode()
            + NOT_HELD
        )
        proxy.lose = 1
        mark = len(proxy.bodies)
        carry = turn.carried()
    finally:
        proxy.close()

    assert calls(proxy.bodies[mark:]) == [("read", [second]), ("read", [first])]
    assert carry == [second]
