# SPDX-License-Identifier: Apache-2.0
"""Every call of the client against a live server in development: the acts `send`, `take`,
`answer`, `refuse`, `release`, `attend`, the take of a seat that registers, and the owner's `rule`;
the signals `pull`, `door` and `card`; and the reads of a task, of a message and of a hold, each
answered in the wire's shape."""

from __future__ import annotations

import uuid

from munus_client import Client, Unsure, digest
from munus_client.reasons import Closed, Full, NotEligible, Superseded, TurnEnded

import pytest
from proxy import Proxy


def registered(server, name: str) -> tuple[Client, str]:
    """A principal of its own, named from `name`, registered at its own seat `agent/<name>`."""
    who = f"{name}-{uuid.uuid4().hex[:8]}"
    client = server.client(who)
    client.register(f"agent/{who}")
    return client, f"agent/{who}"


def sent(server) -> tuple[Client, str, Client, str, str]:
    """Ana's task to bo, each registered: ana, her seat, bo, his seat, and the task."""
    ana, from_ = registered(server, "ana")
    bo, to = registered(server, "bo")
    receipt = ana.send(from_, to, f"status? {uuid.uuid4().hex}")
    return ana, from_, bo, to, receipt["opened"][0]["fact"]


def test_a_send_opens_a_task_its_sender_reads_waiting(server):
    """A send opens a task at the seat it is to, which its sender reads as waiting.

    Scenario: ana and bo each register at their own seat; ana sends bo a task; she reads it.

    Expected behavior:
    - the receipt names the act's id and the digest the client made of it, and opens one task,
      admitted;
    - the task reads as waiting.
    """
    ana, from_ = registered(server, "ana")
    _, to = registered(server, "bo")
    act = {"act": "send", "as": {"seat": from_}, "declared": [to], "content": "status?"}

    receipt = ana.act(act)
    task = receipt["opened"][0]

    assert receipt["digest"] == digest.of({"id": receipt["id"], **act})
    assert (task["kind"], receipt["outcome"]) == ("task", "admitted")
    assert ana.read_task(from_, task["fact"])["task"]["position"] == "waiting"


def test_a_take_then_an_answer_completes_the_task(server):
    """A task its seat takes and answers ends completed by the answer.

    Scenario: ana sends bo a task; bo takes it, then answers it; ana reads it.

    Expected behavior:
    - the task reads closed, completed, its detail `answer`.
    """
    ana, from_, bo, to, task = sent(server)

    bo.take(to, task)
    bo.answer(to, task, "all well")
    seen = ana.read_task(from_, task)["task"]

    assert (seen["position"], seen["ending"], seen["detail"]) == ("closed", "completed", "answer")


def test_the_receipt_of_an_answer_that_came_too_late_says_how_the_task_had_ended(server):
    """An answer of a task that had already ended is recorded, and its receipt says how it ended.

    Scenario: ana sends bo two tasks; bo takes both; ana cancels the first; bo answers each.

    Expected behavior:
    - the first answer's receipt says `late`, `canceled`, and the task reads canceled;
    - the second's, in its time, has no `late`.
    """
    ana, from_, bo, to, task = sent(server)
    other = ana.send(from_, to, f"and the other? {uuid.uuid4().hex}")["opened"][0]["fact"]
    bo.take(to, task)
    bo.take(to, other)
    ana.act({"act": "cancel", "as": {"seat": from_}, "declared": [["task", task]]})

    late = bo.answer(to, task, "all well")
    in_time = bo.answer(to, other, "all well")

    assert late["late"] == "canceled"
    assert ana.read_task(from_, task)["task"]["ending"] == "canceled"
    assert "late" not in in_time


def test_a_question_waits_for_its_reply_and_each_is_one_message_under_a_retry(server):
    """A task's holder asks its sender a question on the task, reads the reply and answers: one task
    from start to end, however often the question is sent.

    Scenario: ana sends bo a task and bo takes it. bo asks ana about it, to be replied to within the
    hour, twice under one id; ana replies on the task; bo pulls it, reads what the pull names last,
    and answers the task.

    Expected behavior:
    - the question is one message, named by both receipts; the task reads `input_required` and says by
      when the reply is due;
    - after the reply the task reads `working`, with no reply due;
    - the pull names the question and the reply, and the reply reads as ana said it;
    - the answer completes the task.
    """
    ana, from_, bo, to, task = sent(server)
    bo.take(to, task)
    due = int(ana.read_task(from_, task)["task"]["opened_at"]) + 3600

    question = [bo.send(to, from_, "in which base?", about=task, reply_by=due, id="q1") for _ in range(2)]
    asked = ana.read_task(from_, task)["task"]
    reply = ana.send(from_, to, "ten", about=task, joins=True)
    replied = ana.read_task(from_, task)["task"]
    shown = bo.pull(to, "work", [task])["shown"][0]
    said = bo.read_message(to, shown["joined_messages"][-1])["message"]
    bo.answer(to, task, "11")

    assert question[0] == question[1]
    named = [receipt["opened"][0] for receipt in (question[0], reply)]
    assert [fact["kind"] for fact in named] == ["message", "message"]
    assert (asked["position"], asked["reply_by"]) == ("input_required", str(due))
    assert (replied["position"], replied.get("reply_by")) == ("working", None)
    assert shown["joined_messages"] == [fact["fact"] for fact in named]
    assert (said["text"], said["author"], said["about"]) == ("ten", from_, task)
    assert ana.read_task(from_, task)["task"]["detail"] == "answer"


def test_a_send_that_may_only_join_is_refused_once_its_task_has_ended(server):
    """A send that may only join a task opens none, and one in a conversation's thread opens a new
    one there.

    Scenario: ana sends bo a task, naming the conversation, and cancels it; then says about it,
    held to joining it; and then sends in the thread of the first message.

    Expected behavior:
    - the first message reads the conversation's name;
    - the send about the ended task is refused `closed`;
    - the one in the thread opens a new task, whose message is in the first message's thread.
    """
    ana, from_ = registered(server, "ana")
    bo, to = registered(server, "bo")
    receipt = ana.send(from_, to, "two seats", context="trip to Lisbon")
    task = receipt["opened"][0]["fact"]
    first = ana.read_task(from_, task)["task"]["message"]
    ana.act({"id": "c1", "act": "cancel", "as": {"seat": from_}, "declared": [["task", task]]})

    with pytest.raises(Closed):
        ana.send(from_, to, "by the window", about=task, joins=True)
    again = ana.send(from_, to, "three seats", thread=first)["opened"][0]

    assert bo.read_message(to, first)["message"]["context"] == "trip to Lisbon"
    assert again["kind"] == "task"
    message = ana.read_task(from_, again["fact"])["task"]["message"]
    assert ana.read_message(from_, message)["message"]["thread"] == first


def test_a_send_that_says_two_things_at_odds_is_refused_before_it_is_sent(server):
    """What no one send says is a `ValueError` before anything is sent, and never the plane's refusal.

    Scenario: ana sends bo a message with each pair of arguments that are at odds, or one that rests
    on `about` with none.

    Expected behavior:
    - each raises `ValueError`, and bo's seat is served nothing.
    """
    ana, from_ = registered(server, "ana")
    _, to = registered(server, "bo")
    at_odds = [
        {"about": "task-1", "thread": "message-1"},
        {"about": "task-1", "context": "trip"},
        {"thread": "message-1", "context": "trip"},
        {"joins": True},
        {"reply_by": 7200},
        {"thread": "message-1", "reply_by": 7200},
        {"about": "task-1", "joins": True, "deadline": 7200},
        {"about": "task-1", "joins": True, "parent": "task-2"},
    ]

    for stated in at_odds:
        with pytest.raises(ValueError):
            ana.send(from_, to, "status?", **stated)

    assert server.unattended(to) == "0"


def test_an_answer_is_read_by_its_two_seats_and_by_no_other(server):
    """What an answer says is read by the asker and by the one who answered, and by nobody else.

    Scenario: ana sends bo a task; bo takes it, then answers it with an object; ana reads the task,
    then the message it names as its answer, as bo does; and cy, at a seat of his own, reads that
    message and one that does not exist.

    Expected behavior:
    - the task names its answer, the one message that joined it;
    - ana and bo read the message: bo's, of the kind `answer`, about the task, its text the object;
    - cy reads `nothing` of both, the same.
    """
    ana, from_, bo, to, task = sent(server)
    cy, elsewhere = registered(server, "cy")
    bo.take(to, task)
    bo.answer(to, task, {"state": "ready"})

    seen = ana.read_task(from_, task)["task"]
    said = [client.read_message(seat, seen["answer"]) for client, seat in ((ana, from_), (bo, to))]
    unseen = [cy.read_message(elsewhere, message) for message in (seen["answer"], "message-0")]

    assert seen["joined_messages"] == [seen["answer"]]
    assert said[0] == said[1]
    message = said[0]["message"]
    assert (message["author"], message["kind"], message["about"]) == (to, "answer", task)
    assert message["text"] == {"state": "ready"}
    assert unseen == [{"nothing": {}}, {"nothing": {}}]


def test_a_refusal_with_its_reason_ends_the_task_refused(server):
    """A task its seat refuses, giving the reason `declined`, ends refused, declined.

    Scenario: ana sends bo a task; bo refuses it, giving `declined`; ana reads it.

    Expected behavior:
    - the task reads closed, refused, its detail `declined`.
    """
    ana, from_, bo, to, task = sent(server)

    bo.refuse(to, task, reason="declined")
    seen = ana.read_task(from_, task)["task"]

    assert (seen["position"], seen["ending"], seen["detail"]) == ("closed", "refused", "declined")


def test_a_task_given_back_waits_again(server):
    """A task its taker releases waits again at its seat.

    Scenario: ana sends bo a task; bo takes it, then releases it; ana reads it.

    Expected behavior:
    - the task reads as taken after the take, and as waiting after the release.
    """
    ana, from_, bo, to, task = sent(server)

    bo.take(to, task)
    taken = ana.read_task(from_, task)["task"]["position"]
    bo.release(to, task=task)

    assert (taken, ana.read_task(from_, task)["task"]["position"]) == ("taken", "waiting")


def test_a_pull_shows_a_task_and_an_attend_ends_its_turn(server):
    """A pull fetches a task its puller holds into a turn, showing it, and an attend ends the turn.

    Scenario: ana sends bo a task; bo takes it, pulls it into the turn `u1`, attends `u1`, then
    pulls it into `u1` again.

    Expected behavior:
    - the pull keeps `u1`, showing the task with ana's message;
    - the attend answers its receipt;
    - the pull after it raises `TurnEnded`.
    """
    _, from_, bo, to, task = sent(server)

    bo.take(to, task)
    kept = bo.pull(to, "u1", [task])
    attended = bo.attend(to, "u1")

    with pytest.raises(TurnEnded):
        bo.pull(to, "u1", [task])
    assert (kept["turn"], [shown["task"] for shown in kept["shown"]]) == ("u1", [task])
    assert kept["shown"][0]["message"]["author"] == from_
    assert attended["opened"] == []


def test_a_registration_of_a_prefix_reads_as_its_hold_and_a_replica_joins_it(server):
    """A runtime's registration of a prefix reads back as its hold, and a replica presenting its
    incarnation joins it.

    Scenario: a runtime registers `review/cases`, whose role matches by prefix; it reads the hold
    its take began; a replica registers presenting incarnation 1.

    Expected behavior:
    - the hold reads live at incarnation 1, covering a prefix;
    - the replica's take lands on the same hold.
    """
    runtime = server.client(f"runtime-{uuid.uuid4().hex[:8]}")
    seat = f"review/cases-{uuid.uuid4().hex[:8]}"

    hold = runtime.register(seat)["opened"][0]["fact"]
    seen = runtime.read_hold(seat, hold)["hold"]
    joined = runtime.register(seat, incarnation=1)["opened"][0]["fact"]

    assert (seen["incarnation"], seen["prefix"], joined) == ("1", True, hold)


def test_a_replaced_client_s_acts_are_refused_and_the_newer_one_goes_on(server):
    """Each act of a client whose registration a newer start replaced is refused, and the newer
    client goes on with its task.

    Scenario: ana sends bo a task, and bo takes it; another client of bo's registers the same seat;
    the first answers the task, sends and attends a turn; the second answers it; then the first
    registers again, and sends.

    Expected behavior:
    - the first client's answer, send and attend each raise `Superseded`;
    - the second client's answer lands, and so does the first's send once it has registered again.
    """
    _, from_, first, seat, task = sent(server)
    first.take(seat, task)
    second = server.client(first.principal)

    second.register(seat)
    for act in (
        lambda: first.answer(seat, task, "late"),
        lambda: first.send(seat, from_, "hi"),
        lambda: first.attend(seat, "n-1"),
    ):
        with pytest.raises(Superseded):
            act()
    second.answer(seat, task, "green")
    first.register(seat)
    back = first.send(seat, from_, "back")

    assert second.read_task(seat, task)["task"]["ending"] is not None
    assert back["opened"][0]["kind"] == "task", back


def test_a_replaced_client_that_sends_its_registration_again_stays_replaced(server):
    """A client whose registration a newer start replaced, and that sends that registration again
    under its id, is answered with the hold it began and still acts under the start it had.

    Scenario: bo's client registers a seat under an id of its own; another client of bo's registers
    the same seat; the first sends its registration again under the same id; then each sends.

    Expected behavior:
    - the registration sent again is answered with the same hold, and names no incarnation;
    - the first client's send raises `Superseded`, and the second's opens a task.
    """
    _, from_, first, seat, _ = sent(server)
    mine = f"start-{uuid.uuid4().hex[:8]}"
    began = first.register(seat, id=mine)
    second = server.client(first.principal)
    second.register(seat)

    again = first.register(seat, id=mine)

    assert (again["opened"], "incarnation" in again) == (began["opened"], False)
    with pytest.raises(Superseded):
        first.send(seat, from_, "late")
    assert second.send(seat, from_, "on")["opened"][0]["kind"] == "task"


def test_a_replaced_client_that_sends_both_its_registrations_again_stays_replaced(server):
    """A client that registered a seat twice, the first hold released, and was then replaced stays
    replaced when it sends both registrations again, the ended hold's first.

    Scenario: bo's client registers a seat, releases it and registers it again, each under an id of
    its own; another client of bo's registers the seat; the first sends its two registrations again
    in their order, then sends.

    Expected behavior:
    - the send raises `Superseded`.
    """
    _, from_, first, seat, _ = sent(server)
    ids = [f"start-{uuid.uuid4().hex[:8]}" for _ in range(2)]
    first.release(seat, hold=first.register(seat, id=ids[0])["opened"][0]["fact"])
    first.register(seat, id=ids[1])
    server.client(first.principal).register(seat)

    for mine in ids:
        first.register(seat, id=mine)

    with pytest.raises(Superseded):
        first.send(seat, from_, "late")


def test_a_client_told_no_start_of_a_later_hold_acts_under_it(server):
    """A client whose hold ended, and that sends again, under its id, the registration by which
    another client began the next hold, acts under that hold, though the answer names no
    incarnation.

    Scenario: bo's client registers a seat and releases it; a second client of bo's registers it
    under an id, and a third starts anew; the first sends the second's registration under its id,
    then sends.

    Expected behavior:
    - the registration's answer names no incarnation;
    - the send opens a task.
    """
    _, from_, first, seat, _ = sent(server)
    first.release(seat, hold=first.register(seat)["opened"][0]["fact"])
    theirs = f"start-{uuid.uuid4().hex[:8]}"
    server.client(first.principal).register(seat, id=theirs)
    server.client(first.principal).register(seat)

    again = first.register(seat, id=theirs)

    assert "incarnation" not in again
    assert first.send(seat, from_, "on")["opened"][0]["kind"] == "task"


def test_a_client_whose_renewal_fails_still_says_its_start(server):
    """A client whose renewal fails, its answer lost or refused, still says the start it acts
    under, so that once a newer start has replaced it each of its acts is refused.

    Scenario: ana sends bo a task, and bo takes it; a replica of bo's joins presenting incarnation
    1, through a proxy, then renews the same way while the proxy loses every answer; another client
    of bo's starts anew; bo renews presenting incarnation 1; then bo and the replica each answer.

    Expected behavior:
    - the lost renewal raises `Unsure`, and bo's `Superseded`;
    - each answer after raises `Superseded`.
    """
    _, _, first, seat, task = sent(server)
    first.take(seat, task)
    proxy = Proxy(server.api, lose=0)
    replica = Client(proxy.url, lambda: server.token, principal=first.principal, deadline=1.0, pause=0.01)
    try:
        replica.register(seat, incarnation=1)
        proxy.lose = 1_000
        with pytest.raises(Unsure):
            replica.register(seat, incarnation=1)
        proxy.lose = 0
        server.client(first.principal).register(seat)
        with pytest.raises(Superseded):
            first.register(seat, incarnation=1)
        for client in (first, replica):
            with pytest.raises(Superseded):
                client.answer(seat, task, "late")
    finally:
        proxy.close()


def test_a_take_of_a_seat_under_one_registered_says_no_start(server):
    """A take of a seat says no start it is made under, though its client registered a seat above
    it: it is judged as any take, and the seat that registration covers is full.

    Scenario: a runtime registers `review/cases-…`, whose role matches by prefix; then a seat under
    it.

    Expected behavior:
    - the second take raises `Full`.
    """
    runtime = server.client(f"runtime-{uuid.uuid4().hex[:8]}")
    seat = f"review/cases-{uuid.uuid4().hex[:8]}"
    runtime.register(seat)

    with pytest.raises(Full):
        runtime.register(f"{seat}/c1")


def test_a_rule_naming_principals_admits_each_of_them_alone_and_a_later_rule_replaces_them(server):
    """A role the owner declares for named principals admits each of them and no other, and a later
    rule of the role naming another replaces them, ending no hold.

    Scenario: the owner rules a role of its own, keyed, eligible to ana and bo, in that order; ana
    registers one of its seats, bo another, then cy a third; the owner rules the role again,
    eligible to cy alone; cy registers again, ana a fourth seat, and ana reads the hold she began.

    Expected behavior:
    - ana's take lands and so does bo's: the list's first principal and its last are both admitted;
    - cy's first take is refused `not_eligible`, with its words;
    - after the second rule, cy's take lands, and ana's is refused `not_eligible`;
    - ana's first hold still reads live.
    """
    role = f"desk{uuid.uuid4().hex[:8]}"
    names = {who: f"{who}-{uuid.uuid4().hex[:8]}" for who in ("ana", "bo", "cy")}
    owner = server.client("owner")
    ana, bo, cy = (server.client(names[who]) for who in ("ana", "bo", "cy"))

    owner.rule(role, eligible=[names["ana"], names["bo"]], scope="key")
    held = ana.register(f"{role}/a")["opened"][0]["fact"]
    bo.register(f"{role}/b")
    with pytest.raises(NotEligible) as before:
        cy.register(f"{role}/c")
    owner.rule(role, eligible=[names["cy"]])
    cy.register(f"{role}/c")
    with pytest.raises(NotEligible):
        ana.register(f"{role}/d")
    seen = ana.read_hold(f"{role}/a", held)["hold"]

    assert before.value.message == "The role does not admit the principal that would take its seat."
    assert seen["live"] is True, seen


def test_any_alone_opens_a_role_and_any_in_a_list_names_a_principal(server):
    """`any`, the bare word, admits every principal; in a list it names a principal so called: on
    the wire a list is always principals.

    Scenario: the owner rules a role of its own, keyed, eligible to `["any"]`; ana registers one of
    its seats; the owner rules the role again, eligible `"any"`; ana registers again.

    Expected behavior:
    - under `["any"]`, ana's take is refused `not_eligible`;
    - under `"any"`, ana's take lands.
    """
    role = f"open{uuid.uuid4().hex[:8]}"
    owner = server.client("owner")
    ana = server.client(f"ana-{uuid.uuid4().hex[:8]}")

    owner.rule(role, eligible=["any"], scope="key")
    with pytest.raises(NotEligible):
        ana.register(f"{role}/a")
    owner.rule(role, eligible="any")
    receipt = ana.register(f"{role}/a")

    assert receipt["opened"], receipt


def test_a_rule_whose_eligible_is_another_text_or_names_nobody_is_refused_before_it_is_sent(server):
    """`eligible` is `any` or a sequence of one principal at least: the client refuses another text,
    and an empty sequence, before anything is sent, and sends a tuple as the list it is.

    Scenario: the owner rules a role of its own with `eligible="pf:runner-1"`, then with
    `eligible=[]`, then with `eligible=()`; then with `eligible=("ana", "bo")`; ana registers one of
    its seats.

    Expected behavior:
    - each of the first three raises `ValueError` before it is sent: the plane would refuse each as
      a form it does not read, which is no `ValueError`;
    - the tuple's rule lands, and ana's take lands under it.
    """
    role = f"named{uuid.uuid4().hex[:8]}"
    owner = server.client("owner")
    ana = server.client("ana")
    refused = []

    for eligible in ("pf:runner-1", [], ()):
        with pytest.raises(ValueError) as raised:
            owner.rule(role, eligible=eligible, scope="key")
        refused.append(str(raised.value))
    owner.rule(role, eligible=("ana", "bo"), scope="key")
    receipt = ana.register(f"{role}/a")

    assert "a principal is named as `['pf:runner-1']`" in refused[0], refused
    assert refused[1:] == ["`eligible` names one principal at least, or is `any`"] * 2, refused
    assert receipt["opened"], receipt


def test_a_registration_s_door_and_card_are_kept(server):
    """A registration's door and card are kept as its runtime states them.

    Scenario: a runtime registers `review/cases`; it opens its door at a URL on 127.0.0.1 with a
    wait of 30 seconds and two hands at once, then states its card, a wait of 30 seconds and a hand
    repeated safe.

    Expected behavior:
    - the door is kept at that URL, with that wait and those hands at once;
    - the card is kept, of the registration.
    """
    runtime = server.client(f"runtime-{uuid.uuid4().hex[:8]}")
    seat = f"review/cases-{uuid.uuid4().hex[:8]}"
    hold = runtime.register(seat)["opened"][0]["fact"]

    door = runtime.door(hold, "http://127.0.0.1:9/bell", wait=30, at_once=2)
    card = runtime.card(hold, wait=30, repeat_safe=True)

    assert (door["url"], door["wait"], door["at_once"]) == ("http://127.0.0.1:9/bell", "30", "2")
    assert card["registration"] == hold


def test_a_released_registration_leaves_its_seat_to_another_principal(server):
    """A registration of a prefix ends at its release, and another principal takes the seat.

    Scenario: one runtime registers a seat under `review`; a second tries to, then the first
    releases the hold its take began, and the second registers the seat again.

    Expected behavior:
    - the second's first try is refused `full`, and its second begins a hold of its own.
    """
    first, second = (server.client(f"runtime-{uuid.uuid4().hex[:8]}") for _ in range(2))
    seat = f"review/cases-{uuid.uuid4().hex[:8]}"
    hold = first.register(seat)["opened"][0]["fact"]

    with pytest.raises(Full):
        second.register(seat)
    first.release(seat, hold=hold)
    anew = second.register(seat)["opened"][0]["fact"]

    assert anew != hold
