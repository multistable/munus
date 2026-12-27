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
