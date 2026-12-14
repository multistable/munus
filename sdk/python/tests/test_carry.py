# SPDX-License-Identifier: Apache-2.0
"""A turn's carry across turns, against a server whose clock is held, its calls read through a
proxy: a task shown after the cursor's stays held when its turn ends, and the next turn, taking
the carry, shows it again before its attend ends it; a carried task that has since ended, or was
given back, is given up with nothing raised."""

from __future__ import annotations

from turns import calls, sent, through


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
