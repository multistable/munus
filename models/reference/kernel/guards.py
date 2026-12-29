# SPDX-License-Identifier: Apache-2.0
"""The default guards of §6.7 that count what is said and what is open (specification §6.7).

The rate and the burst count each message once, against the unit its act was counted as (`tasks.counted_as`). The
limit for a pair counts each address the message is to, under one of two units (the setting `pair_unit`): `seats`,
the seat an act is made as and the seat it is sent to, which is the text's; or `principals`, version 4's rule. The
cap on open tasks has two halves: past the cap of unattended tasks at an address a new task is gated, and past the cap
of gated ones the send is refused; each principal (as counted) has a share of each half. A task opened under a grant
counts against its grantor's share too, as its act counted against her rate (§10). A gated task starts in the order
of its opening when its address and each share it counts against have room. An answer counts against nothing.

None of these lines holds until it is set: `default_guards` sets the grammar's defaults. A model test sets what it
needs, so that the rest of the suite keeps the behaviour it was written for.
"""
from fractions import Fraction

from .world import PLANE, OWNER

HOUR, DAY = 3600, 86400


def default_guards(w, pair_unit="seats"):
    """The grammar's defaults (§6.7): 30 an hour and 10 a minute; 20 exchanges a day for a pair; 20 unattended and
    100 gated tasks at an address, with a half share of each for each principal."""
    w.counts.update(rate=(30, HOUR), burst=(10, 60), pair=(20, DAY), pair_unit=pair_unit,
                    unattended_cap=20, gated_cap=100, share=0.5, hops=4, parent_by="turn")


# ---- the rate, the burst and the limit for a pair ----
def _attending(w, seat):
    """The principals that attend a seat: by a registration that covers it, or, for a seat that parties hold, by
    attending a seat that holds it."""
    from .holds import acts_as
    direct = {b["holder"] for b in w.bindings.values() if b["live"] and isinstance(b["holder"], str)
              and acts_as(w, b["holder"], seat)}
    if direct:
        return direct
    holders = [b["holder"] for b in w.bindings.values() if b["live"] and not isinstance(b["holder"], str)
               and (b["role"], b["region"]) == seat]
    return {p for h in holders for p in _attending(w, h)}


def pair_of(w, principal, as_seat, to):
    """The pair an exchange counts against. Unordered: the two directions of one conversation are one pair."""
    if w.counts.get("pair_unit", OWNER["pair_unit"]) == "seats":
        return frozenset((as_seat, to))
    far = _attending(w, to)                               # known at a send only where one principal attends
    return frozenset((principal, next(iter(far)) if len(far) == 1 else ("seat", to)))


def message(w, unit, principal, as_seat, tos, reach=None, again=False):
    """Decide the rate, the burst and the pair for one message to `tos` (none for a post); refuse past any. Returns the
    record that `count` keeps when the act is admitted, gated or not."""
    sent = w.__dict__.get("sent", [])
    # §6.7: a send to a selection counts once for each address; once in all is not the text's
    each = w.counts.get("rate_selection", OWNER["rate_selection"]) == "each_address"
    n = (reach if reach is not None else len(tos)) if tos and each else 1   # copies each; an ask each member
    if again:
        n = 0                                         # read again at a pass, not counted again
    units = [unit] + [f for f in w.__dict__.get("_for", []) if f != unit]   # §10: and each it is made for
    for name in ("rate", "burst"):
        line = w.counts.get(name)
        for u in units:
            if line and sum(s.get("n", 1) for s in sent if u in s.get("units", [s["unit"]])
                            and s["time"] > w.now - line[1]) + n > line[0]:
                w.refuse(name, limit=line[0], window=line[1])
    pairs = [pair_of(w, principal, as_seat, to) for to in tos]
    line = w.counts.get("pair")
    if line:
        for p in set(pairs):
            had = sum(s["pairs"].count(p) for s in sent if s["time"] > w.now - line[1])
            if had + (0 if again else pairs.count(p)) > line[0]:
                w.refuse("pair", pair=sorted(map(str, p)), limit=line[0])
    return None if again else dict(time=w.now, unit=unit, units=units, pairs=pairs, n=n)


def count(w, record):
    if record is not None:
        w.__dict__.setdefault("sent", []).append(record)


# ---- a number compared exactly ----
def exact(x):
    """A share or an amount, read as the decimal it is written as, so that it is compared as it is, with no rounding
    (§6.2, "Which side of a line"; §1.5, money "in a currency"): 0.1 is a tenth, where a float is just above it. The
    one reader of a share and of an amount."""
    return Fraction(str(x))


def shown(q):
    """An exact number as it is read: whole, or else the float nearest it. Only a reading: past a float's 17
    significant digits it is not the number, so state keeps the exact number and shows it here."""
    return int(q) if q.denominator == 1 else float(q)


# ---- the cap on open tasks, and each principal's share of it ----
def portion(cap, share):
    """A principal's part of a cap: the cap times its share, exactly (§6.2, "Which side of a line": with no rounding).
    A share is read as the decimal it is written as, so 0.29 of 100 is 29, where a float's product is just below it.
    A share of 0 is a share: its sends fill none of the cap (§6.7)."""
    return exact(cap) * exact(share)


def units_of(t):
    """The units a task counts against until it ends: the one its opening act was counted as, and, under a grant, its
    grantor as herself (§6.7, §10)."""
    return t.get("units") or [t.get("sender_key")]


def unattended(w, to, unit=None):
    """Open, not gated, no turn has shown it and run to its end, and the seat has not taken it on."""
    return sum(1 for t in w.tasks.values() if t["open"] and t["to"] == to and not t.get("gated") and not t["attended"]
               and (unit is None or unit in units_of(t)))


def gated(w, to, unit=None):
    return sum(1 for t in w.tasks.values() if t["open"] and t["to"] == to and t.get("gated")
               and (unit is None or unit in units_of(t)))


def place(w, unit, addresses, for_=()):
    """For each task a send would open, at each address in turn: None (it starts) or the line that gates it, and None.
    Or a refusal: (None, code, whose) past the cap of gated tasks, or a share of it, naming the unit whose share is full.
    k copies at one address are k tasks. Each share is the act's unit's and, under a grant, its grantor's (`for_`,
    §10)."""
    ucap, gcap, share = w.counts.get("unattended_cap"), w.counts.get("gated_cap"), w.counts.get("share")
    units = [unit] + [f for f in for_ if f != unit]
    added = {}
    out = []
    for to in addresses:
        u = unattended(w, to) + added.get(("u", to), 0)
        mine = max(unattended(w, to, x) + added.get(("u", to, x), 0) for x in units)
        why = None
        if ucap is not None and u + 1 > ucap:
            why = "cap"
        elif ucap is not None and share is not None and mine + 1 > portion(ucap, share):
            why = "share"
        if why is None:
            for k in [("u", to)] + [("u", to, x) for x in units]:
                added[k] = added.get(k, 0) + 1
            out.append(None)
            continue
        g = gated(w, to) + added.get(("g", to), 0)
        if gcap is not None and g + 1 > gcap:
            return None, "cap", None
        full = [x for x in units if gcap is not None and share is not None
                and gated(w, to, x) + added.get(("g", to, x), 0) + 1 > portion(gcap, share)]   # whose gated share is full
        if full:
            return None, "share", full[0]
        for k in [("g", to)] + [("g", to, x) for x in units]:
            added[k] = added.get(k, 0) + 1
        out.append(why)
    return out, None, None


def start_gated(w):
    """A gated task starts, in the order of its opening, when its address is below the cap of unattended tasks and each
    unit it counts against, its author's and, under a grant, its grantor's, below its share. A task held at a full
    share holds back no other principal's."""
    from .wakes import begun
    ucap, share = w.counts.get("unattended_cap"), w.counts.get("share")
    for tid in sorted((t for t in w.tasks if w.tasks[t]["open"] and w.tasks[t].get("gated")),
                      key=lambda t: (w.tasks[t]["opened"], int(t[1:]))):
        t = w.tasks[tid]
        if ucap is not None and unattended(w, t["to"]) + 1 > ucap:
            continue
        if ucap is not None and share is not None and any(unattended(w, t["to"], x) + 1 > portion(ucap, share)
                                                          for x in units_of(t)):
            continue
        t["gated"] = None
        w.entry(PLANE, ("pass", tid))
        begun(w, tid)                                     # and what is owed of its wakes stands (§8.4, rule 7)
        w.serve(t["to"], "task", tid)                     # served when it starts, not while it waits
