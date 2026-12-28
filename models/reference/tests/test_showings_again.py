# SPDX-License-Identifier: Apache-2.0
"""A task shown again (§4.5, §4.6): in the same turn under another custody, and after a redrive; and the line on a task
taken at a door and never fetched under the custody that began there (§4.4, §8.2)."""
from kernel import surface as S
from test_custodies import (ANA, RUN, at_the_door, by_act, crashed, custodies, ends, past_the_line, pulled, released,
                            sent, showings, space)

NARROW = ("agent", "run/a")


def fetched(w, b, turn):
    """What the turn of the registration's first incarnation fetched, as a read of it names it."""
    return S.read(w, {"turn": turn, "registration": b, "incarnation": 1})["fetched"]


# ---- a turn that pulls a task again (§4.6) ----
def test_a_turn_that_pulls_a_task_again_under_another_custody_shows_it_there_too():
    """A turn that pulls again a task it fetched before, which another custody holds by then, shows it under that one
    too; a read of the turn names the task once, and so does a send made in it.

    Scenario: the runtime pulls ana's task in a turn, gives it back, takes it again at its door and pulls it again in
    the same turn; it sends ana a message in the turn, naming no parent (§4.6, §10); a day passes.

    Expected behavior:
    - both custodies read shown, the turn names the task once, and the message is sent under that task;
    - the task is not taken back.
    """
    w, b = space()
    w, t = sent(w)
    w = released(pulled(at_the_door(w, b, t), t, "main"), t)
    w = pulled(at_the_door(S.tick(w, 5), b, t), t, "main")
    assert ends(w, t) == [("released", 0), (None, 5)] and fetched(w, b, "main") == [t]
    after, u = S.send(w, "runtime", RUN, ANA, "a question", turn="main")
    assert S.read(after, {"task": u})["parent"] == t
    assert ends(past_the_line(w), t) == [("released", 0), (None, 5)]


def test_a_turn_finished_by_a_release_counts_for_nothing_though_it_pulled_the_task_again():
    """A turn is one showing of a task, made by its first pull of it: the runtime's act on the task after that pull
    finished the turn for it, whatever the turn pulled again.

    Scenario: the runtime takes ana's task, pulls it in a turn, gives it back, takes it again and pulls it again in the
    same turn; the turn's hour passes with no act since (§4.5: `release` finishes the turn).

    Expected behavior:
    - no showing counts towards the line.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w = by_act(released(pulled(by_act(w, t), t, "main"), t), t)
    w = pulled(w, t, "main")
    assert showings(S.tick(w, 3700), t) == 0


def test_a_turn_that_pulled_a_task_under_two_custodies_and_ended_unfinished_counts_once():
    """A turn that pulled a task under two custodies, made no act on it and ended unfinished is one showing.

    Scenario: `agent` matches by prefix; the runtime holds `agent/run` and `agent/run/a`, and takes ana's task as
    `agent/run/a`; it pulls it as `agent/run`, gives the hold on `agent/run/a` back, which returns the task, takes that
    hold and the task again, and pulls it again in the same turn; the turn's hour passes (§4.5, §4.6).

    Expected behavior:
    - both custodies read shown, and one showing counts.
    """
    w, _ = space(door=False, match="prefix", places=2)
    w, narrow = S.take(w, "runtime", *NARROW)
    w, t = sent(w, to=NARROW)
    w = pulled(by_act(w, t, NARROW), t, "main", seat=NARROW, as_seat=RUN)
    w = S.release(w, "runtime", narrow, as_seat=NARROW)
    w, _ = S.take(S.tick(w, 5), "runtime", *NARROW)
    w = pulled(by_act(w, t, NARROW), t, "main", seat=NARROW, as_seat=RUN)
    assert ends(w, t) == [("returned", 0), (None, 5)]
    assert showings(S.tick(w, 3700), t) == 1


# ---- a redrive starts the count of showings again, and takes no showing away (§1.3, §4.5) ----
def test_a_redrive_starts_the_count_of_showings_again_and_keeps_what_was_shown():
    """A redrive starts the count of showings again, and each custody still reads when it was shown.

    Scenario: three turns of the runtime pulled ana's task and ended with a new start, and at the fourth it was set
    aside; the owner offers it again.

    Expected behavior:
    - no showing counts, and the custody still reads shown at the first pull.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w = by_act(w, t)
    for turn in ("one", "two", "three"):
        w = crashed(w, t, turn)
    w = S.assign(pulled(w, t, "four"), "owner", t)
    assert showings(w, t) == 0 and ends(w, t) == [("taken_back", 1)]


def test_a_task_offered_again_and_pulled_in_a_turn_open_since_before_is_shown_and_counts_once():
    """A task that is set aside, offered again, taken and pulled in a turn that had fetched it before is shown under its
    new custody, is not taken back, and counts as one showing made since it was offered again.

    Scenario: the runtime pulls ana's task in a turn and gives it back twelve times, so the plane sets it aside; the
    owner offers it again; the door takes it and the runtime pulls it in the same turn, which then runs past its hour; a
    day passes (§4.5, §4.6).

    Expected behavior:
    - the last custody reads shown and lasts, and the turn names the task once;
    - one showing counts: what the runtime did before the task was offered again finishes no turn since.
    """
    w, b = space()
    w, t = sent(w)
    w = released(pulled(at_the_door(w, b, t), t, "main"), t)
    for _ in range(11):
        w = released(by_act(w, t), t)
    assert S.read(w, {"task": t})["position"] == "set aside"
    w = pulled(at_the_door(S.assign(S.tick(w, 5), "owner", t), b, t), t, "main")
    assert ends(w, t)[-1] == (None, 5) and fetched(w, b, "main") == [t]
    w = past_the_line(w)
    assert ends(w, t)[-1] == (None, 5) and showings(w, t) == 1


# ---- the line on a task taken at a door and never fetched (§4.4, §8.2) ----
def test_a_task_pulled_under_an_earlier_custody_alone_is_taken_back_at_the_line():
    """A task that was fetched under an earlier custody, and not under the one a door's `taken` began, is taken back.

    Scenario: the runtime takes ana's task at its door, pulls it and gives it back; its door takes it again, and nobody
    pulls it for a day.

    Expected behavior:
    - the plane takes it back: the first custody reads `released`, and the second `taken_back`, never shown.
    """
    w, b = space()
    w, t = sent(w)
    w = at_the_door(released(pulled(at_the_door(w, b, t), t, "main"), t), b, t)
    assert ends(past_the_line(w), t) == [("released", 0), ("taken_back", None)]


def test_a_task_pulled_after_a_new_start_of_its_runtime_is_not_taken_back():
    """A task taken at a door and pulled after its runtime started again was fetched: it is not taken back.

    Scenario: the runtime takes ana's task at its door, registers again as a new start, and pulls the task; a day
    passes. The custody outlives the new start (§3.1).

    Expected behavior:
    - the custody lasts, and reads shown.
    """
    w, b = space()
    w, t = sent(w)
    w, _ = S.take(at_the_door(w, b, t), "runtime", *RUN)
    assert ends(past_the_line(pulled(w, t, "main")), t) == [(None, 0)]


def test_a_task_pulled_by_a_wider_registration_of_its_runtime_is_not_taken_back():
    """A task taken under one registration and pulled as a wider one of the same principal was fetched: it is not taken
    back.

    Scenario: `agent` matches by prefix; the runtime holds `agent/run` and `agent/run/a`, whose door takes ana's task to
    `agent/run/a`; the runtime pulls it as `agent/run`, which covers that seat (§4.6); a day passes.

    Expected behavior:
    - the custody lasts, and reads shown.
    """
    w, b = space(seat=NARROW, match="prefix", places=2)
    w, _ = S.take(w, "runtime", *RUN)
    w, t = sent(w, to=NARROW)
    w = pulled(at_the_door(w, b, t), t, "main", seat=NARROW, as_seat=RUN)
    assert ends(past_the_line(w), t) == [(None, 0)]


def test_a_task_taken_by_its_runtime_s_own_act_is_never_taken_back_for_not_being_fetched():
    """The line is on a task a door took: one its holder took by its own act stays with it, fetched or not.

    Scenario: the runtime takes ana's task at its door and gives it back, then takes it by its own act and never pulls
    it; a day passes (§4.4).

    Expected behavior:
    - the second custody lasts, and reads neither handed nor shown.
    """
    w, b = space()
    w, t = sent(w)
    w = past_the_line(by_act(released(at_the_door(w, b, t), t), t))
    assert custodies(w, t)[-1] == dict(taken_at=0)
