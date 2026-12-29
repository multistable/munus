# SPDX-License-Identifier: Apache-2.0
"""What the default guards count (§6.7, §10): a principal, or a principal together with the value of an attribute
that the charter names; a task counts as the act that opened it, and a wake as the send that asked for it."""
import pytest

from kernel import door as D, holds as H, rules as R, surface as S, tasks as T, wakes as W
from kernel.props import check
from kernel.world import Refused, World


def fleet_of_runs(count_by=None):
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "svc", "workflow", "run")
    w, _ = H.take(w, "bo", "agent", "bo")
    w.counts["unattended_cap"], w.counts["share"] = 4, 0.5           # an address's cap, and each principal's half share
    if count_by:
        w = S.rule(w, "owner", "count_by", count_by)
    return w


def from_run(w, run, i):
    return T.send(w, "svc", ("workflow", "run/" + run), ("agent", "bo"), "note %s %d" % (run, i), asserted={"run": run})


def two_services(cap, share):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", scope="key", eligible="any", match="prefix", places=2)
    w, _ = H.take(w, "svc1", "workflow", "run")
    w, _ = H.take(w, "svc2", "workflow", "run")
    w, _ = H.take(w, "bo", "agent", "bo")
    w.counts["unattended_cap"], w.counts["share"] = cap, share
    w = S.rule(w, "owner", "count_by", "run")
    return w


def as_run(w, principal, run, text):
    return T.send(w, principal, ("workflow", "run/" + run), ("agent", "bo"), text, asserted={"run": run})


def held_back(result):
    """§6.7: past a share of the cap of unattended tasks a new task is gated, and the send is not refused."""
    w, t = result
    return w.tasks[t]["gated"]


# ---- counted by principal, or by a principal together with its value (§6.7) ----
def test_counted_by_principal_a_fleet_is_one_sender_and_fills_one_share():
    w = fleet_of_runs()
    w, _ = from_run(w, "a", 1)
    w, _ = from_run(w, "b", 1)
    w, t = from_run(w, "c", 1)
    assert w.tasks[t]["gated"] == "share"                             # §6.7: gated past the share, not refused


def test_counted_by_a_named_attribute_each_run_is_a_sender_and_distinct_from_still_compares_principals():
    w = fleet_of_runs(count_by="run")
    for run in ("a", "b"):
        for i in (1, 2):
            w, t = from_run(w, run, i)
    w2, held = from_run(w, "c", 1)
    assert w2.tasks[held]["gated"] == "cap" and check(w2) == []       # §6.7: gated past the cap, not refused
    w = T.take_task(w, "bo", t, via="agent")
    with pytest.raises(Refused) as r:                                 # one principal never witnesses its own work
        R.witness(w, "bo", ("agent", "bo"), t)
    assert r.value.code == "not_distinct"


def test_two_principals_with_one_value_asserted_are_counted_apart_each_with_its_own_share():
    w = two_services(cap=8, share=0.25)                               # a share of two
    w, _ = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc2", "a", "two")
    w, _ = as_run(w, "svc1", "a", "three")                            # refused, were the value counted alone (§10)
    assert held_back(as_run(w, "svc1", "a", "four")) == "share"            # svc1's share for that value is full
    w, _ = as_run(w, "svc2", "a", "five")                             # and svc2's is its own
    assert check(w) == []


def test_each_value_asserted_for_one_principal_is_counted_on_its_own_and_with_none_it_counts_as_itself():
    w = two_services(cap=8, share=0.25)
    w, _ = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc1", "a", "two")
    w, _ = as_run(w, "svc1", "b", "three")                            # another value of the same principal: its own share
    assert held_back(as_run(w, "svc1", "a", "four")) == "share"
    w, _ = T.send(w, "svc1", ("workflow", "run/c"), ("agent", "bo"), "five")     # no value asserted: counted as svc1 itself
    w, _ = T.send(w, "svc1", ("workflow", "run/c"), ("agent", "bo"), "six")
    assert held_back(T.send(w, "svc1", ("workflow", "run/c"), ("agent", "bo"), "seven")) == "share"
    assert check(w) == []


def test_an_empty_value_is_no_value():
    w = two_services(cap=8, share=0.25)
    to_bo = lambda w, text, value: T.send(w, "svc1", ("workflow", "run/c"), ("agent", "bo"), text, asserted={"run": value})
    w, _ = to_bo(w, "one", "")
    w, _ = to_bo(w, "two", None)
    assert held_back(T.send(w, "svc1", ("workflow", "run/c"), ("agent", "bo"), "three")) == "share"   # all three are svc1 itself


# ---- a task counts, until it ends, as the act that opened it was counted (§6.7) ----
def test_a_task_counts_as_its_opening_act_was_counted_until_it_ends():
    w = two_services(cap=8, share=0.25)                               # a share of two
    w, _ = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc1", "a", "two")
    w, _ = as_run(w, "svc1", "b", "three")                            # a later act under another value moves neither
    assert held_back(as_run(w, "svc1", "a", "four")) == "share"
    assert check(w) == []


def test_a_task_opened_before_the_attribute_was_named_still_counts_as_its_principal():
    w = two_services(cap=8, share=0.25)
    del w.counts["count_by"]                                          # the charter names no attribute yet
    w, _ = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc1", "a", "two")
    assert held_back(as_run(w, "svc1", "a", "three")) == "share"           # counted as svc1 itself
    w = S.rule(w, "owner", "count_by", "run")
    w, _ = as_run(w, "svc1", "a", "three")                            # counted from here as svc1 with its value
    w, _ = as_run(w, "svc1", "a", "four")
    assert held_back(as_run(w, "svc1", "a", "five")) == "share"
    assert [t["sender_key"] for t in w.tasks.values()] == ["svc1", "svc1", ("svc1", "a"), ("svc1", "a")]


def test_a_task_that_ends_frees_the_share_it_filled():
    w = two_services(cap=8, share=0.25)                               # a share of two
    w, first = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc1", "a", "two")
    assert held_back(as_run(w, "svc1", "a", "three")) == "share"
    w = T.cancel(w, "svc1", first)                                    # the task ends
    w, _ = as_run(w, "svc1", "a", "three")                            # and counts no longer
    assert check(w) == []


def test_a_message_that_joins_a_task_under_another_value_moves_no_count():
    w = two_services(cap=8, share=0.25)
    w, first = as_run(w, "svc1", "a", "one")
    w, _ = as_run(w, "svc1", "a", "two")
    w = T.take_task(w, "bo", first, via="door")                       # §6.7: taken, not taken on, so still unattended
    w, _ = T.send(w, "svc1", ("workflow", "run/a"), ("agent", "bo"), "more on one", about=first, asserted={"run": "b"})
    assert w.tasks[first]["sender_key"] == ("svc1", "a")              # counted as its opening act was
    assert held_back(as_run(w, "svc1", "a", "three")) == "share"
    assert check(w) == []


def test_the_tasks_of_a_selection_count_as_their_author_was_counted():
    w = two_services(cap=8, share=0.25)
    for text in ("a notice", "another"):
        w, _ = T.send_each(w, "svc1", ("workflow", "run/a"), [("agent", "bo")], text, asserted={"run": "a"})
    assert held_back(as_run(w, "svc1", "a", "a third")) == "share"         # the selections filled the share of svc1 with that value
    w, _ = as_run(w, "svc1", "b", "under another value")              # and no other
    assert check(w) == []


def test_a_wake_counts_as_the_send_that_asked_for_it_was_counted():
    w = two_services(cap=None, share=None)
    bo = next(i for i, b in w.bindings.items() if b["principal"] == "bo")
    w = D.open_door(W.card(w, "bo", bo, wakeable=True), "bo", bo)

    def woken(w, principal, run, text):
        w, ref = W.send(w, principal, ("workflow", "run/" + run), ("agent", "bo"), text, wake=True, asserted={"run": run})
        w = D.wake_reply(D.react(w), bo, ref, "ok")
        return H.tick(w, W.FOLD + 1), w.receipts[ref]["wake"]

    for i in range(6):                                                # a half share of twelve a day
        w, wake = woken(w, "svc1", "a", "note %d" % i)
        assert wake["decision"] == "granted"
    w, wake = woken(w, "svc1", "a", "a seventh")
    assert wake == dict(decision="deferred", why="share")
    w, wake = woken(w, "svc1", "b", "under another value")
    assert wake["decision"] == "granted"
    w, wake = woken(w, "svc2", "a", "another principal, the same value")
    assert wake["decision"] == "granted"


# ---- the attribute is for the guards alone: `distinct_from` still compares principals (§6.3, §10) ----
def test_one_principal_with_two_values_asserted_may_not_witness_its_own_work():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "workflow", carries=("witness",), scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "svc", "workflow", "run")
    w, _ = H.take(w, "bo", "agent", "bo")
    w = S.rule(w, "owner", "count_by", "run")
    w, t = T.send(w, "bo", ("agent", "bo"), ("workflow", "run/a"), "for run a")
    w = T.take_task(w, "svc", t, via="agent")
    with pytest.raises(Refused) as r:
        R.witness(w, "svc", ("workflow", "run/b"), t)
    assert r.value.code == "not_distinct"
