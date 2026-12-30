# SPDX-License-Identifier: Apache-2.0
"""What came back to a seat (§4.6, §13, the read `{news}`): the list, read to a point; the cursor that reports it shown,
by a mark; and the cursor that names a task, which counts for that task alone and passes no news."""
import pytest

from kernel import rules as R, surface as S
from kernel.props import check
from kernel.world import Refused

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")


def space():
    """A space where ana, bo and cy each attend a seat of their own."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    return w


def sent(w, content, deadline=None):
    """The space with a task from ana to bo, and the task."""
    return S.send(w, "ana", ANA, BO, content, deadline=deadline)


def answered(w, content):
    """The space once bo has taken and answered a task from ana, and the task."""
    w, t = sent(w, content)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    return S.answer(w, "bo", t, as_seat=BO), t


def fetched(w, turn, *tasks):
    """The space once bo has taken each task, and pulled them all in one turn."""
    for t in tasks:
        w, _ = S.take(w, "bo", t, as_seat=BO)
    return S.pull(w, "bo", BO, turn, fetch=list(tasks))


def registration(w, principal):
    """The live registration of a principal."""
    return next(k for k, b in w.bindings.items() if b["live"] and b["holder"] == principal)


def news(w, seat=ANA):
    """What a read of the seat's news gives."""
    return S.read(w, {"news": seat})


def facts(w, seat=ANA):
    """Each item of the seat's news by its word and its fact."""
    return [(item["word"], item["fact"]) for item in news(w, seat)]


def endings(w):
    """How each task the seats were told of ended, by its id: none while it is open."""
    return {t: S.read(w, {"task": t})["ending"] for t in w.tasks}


# ---- the read ----
def test_a_joined_message_and_its_task_s_ending_are_news_each_with_what_it_is():
    """A seat's news names what came back in the order served: a message that joined a task with that task, and a
    task's ending with its two parties, how it ended, what was asked and the answer.

    Scenario: ana sent bo a task; bo took it, said something about it, and answered it.

    Expected behavior:
    - the first item is bo's message, `about` the task; the second is the answer, `about` it too;
    - the third is the task's ending: from ana, to bo, `completed` by an `answer`, with ana's message and bo's answer;
    - the three marks differ, and bo, whose head holds the task alone, has no news.
    """
    w, t = sent(space(), "count them")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w, said = S.send(w, "bo", BO, ANA, "by noon", about=t)
    w = S.answer(w, "bo", t, as_seat=BO)
    asked, answer = w.tasks[t]["message"], w.tasks[t]["joined"][-1]

    items = news(w)
    marks = [item.pop("mark") for item in items]

    assert items == [
        {"word": "joined", "fact": said, "about": t},
        {"word": "joined", "fact": answer, "about": t},
        {"word": "ending", "fact": t, "from": ANA, "to": BO, "ending": "completed", "detail": "answer",
         "message": asked, "answer": answer},
    ]
    assert len(set(marks)) == 3
    assert news(w, BO) == [] and S.read(w, {"head": BO}) == [{"word": "task", "fact": t}]


@pytest.mark.parametrize("how, ending, detail", [
    ("refuse", "refused", "declined"), ("cancel", "canceled", None), ("expire", "expired", None),
    ("report", "completed", "report")])
def test_an_ending_with_no_answer_says_how_it_ended_and_names_no_answer(how, ending, detail):
    """A task's ending names its detail where it has one, and an answer only where one ended it.

    Scenario: ana sent bo a task, which bo took; bo refused it, ana canceled it, its deadline came, or bo reported it
    complete.

    Expected behavior:
    - the one item of ana's news is the ending, with how it ended and, for a refusal and a report, its detail;
    - it names what was asked, and no `answer`; a cancel and an expiry name no `detail`.
    """
    w, t = sent(space(), "count them", deadline=100)
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = {"refuse": lambda: S.refuse(w, "bo", t, as_seat=BO), "cancel": lambda: S.cancel(w, "ana", t, as_seat=ANA),
         "expire": lambda: S.courier(S.tick(w, 100)),
         "report": lambda: S.report(w, "bo", t, completion=True, as_seat=BO)}[how]()

    (item,) = news(w)

    assert item.pop("mark")
    assert item == {"word": "ending", "fact": t, "from": ANA, "to": BO, "ending": ending,
                    **({"detail": detail} if detail else {}), "message": w.tasks[t]["message"]}


def test_what_a_head_holds_that_is_no_message_and_no_task_s_ending_is_its_word_and_its_fact():
    """An item of any other word, and the ending of what is no task, holds its word, its fact and its mark alone.

    Scenario: ana's send to bo waits for an approval, and its time runs out; bo's question on another task of ana's
    goes unanswered past its time.

    Expected behavior:
    - ana's news holds the question, which joined its task, and the gated act's ending, with its word and its fact;
    - bo's news holds `unanswered`, with the task, and nothing else.
    """
    w, t = sent(space(), "count them")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w, question = S.send(w, "bo", BO, ANA, "of which month?", about=t, reply_by=50)
    w, gated = S.send(w, "ana", ANA, BO, "needs an approval", gate="approval", expires=60)
    w = S.courier(S.tick(w, 60))

    ana, bo = news(w), news(w, BO)

    assert [(item["word"], item["fact"]) for item in ana] == [("joined", question), ("ending", gated)]
    assert sorted(ana[1]) == ["fact", "mark", "word"]
    assert [{k: v for k, v in item.items() if k != "mark"} for item in bo] == [{"word": "unanswered", "fact": t}]


# ---- the cursor for what came back ----
def test_a_mark_past_the_place_moves_it_to_just_past_that_item():
    """A cursor for what came back moves the position shown at the seat to just past the item whose mark it gives.

    Scenario: bo answered two tasks of ana's, so her news holds four items; ana reports the second's mark, then the
    fourth's; then bo answers a third task.

    Expected behavior:
    - after the first report her news is the last two; after the second it is empty;
    - after the third answer it is that answer's two items alone.
    """
    w, _ = answered(space(), "one")
    w, _ = answered(w, "two")
    first = news(w)

    w = S.news(w, "ana", ANA, first[1]["mark"])
    assert news(w) == first[2:]
    w = S.news(w, "ana", ANA, first[3]["mark"])
    assert news(w) == []
    w, third = answered(w, "three")

    assert facts(w) == [("joined", w.tasks[third]["joined"][-1]), ("ending", third)] and check(w) == []


def test_a_mark_at_or_before_the_place_moves_nothing_and_is_not_refused():
    """A report made again, or one of an earlier item, leaves the position where it stands.

    Scenario: bo answered two tasks of ana's; ana reports the third item of her four, then the same again, then the
    first.

    Expected behavior:
    - after each of the three her news is the fourth item alone.
    """
    w, _ = answered(space(), "one")
    w, _ = answered(w, "two")
    first = news(w)

    for item in (first[2], first[2], first[0]):
        w = S.news(w, "ana", ANA, item["mark"])
        assert news(w) == first[3:]


@pytest.mark.parametrize("whose", ["another seat's", "no mark"])
def test_a_mark_that_no_item_of_the_seat_s_news_carries_is_refused_and_moves_nothing(whose):
    """A report made as a seat its author attends is refused where no item on that seat's head carries its mark.

    Scenario: bo answered ana's task, and cy answered bo's; ana reports the mark of bo's first item, or a text that is
    no mark.

    Expected behavior:
    - she is refused `malformed`, and her news is what it was.
    """
    w, _ = answered(space(), "one")
    w, t = S.send(w, "bo", BO, CY, "two")
    w, _ = S.take(w, "cy", t, as_seat=CY)
    w = S.answer(w, "cy", t, as_seat=CY)
    before = news(w)

    with pytest.raises(Refused) as refused:
        S.news(w, "ana", ANA, news(w, BO)[0]["mark"] if whose == "another seat's" else "the last one")

    assert refused.value.code == "malformed"
    assert news(w) == before


def test_a_mark_from_before_a_restore_is_refused_and_every_place_starts_before_anything():
    """A restore starts each seat's position again, before the first item, and no mark given before it is one now.

    Scenario: bo answered ana's task and she reported all of it; the space is backed up and restored, and she takes her
    seat again; she gives back the mark she reported before.

    Expected behavior:
    - her news holds both items again, each with another mark than before;
    - the old mark is refused `malformed`; the new one of the same item is taken.
    """
    w, _ = answered(space(), "one")
    before = news(w)
    w = S.news(w, "ana", ANA, before[1]["mark"])
    w = S.restore(S.backup(w))
    w, _ = S.take(w, "ana", "agent", "ana")
    again = news(w)

    with pytest.raises(Refused) as refused:
        S.news(w, "ana", ANA, before[1]["mark"])

    assert [item["fact"] for item in again] == [item["fact"] for item in before]
    assert not {item["mark"] for item in again} & {item["mark"] for item in before}
    assert refused.value.code == "malformed"
    assert news(S.news(w, "ana", ANA, again[1]["mark"])) == []


@pytest.mark.parametrize("mark", ["the seat's own", "no mark"])
def test_a_report_made_as_a_seat_its_author_does_not_attend_moves_nothing_whatever_its_mark(mark):
    """Whose a seat is comes before what a mark is: a stranger is answered alike, whatever it gives.

    Scenario: bo answered ana's task; cy, who attends another seat, reports her news as her seat, with the mark of her
    last item, or with a text that is no mark.

    Expected behavior:
    - cy is not refused, and ana's news is what it was.
    """
    w, _ = answered(space(), "one")
    before = news(w)

    w = S.news(w, "cy", ANA, before[-1]["mark"] if mark == "the seat's own" else "the last one")

    assert news(w) == before


def test_the_position_shown_is_the_seat_s_whoever_attends_it():
    """A seat has one position, which a runtime that takes the seat after another goes on from.

    Scenario: bo answered two tasks of ana's; her runtime reports the first answer's two items and gives up its seat;
    cy takes it, and reports the rest.

    Expected behavior:
    - cy finds the second answer's two items alone, and then none.
    """
    w, _ = answered(space(), "one")
    w, second = answered(w, "two")
    w = S.news(w, "ana", ANA, news(w)[1]["mark"])
    w = S.release(w, "ana", registration(w, "ana"), as_seat=ANA)
    w, _ = S.take(w, "cy", "agent", "ana")

    left = news(w)

    assert [item["fact"] for item in left] == [w.tasks[second]["joined"][-1], second]
    assert news(S.news(w, "cy", ANA, left[-1]["mark"])) == []


def test_a_brief_moves_no_position():
    """A brief hands a newcomer the endings past the position shown at the seat, which moves only once it reports them.

    Scenario: bo answered ana's task; a newcomer at her seat is briefed, dies before its first turn, and is briefed
    again; then its runtime reports what it was shown.

    Expected behavior:
    - her news is the same after each brief, and empty after the report.
    """
    w, _ = answered(space(), "one")
    before = news(w)

    w = R.brief(w, "ana", ANA)
    assert news(w) == before
    w = R.brief(R.crash(w, "ana", ANA), "ana", ANA)
    assert news(w) == before
    w = R.show_all(w, "ana", ANA)

    assert news(w) == []


# ---- the cursor that names a task ----
def test_of_two_tasks_a_turn_fetched_only_the_one_reported_completes():
    """A cursor that names a task counts for that task alone, and for none before it on the head.

    Scenario: bo pulled two tasks of ana's in one turn, reported the second, and attended the turn.

    Expected behavior:
    - the second ends `completed`; the first stays open, in bo's custody.
    """
    w, first = sent(space(), "one")
    w, second = sent(w, "two")
    w = S.cursor(fetched(w, "u", first, second), "bo", second)
    w = S.attend(w, "bo", BO, "u")

    assert endings(w) == {first: None, second: "completed"}
    assert S.read(w, {"task": first})["custodian"] == "bo"


def test_what_came_back_to_an_empty_seat_is_news_after_new_work_there_was_taken_and_reported():
    """A report of a task passes no news: what came back while nobody was at the seat is news still.

    Scenario: bo sent cy a task and gave up his seat; cy answered; ana sent bo's seat a task; bo came back, pulled it,
    reported it and attended the turn.

    Expected behavior:
    - bo's news is cy's answer and its task's ending; ana's task ended `completed`.
    """
    w, asked = S.send(space(), "bo", BO, CY, "how many?")
    w = S.release(w, "bo", registration(w, "bo"), as_seat=BO)
    w, _ = S.take(w, "cy", asked, as_seat=CY)
    w = S.answer(w, "cy", asked, as_seat=CY)
    w, work = sent(w, "count them")
    w, _ = S.take(w, "bo", "agent", "bo")
    w = S.attend(S.cursor(fetched(w, "u", work), "bo", work), "bo", BO, "u")

    assert facts(w, BO) == [("joined", w.tasks[asked]["joined"][-1]), ("ending", asked)]
    assert endings(w)[work] == "completed"


def test_a_task_given_back_and_taken_again_starts_as_not_shown():
    """A report counts until the custody it was made under ends, and a new custody starts as not shown.

    Scenario: bo pulled a task of ana's and reported it, gave it back, took it again, and pulled and attended it in a
    second turn with no report; then a third turn reports it.

    Expected behavior:
    - after the second turn it is open and held by bo; after the third it ends `completed`.
    """
    w, t = sent(space(), "one")
    w = S.cursor(fetched(w, "u1", t), "bo", t)
    w = S.release(w, "bo", t, as_seat=BO)
    w = S.attend(fetched(w, "u2", t), "bo", BO, "u2")
    assert endings(w) == {t: None} and S.read(w, {"task": t})["custodian"] == "bo"
    w = S.attend(S.cursor(S.pull(w, "bo", BO, "u3", fetch=[t]), "bo", t), "bo", BO, "u3")

    assert endings(w) == {t: "completed"}


def test_a_report_of_a_task_made_again_or_by_one_who_does_not_hold_it_changes_nothing():
    """A report made again leaves the task as shown, and one by another than its custodian counts for nothing.

    Scenario: bo pulled two tasks of ana's in one turn; he reported the first twice, and cy, who holds neither,
    reported the second; bo attended the turn.

    Expected behavior:
    - neither report is refused; the first task ends `completed`, and the second stays open.
    """
    w, first = sent(space(), "one")
    w, second = sent(w, "two")
    w = fetched(w, "u", first, second)
    w = S.cursor(S.cursor(S.cursor(w, "bo", first), "bo", first), "cy", second)
    w = S.attend(w, "bo", BO, "u")

    assert endings(w) == {first: "completed", second: None}
