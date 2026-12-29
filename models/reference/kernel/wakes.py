# SPDX-License-Identifier: Apache-2.0
"""Waking (specification §6.7, and §8.4, rule 7).

A wake is the door's own call: it starts whatever attends an address, so that it takes a turn. Quiet is the
default. A wake is owed only when a send asks for one, or the receiver's card declares that arrivals wake it,
and only if the card says that it may be woken. The plane owns the budget and the fold; the card prices.
"""
from .guards import exact, portion
from .tasks import counted_as, send as _send
from .world import OWNER


DAY, FOLD, PER_DAY, SHARE, NEVER = 86400, 900, 12, 0.5, 2 ** 63      # the guard on wakes: 12 a day, a fold of 15 minutes, a half share


def _wk(w):
    if not hasattr(w, "wakes"):
        w.wakes = dict(owed=[], granted=[], estimates=[])
    for kept in ("inflight", "calls"):                 # a request by its reference; an address's last call
        w.wakes.setdefault(kept, {})
    if not hasattr(w, "receipts"):
        w.receipts = {}
    return w.wakes


def spend_line(w, per_send=None, per_day=None):
    """An owner's line on the estimated cost of waking, on the built-in meters. There is none until one is set."""
    _wk(w)["spend"] = dict(per_send=per_send or {}, per_day=per_day or {})


def _over_spend(w, estimate):
    line = _wk(w).get("spend")
    if not line or not estimate:
        return False
    spent = {}                                        # money is exact: summed and compared as written (§6.2)
    for e, t in _wk(w)["estimates"]:
        if w.now - t < DAY:
            for m, a in e.items():
                spent[m] = spent.get(m, 0) + exact(a)

    def past(m, a):                                   # reaching a line is not passing it
        return ((m in line["per_send"] and exact(a) > exact(line["per_send"][m]))
                or (m in line["per_day"] and spent.get(m, 0) + exact(a) > exact(line["per_day"][m])))
    return any(past(m, a) for m, a in estimate.items())


def decide(w, seat, units, estimate=None):
    """The plane's decision about a wake that is asked or declared: granted, folded or deferred, and why; and when a call
    may be made for it. The spend line is looked at before the fold, since past it nothing is owed. A wake counts once a
    door answers it, against the share of each unit it is counted as: its send's, and, under a grant, its grantor's
    (§6.7, §10)."""
    if _over_spend(w, estimate):                       # the estimate is the card's own word, and is shown as such
        return dict(decision="deferred", why="spend", estimate=dict(estimate), source="card"), None
    k = _wk(w)
    today = [(t, s) for to, t, s in k["granted"] if to == seat and w.now - t < DAY]
    fold, per_day, share = w.counts.get("fold", FOLD), w.counts.get("wakes", PER_DAY), w.counts.get("wake_share", SHARE)
    folds = max([t + fold for t, _ in today], default=w.now)

    def room(times, line):                             # §6.2: the wake counted with itself, and exactly
        return next((times[n - 1] + DAY if n else w.now for n in range(len(times) + 1) if len(times) - n + 1 <= line), NEVER)
    guard = room([t for t, _ in today], exact(per_day))
    mine = max([room([t for t, s in today if u in s], portion(per_day, share)) for u in units])   # each unit (§10)
    d = (dict(decision="folded", why="fold") if folds > w.now else dict(decision="deferred", why="guard") if guard > w.now
         else dict(decision="deferred", why="share") if mine > w.now else dict(decision="granted", why=None))
    return d, max(folds, guard, mine, w.now)


def request(w, seat, ref, units, c):
    """What a wake asked at a seat comes to, kept until it is met, answered or a day old. The receipt's word comes from the
    address and from the asker's own guard, and from no other request: folded in a fold, and while a call there is
    outstanding or already due."""
    k = _wk(w)
    d, at = decide(w, seat, units, c["wake_cost"]) if c["wakeable"] else (dict(decision="deferred", why="card"), None)
    if at is None:                                     # by the card, or the spend: owed nothing
        return d
    if outstanding(w, seat) or any(at <= w.now for at, _, _ in comes(w, seat)):
        d = dict(decision="folded", why="fold")
    k["owed"].append((seat, ref))
    k["inflight"][ref] = dict(seat=seat, at=w.now, rev=w.rev, units=units)
    return d


def outstanding(w, seat):
    """Whether a call is outstanding at an address: from when it began until its `ok`, and to the end of the last second at
    which a reply counts, however soon it fails and whatever becomes of its registration."""
    call = _wk(w)["calls"].get(seat)
    return call is not None and w.now <= call["until"]


def doors(w, seat):
    """The doors a wake owed at an address is called at: each that serves it and whose card says, by now, it may be woken."""
    from .door import doors_at
    return [b for b in doors_at(w, seat) if w.bindings[b].get("card", {}).get("wakeable")]


def comes(w, seat):
    """When a call may be made for each request that stands at an address, its task started, in the order they were asked:
    `(at, guard, request)`, where the guard allows it at `guard`, and what the last call was made for waits for its retry
    as well, whatever happened at the address since. None while a call is outstanding, nor where no door may be called."""
    k = _wk(w)
    if outstanding(w, seat) or not doors(w, seat):
        return []
    there = sorted(((r, f) for r, f in k["inflight"].items() if f["seat"] == seat and not unstarted(w, r) and not over(w, r)),
                   key=lambda x: x[1]["rev"])
    last = k["calls"].get(seat)
    may = [(decide(w, seat, f["units"])[1], dict(f, ref=r)) for r, f in there]
    return [(max(m, last["again"]) if last and f["rev"] <= last["rev"] else m, m, f) for m, f in may]


def _task(w, ref):
    return next((t for i, t in w.tasks.items() if i == ref or ref in t.get("joined", ())), None)


def about(w, ref):
    """What an entry of a wake names (§1.1): the task that its arrival opened or joined, and a notice's own fact."""
    t = _task(w, ref)
    return ref if t is None else t["id"]


def unstarted(w, ref):
    """§8.4 rule 7: whether a wake owed waits for its task to start: no call begins for it, and none is made for it, until then."""
    t = _task(w, ref)
    return t is not None and bool(t.get("gated")) and t["open"] and t["to"] == w.wakes["inflight"][ref]["seat"]


def begun(w, tid):
    """A task gated at a cap started: what is owed of its wakes stands from here, its day still from when it was asked."""
    for r, f in _wk(w)["inflight"].items():
        if _task(w, r) is w.tasks[tid] and f["seat"] == w.tasks[tid]["to"]:
            f["rev"] = w.rev


def over(w, ref):
    """§8.4 rule 7: whether a wake owed is over with no answer: a day old, or met, what arrived at the task's own seat
    fetched by a turn since, or its task ended."""
    f = w.wakes["inflight"][ref]
    t = _task(w, ref)
    return w.now >= f["at"] + DAY or (t is not None and t["to"] == f["seat"] and (
        not t["open"] or any(r["rev"] >= f["rev"] for r in t.get("shown_turns", []))))


def asked_since(w, tid, rev):
    """Whether a wake still owed to the task at its own seat was asked for after `rev`: a fetch by a turn that fetched the
    task before is kept again then, since it meets it (§8.4 rule 7)."""
    t = w.tasks[tid]
    return any(f["rev"] > rev and f["seat"] == t["to"] and _task(w, r) is t for r, f in _wk(w)["inflight"].items())


def forget(w, ref):
    k = _wk(w)
    k["owed"] = [(s, r) for s, r in k["owed"] if r != ref]
    del k["inflight"][ref]


def card(w, principal, bid, wakeable=False, arrivals_wake=False, wake_cost=None, repeat_safe=False, wait=None):
    """What a registration's card says about waking. The card is its author's word."""
    w = w.clone()
    b = w.bindings[bid]
    assert b["principal"] == principal
    b["card"] = dict(wakeable=wakeable, arrivals_wake=arrivals_wake, wake_cost=wake_cost, repeat_safe=repeat_safe,
                     wait=wait)
    return w


def card_of(w, seat):
    for b in w.bindings.values():
        if b["live"] and (b["role"], b["region"]) == seat and "card" in b:
            return b["card"]
    return dict(wakeable=False, arrivals_wake=False, wake_cost=None)


def send(w, principal, as_seat, to, content, wake=False, **kw):
    """A send, with one field that asks for a wake. The message is admitted whatever is decided about the wake."""
    w, ref = _send(w, principal, as_seat, to, content, **kw)
    return decide_after(w, principal, to, ref, wake, kw.get("asserted"))


def decide_after(w, principal, to, ref, wake=False, asserted=None):
    """§8.4 rule 7: what a send that was admitted owes of a wake, decided in its own step; gated, at its pass."""
    kw = {"asserted": asserted}
    if ref is None or isinstance(ref, list) or not (isinstance(to, tuple) and len(to) == 2 and isinstance(to[1], str)):
        return w, ref
    c = card_of(w, to)
    _wk(w)
    unit = counted_as(w, principal, kw.get("asserted"))     # a wake counts as the send that asked for it was counted:
    units = [unit] + [f for f in w.__dict__.get("_for", []) if f != unit]   # under a grant, for its grantor too (§10)
    if (wake or c["arrivals_wake"]) and ref in getattr(w, "gated", {}):
        w.gated[ref].update(wake_asked=True, wake_units=units)
        w.receipts[ref] = dict(wake=dict(decision="at the pass", why=None))   # nothing is decided or called while it waits
        return w, ref
    if wake or c["arrivals_wake"]:
        d = request(w, to, ref, units, c)
        w.receipts[ref] = dict(wake=d)               # told with the receipt, at once; the wake itself follows
    return w, ref


def serve_notice(w, seat, fact, subscriber):
    """§8.4 rule 7: a notice that a subscription serves is an arrival. Under `notices_wake` (the text's form; off,
    a notice wakes nothing) the courier decides the wake when it serves the notice, as a reaction of its own (§8.2), records
    it before any call, charges it to the subscriber's own share, and reports it on no act's receipt."""
    w = w.clone()
    w.serve(seat, "notice", fact)
    c = card_of(w, seat)
    k = _wk(w)
    if not w.counts.get("notices_wake", OWNER["notices_wake"]) or not c["arrivals_wake"]:
        return w
    d = request(w, seat, fact, [subscriber], c)
    w.entry("plane", ("wake", seat, fact, d["decision"]))
    k.setdefault("notice_decisions", {})[fact] = d
    return w


def decide_at_pass(w, g, ref):
    """The wake that a gated send asked for, decided when its task opens, as at the admission of a send."""
    to = g["to"]
    c = card_of(w, to)
    _wk(w)
    units = g.get("wake_units", [g["principal"]])
    d = request(w, to, ref, units, c)
    w.receipts[ref] = dict(wake=d)


def owed(w, seat):
    return [ref for to, ref in _wk(w)["owed"] if to == seat and not over(w, ref)]
