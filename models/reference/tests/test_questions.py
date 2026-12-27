# SPDX-License-Identifier: Apache-2.0
"""A question on a task (§4.3; §5; §13): it is open only while its task is, and only ever holds the task's deadline
still."""
import pytest

from kernel import surface as S
from kernel.props import check

ANA, RUN = ("agent", "ana"), ("agent", "run")


def in_hand(deadline=1000):
    """A space where the runtime has taken ana's one task, whose deadline is given, and the task."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = S.take(w, "ana", "agent", "ana")
    w, _ = S.take(w, "runtime", "agent", "run")
    w, t = S.send(w, "ana", ANA, RUN, "the report", deadline=deadline)
    w, _ = S.take(w, "runtime", t, as_seat=RUN)
    return w, t


def asked(w, t, reply_by, words="which month?"):
    """The space after the runtime asks ana a question about the task, with a time to reply by."""
    w, _ = S.send(w, "runtime", RUN, ANA, words, about=t, reply_by=reply_by)
    return w


# ---- a task that has ended has no question open (§13, the read `{task}`) ----
@pytest.mark.parametrize("ending", ["cancel", "answer", "refuse"])
def test_a_task_that_ends_with_its_question_open_reads_no_input_required(ending):
    """A task that has ended waits for no input, though a question was open when it ended.

    Scenario: the runtime asks ana about her task, with 500 seconds to reply; before she does, she cancels the task, or
    the runtime answers it, or refuses it.

    Expected behavior:
    - before the end the task reads `input-required`, and `input_required` is true;
    - after it the task reads `closed`, and `input_required` is false.
    """
    w, t = in_hand()
    w = asked(w, t, 500)
    before = S.read(w, {"task": t})
    if ending == "cancel":
        w = S.cancel(w, "ana", t, as_seat=ANA)
    elif ending == "answer":
        w = S.answer(w, "runtime", t, as_seat=RUN)
    else:
        w = S.refuse(w, "runtime", t, reason="failed", as_seat=RUN)
    after = S.read(w, {"task": t})
    assert (before["position"], before["input_required"]) == ("input-required", True)
    assert (after["position"], after["input_required"]) == ("closed", False) and check(w) == []


# ---- a time to reply by that is already past stops no clock (§4.3; §5) ----
@pytest.mark.parametrize("replied", [False, True])
def test_a_question_whose_time_to_reply_by_is_already_past_leaves_the_deadline_where_it_was(replied):
    """A question asked with a time to reply by that is already past stops no clock, so the deadline stays.

    Scenario: at 100 the runtime asks ana about a task whose deadline is 1,000, to be answered by 50; she replies in
    that second, or the courier passes first; it passes again one second before the deadline, and at it.

    Expected behavior:
    - once the question has ended, the task's deadline is still 1,000;
    - the task is open at 999, and has ended as `expired` at 1,000.
    """
    w, t = in_hand()
    w = asked(S.tick(w, 100), t, 50)
    if replied:
        w, _ = S.send(w, "ana", ANA, RUN, "october", about=t)
    w = S.courier(w)
    assert S.read(w, {"task": t})["deadline"] == 1000
    w = S.courier(S.tick(w, 899))
    assert S.read(w, {"task": t})["position"] == "working"
    w = S.courier(S.tick(w, 1))
    assert S.read(w, {"task": t})["ending"] == "expired" and check(w) == []


def test_a_later_question_whose_time_is_already_past_leaves_the_pause_of_the_one_before_it():
    """A hold that an earlier question began counts from when it began until the time the later question names, and
    counts nothing where that time is before it began.

    Scenario: at 100 the runtime asks ana about a task whose deadline is 1,000, to be answered by 600; at 300 it asks
    again, to be answered by 200; the courier passes.

    Expected behavior:
    - the deadline is 1,100: the clock stood from the first question, at 100, to the time the second names, 200.
    """
    w, t = in_hand()
    w = asked(S.tick(w, 100), t, 600)
    w = S.courier(asked(S.tick(w, 200), t, 200, "and which year?"))
    assert S.read(w, {"task": t})["deadline"] == 1100 and check(w) == []
