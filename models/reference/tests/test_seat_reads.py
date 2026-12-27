# SPDX-License-Identifier: Apache-2.0
"""What a read of a seat names (§13, the read `{seat}`): the tasks that wait there, those its reader's registration
holds, and those the seat sent."""
from kernel import surface as S
from kernel.world import World

ANA, BO = ("agent", "ana"), ("agent", "bo")


def space(tasks):
    """The space where ana sent bo `tasks` tasks, `bo`'s registration, and the tasks in the order they were opened."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = S.take(w, "ana", "agent", "ana")
    w, b = S.take(w, "bo", "agent", "bo")
    opened = []
    for i in range(tasks):
        w, t = S.send(w, "ana", ANA, BO, "report %d" % i)
        opened.append(t)
    return w, b, opened


def test_a_seat_s_read_names_what_waits_there_and_what_its_reader_s_registration_holds():
    """A read of a seat names, in the order of its head, the tasks at `waiting` and those its reader's registration has.

    Scenario: ana sent bo four tasks; bo took the third, then the first, and answered the first; the seat is read as
    bo's registration, and as none.

    Expected behavior:
    - the second and the fourth wait, and the third is held;
    - read as no registration, the same two wait and nothing is held.
    """
    w, b, (first, second, third, fourth) = space(4)
    w, _ = S.take(w, "bo", third, as_seat=BO)
    w, _ = S.take(w, "bo", first, as_seat=BO)
    w = S.answer(w, "bo", first, as_seat=BO)

    seen, unread = S.read(w, {"seat": BO}, reader=b), S.read(w, {"seat": BO})

    assert (seen["waiting"], seen["held"]) == ([second, fourth], [third])
    assert (unread["waiting"], unread["held"]) == ([second, fourth], [])


def test_a_seat_s_read_names_no_task_of_its_head_that_is_addressed_to_another_seat():
    """A read of a seat names as waiting, and as held, a task its head was served only where the task is to that seat.

    Scenario: ana sent bo two tasks; no act serves a head a task to another seat, so the test writes both into ana's
    head itself; bo took the second, and her seat and his are read as his registration.

    Expected behavior:
    - neither task waits at ana's seat, and neither is held there;
    - at bo's own seat the first waits and the second is held.
    """
    w, b, (first, second) = space(2)
    for t in (first, second):
        w.serve(ANA, "task", t)
    w, _ = S.take(w, "bo", second, as_seat=BO)

    ana, bo = S.read(w, {"seat": ANA}, reader=b), S.read(w, {"seat": BO}, reader=b)

    assert (ana["waiting"], ana["held"]) == ([], [])
    assert (bo["waiting"], bo["held"]) == ([first], [second])


def test_a_seat_s_read_names_what_it_sent_that_is_open_in_the_order_opened():
    """A read of a seat names each open task the seat sent, in the order they were opened, past the tenth.

    Scenario: ana sent bo eleven tasks; bo took the second, asked a question on it, and took and answered the third.

    Expected behavior:
    - ana's seat names ten, in the order sent, the third left out, each to bo's seat and opened at 0;
    - the first reads `waiting`, and the second `input-required`;
    - bo's seat, which sent a question and an answer and opened no task, names none.
    """
    w, _, opened = space(11)
    for t in opened[1:3]:
        w, _ = S.take(w, "bo", t, as_seat=BO)
    w, _ = S.send(w, "bo", BO, ANA, "of which month?", about=opened[1], reply_by=500)
    w = S.answer(w, "bo", opened[2], as_seat=BO)

    sent = S.read(w, {"seat": ANA})["sent"]

    assert [t["id"] for t in sent] == opened[:2] + opened[3:]
    assert {(t["to"], t["opened_at"]) for t in sent} == {(BO, 0)}
    assert [t["position"] for t in sent[:3]] == ["waiting", "input-required", "waiting"]
    assert S.read(w, {"seat": BO})["sent"] == []
