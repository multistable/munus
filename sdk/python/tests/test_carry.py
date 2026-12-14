# SPDX-License-Identifier: Apache-2.0
"""A turn's carry across turns, against a server whose clock is held, its calls read through a
proxy: a task shown after the cursor's stays held when its turn ends, and the next turn, taking
the carry, shows it again before its attend ends it; a carried task that has since ended, or was
given back, is given up with nothing raised. A turn whose attend's answers were lost ends by that
attend alone, settled through `again`, and then carries as after a clean end; and only a turn no
pull opened ends quietly where the plane does not know it."""

from __future__ import annotations

import uuid

import pytest
from turns import calls, sent, through

from munus_client.errors import Unsure
from munus_client.reasons import NoSuchTurn

#: More answers than a test's calls, for a proxy to lose every one.
EVERY = 10**6


def test_a_task_shown_past_the_cursor_is_carried_and_ends_at_the_next_turn_s_close(held):
    """A task shown out of the head's order, after the cursor's, stays held when its turn ends; the
    next turn, taking the carry, hands it back shown before its cursor and attend end it.

    Scenario: ana sends bo two tasks, and he takes them; his first turn, through a proxy that loses
    nothing, pulls the second, then the first, and returns, answering nothing; a second turn at his
    seat takes the first's carry, ends, then ends again.

    Expected behavior:
    - after the first turn, the first task reads completed by attention, the second `taken`, and
      the carry names the second alone;
    - the second turn's first end pulls the second and hands it back, with ana's message, making
      no cursor and no attend, and the turn, still open, carries nothing;
    - its second end reports the cursor through the second and attends; the second reads
      completed by attention, and that turn carries nothing.
    """
    ana, seat, at, (first, second) = sent(held)
    proxy, bo = through(held, at)
    try:
        with bo.turn(at) as before:
            before.pull([second])
            before.pull([first])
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
    ended, held_on = (ana.read_task(seat, task)["task"] for task in (first, second))

    assert (ended["ending"], ended["detail"]) == ("completed", "attention")
    assert carry == [second]
    assert [(shown["task"], shown["message"]["text"]) for shown in handed] == [(second, "second")]
    assert calls(proxy.bodies[mark:between]) == [("pull", [second])]
    assert unended == []
    assert again == []
    assert calls(proxy.bodies[between:last]) == [("cursor", [second]), ("attend", [after.name])]
    assert left == []
    assert (held_on["ending"], held_on["detail"]) == ("completed", "attention")


def test_a_carried_task_that_has_ended_or_was_given_back_is_given_up_quietly(held):
    """A carried task no longer held, ended or given back since, is refused and given up, and the
    turn ends with nothing raised and nothing carried.

    Scenario: ana sends bo three tasks, and he takes them; his first turn, through a proxy that
    loses nothing, pulls the second, the third, then the first, and returns, answering nothing;
    ana then cancels the second, and bo gives the third back to his seat; a second turn takes the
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
            before.pull([second, third])
            before.pull([first])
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

    Scenario: ana sends bo two tasks, and he takes them; his first turn pulls the second, then the
    first, and ends through a proxy that loses every answer past the client's deadline; with
    answers passing again, he sends the attend's retry again through his client, reads the turn's
    carry, and ends the turn once more; a second turn at his seat takes the carry, ends, then ends
    again.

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
        before.pull([second])
        before.pull([first])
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
