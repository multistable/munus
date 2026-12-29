# SPDX-License-Identifier: Apache-2.0
"""Waking (§8.4, rule 7, and the guard on wakes of §6.7): when a wake is owed, what the receipt reports,
the spend line, and the wake's own call."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T, wakes as W
from kernel.entry import brief
from kernel.props import check
from kernel.world import World
from seats import set_lines

SENDER, OTHER, RUN = ("agent", "ana"), ("agent", "bo"), ("agent", "run")
MIN = 60


def space(**card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "bo", "agent", "bo")
    w, b = H.take(w, "runtime", "agent", "run")
    return W.card(w, "runtime", b, **card), b


def space_with_a_door(push=False, **card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, **card)
    return D.open_door(w, "runtime", b, push=push), b


def asked(w, who, seat, text):
    w, t = W.send(w, who, seat, RUN, text, wake=True)
    return answered(w), w.receipts[t]["wake"]


def answered(w, seat=RUN):
    """What is owed at the seat called, and its door's `ok`."""
    b = next(i for i, x in w.bindings.items() if x["live"] and (x["role"], x["region"]) == seat)
    if b not in getattr(w, "doors", {}):
        w = D.open_door(w, w.bindings[b]["principal"], b)
    n = len(wake_calls(w, b))
    w = D.react(w)
    return D.wake_reply(w, b, wake_calls(w, b)[-1]["wake"], "ok") if len(wake_calls(w, b)) > n else w


def wake_calls(w, b):
    return [c for c in w.doors[b]["calls"] if c["call"] == "wake"]


def wake_space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, wakeable=True)
    return D.open_door(w, "runtime", b), b


# ---- a wake is owed only where a send asks for one, or the receiver's card declares that arrivals wake it (§8.4, rule 7) ----
def test_a_quiet_send_owes_no_wake_even_while_something_waits():
    w, _ = space(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "quiet")
    assert w.tasks[t]["open"] and W.owed(w, RUN) == [] and check(w) == []


def test_a_send_that_asks_owes_one_wake():
    w, _ = space(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert W.owed(w, RUN) == [t]


def test_a_receiver_that_declares_arrivals_wake_it_is_woken_by_a_quiet_send():
    w, _ = space(wakeable=True, arrivals_wake=True)
    w, t = W.send(w, "ana", SENDER, RUN, "quiet")
    assert W.owed(w, RUN) == [t]


def test_a_receiver_whose_card_says_it_may_not_be_woken_is_never_owed_a_wake():
    w, _ = space(wakeable=False)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert W.owed(w, RUN) == [] and w.tasks[t]["open"]                 # the message is kept


# ---- the receipt reports the decision at once: granted, folded or deferred, and why (§8.4, rule 7; §6.7) ----
def test_arrivals_inside_the_fold_wait_for_its_end_and_share_one_call():
    w, b = two_senders()
    w, first = asked(w, "ana", SENDER, "one")
    w, two = W.send(H.tick(w, 5 * MIN), "bo", OTHER, RUN, "two", wake=True)
    w, three = W.send(H.tick(w, 5 * MIN), "ana", SENDER, RUN, "three", wake=True)
    assert first == dict(decision="granted", why=None)
    assert [w.receipts[t]["wake"] for t in (two, three)] == [dict(decision="folded", why="fold")] * 2
    w = D.react(H.tick(w, 5 * MIN - 1))
    assert len(wake_calls(w, b)) == 1
    w = answered(H.tick(w, 1))
    assert calls_of(w, b, 1) == [(three, 1)] and W.owed(w, RUN) == []
    w, fourth = asked(H.tick(w, 16 * MIN), "ana", SENDER, "four")
    assert fourth["decision"] == "granted"


def test_each_sender_has_a_half_share_of_the_day_and_the_seat_twelve():
    w, _ = space(wakeable=True)
    out = []
    for i in range(7):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append(r["decision"])
    assert out == ["granted"] * 6 + ["deferred"] and w.receipts[max(w.tasks)]["wake"]["why"] == "share"
    for i in range(6):
        w, r = asked(H.tick(w, 16 * MIN), "bo", OTHER, "b%d" % i)
    assert r["decision"] == "granted"
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "cy", "agent", "cy")
    w, r = asked(H.tick(w, 16 * MIN), "cy", ("agent", "cy"), "c")
    assert r == dict(decision="deferred", why="guard") and check(w) == []


def test_a_senders_share_of_the_wakes_of_a_day_is_compared_exactly_with_no_rounding():
    """A sender's share of a seat's wakes in a day is the day's wakes times the share, compared exactly: at a share of
    0.07 of 100 wakes, its 7th wake is granted and its 8th deferred.

    Scenario: the guard on wakes allows 100 a day at a seat, and a sender's share is 0.07; ana asks the woken seat
    something eight times, 16 minutes apart, each past the fold (§6.2, "Which side of a line": with no rounding).

    Expected behavior:
    - the first seven are granted, and the eighth is deferred by its share.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 100, "wake_share": 0.07})
    out = []
    for i in range(8):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append(r["decision"])
    assert out == ["granted"] * 7 + ["deferred"] and w.receipts[max(w.tasks)]["wake"]["why"] == "share"


def test_a_wake_is_counted_with_itself_against_a_share_that_is_not_whole():
    """A sender's wake is counted with itself against its share, and a share that is not whole is not rounded up: of
    13 wakes at a share of one half, 6.5, its 7th wake is past it.

    Scenario: the guard on wakes allows 13 a day at a seat, and a sender's share is 0.5; ana asks the woken seat
    something eight times, 16 minutes apart, each past the fold (§6.2, "Which side of a line": an act is counted with
    itself, and a part of a line is compared as it is, with no rounding).

    Expected behavior:
    - the first six are granted, and the seventh and eighth are deferred by her share.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 13, "wake_share": 0.5})
    out = []
    for i in range(8):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 6 + [("deferred", "share")] * 2


def test_a_wake_is_counted_with_itself_against_a_line_of_wakes_that_is_not_whole():
    """A seat's wakes in a day are counted with the wake asked against the line, and a line that is not whole is not
    rounded up: under a line of 2.5, the third wake is past it.

    Scenario: the guard on wakes allows 2.5 a day at a seat, and a sender's share is the whole of it; ana asks the
    woken seat something three times, 16 minutes apart (§6.2: an act is counted with itself).

    Expected behavior:
    - the first two are granted, and the third is deferred by the guard.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wakes": 2.5, "wake_share": 1})
    out = []
    for i in range(3):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 2 + [("deferred", "guard")]


def test_a_wake_share_of_0_fills_none_of_the_wakes():
    """A wake share of 0 is a share: a sender's wakes fill none of the day's, so its first wake is deferred.

    Scenario: a sender's share of a seat's wakes is 0 (§6.7), and ana asks the woken seat something.

    Expected behavior:
    - her wake is deferred `share`, as a task is gated `share` under a share of 0 of a cap.
    """
    w, _ = space(wakeable=True)
    w = set_lines(w, {"wake_share": 0})
    w, r = asked(w, "ana", SENDER, "one, under a share of none")
    assert (r["decision"], r["why"]) == ("deferred", "share")


def test_a_card_that_may_not_be_woken_is_reported_as_deferred_by_the_card():
    w, _ = space(wakeable=False)
    w, r = asked(w, "ana", SENDER, "one")
    assert r == dict(decision="deferred", why="card")


# ---- past the spend line a send keeps its message and loses its wake; the estimate is the card's word (§6.7) ----
def test_a_wake_whose_card_price_passes_the_line_for_a_send_is_deferred_and_the_message_kept():
    w, _ = space(wakeable=True, wake_cost={"money": 140})
    W.spend_line(w, per_send={"money": 100})
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    assert w.tasks[t]["open"] and W.owed(w, RUN) == []
    assert w.receipts[t]["wake"] == dict(decision="deferred", why="spend", estimate={"money": 140}, source="card")


def test_the_line_for_a_space_in_a_day_counts_the_estimates_of_the_wakes_answered():
    w, _ = space(wakeable=True, wake_cost={"money": 50})
    W.spend_line(w, per_day={"money": 100})
    out = []
    senders = [("ana", SENDER), ("bo", OTHER), ("ana", SENDER)]
    for i, (who, seat) in enumerate(senders):
        w, t = W.send(H.tick(w, 16 * MIN), who, seat, RUN, "m%d" % i, wake=True)
        w = answered(w)
        out.append(w.receipts[t]["wake"]["decision"])
    assert out == ["granted", "granted", "deferred"] and all(x["open"] for x in w.tasks.values()) and check(w) == []


def test_wakes_whose_estimates_reach_the_line_for_a_day_exactly_are_granted():
    """Money is compared as it is written: wakes whose estimates sum to the line for a day reach it and do not pass it.

    Scenario: the card prices each wake at 0.1 of money, and the line on the spend on wakes in a day is 0.3; ana asks
    the woken seat something four times, 16 minutes apart (§6.2, "Which side of a line": a count equal to the line's
    number is within it, and a number is compared with no rounding).

    Expected behavior:
    - the first three are granted, the third reaching the line, and the fourth is deferred by the spend.
    """
    w, _ = space(wakeable=True, wake_cost={"money": 0.1})
    w = set_lines(w, {"spend": {"per_day": {"money": 0.3}}})       # the owner's limit, so that the vector holds it
    out = []
    for i in range(4):
        w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a%d" % i)
        out.append((r["decision"], r["why"]))
    assert out == [("granted", None)] * 3 + [("deferred", "spend")]


def test_a_wake_whose_estimate_reaches_the_line_for_one_wake_exactly_is_granted():
    """Reaching the line on the spend of one wake is not passing it: an estimate equal to the line is within it.

    Scenario: the card prices each wake at 0.1 of money, and the line on the spend of one wake is 0.1; ana asks the
    woken seat something. Then the owner lowers that line to 0.09, and 16 minutes later ana asks again (§6.2, "Which
    side of a line": a number equal to the line's is within it, compared with no rounding).

    Expected behavior:
    - the first is granted, its estimate reaching the line;
    - the second is deferred by the spend, its estimate past the line.
    """
    w, _ = space(wakeable=True, wake_cost={"money": 0.1})
    w = set_lines(w, {"spend": {"per_send": {"money": 0.1}}})       # the owner's limit, so that the vector holds it
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a0")
    assert (r["decision"], r["why"]) == ("granted", None)
    w = set_lines(w, {"spend": {"per_send": {"money": 0.09}}})
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "a1")
    assert (r["decision"], r["why"]) == ("deferred", "spend")


# ---- the wake's call: recorded before it is made, answered `ok`, made again on the door's schedule (§8.4, rule 7) ----
def test_an_unanswered_wake_is_called_again_on_the_doors_schedule_and_spends_none_of_the_budget():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    for _ in range(200):                                              # 2,000 seconds
        w = D.react(H.tick(w, 10))
    wakes = [c for c in w.doors[b]["calls"] if c["call"] == "wake"]
    assert [c["attempt"] for c in wakes] == [1, 2, 3, 4, 5] and all(c["wake"] == wakes[0]["wake"] for c in wakes)
    assert w.wakes["granted"] == [] and W.owed(w, RUN) == [t]         # no `ok`: none of the budget, and owed still
    assert [e["act"] for e in w.entries].count("wake") == 5 and check(w) == []


def test_a_wake_answered_ok_is_not_called_again():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    w = D.react(w)
    w = D.wake_reply(w, b, w.doors[b]["calls"][-1]["wake"], "ok")
    for _ in range(30):
        w = D.react(H.tick(w, 10))
    assert [c["call"] for c in w.doors[b]["calls"]].count("wake") == 1


# ---- a wake that is owed is called while its request stands: however late the courier, across an interruption, and only once a gated send passes (§8.4, rule 7) ----
def test_an_unanswered_wake_is_called_however_late_the_courier_and_no_more_once_it_is_a_day_old():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "wake me", wake=True)
    w = D.react(H.tick(w, 16 * 60))
    assert len(wake_calls(w, b)) == 1
    w = D.react(H.tick(w, 86400 - 16 * 60 - 1))
    assert len(wake_calls(w, b)) == 2 and W.owed(w, RUN) == [t]
    w = D.react(H.tick(w, 1))
    assert W.owed(w, RUN) == []
    w = D.react(H.tick(w, 86400))
    assert len(wake_calls(w, b)) == 2


def test_after_an_interruption_a_wakes_unanswered_call_is_made_again_on_its_schedule():
    w, b = space_with_a_door(wakeable=True)
    w, t = W.send(w, "ana", SENDER, RUN, "wake me", wake=True)
    w = D.react(H.outage(D.react(w), 16 * 60))                         # its retry's time passed during the interruption
    assert calls_of(w, b) == [(t, 1), (t, 2)]
    w = D.react(H.tick(w, 149))
    assert len(wake_calls(w, b)) == 2
    w = D.react(H.tick(w, 1))                                         # the wait of 30 s, and two minutes
    assert calls_of(w, b, 2) == [(t, 3)]


def test_a_wake_asked_on_a_gated_send_is_decided_at_its_pass_and_not_called_while_it_waits():
    from kernel import rules as R
    w, b = space_with_a_door(wakeable=True)
    w, g = W.send(w, "ana", SENDER, RUN, "wake me once approved", wake=True, gate="approval")
    w = D.react(H.tick(w, 10))
    assert wake_calls(w, b) == [] and w.receipts[g]["wake"]["decision"] == "at the pass"
    w = S.witness(w, "owner", None, g)                                     # a witness that is not the act's author
    t = max(w.tasks, key=lambda x: int(x[1:]))
    assert w.receipts[t]["wake"]["decision"] == "granted"
    w = D.react(w)
    assert [c["wake"] for c in wake_calls(w, b)] == [t]


def test_a_wake_granted_just_before_an_outage_longer_than_the_fold_is_called_after_it():
    w, b = wake_space()
    w, t = W.send(w, "ana", ("agent", "ana"), ("agent", "run"), "now please", wake=True)
    assert w.receipts[t]["wake"]["decision"] == "granted"
    w = H.outage(w, 16 * 60)                                        # the courier never ran inside the fold
    w = D.react(H.tick(w, 1))
    assert len(wake_calls(w, b)) == 1


def test_the_fold_is_counted_from_the_doors_ok_and_not_from_the_send_nor_the_call():
    w, b = wake_space()
    w, t = W.send(w, "ana", SENDER, RUN, "now please", wake=True)
    w = D.react(H.tick(w, 600))                                       # the courier is late
    w = D.wake_reply(H.tick(w, 20), b, t, "ok")
    w, u = W.send(H.tick(w, 899), "ana", SENDER, RUN, "more", wake=True)
    assert w.receipts[u]["wake"] == dict(decision="folded", why="fold")
    assert len(wake_calls(D.react(w), b)) == 1
    w = D.react(H.tick(w, 1))
    assert calls_of(w, b, 1) == [(u, 1)]


# ---- a notice that a subscription serves is an arrival (§8.4, rule 7) ----
@pytest.mark.parametrize("on", [True, False])
def test_a_notice_wakes_its_subscriber_on_its_own_share_and_on_no_receipt(on):
    w, b = space_with_a_door(wakeable=True, arrivals_wake=True)
    w.counts["notices_wake"] = on
    w, t = T.send(w, "ana", SENDER, ("agent", "ana"), "a fact the subscriber watches")
    w = W.serve_notice(w, RUN, t, "runtime")
    assert ("notice", t) in w.heads[RUN]
    assert [brief(e)[-1] for e in w.entries if e["act"] == "wake" and RUN in brief(e)] == (["granted"] if on else [])
    assert (W.owed(w, RUN) == [t]) is on and t not in w.receipts
    w = D.react(w)
    assert len(wake_calls(w, b)) == (1 if on else 0)


# ---- with nothing set, a notice wakes its subscriber (§8.4, rule 7) ----
def test_with_nothing_set_a_notice_wakes_its_subscriber():
    w, b = space_with_a_door(wakeable=True, arrivals_wake=True)
    w, t = T.send(w, "ana", SENDER, ("agent", "ana"), "a fact the subscriber watches")
    w = W.serve_notice(w, RUN, t, "runtime")
    assert W.owed(w, RUN) == [t]


# ---- until when a request for a wake stands (§8.4, rule 7) ----
def test_a_request_folded_after_the_doors_ok_is_called_for_once_the_fold_ends():
    w, b = wake_space()
    w, _ = asked(w, "ana", SENDER, "one")
    w, t = W.send(H.tick(w, 60), "ana", SENDER, RUN, "two", wake=True)
    w = D.react(H.tick(w, 839))
    assert len(wake_calls(w, b)) == 1
    w = D.react(H.tick(w, 1))
    assert [c["wake"] for c in wake_calls(w, b)][1:] == [t] and check(w) == []


def test_a_request_the_day_has_no_room_for_is_called_for_once_it_has():
    w, b = wake_space()
    w = set_lines(w, {"wakes": 1, "wake_share": 1})
    w, _ = asked(w, "ana", SENDER, "one")
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "two")
    assert r == dict(decision="deferred", why="guard") and len(wake_calls(w, b)) == 1
    w = D.react(H.tick(w, 86400 - 16 * MIN - 1))
    assert len(wake_calls(w, b)) == 1
    w = D.react(H.tick(w, 1))
    assert len(wake_calls(w, b)) == 2 and check(w) == []


def test_a_request_whose_task_ended_or_was_fetched_is_called_for_no_more():
    from kernel import tasks as T
    w, b = wake_space()
    w, _ = asked(w, "ana", SENDER, "one")
    w, t = W.send(H.tick(w, 60), "ana", SENDER, RUN, "two", wake=True)
    ended = D.react(H.tick(S.cancel(w, "ana", t, as_seat=SENDER), 900))
    assert len(wake_calls(ended, b)) == 1 and W.owed(ended, RUN) == []
    w, _ = S.take(w, "runtime", t, as_seat=RUN, task=True)
    w = D.pull(w, "runtime", RUN, "turn", [t])
    w = D.react(H.tick(w, 900))
    assert len(wake_calls(w, b)) == 1 and W.owed(w, RUN) == []


def test_a_request_made_in_an_open_turn_is_met_by_a_second_fetch_in_it_and_not_by_the_first():
    w, b = wake_space()
    w, t = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.wake_reply(D.react(w), b, t, "ok")
    w, _ = S.take(w, "runtime", t, as_seat=RUN, task=True)
    w = D.pull(w, "runtime", RUN, "turn", [t])
    w, _ = W.send(w, "ana", SENDER, RUN, "more", about=t, wake=True)
    again = D.react(H.tick(D.pull(w, "runtime", RUN, "turn", [t]), 900))
    assert len(wake_calls(again, b)) == 1 and W.owed(again, RUN) == []
    assert D.counts(again, t)["showings"] == D.counts(w, t)["showings"]
    w = D.react(H.tick(w, 900))
    assert len(wake_calls(w, b)) == 2


def test_the_entries_of_a_joined_messages_wake_name_its_task_and_its_call_the_message():
    w, b = wake_space()
    w, t = W.send(w, "ana", SENDER, RUN, "one")
    w, m = W.send(w, "ana", SENDER, RUN, "more", about=t, wake=True)
    w = D.react(w)
    assert m != t and [c["wake"] for c in wake_calls(w, b)] == [m]
    w = D.wake_reply(w, b, m, "ok")
    assert [t in brief(e) and m not in brief(e) for e in w.entries if e["act"] == "wake"] == [True, True]


def test_a_wake_is_counted_to_whoever_asked_first_among_those_the_guard_allows():
    w, b = wake_space()
    w, _ = H.take(w, "bo", "agent", "bo")
    w = set_lines(w, {"wakes": 4})                                    # a share of two
    for text in ("one", "two"):
        w, _ = asked(H.tick(w, 16 * MIN), "ana", SENDER, text)
    w, _ = W.send(H.tick(w, 16 * MIN), "ana", SENDER, RUN, "three", wake=True)   # past her share, and it stands
    w, t = asked(H.tick(w, MIN), "bo", OTHER, "four")
    assert t["decision"] == "granted" and [c["wake"] for c in wake_calls(w, b)][-1] == max(w.tasks)
    assert [u for _, _, us in w.wakes["granted"] for u in us] == ["ana", "ana", "bo"]


def test_a_request_for_a_task_gated_at_a_cap_waits_until_the_task_starts():
    w, b = wake_space()
    w = S.rule(w, "owner", "limit", unattended=1)
    w, first = asked(w, "ana", SENDER, "one")
    w, gated = W.send(w, "ana", SENDER, RUN, "two", wake=True)
    w = D.react(H.tick(w, 20 * MIN))
    assert w.tasks[gated]["gated"] and len(wake_calls(w, b)) == 1     # its time came, and nothing is called for it
    one = next(t for t in w.tasks if t != gated)
    w = D.react(S.cancel(w, "ana", one, as_seat=SENDER))
    assert not w.tasks[gated]["gated"] and [c["wake"] for c in wake_calls(w, b)] == [one, gated]


def test_a_door_opened_again_is_called_for_what_it_did_not_answer_no_sooner_than_its_retry():
    w, b = wake_space()
    w, t = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    for _ in range(12):
        w = D.react(H.tick(w, 30 * MIN))
    calls = calls_of(w, b)
    again = w.wakes["calls"][RUN]["again"]
    w = D.react(D.open_door(H.tick(w, MIN), "runtime", b))
    assert calls_of(w, b, len(calls)) == []                           # its retry is up to an hour away
    w = D.react(H.tick(w, again - w.now))
    assert calls_of(w, b, len(calls)) == [(t, calls[-1][1] + 1)]


def test_a_raised_line_on_wakes_frees_what_waits_for_it_at_the_next_pass():
    w, b = wake_space()
    w = S.rule(w, "owner", "limit", wakes=2)                          # a share of one
    w, _ = asked(w, "ana", SENDER, "one")
    w, t = W.send(H.tick(w, 20 * MIN), "ana", SENDER, RUN, "two", wake=True)
    w = D.react(w)
    assert len(wake_calls(w, b)) == 1
    w = D.react(S.rule(w, "owner", "limit", wakes=100))
    assert [c["wake"] for c in wake_calls(w, b)][1:] == [t]


# ---- what is kept once for the address (§8.4, rule 7) ----
def two_senders(**lines):
    w, b = wake_space()
    w, _ = H.take(w, "bo", "agent", "bo")
    return (set_lines(w, lines) if lines else w), b


def calls_of(w, b, start=0):
    return [(c["wake"], c["attempt"]) for c in wake_calls(w, b)[start:]]


def test_a_request_the_guard_allows_does_not_wait_for_a_retry_and_starts_the_schedule_again():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    for _ in range(12):
        w = D.react(H.tick(w, 30 * MIN))
    n = len(wake_calls(w, b))
    w, t = W.send(H.tick(w, MIN), "bo", OTHER, RUN, "two", wake=True)
    assert w.receipts[t]["wake"] == dict(decision="granted", why=None)
    w = D.react(w)
    assert calls_of(w, b, n) == [(t, 1)]
    w = D.wake_reply(w, b, t, "ok")
    assert W.owed(w, RUN) == []                                       # it was made for the first request too


def test_no_call_is_made_while_one_is_outstanding_which_it_is_to_the_time_by_which_a_reply_counts():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    w, two = W.send(H.tick(w, 10), "bo", OTHER, RUN, "two", wake=True)
    assert w.receipts[two]["wake"]["decision"] == "folded"
    w = D.react(D.open_door(D.react(w), "runtime", b))
    assert calls_of(w, b) == [(one, 1)]
    w = D.react(H.tick(w, 20))                                        # the door's wait, of 30 s, ends in this second
    assert calls_of(w, b) == [(one, 1)]
    w = D.react(H.tick(w, 1))
    assert calls_of(w, b) == [(one, 1), (two, 1)]


@pytest.mark.parametrize("at, counted", [(29, True), (30, True), (31, False)])
def test_an_ok_in_the_last_second_a_reply_counts_is_one_though_another_request_waits(at, counted):
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    w, two = W.send(H.tick(w, 10), "bo", OTHER, RUN, "two", wake=True)
    w = D.react(H.tick(w, at - 10))                                   # the courier passes before the answer comes
    w = D.react(D.wake_reply(w, b, one, "ok"))
    assert [us for _, _, us in w.wakes["granted"]] == ([["ana"]] if counted else [])
    assert W.owed(w, RUN) == ([two] if counted else [one, two])
    assert calls_of(w, b, 1) == ([] if counted else [(two, 1)])
    w = D.react(H.tick(w, 899))                                       # the fold the `ok` started, where it counted
    assert len(wake_calls(w, b)) == (1 if counted else 3)
    w = D.react(H.tick(w, 1))
    assert not counted or calls_of(w, b, 1) == [(two, 1)]


def test_an_ok_ends_all_its_call_was_made_for_though_the_one_it_names_no_longer_stands():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w, two = W.send(w, "bo", OTHER, RUN, "two", wake=True)
    w = D.react(w)
    w = D.react(S.cancel(w, "bo", two, as_seat=OTHER))
    w = D.wake_reply(w, b, two, "ok")
    assert W.owed(w, RUN) == [] and [us for _, _, us in w.wakes["granted"]] == [["ana"]]
    w = D.react(H.tick(w, 20 * MIN))
    assert calls_of(w, b) == [(two, 1)]


def test_a_request_past_its_share_waits_for_it_and_another_principals_is_called_at_once():
    w, b = two_senders(wakes=4)                                       # a share of two
    for text in ("one", "two"):
        w, _ = asked(H.tick(w, 16 * MIN), "ana", SENDER, text)
    w, late = W.send(H.tick(w, 16 * MIN), "ana", SENDER, RUN, "three", wake=True)
    w = D.react(H.tick(w, 60 * MIN))
    n = len(wake_calls(w, b))
    assert w.receipts[late]["wake"] == dict(decision="deferred", why="share") and n == 2
    w, t = W.send(w, "bo", OTHER, RUN, "four", wake=True)
    w = D.wake_reply(D.react(w), b, t, "ok")
    assert calls_of(w, b, n) == [(t, 1)] and W.owed(w, RUN) == []


def test_a_registration_that_starts_anew_leaves_the_call_made_at_it_outstanding_and_its_ok_counts():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    w, _ = H.take(H.tick(w, 5), "runtime", "agent", "run")
    w = D.react(w)
    assert calls_of(w, b) == [(one, 1)]
    w = D.react(D.wake_reply(w, b, one, "ok"))
    assert W.owed(w, RUN) == [] and [u for _, _, us in w.wakes["granted"] for u in us] == ["ana"]


def test_an_ok_from_a_registration_that_ended_counts_and_the_next_holder_is_not_called_for_it():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    w = D.react(H.release(H.tick(w, 5), "runtime", b))
    w = D.react(D.wake_reply(w, b, one, "ok"))
    assert W.owed(w, RUN) == [] and [u for _, _, us in w.wakes["granted"] for u in us] == ["ana"]
    w, new = H.take(w, "runtime", "agent", "run")
    w = D.react(D.open_door(W.card(w, "runtime", new, wakeable=True), "runtime", new))
    assert calls_of(w, new) == []


def test_a_card_that_lets_it_be_woken_again_has_what_is_owed_called_for_as_its_retry():
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    w = D.react(H.tick(W.card(w, "runtime", b, wakeable=False), 20 * MIN))
    assert calls_of(w, b) == [(one, 1)] and W.owed(w, RUN) == [one]
    w = D.react(W.card(w, "runtime", b, wakeable=True))
    assert calls_of(w, b, 1) == [(one, 2)]                            # its retry's time passed while the card said no


@pytest.mark.parametrize("late, counted", [(0, ["ana"]), (1, []), (10, [])])
def test_an_ok_counts_by_its_time_and_after_it_ends_nothing_counts_nothing_and_starts_no_fold(late, counted):
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(w)
    again = w.wakes["calls"][RUN]["again"]
    w = D.wake_reply(H.tick(w, wake_calls(w, b)[0]["reply_by"] - w.now + late), b, one, "ok")
    assert [u for _, _, us in w.wakes["granted"] for u in us] == counted
    assert W.owed(w, RUN) == ([] if counted else [one])
    if not counted:
        w = D.react(H.tick(w, max(0, again - w.now)))
        assert calls_of(w, b) == [(one, 1), (one, 2)]                 # on its schedule, no fold before it


def test_a_call_that_waits_for_its_retry_is_not_due_though_its_door_is_opened_again():
    """A send reads `folded` where a call there may be made and no pass has made it yet, and not where one waits.

    Scenario: ana asks at 0, the call at 0 has no answer, and the door is opened again at 40; bo asks before the courier
    passes; then, in a space of the same kind, bo asks at 0 before the courier has passed for ana's request.

    Expected behavior:
    - at 40 bo's wake reads `granted`: ana's call waits for its retry, and nothing else is due;
    - at 0 bo's reads `folded`: ana's call is due.
    """
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    before = w
    w = D.open_door(H.tick(D.react(w), 40), "runtime", b)
    w, two = W.send(w, "bo", OTHER, RUN, "two", wake=True)
    assert w.receipts[two]["wake"] == dict(decision="granted", why=None)
    w, two = W.send(before, "bo", OTHER, RUN, "two", wake=True)
    assert w.receipts[two]["wake"] == dict(decision="folded", why="fold")


def test_a_card_that_comes_to_say_yes_brings_forward_no_call_that_waits_for_its_retry():
    """A card that says no and then yes again leaves a retry its own time.

    Scenario: ana asks at 0, and the call at 0 has no answer in the 30 seconds a reply counts, so another waits for 90;
    the card says at 35 that the runtime may not be woken, and at 40 that it may; the courier passes after each, and at
    89 and at 90.

    Expected behavior:
    - no pass before 90 calls, and call 2 is made at 90.
    """
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = D.react(W.card(H.tick(D.react(w), 35), "runtime", b, wakeable=False))
    w = D.react(W.card(H.tick(w, 5), "runtime", b, wakeable=True))
    w = D.react(H.tick(w, 49))
    assert calls_of(w, b) == [(one, 1)]
    w = D.react(H.tick(w, 1))
    assert calls_of(w, b) == [(one, 1), (one, 2)]


def test_a_registration_that_begins_brings_forward_no_call_that_waits_for_its_retry():
    """A registration that starts anew leaves a retry its own time, and so does the next one at the address.

    Scenario: ana asks at 0, and the call at 0 has no answer in the 30 seconds a reply counts, so another waits for 90.
    In one space the runtime's registration starts anew at 40; in the other it is released then, and the next begins,
    with a card that says it may be woken and a door. The courier passes at 40, at 89 and at 90.

    Expected behavior:
    - in each, no pass before 90 calls, and call 2 is made at 90, at the door of the registration that is live by then.
    """
    w, b = two_senders()
    w, one = W.send(w, "ana", SENDER, RUN, "one", wake=True)
    w = H.tick(D.react(w), 40)
    anew, _ = H.take(w, "runtime", "agent", "run")
    new, n = H.take(H.release(w, "runtime", b), "runtime", "agent", "run")
    new = D.open_door(W.card(new, "runtime", n, wakeable=True), "runtime", n)
    for w, at, before in ((anew, b, [(one, 1)]), (new, n, [])):
        w = D.react(H.tick(D.react(w), 49))
        assert calls_of(w, at) == before
        w = D.react(H.tick(w, 1))
        assert calls_of(w, at) == before + [(one, 2)]


def test_the_attempt_counts_the_calls_at_the_address_whoever_asked_until_the_guard_allows_a_new_request():
    w, b = two_senders(wakes=2)                                       # a share of one
    w, _ = asked(w, "ana", SENDER, "one")
    w, two = W.send(H.tick(w, 16 * MIN), "bo", OTHER, RUN, "two", wake=True)
    w = D.react(w)
    w, three = W.send(H.tick(w, 40), "ana", SENDER, RUN, "three", wake=True)   # past her share: allowed no call
    assert w.receipts[three]["wake"] == dict(decision="deferred", why="share")
    w = D.react(D.react(H.tick(w, 50)))
    assert calls_of(w, b, 1) == [(two, 1), (three, 2)]                # on the address's schedule, by the last asked
    w = D.react(S.rule(w, "owner", "limit", wakes=100))
    assert calls_of(w, b, 3) == []                                    # one is outstanding
    w = D.react(H.tick(w, 90))
    w, four = W.send(w, "ana", SENDER, RUN, "four", wake=True)
    w = D.react(w)
    assert calls_of(w, b, 3) == [(four, 1)]


@pytest.mark.parametrize("hours, called", [(23, True), (25, False)])
def test_the_day_of_a_request_whose_task_waits_at_a_cap_runs_from_when_it_was_asked(hours, called):
    w, b = two_senders()
    w = S.rule(w, "owner", "limit", unattended=1)
    w, _ = asked(w, "ana", SENDER, "one")
    one = max(w.tasks)
    w, gated = W.send(w, "ana", SENDER, RUN, "two", wake=True)
    w = D.react(S.cancel(H.tick(w, hours * 3600), "ana", one, as_seat=SENDER))
    assert not w.tasks[gated]["gated"] and calls_of(w, b, 1) == ([(gated, 1)] if called else [])


# ---- the spend line: before the fold, and by the wakes answered (§6.7; §8.4, rule 7) ----
def test_a_wake_past_the_spend_line_is_deferred_by_it_in_a_fold_too_and_nothing_is_owed():
    w, b = space_with_a_door(wakeable=True, wake_cost={"money": 60})
    W.spend_line(w, per_day={"money": 100})
    w, first = asked(w, "ana", SENDER, "one")
    w, t = W.send(H.tick(w, MIN), "ana", SENDER, RUN, "two", wake=True)
    assert first["decision"] == "granted"
    assert w.receipts[t]["wake"] == dict(decision="deferred", why="spend", estimate={"money": 60}, source="card")
    assert W.owed(w, RUN) == [] and w.tasks[t]["open"]


def test_a_wakes_cost_counts_at_the_ok_whatever_its_receipt_said_and_with_no_ok_not_at_all():
    w, b = space_with_a_door(wakeable=True, wake_cost={"money": 50})
    W.spend_line(w, per_day={"money": 100})
    w, one = asked(w, "ana", SENDER, "one")
    w, two = W.send(H.tick(w, MIN), "ana", SENDER, RUN, "two", wake=True)
    assert w.receipts[two]["wake"]["decision"] == "folded"
    w = D.react(H.tick(w, 14 * MIN))                                  # called, and not answered: its cost is not counted
    w, r = W.send(H.tick(w, 40), "ana", SENDER, RUN, "three", wake=True)
    assert w.receipts[r]["wake"]["decision"] == "granted"
    w = answered(w)                                                   # one call for both, and its cost once
    w, r = asked(H.tick(w, 16 * MIN), "ana", SENDER, "four")
    assert (r["decision"], r["why"]) == ("deferred", "spend") and len(w.wakes["granted"]) == 2
