# SPDX-License-Identifier: Apache-2.0
"""Each custody a task has had (§4.5, §13, the read `{task}`): the seat that held it, its milestones, and how and when it
ended; and which custody a pull is under."""
import pytest

from kernel import surface as S
from kernel.props import check

ANA, RUN, CY = ("agent", "ana"), ("agent", "run"), ("agent", "cy")
DAY = 86400


def space(door=True, seat=RUN, **declared):
    """A space where ana and cy each have a seat, and the runtime's registration of its own has its door open; and that
    registration."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", **declared)
    w, _ = S.take(w, "ana", "agent", "ana")
    w, _ = S.take(w, "cy", "agent", "cy")
    w, b = S.take(w, "runtime", *seat)
    return (S.door(w, "runtime", b) if door else w), b


def sent(w, content="work", to=RUN):
    """The space with a task from ana to the seat, due in thirty days, and the task."""
    return S.send(w, "ana", ANA, to, content, deadline=w.now + 30 * DAY)


def at_the_door(w, b, t):
    """The space once a pass of the courier has rung the door and the door has answered `taken`."""
    return S.reply(S.courier(w), b, t, "taken")


def pulled(w, t, turn, seat=RUN, as_seat=None):
    """The space once the runtime has pulled the task in the turn."""
    return S.pull(w, "runtime", seat, turn, fetch=[t], as_seat=as_seat)


def released(w, t):
    """The space once the runtime has given the task back."""
    return S.release(w, "runtime", t, as_seat=RUN)


def by_act(w, t, seat=RUN):
    """The space once the runtime has taken the task by an act of its own."""
    return S.take(w, "runtime", t, as_seat=seat)[0]


def crashed(w, t, turn):
    """The space a second later, once the runtime has pulled the task in the turn and started again."""
    return S.take(pulled(S.tick(w, 1), t, turn), "runtime", *RUN)[0]


def past_the_line(w):
    """The space a day later, once the courier has passed: past the line on a task taken and never fetched."""
    return S.courier(S.tick(w, DAY))


def custodies(w, t):
    """The task's custodies as a read gives them, each without its seat and without what it does not have."""
    return [{k: v for k, v in c.items() if k != "seat" and v is not None} for c in S.read(w, {"task": t})["custodies"]]


def ends(w, t):
    """How each custody ended, and when it was first shown."""
    return [(c["ended"], c["shown_at"]) for c in S.read(w, {"task": t})["custodies"]]


def showings(w, t):
    """The showings that count towards the line of three."""
    return S.read(w, {"task": t})["showings"]


# ---- what a read gives of each custody (§4.5, §13) ----
def test_a_task_s_read_gives_each_custody_it_had_with_its_milestones_and_how_it_ended():
    """A task's read gives each custody it has had, oldest first, with its milestones and how and when it ended.

    Scenario: the runtime's door is handed ana's task at 97 and answers `taken` at 100; nobody pulls it, and a day later
    the plane takes it back; the runtime takes it by its own act at 90000 and pulls it at 90002 (§4.5).

    Expected behavior:
    - the first custody was handed at 97 and taken at 100, was never shown, and was taken back at 86500;
    - the second was taken at 90000 and shown at 90002; no hand began it, and it lasts.
    """
    w, b = space()
    w, t = sent(S.tick(w, 97))
    w = S.reply(S.tick(S.courier(w), 3), b, t, "taken")
    w = past_the_line(w)
    w = by_act(S.tick(w, 3500), t)
    w = pulled(S.tick(w, 2), t, "main")
    assert S.read(w, {"task": t})["custodies"] == [
        dict(seat=RUN, handed_at=97, taken_at=100, shown_at=None, ended="taken_back", ended_at=86500),
        dict(seat=RUN, handed_at=None, taken_at=90000, shown_at=90002, ended=None, ended_at=None)]
    assert check(w) == []


def test_a_task_nobody_has_taken_has_had_no_custody():
    """A task that no holder has taken has had no custody, though a door was handed it.

    Scenario: a pass of the courier rings the runtime's door with ana's task, and the door has not replied.

    Expected behavior:
    - the read gives an empty list.
    """
    w, b = space()
    w, t = sent(w)
    assert custodies(S.courier(w), t) == []


def _answered(w, t):
    return S.answer(w, "runtime", t, as_seat=RUN)


def _attended(w, t):
    w = S.cursor(pulled(w, t, "main"), "runtime", t)
    return S.attend(w, "runtime", RUN, "main")


def _refused(w, t):
    return S.refuse(w, "runtime", t, as_seat=RUN)


def _canceled(w, t):
    return S.cancel(w, "ana", t, as_seat=ANA)


def _expired(w, t):
    return S.courier(S.tick(w, 30 * DAY))


def _revoked(w, t):
    return S.revoke(w, "owner", "runtime")


def _registration_released(w, t):
    return S.release(w, "runtime", w.tasks[t]["custody"][0]["binding"], as_seat=RUN)


def _transferred(w, t):
    return S.take(S.transfer(w, "runtime", t, "cy", as_seat=RUN), "cy", t, as_seat=CY)[0]


@pytest.mark.parametrize("act,word", [
    (released, "released"), (_transferred, "transferred"), (_registration_released, "returned"), (_revoked, "returned"),
    (_answered, "ended"), (_attended, "ended"), (_refused, "ended"), (_canceled, "ended"), (_expired, "ended")])
def test_a_custody_s_end_reads_by_what_ended_it(act, word):
    """A custody that has ended reads how it ended, by one word of five, and when.

    Scenario: the runtime took ana's task by its own act at 0, and at 5 the custody ends: by its release of the task, by
    a successor's take, by the end of its registration or a revoke, or with the task, which its holder ends or refuses,
    its sender cancels, or its deadline ends (§4.5, §13).

    Expected behavior:
    - the custody reads the word, at 5, or at the task's deadline where that ended it.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w = act(S.tick(by_act(w, t), 5), t)
    first = S.read(w, {"task": t})["custodies"][0]
    assert (first["ended"], first["ended_at"]) == (word, 30 * DAY if act is _expired else 5)


def test_a_custody_the_plane_ended_by_setting_the_task_aside_reads_taken_back():
    """A custody that the plane ends by setting its task aside reads `taken_back`, as one at the 24-hour line does.

    Scenario: three turns of the runtime each pulled ana's task and ended with a new start; it pulls it a fourth time
    (§4.5).

    Expected behavior:
    - the task is set aside, and its one custody, shown at its first pull, reads `taken_back` at the fourth.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w = by_act(w, t)
    for turn in ("one", "two", "three"):
        w = crashed(w, t, turn)
    w = pulled(S.tick(w, 1), t, "four")
    assert S.read(w, {"task": t})["position"] == "set aside"
    assert custodies(w, t) == [dict(taken_at=0, shown_at=1, ended="taken_back", ended_at=4)]


def test_a_task_refused_at_its_doors_has_no_custody_that_ended_with_it():
    """A task refused at its doors was refused by no holder: no custody of it ended with the task.

    Scenario: the runtime took ana's task at its door and gave it back; rung again, the door answers `refused`
    (§8.4, rule 2). Another of ana's tasks it takes, and then refuses by its own act.

    Expected behavior:
    - both tasks read `refused`; the first one's last custody reads `released`, and the second one's `ended`.
    """
    w, b = space()
    w, t = sent(w)
    w = S.reply(S.courier(released(at_the_door(w, b, t), t)), b, t, "refused")
    w, u = sent(w, "another")
    w = _refused(by_act(w, u), u)
    assert [S.read(w, {"task": x})["ending"] for x in (t, u)] == ["refused", "refused"]
    assert [custodies(w, x)[-1]["ended"] for x in (t, u)] == ["released", "ended"]


# ---- the time of `shown` (§4.5) ----
def test_shown_is_when_the_first_pull_was_made_whenever_its_turn_opened():
    """`shown` is when the first pull under the custody was made, and not when that pull's turn opened.

    Scenario: the runtime takes ana's first task at 0 and pulls it at 10 in a turn that this opens; it takes the second
    at 20 and pulls it at 30 in the same turn (§4.5).

    Expected behavior:
    - the first was shown at 10, and the second at 30.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w, u = sent(w, "another")
    w = pulled(S.tick(by_act(w, t), 10), t, "main")
    w = pulled(S.tick(by_act(S.tick(w, 10), u), 10), u, "main")
    assert (custodies(w, t), custodies(w, u)) == ([dict(taken_at=0, shown_at=10)], [dict(taken_at=20, shown_at=30)])


def test_a_pull_after_an_interruption_is_shown_when_it_was_made():
    """A pull made after an interruption, in a turn that was open before it, is shown when the pull was made.

    Scenario: the runtime takes two of ana's tasks at 0 and pulls the first at 1; the plane is away for 500; it then
    pulls the second in the same turn, with no entry made since (§4.5, §5).

    Expected behavior:
    - the first was shown at 1, and the second at 501.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w, u = sent(w, "another")
    w = pulled(S.tick(by_act(by_act(w, t), u), 1), t, "main")
    w = pulled(S.outage(w, 500), u, "main")
    assert [custodies(w, x)[0]["shown_at"] for x in (t, u)] == [1, 501]


def test_a_later_pull_in_a_turn_that_opened_earlier_does_not_move_when_a_task_was_shown():
    """A later pull of a task, in a turn that opened before the first pull's, does not move when the task was shown.

    Scenario: the runtime takes two of ana's tasks at 0; it pulls the second at 10 in the turn `older`, and the first at
    600 in the turn `newer`; at 900 it pulls the first in `older` too, with no entry made since the takes (§4.5).

    Expected behavior:
    - the first task reads shown at 600 before that last pull and after it.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w, u = sent(w, "another")
    w = pulled(S.tick(by_act(by_act(w, t), u), 10), u, "older")
    w = pulled(S.tick(w, 590), t, "newer")
    before = custodies(w, t)
    w = pulled(S.tick(w, 300), t, "older")
    assert (before, custodies(w, t)) == ([dict(taken_at=0, shown_at=600)], [dict(taken_at=0, shown_at=600)])


def test_a_custody_may_read_shown_after_it_ended_where_its_hold_s_lapse_was_recorded_late():
    """A custody whose hold had lapsed when its task was pulled, and whose lapse no pass had yet recorded, ended at the
    lapse and was shown after it.

    Scenario: registrations lapse after 100 of silence; the runtime takes ana's task at 0 and pulls it at 150, before
    the courier passes (§4.5, §8.2).

    Expected behavior:
    - the pull is answered; after the pass the custody reads `returned` at 100, and shown at 150.
    """
    w, b = space(door=False, lease=100)
    w, t = sent(w)
    w = S.courier(pulled(S.tick(by_act(w, t), 150), t, "main"))
    assert custodies(w, t) == [dict(taken_at=0, shown_at=150, ended="returned", ended_at=100)]


# ---- which custody a pull is under (§4.5, §4.6) ----
@pytest.mark.parametrize("pull", ["under_the_first", "under_the_second", "under_both"])
def test_a_pull_is_under_the_custody_that_held_the_task_at_the_revision_it_saw(pull):
    """A pull is under the custody that held the task at the revision the pull saw, though two of them share a second.

    Scenario: in one second the runtime takes ana's task, gives it back and takes it again; it pulls it, each time in a
    turn of its own, before it gives it back, after it takes it again, or both.

    Expected behavior:
    - a custody reads shown where a pull was made while it held the task, and only there.
    """
    w, b = space(door=False)
    w, t = sent(S.tick(w, 5))
    w = by_act(w, t)
    if pull != "under_the_second":
        w = pulled(w, t, "one")
    w = by_act(released(w, t), t)
    if pull != "under_the_first":
        w = pulled(w, t, "two")
    shown = [None if pull == "under_the_second" else 5, None if pull == "under_the_first" else 5]
    assert ends(w, t) == [("released", shown[0]), (None, shown[1])]


@pytest.mark.parametrize("take", ["by_act", "at_the_door"])
@pytest.mark.parametrize("again", [False, True])
def test_a_pull_before_the_one_take_of_its_second_is_under_the_custody_before_it(take, again):
    """A pull made in the second of a task's next take, but before that take, is under the custody it was pulled in.

    Scenario: the runtime takes ana's task at 5; at 10 ana sends herself a note, which is the entry the runtime's pull
    then sees, and the runtime gives the task back and takes it again, the one take of that second. What varies is
    whether it takes by its own act or at its door, and whether it pulls the task again at 50, in another turn (§4.5).

    Expected behavior:
    - the first custody reads shown at 10, and the second shown at 50 where it was pulled again, or not at all.
    """
    w, b = space()
    w, t = sent(S.tick(w, 5))
    taken = by_act if take == "by_act" else lambda w, t: at_the_door(w, b, t)
    w = S.tick(taken(w, t), 5)
    w, _ = sent(w, "note", to=ANA)
    w = taken(released(pulled(w, t, "one"), t), t)
    if again:
        w = pulled(S.tick(w, 40), t, "two")
    assert ends(w, t) == [("released", 10), (None, 50 if again else None)]


def test_a_take_of_an_amendment_begins_no_custody_and_moves_no_pull():
    """A take of the amendment offered of a task begins no custody, so the pull before it stays under the one it was in.

    Scenario: in one second the runtime takes ana's task, gives it back, takes it again and pulls it; ana offers an
    earlier deadline, and the runtime takes that amendment (§4.4, §7).

    Expected behavior:
    - the task has had two custodies, and the second reads shown: the take of the amendment is none of its takes.
    """
    w, b = space(door=False)
    w, t = sent(S.tick(w, 5))
    w = pulled(by_act(released(by_act(w, t), t), t), t, "main")
    w = S.amend(w, "ana", t, 20 * DAY, as_seat=ANA)
    w, _ = S.take(w, "runtime", t, as_seat=RUN, amend=True)
    assert ends(w, t) == [("released", None), (None, 5)]


def test_a_successor_s_custody_is_not_shown_by_the_pull_of_the_one_it_succeeded():
    """A pull by a custodian that then transferred the task shows nothing under its successor's custody.

    Scenario: in one second the runtime takes ana's task, pulls it and transfers it to cy, which takes it (§3.3).

    Expected behavior:
    - the first custody was shown and reads `transferred`; the second, of cy's seat, was not shown.
    """
    w, b = space(door=False)
    w, t = sent(w)
    w = _transferred(pulled(by_act(w, t), t, "main"), t)
    assert ends(w, t) == [("transferred", 0), (None, None)]
    assert [c["seat"] for c in S.read(w, {"task": t})["custodies"]] == [RUN, CY]
