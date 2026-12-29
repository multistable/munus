# SPDX-License-Identifier: Apache-2.0
"""Two properties of every walk over what a wake's calls rest on (§8.4, rule 7): sends that ask, time, answers in time and
late, a door opened again, a registration that starts anew or passes to the next, and a card that says no and yes."""
import functools
import random

from kernel import door as D, holds as H, wakes as W
from test_wakes import MIN, OTHER, RUN, SENDER, two_senders, wake_calls


def walked(seed, steps=120):
    """One walk: each call made at the address, as (when, by when a reply counts, at which door, by what name), and each
    `ok` that ended a request or was counted, as (when, by when it had to come, how often it was counted, to whom)."""
    rng = random.Random(seed)
    w, b = two_senders()
    made, calls, oks = {b: 0}, [], []
    for step in range(steps):
        act = rng.choice(("send", "send", "pass", "pass", "last", "any", "open", "anew", "next", "no", "yes"))
        if act == "send":
            who, seat = rng.choice((("ana", SENDER), ("bo", OTHER)))
            w, _ = W.send(w, who, seat, RUN, f"work {step}", wake=True)
        elif act == "pass":
            w = H.tick(w, rng.choice((1, 7, 29, 30, 31, 5 * MIN, 61 * MIN)))
        elif act in ("last", "any") and calls:
            _, until, at, ref = calls[-1 if act == "last" else rng.randrange(len(calls))]
            owed, counted = W.owed(w, RUN), len(w.wakes["granted"])
            w = D.wake_reply(w, at, ref, "ok")
            new = w.wakes["granted"][counted:]
            if W.owed(w, RUN) != owed or new:
                oks.append((w.now, len(new), [u for _, _, us in new for u in us]))
        elif act == "open":
            w = D.open_door(w, "runtime", b, wait=rng.choice((10, 30, 60)))
        elif act == "anew":
            w, b = H.take(w, "runtime", "agent", "run")
        elif act == "next":
            w, b = H.take(H.release(w, "runtime", b), "runtime", "agent", "run")
            w = D.open_door(W.card(w, "runtime", b, wakeable=True), "runtime", b)
        elif act in ("no", "yes"):
            w = W.card(w, "runtime", b, wakeable=act == "yes")
        w = D.react(w)
        for at in w.doors:
            for c in wake_calls(w, at)[made.get(at, 0):]:
                calls.append((w.now, c["reply_by"], at, c["wake"]))
            made[at] = len(wake_calls(w, at))
    return calls, oks


@functools.cache
def walks():
    return [walked(seed) for seed in range(40)]


def test_no_two_calls_are_made_at_an_address_within_a_doors_wait_unless_an_ok_came_between():
    pairs = [(a, b, oks) for calls, oks in walks() for a, b in zip(calls, calls[1:])]
    alone = [(a, b) for a, b, oks in pairs if not any(a[0] <= at <= b[0] for at, _, _ in oks)]
    assert len(alone) > 40 and all(b[0] > a[1] for a, b in alone), alone


def test_every_ok_that_ends_a_request_is_counted_once_to_one_who_asked():
    oks = [ok for _, oks in walks() for ok in oks]
    assert len(oks) > 40 and all(n == 1 and whom in (["ana"], ["bo"]) for _, n, whom in oks), oks
