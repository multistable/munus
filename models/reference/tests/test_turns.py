# SPDX-License-Identifier: Apache-2.0
"""Turns and showings: a pull, the end of a turn, and the two lines at which a task is set aside (§4.4 to §4.6)."""
import pytest

from kernel import door as D, holds as H, surface as S, tasks as T, wakes as W
from kernel.entry import brief
from kernel.props import check
from kernel.world import Refused, World
from seats import hold_seat, seat_of, set_lines

ANA, RUN = ("agent", "ana"), ("agent", "run")
DAY = 86400


def pull_all(w, principal, seat, turn):
    """A test's pull that names every task the principal holds at the seat: the fetch is named, as the text asks."""
    held = [tid for tid, t in w.tasks.items() if t["open"] and t["to"] == seat and T._custodian(t)
            and T._custodian(t)["principal"] == principal]
    return D.pull(w, principal, seat, turn, fetch=held)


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


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def taken(w, b, t):
    w = D.react(w)
    return D.reply(w, b, t, "taken")


def held(w, t):
    w, b = w
    return D.reply(D.react(w), b, t, "taken"), b


def take_all(w, b, tids):
    for t in tids:
        w = D.reply(D.react(w), b, t, "taken")
    return w


def crashed_turns(w, b, t, n):
    """n turns that pull the task and end with nothing: no act on it, no `attend`, no `release`."""
    for i in range(n):
        w = taken(H.tick(w, 1), b, t)
        w = pull_all(w, "runtime", RUN, turn="crash-%d" % i)
        w, _ = H.take(H.tick(w, 1), "runtime", "agent", "run")   # the runtime crashed and starts again: the turn ended
    return w


def aside_after_crashes():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=10 * DAY)
    w = crashed_turns(w, b, t, 3)
    w = pull_all(taken(w, b, t), "runtime", RUN, turn="fourth")
    assert w.tasks[t]["aside"]
    return w, b, t


def one_runtime(**counts):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "r1", "agent", "run")
    w = set_lines(w, counts)
    w, t = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "work", deadline=10 ** 7)
    return T.take_task(w, "r1", t), t


def crash(w, t, turn):
    w = D.pull(w, "r1", ("agent", "run"), turn, fetch=[t])
    w, _ = H.take(w, "r1", "agent", "run")                            # a new start: the turn ended unfinished
    return w


def wake_space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "runtime", "agent", "run")
    w = W.card(w, "runtime", b, wakeable=True)
    return D.open_door(w, "runtime", b), b


# ---- the line of 3 counts showings after which no turn finished; the line of 12 counts releases (§4.5) ----
def test_three_showings_after_which_no_turn_finished_set_the_task_aside_and_it_is_not_shown_a_fourth_time():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=10_000)
    w = crashed_turns(w, b, t, 3)
    w = taken(w, b, t)
    w = pull_all(w, "runtime", RUN, turn="fourth")
    assert w.tasks[t]["aside"] and t not in D.shown_in(w, "fourth")
    assert ("aside", t) in w.heads[ANA] and ("aside", t) in w.heads["owner"]       # its sender and the owner are told
    hands = len(w.doors[b]["calls"])
    w = D.react(H.tick(w, 100))
    assert T._custodian(w.tasks[t]) is None and w.tasks[t]["open"]                  # with the plane
    assert len(w.doors[b]["calls"]) == hands                                         # and not handed again by itself
    w = D.react(H.tick(w, 10_000))
    assert w.tasks[t]["ending"] == "expired" and check(w) == []


def test_a_turn_that_finished_counts_towards_neither_line_however_many_turns_work_the_task():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "a long piece of work")
    w = taken(w, b, t)
    for i in range(20):
        w = pull_all(H.tick(w, 1), "runtime", RUN, turn="work-%d" % i)
        w, _ = T.send(w, "runtime", RUN, ANA, "progress %d" % i, about=t)       # an act on the task: the turn finished
    assert w.tasks[t]["open"] and not w.tasks[t].get("aside") and D.counts(w, t) == dict(showings=0, releases=0)


def test_a_release_costs_nothing_against_the_line_of_3_and_the_twelfth_sets_the_task_aside():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "goes round")
    for i in range(12):
        w = taken(H.tick(w, 1), b, t)
        w = pull_all(w, "runtime", RUN, turn="r-%d" % i)
        w = D.release(w, "runtime", t)
        if i == 10:
            assert not w.tasks[t].get("aside") and D.counts(w, t) == dict(showings=0, releases=11)
    assert w.tasks[t]["aside"] and D.counts(w, t)["releases"] == 12 and check(w) == []


def test_quiet_turns_that_report_their_end_on_a_taken_on_task_count_towards_nothing():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "a long piece of work", deadline=10_000)
    w = take_all(w, b, [t])
    w = T.take_on(pull_all(H.tick(w, 1), "runtime", RUN, turn="start"), "runtime", t)
    for i in range(6):
        w = pull_all(H.tick(w, 1), "runtime", RUN, turn="quiet-%d" % i)
        w = D.turn_ended(w, "runtime", RUN, "quiet-%d" % i)
    assert not w.tasks[t].get("aside") and D.counts(w, t)["showings"] == 0 and check(w) == []


@pytest.mark.parametrize("attends,aside", [(True, False), (False, True)])
def test_quiet_turns_on_a_taken_on_task_count_only_where_the_runtime_does_not_attend_them(attends, aside):
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "a long piece of work", deadline=10_000)
    w, b = held((w, b), t)
    w = T.take_on(D.pull(w, "runtime", RUN, "start", fetch=[t]), "runtime", t)
    w = D.turn_ended(w, "runtime", RUN, "start")
    w = S.rule(w, "owner", "limit", **{'turns': 10})                                        # a turn not attended in its time ends unfinished
    for i in range(4):
        w = D.pull(H.tick(w, 11), "runtime", RUN, "quiet-%d" % i, fetch=[t])
        if attends:
            w = D.turn_ended(w, "runtime", RUN, "quiet-%d" % i)
    assert bool(w.tasks[t].get("aside")) is aside and check(w) == []


# ---- a pull names its turn and what it fetches, and is a signal (§4.6) ----
def test_pulls_that_name_one_turn_count_once():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "fetched twice in one turn")
    w = taken(w, b, t)
    for turn, crash in (("a", False), ("a", True), ("b", True), ("c", False)):   # a fetched it twice, then crashed; so did b
        w = pull_all(H.tick(w, 1), "runtime", RUN, turn=turn)
        if crash:
            w, _ = H.take(w, "runtime", "agent", "run")               # a new start ends the turn unfinished
    assert not w.tasks[t].get("aside") and t in D.shown_in(w, "c") and D.counts(w, t)["showings"] == 2


def test_a_pull_is_a_signal_and_counts_only_for_the_custodian():
    w, b = space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "replica-b", "agent", "run")                    # a second principal at the same address, a pool
    w, t = T.send(w, "ana", ANA, RUN, "only one of them holds it")
    w = D.react(w)
    rev = w.rev
    assert refused(D.pull, w, "runtime", RUN, turn="early", fetch=[t]).code == "not_held"   # handed, not taken
    assert T._custodian(w.tasks[t]) is None                                     # a pull lands no take
    w = D.reply(w, b, t, "taken")
    assert refused(D.pull, w, "replica-b", RUN, turn="other", fetch=[t]).code == "not_held"  # not the custodian
    assert D.counts(w, t)["showings"] == 0


def test_a_pull_is_a_signal_and_reports_no_cursor():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "fetched", deadline=10_000)
    w = take_all(w, b, [t])
    rev = w.rev
    w = D.pull(w, "runtime", RUN, turn="one", fetch=[t])
    assert w.rev == rev and t in D.shown_in(w, "one")                   # no revision: a signal (§4.6)
    assert T._custodian(w.tasks[t])["shown"] is False                  # what was seen is the cursor's to say, after the showing


def test_a_runtime_that_fetches_one_task_a_turn_from_its_backlog_has_none_set_aside():
    w, b = space()
    tids = []
    for i in range(4):
        w, t = T.send(w, "ana", ANA, RUN, "job %d" % i, deadline=10_000)
        tids.append(t)
    w = take_all(w, b, tids)
    for i, t in enumerate(tids):
        w = D.pull(H.tick(w, 1), "runtime", RUN, turn="turn-%d" % i, fetch=[t])
        w = (lambda _w: S.answer(_w, "runtime", t, as_seat=seat_of(_w, "runtime", t)))(w)
    assert all(w.tasks[t]["ending"] == "completed" for t in tids) and check(w) == []


def test_a_pull_that_names_no_task_is_refused_and_so_is_one_that_names_an_empty_list():
    w, b = space()
    assert code(D.pull, w, "runtime", RUN, "t1") == "fetch_unnamed"
    assert code(D.pull, w, "runtime", RUN, "idle", fetch=()) == "fetch_unnamed"   # an empty list names no task


# ---- a turn's name is its registration's; `attend` ends the turn (§4.6, §7) ----
def test_a_strangers_attend_ends_no_turn_of_another_runtime_and_an_ended_turn_is_refused():
    w, b = space()
    w, _ = H.take(w, "stranger", "agent", "x")
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=10_000)
    w, b = held((w, b), t)
    w = S.rule(w, "owner", "limit", **{'turns': 10})                                        # each turn ends unfinished in its time
    for i in range(3):
        w = D.pull(H.tick(w, 11), "runtime", RUN, "t%d" % i, fetch=[t])
        assert code(D.turn_ended, w, "stranger", ("agent", "x"), "t%d" % i) == "no_such_turn"
    w = D.pull(H.tick(w, 11), "runtime", RUN, "t3", fetch=[t])
    assert w.tasks[t]["aside"]                                        # three crashed turns, counted
    w2, b2 = space()
    w2, t2 = T.send(w2, "ana", ANA, RUN, "work", deadline=10_000)
    w2, b2 = held((w2, b2), t2)
    w2 = D.turn_ended(D.pull(w2, "runtime", RUN, "a", fetch=[t2]), "runtime", RUN, "a")
    assert code(D.pull, w2, "runtime", RUN, "a", fetch=[t2]) == "turn_ended"


def test_attending_a_turn_completes_by_attention_what_it_fetched_and_showed_and_did_not_take_on():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "a notice")
    w, b = held((w, b), t)
    w, t2 = T.send(w, "ana", ANA, RUN, "fetched, never shown")
    w = D.reply(D.react(w), b, t2, "taken")
    w = D.pull(w, "runtime", RUN, "one", fetch=[t, t2])
    w = T.show(w, "runtime", t)                                       # the cursor shows the first only
    w = D.turn_ended(w, "runtime", RUN, "one")
    assert w.tasks[t]["ending"] == "completed" and w.tasks[t]["by"] == "attention" and check(w) == []
    assert w.tasks[t2]["open"]                                        # fetched and not shown: not completed unseen


def test_a_turn_not_attended_within_its_line_ends_unfinished_and_its_name_is_refused():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=100_000)
    w, b = held((w, b), t)
    w = D.pull(w, "runtime", RUN, "main", fetch=[t])
    w = D.pull(H.tick(w, 10), "runtime", RUN, "main", fetch=[t])      # inside the line: the same turn
    assert code(D.pull, H.tick(w, 3600), "runtime", RUN, "main", fetch=[t]) == "turn_ended"
    w = D.pull(H.tick(w, 3600), "runtime", RUN, "next", fetch=[t])
    assert D.counts(w, t)["showings"] == 1                            # "main" ended unfinished, and counts


# ---- a task taken at a door and not fetched within a line is taken back (§4.4) ----
def test_a_task_taken_and_never_fetched_returns_at_the_line_and_counts_against_neither_line():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "taken by the route, never pulled", deadline=10 * DAY)
    w = taken(w, b, t)
    w = D.react(H.tick(w, DAY - 1))
    assert T._custodian(w.tasks[t])["principal"] == "runtime"            # inside the line it stays taken
    w = D.react(H.tick(w, 2))
    assert ("take back", t) in [brief(e)[:2] for e in w.entries]
    assert w.doors[b]["outstanding"]["task"] == t                        # handed again
    assert D.counts(w, t) == dict(showings=0, releases=0) and w.tasks[t]["open"] and check(w) == []


def test_a_task_that_was_fetched_is_not_taken_back_by_that_line():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "pulled once, then worked slowly", deadline=10 * DAY)
    w = pull_all(taken(w, b, t), "runtime", RUN, turn="one")
    w = D.react(H.tick(w, 2 * DAY))
    assert T._custodian(w.tasks[t])["principal"] == "runtime"


def test_a_push_taken_and_never_worked_counts_and_is_set_aside_at_three():
    w, b = space(push=True)                                           # a card that does not say `repeat_safe`
    w, t = T.send(w, "ana", ANA, RUN, "kills the turn", deadline=10 * 86400)
    for _ in range(4):
        w = D.react(w)
        if T._custodian(w.tasks[t]) is None and w.doors[b]["out"]:
            w = D.reply(w, b, t, "taken")
        w = D.react(H.tick(w, 86400 + 1))
    assert w.tasks[t]["aside"] and D.counts(w, t)["showings"] == 3 and check(w) == []


# ---- a redrive starts both of the task's counts again (§4.5) ----
def test_a_redrive_by_a_party_with_the_power_offers_the_task_again_with_its_counts_reset():
    w, b, t = aside_after_crashes()
    assert refused(S.assign, w, "ana", t, as_seat=("agent", "ana")).code == "no_power"
    w = S.assign(w, "owner", t)
    assert not w.tasks[t]["aside"] and D.counts(w, t) == dict(showings=0, releases=0)
    w = crashed_turns(w, b, t, 2)
    assert not w.tasks[t]["aside"] and check(w) == []                 # its full lines again


def test_a_redrive_that_kept_the_counts_would_set_the_task_aside_at_its_next_failure():
    w, b, t = aside_after_crashes()
    w = D.redrive(w, "owner", t, reset=False)
    w = crashed_turns(w, b, t, 1)                                     # set aside at its next pull, unfetched
    assert w.tasks[t]["aside"]


# ---- a turn's name belongs to the registration at its incarnation; a new start ends the old one's turns (§4.6) ----
def test_a_new_start_cannot_attend_the_turn_of_the_runtime_it_replaced_and_that_turn_counts_as_a_crash():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "poison", deadline=100_000)
    w = taken(w, b, t)
    w = D.pull(w, "runtime", RUN, "main", fetch=[t])
    w, _ = H.take(w, "runtime", "agent", "run")                       # a new start: no incarnation presented
    assert code(D.turn_ended, w, "runtime", RUN, "main") == "no_such_turn"
    w = D.pull(w, "runtime", RUN, "next", fetch=[t])
    assert D.counts(w, t)["showings"] == 1 and check(w) == []


def test_a_replica_presenting_the_live_incarnation_attends_the_turn_it_shares():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=100_000)
    w = taken(w, b, t)
    w = D.pull(w, "runtime", RUN, "main", fetch=[t])
    w, _ = H.take(w, "runtime", "agent", "run", presenting=w.bindings[b]["gen"])   # the same runtime
    w = D.turn_ended(w, "runtime", RUN, "main")
    w = D.pull(w, "runtime", RUN, "next", fetch=[t])
    assert D.counts(w, t)["showings"] == 0                            # "main" finished: it counts towards nothing


def test_an_act_by_a_later_incarnation_does_not_finish_the_turn_of_the_one_it_replaced():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "r1", "agent", "run")
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=10 ** 7)
    w = T.take_task(w, "r1", t)
    w = D.pull(w, "r1", RUN, "T1", fetch=[t])
    w, _ = H.take(w, "r1", "agent", "run")                            # a crash: a new start
    w = T.take_on(w, "r1", t)                                         # the new runtime acts on the task
    w = D.pull(w, "r1", RUN, "T2", fetch=[t])
    assert D.counts(w, t)["showings"] == 1                            # T1 still counts


# ---- a pull that names a task its runtime does not hold is refused whole (§4.6) ----
def test_a_pull_naming_a_task_it_does_not_hold_is_refused_whole():
    w, b = space()
    w, t1 = T.send(w, "ana", ANA, RUN, "mine")
    w, t2 = T.send(w, "ana", ANA, RUN, "not yet taken")
    w = taken(w, b, t1)
    assert code(D.pull, w, "runtime", RUN, "one", fetch=[t1, t2]) == "not_held"
    w = D.pull(w, "runtime", RUN, "one", fetch=[t1])
    assert D.shown_in(w, "one") == [t1]


# ---- a turn's hour: past it the turn has ended unfinished, and it starts again after an interruption (§4.6, §5) ----
def test_a_turn_attended_after_its_hour_is_refused_and_counts_as_unfinished():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=10 ** 7)
    w = T.show(D.pull(taken(w, b, t), "runtime", RUN, "T1", fetch=[t]), "runtime", t)
    w = H.tick(w, 5 * 3600)
    assert code(D.turn_ended, w, "runtime", RUN, "T1") == "turn_ended"
    assert w.tasks[t]["open"] and D.counts(w, t)["showings"] == 1


def test_a_turn_that_an_interruption_crossed_has_its_hour_again_and_is_not_counted():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=10 ** 7)
    w = D.pull(taken(w, b, t), "runtime", RUN, "T1", fetch=[t])
    w = H.outage(w, 2 * 3600)
    w = D.turn_ended(w, "runtime", RUN, "T1")
    w = D.pull(w, "runtime", RUN, "T2", fetch=[t])
    assert D.counts(w, t)["showings"] == 0 and check(w) == []


def test_an_act_after_a_turns_hour_does_not_finish_the_turn():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "work", deadline=10 ** 7)
    w = D.pull(taken(w, b, t), "runtime", RUN, "T1", fetch=[t])
    w = H.tick(w, 3601)
    w = T.take_on(w, "runtime", t)                                    # too late for T1
    w = D.pull(w, "runtime", RUN, "T2", fetch=[t])
    assert D.counts(w, t)["showings"] == 1


# ---- after a take-back the task is handed again; attention completes only what was shown (§4.4) ----
def test_a_push_taken_and_taken_back_is_handed_again_though_the_card_does_not_say_a_repeat_is_safe():
    w, b = space(push=True)                                           # repeat_safe is not declared
    w, t = T.send(w, "ana", ANA, RUN, "taken, never fetched", deadline=10 * 86400)
    w = taken(w, b, t)
    w = D.react(H.tick(w, 86401))
    assert ("take back", t) in [brief(e)[:2] for e in w.entries]
    assert w.doors[b]["outstanding"]["task"] == t


def test_attention_completes_only_what_the_cursor_shows_was_shown():
    w, b = space()
    w, t = T.send(w, "ana", ANA, RUN, "fetched and not shown")
    w = taken(w, b, t)
    w = D.turn_ended(D.pull(w, "runtime", RUN, "one", fetch=[t]), "runtime", RUN, "one")
    assert w.tasks[t]["open"]


# ---- what is a showing, and when its turn finished, for the line of showings (§4.5, §4.6, §5) ----
def test_a_push_taken_and_never_fetched_counts_as_a_showing():
    w, b = space(push=True)
    w, t = T.send(w, "ana", ANA, RUN, "taken, never fetched", deadline=10 * 86400)
    w = D.react(H.tick(taken(w, b, t), 86401))
    assert D.counts(w, t)["showings"] == 1


def test_a_push_whose_wait_an_interruption_crossed_is_not_counted():
    w, b = space(push=True, repeat_safe=True)
    w, h0 = T.send(w, "ana", ANA, RUN, "warm-up")
    w = D.reply(D.react(w), b, h0, "taken")                           # the door answered a hand
    w, t = T.send(w, "ana", ANA, RUN, "pushed as the plane went down")
    w = D.react(w)
    w = H.outage(w, 120)                                              # its wait runs out inside the interruption
    w = D.react(w)                                                    # and the push is handed again after it
    nxt = w.doors[b]["outstanding"]["task"]
    w = D.reply(w, b, nxt, "taken")                                   # the door answers its next hand
    assert D.counts(w, t)["showings"] == 0 and check(w) == []


def test_showings_under_one_custody_count_after_the_custody_returns_and_another_takes_the_task():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b1 = H.take(w, "r1", "agent", "run")
    w, b2 = H.take(w, "r2", "agent", "run")
    w, t = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "poison", deadline=10_000)
    regs = {"r1": b1, "r2": b2}
    for i, p in enumerate(("r1", "r2", "r1")):
        w = T.take_task(w, p, t)
        w = D.pull(w, p, ("agent", "run"), "turn-%d" % i, fetch=[t])
        w = (lambda _w: S.release(_w, p, regs[p], as_seat=hold_seat(_w, regs[p])))(w)                                  # the runtime goes: custody returns, the turn ends
        w, regs[p] = H.take(w, p, "agent", "run")                     # and it registers again
    w = T.take_task(w, "r2", t)
    w = D.pull(w, "r2", ("agent", "run"), "turn-3", fetch=[t])
    assert w.tasks[t]["aside"] and check(w) == []                     # three showings, under three custodies


@pytest.mark.parametrize("mode,count,aside", [("in_a_row", 1, False), ("ever", 3, True)])
def test_the_line_of_showings_in_a_row_or_ever_after_crash_crash_finish_crash(mode, count, aside):
    w, t = one_runtime(showings_count=mode)
    w = crash(crash(w, t, "T1"), t, "T2")
    w = D.turn_ended(D.pull(w, "r1", ("agent", "run"), "T3", fetch=[t]), "r1", ("agent", "run"), "T3")
    w = crash(w, t, "T4")
    assert D.counts(w, t)["showings"] == count
    w = D.pull(w, "r1", ("agent", "run"), "T5", fetch=[t])
    assert bool(w.tasks[t].get("aside")) is aside


def test_turns_open_at_once_count_for_nothing_until_they_end():
    w, t = one_runtime()
    for n in ("A", "B", "C"):
        w = D.pull(w, "r1", ("agent", "run"), n, fetch=[t])           # three turns open at once
    w = D.pull(w, "r1", ("agent", "run"), "D", fetch=[t])
    assert not w.tasks[t].get("aside") and D.counts(w, t)["showings"] == 0


def test_only_the_turns_own_runtime_finishes_it_and_the_senders_message_clears_nothing():
    w, t = one_runtime()
    w = crash(crash(w, t, "T1"), t, "T2")
    w, _ = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "any news?", about=t)   # the sender's joined message
    w = crash(w, t, "T3")
    w = D.pull(w, "r1", ("agent", "run"), "T4", fetch=[t])
    assert w.tasks[t]["aside"]


def test_an_act_by_the_turns_runtime_while_it_is_open_finishes_the_turn():
    w, t = one_runtime()
    w = crash(crash(w, t, "T1"), t, "T2")
    w = D.pull(w, "r1", ("agent", "run"), "T3", fetch=[t])
    w, _ = T.send(w, "r1", ("agent", "run"), ("agent", "ana"), "progress", about=t)
    w, _ = H.take(w, "r1", "agent", "run")                            # it ends after the act: finished all the same
    w = D.pull(w, "r1", ("agent", "run"), "T4", fetch=[t])
    assert D.counts(w, t)["showings"] == 0 and not w.tasks[t].get("aside")


@pytest.mark.parametrize("mode,aside", [("in_a_row", False), ("ever", True)])
def test_a_push_showing_is_cleared_by_a_finished_turn_only_in_a_row(mode, aside):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, b = H.take(w, "r1", "agent", "run")
    w.counts.update(showings_count=mode)
    w = W.card(w, "r1", b)
    w = D.open_door(w, "r1", b, push=True)
    w, t = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "pushed", deadline=10 ** 7)
    for _ in range(2):                                                # taken, never fetched: two push showings
        w = D.react(H.tick(D.reply(D.react(w), b, t, "taken"), 86401))
    w = D.reply(D.react(w), b, t, "taken")
    w = D.turn_ended(D.pull(w, "r1", ("agent", "run"), "ok", fetch=[t]), "r1", ("agent", "run"), "ok")
    w = crash(w, t, "bad")
    w = D.pull(w, "r1", ("agent", "run"), "next", fetch=[t])
    assert bool(w.tasks[t].get("aside")) is aside


def test_a_task_worked_in_many_attended_turns_is_never_set_aside():
    w, b = wake_space()
    w, t = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "long work", deadline=10_000)
    w = D.reply(D.react(w), b, t, "taken")
    w = T.take_on(w, "runtime", t)
    for i in range(6):
        w = D.turn_ended(D.pull(H.tick(w, 1), "runtime", ("agent", "run"), "turn-%d" % i, fetch=[t]),
                         "runtime", ("agent", "run"), "turn-%d" % i)
    assert not w.tasks[t].get("aside") and D.counts(w, t)["showings"] == 0 and check(w) == []


# ---- a reply to a hand made before a new start counts, and the live incarnation takes the task (§4.6, §8.4) ----
def test_a_reply_to_a_hand_made_before_a_new_start_counts_and_the_live_incarnation_takes_it():
    w, b = space()
    w, t = T.send(w, "ana", ("agent", "ana"), ("agent", "run"), "x")
    w = D.react(w)
    w, _ = H.take(w, "runtime", "agent", "run")                      # a new start: no incarnation presented
    w = D.reply(w, b, t, "taken")
    assert T._custodian(w.tasks[t])["principal"] == "runtime" and check(w) == []
