# SPDX-License-Identifier: Apache-2.0
"""A pool (§3.4): several runtimes at one address, each handed the task at its own door, and what their replies
decide (§8.4, rule 2)."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T
from kernel.props import check
from kernel.world import World
from seats import hold_seat, set_lines

ANA, RUN = ("agent", "ana"), ("agent", "run")


def pool():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    for p, b in (("r1", b1), ("r2", b2)):
        w = D.open_door(w, p, b)
    return w, b1, b2


def pool_with_counts(**counts):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    w = set_lines(w, counts)
    for p, b in (("r1", b1), ("r2", b2)):
        w = D.open_door(w, p, b)
    return w, b1, b2


def three_doors():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=3)
    w, _ = H.take(w, "ana", "agent", "ana")
    bs = []
    for p in ("r1", "r2", "r3"):
        w, b = H.take(w, p, "agent", "run")
        w = D.open_door(w, p, b)
        bs.append(b)
    return w, bs


# ---- a no ends the task only when every door it was handed at has given one, a lone door included (§8.4, rule 2) ----
@pytest.mark.parametrize("second,ending", [("refused", ("refused", "declined")), ("gone", ("refused", "gone")),
                                           ("taken", None)])
def test_at_a_pool_a_no_from_one_door_waits_for_the_other(second, ending):
    w, b1, b2 = pool()
    w, t = T.send(w, "ana", ANA, RUN, "for whichever runtime")
    w = D.react(w)
    w = D.reply(w, b1, t, "gone" if second == "gone" else "refused")
    assert w.tasks[t]["open"]                                         # one no: the task waits for the other door
    w = D.reply(w, b2, t, second)
    if ending:
        assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ending
    else:
        assert w.tasks[t]["open"] and T._custodian(w.tasks[t])["principal"] == "r2"
    assert check(w) == []


def test_a_no_from_one_door_waits_for_a_door_that_was_busy_and_was_never_asked():
    w, b1, b2 = pool()
    w, t0 = T.send(w, "ana", ANA, RUN, "first")
    w = D.reply(D.react(w), b1, t0, "taken")                          # r2's door still holds t0's hand
    w, t1 = T.send(w, "ana", ANA, RUN, "second", deadline=10 ** 6)
    w = D.react(w)
    w = D.reply(w, b1, t1, "refused")
    assert w.tasks[t1]["open"] and "r2" not in w.tasks[t1]["hands"]   # r2 has not been asked
    for _ in range(20):                                               # r2's hand for t0 runs out; it is asked t1
        w = D.react(H.tick(w, 31))
        if w.doors[b2]["out"].get(RUN, {}).get("task") == t1:
            break
    w = D.reply(w, b2, t1, "refused")
    assert (w.tasks[t1]["ending"], w.tasks[t1]["by"]) == ("refused", "declined") and check(w) == []


def test_a_door_that_said_no_is_not_handed_the_task_again_and_is_free_for_the_next():
    w, b1, b2 = pool()
    w, t = T.send(w, "ana", ANA, RUN, "refused by r1", deadline=10 ** 6)
    w = D.reply(D.react(w), b1, t, "refused")
    w, u = T.send(w, "ana", ANA, RUN, "the next")
    for _ in range(5):
        w = D.react(H.tick(w, 1))
    assert w.tasks[t]["hands"]["r1"] == 1 and w.doors[b1]["out"][RUN]["task"] == u


def test_a_take_clears_the_noes_so_a_returned_task_asks_every_door_again():
    w, b1, b2 = pool()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.reply(D.react(w), b1, t, "refused"), b2, t, "taken")
    w = D.release(w, "r2", t)
    w = D.react(H.tick(w, 1))
    assert w.doors[b1]["out"].get(RUN, {}).get("task") == t


def test_a_no_is_kept_for_its_round_and_asked_again_when_the_task_is_handed_again():
    w, b1, b2 = pool_with_counts()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 7)
    w = D.reply(D.reply(D.react(w), b1, t, "refused"), b2, t, "taken")
    w = D.release(w, "r2", t)
    w = D.react(H.tick(w, 1))
    w = D.reply(w, b2, t, "refused")
    assert w.tasks[t]["open"]                                          # r1's earlier no is not this round's


# ---- the reason it ends with: `gone` if every door said `gone`, and `declined` otherwise (§8.4, rule 2) ----
def test_mixed_noes_end_declined_by_default():
    w, b1, b2 = pool()                                               # the switch is not set
    w, t = T.send(w, "ana", ANA, RUN, "x")
    w = D.reply(D.reply(D.react(w), b1, t, "gone"), b2, t, "refused")
    assert w.tasks[t]["by"] == "declined"


@pytest.mark.parametrize("mixed,reason", [("declined", "declined"), ("gone", "gone")])
def test_where_one_door_says_gone_and_another_refused(mixed, reason):
    w, b1, b2 = pool_with_counts(pool_mixed=mixed)
    w, t = T.send(w, "ana", ANA, RUN, "x")
    w = D.reply(D.reply(D.react(w), b1, t, "gone"), b2, t, "refused")
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("refused", reason)


# ---- when doors leave: the courier ends the task as a reply would, or it waits at its seat (§8.4, rule 2) ----
def test_when_the_last_door_that_had_not_answered_leaves_the_courier_ends_the_task():
    w, (b1, b2, b3) = three_doors()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.reply(D.react(w), b1, t, "refused"), b2, t, "refused")
    w = (lambda _w: S.release(_w, "r3", b3, as_seat=hold_seat(_w, b3)))(w)                                        # the last one leaves without answering
    w = D.react(w)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("refused", "declined")


def test_when_a_lone_door_is_left_and_it_said_no_the_courier_ends_the_task():
    w, b1, b2 = pool()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.react(w), b1, t, "refused")
    w = (lambda _w: S.release(_w, "r2", b2, as_seat=hold_seat(_w, b2)))(w)
    w = D.react(w)
    assert w.tasks[t]["ending"] == "refused"


def test_when_a_lone_door_is_left_and_it_said_gone_the_courier_ends_the_task_as_gone():
    """A door that said `gone` for a task still serves the seat, so its no ends the task once no other door is left.

    Scenario: at a pool of two doors, the first says `gone` for ana's task; the second runtime ends its registration
    with its door's hand unanswered; the courier passes, long before the task's deadline.

    Expected behavior:
    - the task is open until that pass, and then ends `refused`, as `gone`.
    """
    w, b1, b2 = pool()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.react(w), b1, t, "gone")
    w = S.release(w, "r2", b2, as_seat=hold_seat(w, b2))
    assert w.tasks[t]["open"]
    w = D.react(w)
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("refused", "gone") and check(w) == []


def test_a_question_open_on_a_task_delays_no_ending_once_every_live_door_has_said_no():
    """A task on which a question is open ends at once where the last live door that had not said no leaves.

    Scenario: a pool of three doors, all handed ana's one task; the third runtime takes it, asks ana a question with
    500 seconds to reply, and gives the task back; the first two answer their hands `refused`; the courier passes, the
    third runtime ends its registration, and the courier passes again, the question open still.
    The time is the same throughout.

    Expected behavior:
    - at the first pass the task is open, since the third door has not said no, and no bell rings again;
    - at the second it has ended `refused`, with the reason `declined`;
    - no property is broken.
    """
    w, (b1, b2, b3) = three_doors()
    w, t = T.send(w, "ana", ANA, RUN, "which report?", deadline=10 ** 6)
    w = D.reply(D.react(w), b3, t, "taken")
    w, _ = T.send(w, "r3", RUN, ANA, "of which month?", about=t, reply_by=500)
    w = D.release(w, "r3", t)
    w = D.react(D.reply(D.reply(w, b1, t, "refused"), b2, t, "refused"))
    before = (w.tasks[t]["open"], [len(w.doors[b]["calls"]) for b in (b1, b2, b3)])
    w = D.react(S.release(w, "r3", b3, as_seat=hold_seat(w, b3)))

    assert before == (True, [1, 1, 1])
    assert (w.tasks[t]["ending"], w.tasks[t]["by"]) == ("refused", "declined") and check(w) == []


def test_a_door_that_said_gone_for_one_task_is_among_the_doors_the_next_waits_for():
    """A door that said `gone` for one task still serves the seat, so the next task ends only once it has said no too.

    Scenario: at a pool of two doors, the first says `gone` for ana's task, and the second takes it; ana sends another,
    and the courier passes; the second door refuses it, and then the first.

    Expected behavior:
    - both doors are rung the second task;
    - it is open after the second door's no, and ends as `declined` after the first door's.
    """
    w, b1, b2 = pool()
    w, t1 = T.send(w, "ana", ANA, RUN, "first")
    w = D.reply(D.reply(D.react(w), b1, t1, "gone"), b2, t1, "taken")
    w, t2 = T.send(w, "ana", ANA, RUN, "second", deadline=10 ** 6)
    w = D.react(w)
    assert [D.outstanding(w, b)[RUN]["task"] for b in (b1, b2)] == [t2, t2]
    w = D.reply(w, b2, t2, "refused")
    assert w.tasks[t2]["open"]
    w = D.reply(w, b1, t2, "refused")
    assert (w.tasks[t2]["ending"], w.tasks[t2]["by"]) == ("refused", "declined") and check(w) == []


def test_when_every_door_leaves_after_a_no_the_task_waits_at_its_seat():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=3)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    w = D.open_door(D.open_door(w, "r1", b1), "r2", b2)
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 6)
    w = D.reply(D.react(w), b1, t, "refused")
    w = (lambda _w: S.release(_w, "r2", b2, as_seat=hold_seat(_w, b2)))((lambda _w: S.release(_w, "r1", b1, as_seat=hold_seat(_w, b1)))(w))
    w = D.react(H.tick(w, 1))
    assert w.tasks[t]["open"] and check(w) == []
    w = D.react(H.tick(w, 10 ** 6))
    assert w.tasks[t]["ending"] == "expired"                          # until its deadline
