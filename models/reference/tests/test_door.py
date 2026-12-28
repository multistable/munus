# SPDX-License-Identifier: Apache-2.0
"""The door (§8.4): its two calls, the bell and the push, what a reply means, attempts and their retries,
and `unreached`."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T, wakes as W
from kernel.props import check
from kernel.world import Refused, World

ANA, RUN = ("agent", "ana"), ("agent", "run")
DAY = 86400


def space(push=False, **card):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, **card)
    return D.open_door(w, "runtime", b, push=push), b


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


def unanswered(w, n, step=31):
    """n more hands that nobody answers: time moves on until each next hand is made."""
    for _ in range(n):
        made = len(w.doors[next(iter(w.doors))]["calls"])
        while len(w.doors[next(iter(w.doors))]["calls"]) == made and not any(t.get("aside") for t in w.tasks.values()):
            w = D.react(H.tick(w, step))
    return w


def fleet_door(**kw):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "route", "workflow", "run")                      # one registration covers every run
    return D.open_door(w, "route", b, **kw), b


def traffic(w, b, poison, rounds):
    """Fresh tasks arrive and are answered; the poison task's pushes are never answered."""
    for i in range(rounds):
        w, _ = T.send(w, "ana", ANA, RUN, "healthy %d" % i)
        w = D.react(w)
        o = w.doors[b]["outstanding"]
        if o is not None and o["task"] != poison:
            w = D.reply(w, b, o["task"], "taken")
        w = H.tick(w, 31)
    return D.react(w)


def traffic_answered_at_every_key(w, b, poison, rounds):
    for i in range(rounds):
        w, _ = T.send(w, "ana", ANA, RUN, "healthy %d" % i)
        w = D.react(w)
        for o in list(D.outstanding(w, b).values()):
            if o["task"] != poison:
                w = D.reply(w, b, o["task"], "taken")
        w = H.tick(w, 31)
    return D.react(w)


def three_runs(**kw):
    w, b = fleet_door(**kw)
    tids = []
    for k in ("d1", "d2", "d3", "d3"):
        w, t = T.send(w, "ana", ANA, ("workflow", "run/" + k), "to " + k + " " + str(len(tids)))
        tids.append(t)
    return D.react(w), b, tids


def hand_times(w, b, n):
    times = []
    while len(times) < n:
        w = D.react(H.tick(w, 10))
        times = [c["reply_by"] - 30 for c in w.doors[b]["calls"] if c["call"] == "hand"]
    return times


def handed(w, b, t):
    """Time moves on until the task's next hand is outstanding at the door."""
    for _ in range(1000):
        if t in [o["task"] for o in w.doors[b]["out"].values()]:
            return w
        w = D.react(H.tick(w, 10))
    raise AssertionError("never handed again")


# ---- the plane makes two calls at a door, and a runtime makes none back (§8.4) ----
def test_the_plane_calls_a_door_only_to_hand_and_to_wake():
    w, b = space(wakeable=True)
    w, t = W.send(w, "ana", ANA, RUN, "now please", wake=True)
    w = D.react(w)
    assert [c["call"] for c in w.doors[b]["calls"]] == ["hand", "wake"] and check(w) == []
    assert refused(D.call, w, b, "find", {}).code == "no_such_call"


# ---- a bell (§8.4, rules 1 and 2) ----
def test_a_bell_names_the_hand_the_task_its_address_and_attempt_and_carries_no_content():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "the words stay in the ledger")
    w = D.react(w)
    bell = w.doors[b]["calls"][0]
    assert set(bell) == {"call", "hand", "task", "address", "attempt", "reply_by"}
    assert bell["task"] == t and bell["address"] == RUN and bell["attempt"] == 1 and bell["reply_by"] == w.now + 30
    assert "the words" not in repr(bell)


def test_any_answer_but_taken_refused_or_gone_reads_unknown_and_ends_nothing():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "quiet")
    w = D.reply(D.react(w), b, t, "503")
    assert w.tasks[t]["open"] and t in [o["task"] for o in w.doors[b]["out"].values()]   # no reply: the hand waits on
    w = D.react(H.tick(w, 30))
    assert w.tasks[t]["open"] and w.doors[b]["unanswered"] == 1 and D.counts(w, t)["showings"] == 0
    w = D.reply(handed(w, b, t), b, t, "refused")
    assert w.tasks[t]["ending"] == "refused" and w.tasks[t]["by"] == "declined" and check(w) == []


def test_a_bell_that_nobody_answers_is_charged_to_the_door_and_the_door_rings_again():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "quiet")
    w = D.react(w)
    w = unanswered(w, 9)                                            # each wait runs out with no reply
    assert len([c for c in w.doors[b]["calls"] if c["call"] == "hand"]) == 10
    assert w.doors[b]["unanswered"] == 9
    assert w.tasks[t]["open"] and D.counts(w, t) == dict(showings=0, releases=0) and check(w) == []


def test_with_the_rule_off_every_hand_counts_and_a_door_that_fails_sets_aside_a_task_with_nothing_wrong():
    w = World(door_owns_unanswered=False)                                            # the switch off: version 3's rule
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = D.open_door(w, "runtime", b)
    w, t = T.send(w, "ana", ANA, RUN, "quiet")
    w = D.react(w)
    w = unanswered(w, 3)
    assert w.tasks[t]["aside"]                                                       # the fault the line removes


# ---- a push: one sent and unanswered is a showing only where the door answered on both sides of it (§8.4, rule 2) ----
def test_a_push_sent_and_unanswered_where_the_door_answers_others_is_a_showing():
    w, b = space(push=True, repeat_safe=True)
    w, t = T.send(w, "ana", ANA, RUN, "kills the endpoint")
    w = traffic(w, b, t, 40)
    assert w.doors[b]["calls"][0]["content"] == "kills the endpoint"   # content leaves with the hand
    assert w.tasks[t]["aside"] and D.counts(w, t)["showings"] == 3 and check(w) == []


def test_a_push_that_could_not_be_sent_delivered_nothing_and_is_the_doors():
    w, b = space(push=True)
    w, t = T.send(w, "ana", ANA, RUN, "never left")
    for _ in range(6):
        w = D.unsent(D.react(w), b)
        w = H.tick(w, 31)
    assert D.counts(w, t)["showings"] == 0 and w.doors[b]["unanswered"] == 6 and not w.tasks[t].get("aside")


def test_while_a_door_fails_for_every_task_no_task_is_counted():
    w, b = space(push=True, repeat_safe=True)
    w, t1 = T.send(w, "ana", ANA, RUN, "first")
    w, t2 = T.send(w, "ana", ANA, RUN, "second")
    for _ in range(40):                                               # the endpoint is down for everything
        w = D.react(H.tick(w, 31))
    w = D.react(H.tick(w, 3600))
    o = w.doors[b]["outstanding"]
    w = D.reply(w, b, o["task"], "taken")                             # it comes back
    assert D.counts(w, t1)["showings"] == 0 and D.counts(w, t2)["showings"] == 0
    assert not w.tasks[t1].get("aside") and not w.tasks[t2].get("aside") and check(w) == []


def test_a_push_of_one_task_at_both_doors_of_a_pool_counts_once_through_the_replies():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    for p, b in (("r1", b1), ("r2", b2)):
        w = D.open_door(W.card(w, p, b, repeat_safe=True), p, b, push=True)
    w, h0 = T.send(w, "ana", ANA, RUN, "warm-up")
    w = D.react(w)
    w = D.reply(D.reply(w, b1, h0, "taken"), b2, h0, "refused")       # both doors answered a hand
    w, t = T.send(w, "ana", ANA, RUN, "kills both")
    w = D.react(H.tick(w, 1))                                         # one round: pushed at both doors
    w = D.react(H.tick(w, 31))                                        # both run out
    w, h1 = T.send(w, "ana", ANA, RUN, "healthy")
    w = D.react(w)
    w = D.reply(D.reply(w, b1, h1, "taken"), b2, h1, "refused")       # both answer their next hand
    assert D.counts(w, t)["showings"] == 1 and check(w) == []


def test_pushes_of_one_task_at_two_doors_of_a_pool_count_once_for_the_round():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    for p, b in (("r1", b1), ("r2", b2)):
        w = D.open_door(W.card(w, p, b, repeat_safe=True), p, b, push=True)
    for b in (b1, b2):
        w.doors[b]["prev_answered"] = True                           # both doors had answered the hand before
    w, t = T.send(w, "ana", ANA, RUN, "kills both")
    w = D.react(H.tick(w, 1))                                         # one round: pushed at both doors
    assert [o["task"] for o in D.outstanding(w, b1).values()] == [t] == [o["task"] for o in D.outstanding(w, b2).values()]
    w = D.react(H.tick(w, 31))                                        # both run out: each door holds it pending
    assert w.doors[b1]["pending"] == w.doors[b2]["pending"] == [(t, 1)]
    for b in (b1, b2):                                                # each door then answers its next hand, as reply does
        for p, rnd in w.doors[b]["pending"]:
            D._charge(w, w.tasks[p], rnd)
    assert D.counts(w, t)["showings"] == 1


@pytest.mark.parametrize("order", ["head", "last_hand"])
def test_a_poison_push_among_healthy_traffic_is_set_aside_by_head_order_or_by_last_hand(order):
    w, b = space(push=True, repeat_safe=True)
    w.doors[b]["order"] = order
    w, t = T.send(w, "ana", ANA, RUN, "kills the endpoint")
    w = traffic_answered_at_every_key(w, b, t, 60)
    assert w.tasks[t]["aside"] and check(w) == []


# ---- one hand outstanding for each key, and the state of an attempt (§8.4, rule 4) ----
def test_a_key_whose_hands_go_unanswered_does_not_hold_the_door_for_the_others():
    w, b = fleet_door()
    w, t1 = T.send(w, "ana", ANA, ("workflow", "run/d1"), "to a run whose route hangs")
    w, t2 = T.send(w, "ana", ANA, ("workflow", "run/d2"), "to a run that answers")
    w = D.react(w)                                                   # the door's one hand goes to d1, in head order
    w = D.react(H.tick(w, 31))                                       # d1's hand ran out: the next goes to d2
    o = w.doors[b]["outstanding"]
    assert o is not None and o["task"] == t2
    w = D.reply(w, b, t2, "taken")
    assert T._custodian(w.tasks[t2])["principal"] == "route"
    assert D.attempts(w, b)[("workflow", "run/d1")]["n"] == 1 and ("workflow", "run/d2") not in D.attempts(w, b)
    assert check(w) == []


def test_a_door_whose_card_states_hands_at_once_has_one_outstanding_for_each_key_up_to_that_number():
    w, b, tids = three_runs(at_once=8)
    out = D.outstanding(w, b)
    assert sorted(out) == [("workflow", "run/d1"), ("workflow", "run/d2"), ("workflow", "run/d3")]   # never two at one key
    w = D.react(H.tick(w, 31))                                       # all three ran out; d3's second waits its turn
    w = D.reply(handed(w, b, tids[0]), b, tids[0], "taken")
    assert T._custodian(w.tasks[tids[0]])["principal"] == "route" and check(w) == []


def test_by_default_a_door_has_one_hand_outstanding():
    w, b, tids = three_runs()
    assert len(D.outstanding(w, b)) == 1


# ---- `gone` at a door that covers many keys says so of the hand's key alone (§8.4, rule 2) ----
def test_gone_for_one_key_ends_that_task_and_leaves_the_registration_and_other_keys():
    w, b = fleet_door(at_once=2)
    w, t1 = T.send(w, "ana", ANA, ("workflow", "run/d1"), "to a closed run")
    w, t2 = T.send(w, "ana", ANA, ("workflow", "run/d2"), "to a live run")
    w = D.reply(D.react(w), b, t1, "gone")
    assert w.tasks[t1]["ending"] == "refused" and w.tasks[t1]["by"] == "gone"
    w = D.reply(D.react(w), b, t2, "taken")
    assert w.bindings[b]["live"] and T._custodian(w.tasks[t2])["principal"] == "route" and check(w) == []


# ---- `unreached`: read off the door's hands, told to its registrant, and it ends nothing (§8.4, rule 8) ----
def test_a_door_whose_hand_went_unanswered_reads_unreached_until_it_next_answers():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "quiet", deadline=10_000)
    w = D.react(w)
    assert D.state(w, b) == "present"
    w = unanswered(w, 3)
    assert D.state(w, b) == "unreached" and w.heads[RUN].count(("unreached", b)) == 1        # told once, not at every hand
    assert w.bindings[b]["live"] and w.tasks[t]["open"] and T._custodian(w.tasks[t]) is None
    w = D.reply(handed(w, b, t), b, t, "taken")                       # a reply to an outstanding hand
    assert D.state(w, b) == "present" and check(w) == []


# ---- the schedule of retries, and which hand may be repeated (§8.4, rule 9) ----
def test_an_unanswered_key_is_tried_again_after_a_minute_doubling_to_an_hour():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "quiet", deadline=30 * DAY)
    times = hand_times(D.react(w), b, 10)
    gaps = [b_ - a_ - 30 for a_, b_ in zip(times, times[1:])]       # less the door's wait of 30 seconds
    assert gaps[:6] == [60, 120, 240, 480, 960, 1920] and gaps[6:] == [3600, 3600, 3600]


def test_a_door_may_state_its_own_schedule():
    w, b = space()
    w.doors[b]["schedule"] = (10, 40)
    w, t = T.send(w, "ana", ANA, RUN, "quiet", deadline=30 * DAY)
    times = hand_times(D.react(w), b, 5)
    assert [b_ - a_ - 30 for a_, b_ in zip(times, times[1:])] == [10, 20, 40, 40]


def test_a_push_is_not_repeated_unless_the_card_says_so_and_a_bell_always_may_be():
    w, b = space(push=True)
    w, t = T.send(w, "ana", ANA, RUN, "transfer the money", deadline=10_000)
    for _ in range(40):
        w = D.react(H.tick(w, 31))
    assert len([c for c in w.doors[b]["calls"] if c["call"] == "hand"]) == 1
    w2, b2 = space()
    w2, t2 = T.send(w2, "ana", ANA, RUN, "a bell", deadline=10_000)
    for _ in range(40):
        w2 = D.react(H.tick(w2, 31))
    assert len([c for c in w2.doors[b2]["calls"] if c["call"] == "hand"]) > 1


# ---- a reply counts only within the door's wait, which is its card's, 30 seconds by default (§8.4, rule 2) ----
def test_a_reply_after_the_time_by_which_it_counts_is_no_reply():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "x", deadline=10 ** 7)
    w = D.react(H.tick(D.react(w), 31))                                # its wait ran out
    w = D.reply(w, b, t, "taken")
    assert T._custodian(w.tasks[t]) is None


@pytest.mark.parametrize("answer", ["taken", "refused", "gone"])
def test_a_reply_after_its_time_is_none_though_no_pass_has_come_since(answer):
    """A reply after the time its bell named is no reply, whether or not the courier has passed since that time.

    Scenario: a bell goes at 0 with a wait of 30 seconds; with no pass between, the door answers it at 31 with `taken`,
    `refused` or `gone`; the courier then passes.

    Expected behavior:
    - the task waits at its seat, and its bell is still out until the pass;
    - the pass reads the bell as unanswered: the door reads `unreached`, with no hand out.
    """
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "x")
    w = D.reply(H.tick(D.react(w), 31), b, t, answer)
    assert S.read(w, {"task": t})["position"] == "waiting"
    assert S.read(w, {"door": b})["outstanding"] == [[t, 1]]
    w = D.react(w)
    assert (S.read(w, {"door": b})["state"], S.read(w, {"door": b})["outstanding"]) == ("unreached", [])
    assert check(w) == []


@pytest.mark.parametrize("answer,position", [("taken", "taken"), ("refused", "closed"), ("gone", "closed")])
def test_a_reply_at_the_very_time_its_bell_named_counts(answer, position):
    """A reply in the second its bell named still counts, where no pass has come in that second.

    Scenario: a bell goes at 0 with a wait of 30 seconds; with no pass between, the door answers it at 30.

    Expected behavior:
    - `taken` puts the task in hand, and `refused` and `gone` end it.
    """
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "x")
    w = D.reply(H.tick(D.react(w), 30), b, t, answer)
    assert S.read(w, {"task": t})["position"] == position and check(w) == []


def test_the_doors_wait_is_its_cards_thirty_seconds_by_default():
    w, b = space(wait=90)
    w, t = T.send(w, "ana", ANA, RUN, "x")
    w = D.react(w)
    assert w.doors[b]["calls"][-1]["reply_by"] == w.now + 90
    w2, b2 = space()
    assert w2.doors[b2]["wait"] == 30


def test_a_cards_long_wait_is_held_to_the_ceiling():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, b = H.take(w, "runtime", "agent", "run")
    w = D.open_door(W.card(w, "runtime", b, wait=10 ** 6), "runtime", b)
    assert w.doors[b]["wait"] == D.WAIT_CEILING == 300


# ---- a push with no settled hand before it at its door is never counted; a pending one counts only when the door replies to the next hand (§8.4, rule 2) ----
def test_the_first_push_at_a_door_that_goes_unanswered_is_not_counted():
    w, b = space(push=True, repeat_safe=True)
    w, t = T.send(w, "ana", ANA, RUN, "the first hand at this door")
    w = D.react(H.tick(D.react(w), 31))                               # runs out with no reply
    w, t2 = T.send(w, "ana", ANA, RUN, "the next")
    w = D.react(w)
    w = D.reply(w, b, w.doors[b]["outstanding"]["task"], "taken")
    assert D.counts(w, t)["showings"] == 0


def test_a_pushs_showing_is_dropped_when_the_next_hand_also_runs_out():
    w, b = space(push=True, repeat_safe=True)
    w, h0 = T.send(w, "ana", ANA, RUN, "warm-up")
    w = D.reply(D.react(w), b, h0, "taken")
    w, t = T.send(w, "ana", ANA, RUN, "first, unanswered")
    w = D.react(H.tick(D.react(w), 31))                                # runs out after an answered hand: pending
    w, t2 = T.send(w, "ana", ANA, RUN, "second, unanswered")
    w = D.react(H.tick(D.react(w), 31))                                # the next hand also runs out
    assert w.doors[b]["pending"] == []
    for _ in range(300):
        w = D.react(H.tick(w, 10))
        o = w.doors[b]["outstanding"]
        if o is not None:
            w = D.reply(w, b, o["task"], "taken")
            break
    assert D.counts(w, t)["showings"] == 0


# ---- `gone` answers its own hand alone: each later task at the key is handed as any other (§8.4, rule 2) ----
def test_gone_at_a_key_answers_its_own_hand_alone():
    """A door that said `gone` for one task is handed every other task at that key, and replies to each in its turn.

    Scenario: a door covers every run, and has taken ana's first task to `run/d1`; it is rung her second there, a third
    waits behind it, and the runtime gives the first back; the door says `gone` for the second. The courier then passes
    after each reply: the door refuses the first, takes the third, and takes a fourth sent there after.

    Expected behavior:
    - the second ends `refused`, as `gone`;
    - the door is rung the first again, then the third and the fourth, each as attempt 1;
    - the first ends as `declined`, and the third and the fourth are in the runtime's hands.
    """
    d1 = ("workflow", "run/d1")
    w, b = fleet_door()
    w, first = T.send(w, "ana", ANA, d1, "given back")
    w = D.reply(D.react(w), b, first, "taken")
    w, second = T.send(w, "ana", ANA, d1, "to a closed run")
    w, third = T.send(w, "ana", ANA, d1, "waits behind it")
    w = D.reply(D.release(D.react(w), "route", first), b, second, "gone")
    w = D.reply(D.react(w), b, first, "refused")
    w = D.reply(D.react(w), b, third, "taken")
    w, fourth = T.send(w, "ana", ANA, d1, "sent there later")
    w = D.reply(D.react(w), b, fourth, "taken")

    assert [(c["task"], c["attempt"]) for c in w.doors[b]["calls"]] == \
        [(first, 1), (second, 1), (first, 1), (third, 1), (fourth, 1)]
    assert [(w.tasks[t]["ending"], w.tasks[t]["by"]) for t in (second, first)] == \
        [("refused", "gone"), ("refused", "declined")]
    assert [T._custodian(w.tasks[t])["principal"] for t in (third, fourth)] == ["route", "route"] and check(w) == []


# ---- an unanswered push is charged to its own task when the door replies to the next hand (§8.4, rule 2) ----
def test_an_unanswered_push_is_charged_to_its_own_task_when_the_door_replies_to_the_next_hand():
    w, b = space(push=True)
    w, h0 = T.send(w, "ana", ANA, RUN, "warm-up")
    w = D.react(w)
    w = D.reply(w, b, h0, "taken")                                    # the hand before it is answered
    w, p = T.send(w, "ana", ANA, RUN, "never answered")
    w = D.react(w)
    w, h1 = T.send(w, "ana", ANA, RUN, "the next")
    w = D.react(H.tick(w, 31))                                        # the push runs out; the next hand goes
    assert w.doors[b]["outstanding"]["task"] == h1
    assert (D.counts(w, p)["showings"], D.counts(w, h1)["showings"]) == (0, 0)   # not yet charged
    w = D.reply(w, b, h1, "taken")
    assert (D.counts(w, p)["showings"], D.counts(w, h1)["showings"]) == (1, 0) and check(w) == []


def test_a_taken_from_a_door_whose_registration_ended_is_refused_for_its_seat_before_anything_is_due():
    """A door's `taken`, from a runtime that no longer attends the seat its door is on, is refused `not_holder` with
    its hand's end recorded alone: the take a reply makes checks its seat before anything is brought up to date, as any
    take does.

    Scenario: the runtime registers `agent/run`, whose card states a wait of 120 seconds, and opens its door; ana sends
    it a task due in 50 seconds, which the courier hands at the door; the runtime then releases its registration. At
    60 seconds, past the task's deadline and within the door's wait, with no courier since, the door replies `taken`
    (§8.1, steps 3 and 4; §8.4, rule 2).

    Expected behavior:
    - the reply is refused `not_holder`, and what stays is the plane's `hand` that states `taken`, and not the task's
      expiry.
    """
    w, b = space(wait=120)
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=50)
    w = H.release(D.react(w), "runtime", b)
    w = H.tick(w, 60)
    r = refused(S.reply, w, b, t, "taken")
    stays = [(e["author"], e["act"], e["declared"]) for e in r.world.entries[len(w.entries):]]
    assert (r.code, stays) == ("not_holder", [("plane", "hand", ["taken"])])


# ---- a task that comes back to wait at its seat is handed whether or not a door had handed it (§3.3, rule 5; §8.2, step 10) ----
def test_a_task_taken_before_its_door_opened_and_released_is_handed_at_the_door():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w, t = T.send(w, "ana", ANA, RUN, "taken with no bell")
    w = T.take_task(w, "runtime", t)
    w = D.react(D.open_door(w, "runtime", b))
    assert w.doors[b]["calls"] == []                                 # it is in hand: nothing is due
    w = D.react(D.release(H.tick(w, 10), "runtime", t))
    assert [(c["task"], c["attempt"]) for c in w.doors[b]["calls"]] == [(t, 1)] and check(w) == []


def test_a_task_taken_with_no_bell_beside_a_bell_out_at_its_key_is_handed_once_released():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "first")
    w = D.react(w)
    w, u = T.send(w, "ana", ANA, RUN, "second")
    w = D.react(T.take_task(w, "runtime", u))
    assert [c["task"] for c in w.doors[b]["calls"]] == [t]           # one bell out at a key
    w = D.react(D.reply(w, b, t, "taken"))
    assert [c["task"] for c in w.doors[b]["calls"]] == [t]           # the second is in hand
    w = D.react(D.release(w, "runtime", u))
    assert [c["task"] for c in w.doors[b]["calls"]] == [t, u] and check(w) == []


# ---- a door opened over a task that waits, and what comes before the courier's pass (§8.2, step 10; §8.4, rule 2) ----
@pytest.mark.parametrize("act", ["message", "deadline"])
@pytest.mark.parametrize("given_back", [False, True])
def test_a_task_an_act_moves_between_its_door_s_opening_and_the_courier_is_handed_at_once(given_back, act):
    """A task that waits when a door opens over it is handed at the courier's next pass, though an act writes it again
    before that pass, and whether or not it was in hand before.

    Scenario: ana's task waits at `agent/run`, never taken, or taken and given back; at 10 the runtime opens its door,
    and before the courier passes ana sends a message about the task, or gives it a later deadline.

    Expected behavior:
    - the pass at 10 hands the task, attempt 1, and a pass at 11 hands nothing more.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w, t = T.send(w, "ana", ANA, RUN, "work")
    if given_back:
        w = D.release(T.take_task(w, "runtime", t), "runtime", t)
    w = D.open_door(H.tick(w, 10), "runtime", b)
    if act == "message":
        w, _ = T.send(w, "ana", ANA, RUN, "more about it", about=t)
    else:
        w = T.amend(w, "ana", t, 900000)
    w = D.react(w)
    assert [(c["task"], c["attempt"]) for c in w.doors[b]["calls"] if c["call"] == "hand"] == [(t, 1)]
    w = D.react(H.tick(w, 1))
    assert len([c for c in w.doors[b]["calls"] if c["call"] == "hand"]) == 1 and check(w) == []


def test_an_unanswered_hand_of_an_ended_registration_holds_nothing_back_at_the_next_one_s_door():
    """A hand that nobody answered at the door of a registration since ended holds back no task at the door of the next
    registration of the same seat.

    Scenario: ana's task is handed at 0 at the runtime's door, whose wait is 30 seconds, and nobody answers; at 5 the
    runtime ends its registration and registers again, and at 31, with no pass between, it opens its door.

    Expected behavior:
    - the pass at 31 hands the task at the new door, attempt 1.
    """
    w, a = space()
    w, t = T.send(w, "ana", ANA, RUN, "work")
    w = H.tick(D.react(w), 5)
    w, b = H.take(H.release(w, "runtime", a), "runtime", "agent", "run")
    w = D.react(D.open_door(H.tick(w, 26), "runtime", b))
    assert [(c["task"], c["attempt"]) for c in w.doors[b]["calls"] if c["call"] == "hand"] == [(t, 1)]
    assert check(w) == []


# ---- a task given back with its question open is handed once the question ends, and not before (§4.3; §4.5) ----
def given_back_with_a_question(**ask):
    """The space where the runtime asked ana a question on her one task, gave the task back, and the courier passed."""
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "which report?")
    w = T.take_task(w, "runtime", t)
    w, _ = T.send(w, "runtime", RUN, ANA, "of which month?", about=t, **ask)
    return D.react(D.release(w, "runtime", t)), b, t


def test_a_task_given_back_with_its_question_open_is_handed_at_the_reply():
    """A task given back while a question on it is open is not handed until its sender replies.

    Scenario: the runtime took ana's one task, asked her a question with 500 seconds to reply, and gave the task
    back; the courier passes at once, 400 seconds later, and after she replies.

    Expected behavior:
    - at the first two passes no bell rings, and the task reads `input-required`;
    - at the third one bell rings, naming the task, and it reads `waiting`;
    - no property is broken.
    """
    w, b, t = given_back_with_a_question(reply_by=500)
    w = D.react(H.tick(w, 400))
    before = [c["task"] for c in w.doors[b]["calls"]]
    position = S.read(w, {"task": t})["position"]
    w, _ = T.send(w, "ana", ANA, RUN, "the last one", about=t)
    w = D.react(w)

    assert (before, position) == ([], "input-required")
    assert [c["task"] for c in w.doors[b]["calls"]] == [t]
    assert S.read(w, {"task": t})["position"] == "waiting" and check(w) == []


def test_a_task_given_back_with_its_question_open_is_handed_at_the_time_to_reply():
    """A task given back while a question on it is open is handed once the time to reply runs out.

    Scenario: the runtime took ana's one task, asked her a question with 500 seconds to reply, and gave the task
    back; she says nothing, and the courier passes one second before that time and at it.

    Expected behavior:
    - at the first pass no bell rings;
    - at the second one bell rings, naming the task;
    - no property is broken.
    """
    w, b, t = given_back_with_a_question(reply_by=500)
    w = D.react(H.tick(w, 499))
    before = [c["task"] for c in w.doors[b]["calls"]]
    w = D.react(H.tick(w, 1))

    assert before == []
    assert [c["task"] for c in w.doors[b]["calls"]] == [t] and check(w) == []


@pytest.mark.parametrize("behind", [False, True])
def test_a_message_about_a_task_past_its_deadline_opens_one_handed_in_its_turn_before_the_courier_passes(behind):
    """A message about a task whose deadline has passed ends the task and opens another, though the courier has recorded
    nothing since; the next pass hands what is first at the key then.

    Scenario: ana's task, with the deadline 50, waits at `agent/run` where the runtime's door is open and has not been
    rung, alone or with a second task behind it. At 50, before the courier passes, ana sends a message about it.

    Expected behavior:
    - the task ends `expired`, and the message opens another;
    - the pass at 50 hands the task the message opened, or the second task where one waited, attempt 1.
    """
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=50)
    second = None
    if behind:
        w, second = T.send(w, "ana", ANA, RUN, "more work")
    w, other = T.send(H.tick(w, 50), "ana", ANA, RUN, "more about it", about=t)
    assert w.tasks[t]["ending"] == "expired" and w.tasks[other]["open"]
    w = D.react(w)
    assert [(c["task"], c["attempt"]) for c in w.doors[b]["calls"] if c["call"] == "hand"] == [(second or other, 1)]
    assert check(w) == []
