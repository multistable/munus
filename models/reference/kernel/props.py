# SPDX-License-Identifier: Apache-2.0
"""The properties of the specification (§11), checked on any state."""
from .guards import exact, shown
from .holds import covers


def check(w):
    bad = []
    # P1 capacity: seats, by point of the resource; tasks, by place
    for name, d in w.roles.items():                    # P1: against the places in force when the latest of them was taken
        live = [b for b in w.bindings.values() if b["live"] and b["role"] == name]
        for b in live:
            point = b["region"] if d["match"] != "interval" else (b["region"][0], b["region"][1])
            covering = [x for x in live if covers(d["match"], x["region"], point)]
            latest = max(covering, key=lambda x: x.get("first", 0))
            limit = latest.get("limit", d["capacity"] if d["capacity"] is not None else d["places"])
            n = sum(x["units"] for x in covering)
            if limit is not None and n > limit:
                bad.append("P1 capacity: %s has %d at %r, limit %d" % (name, n, point, limit))
    for t in w.tasks.values():
        active = [c for c in t["custody"] if c["outcome"] is None]
        if len(active) > t["places"]:
            bad.append("P1 capacity: task %s has %d custodians for %d places" % (t["id"], len(active), t["places"]))
        # P2 / P4 endings
        if t["open"] and t["ending"] is not None or (not t["open"] and t["ending"] is None):
            bad.append("P2 nothing lost: task %s open=%s ending=%s" % (t["id"], t["open"], t["ending"]))
        if t["closes"] > 1:
            bad.append("P4 endings: task %s ended %d times" % (t["id"], t["closes"]))
    for s in w.sets.values():
        if s["closes"] > 1:
            bad.append("P6 closing: set %s closed %d times" % (s["id"], s["closes"]))
        if not s["open"] and s["expected"] is not None and s["answers"] != s["counted_at_close"]:
            bad.append("P6 closing: set %s counted an answer after its close" % s["id"])
        told = [it for it in w.heads.get(s["sender"], []) if it == ("ending", s["id"])]
        apart = [it for it in w.heads.get(s["sender"], []) if it[0] == "ending" and it[1] in s["copies"]]
        if len(told) > 1 or apart:
            bad.append("P6 closing: the sender of set %s was told %d endings and %d of its copies" % (s["id"], len(told), len(apart)))
    for kind, log in (("P4 endings: task", "endings"), ("P6 closing: set", "closings"),
                      ("P5 waiting: gated act", "passes")):   # P4, P5, P6: within one generation
        seen = {}
        for key in w.outside.get(log, []):
            seen[key] = seen.get(key, 0) + 1
        for (G, ref), n in sorted(seen.items()):
            if n > 1:
                bad.append("%s %s ended %d times in generation %d" % (kind, ref, n, G))
    for t in w.tasks.values():                         # L1, its state half: an ending is served to the party it is owed to
        owed = ("set", t["parent"]) if t["parent"] else t["sender"]
        if not t["open"] and ("ending", t["id"]) not in w.heads.get(owed, []):
            bad.append("L1 served: the ending of %s was served to nobody" % t["id"])
    held = {}
    for t in w.tasks.values():                         # one principal, one copy of what was said
        if t.get("message") is None:
            continue
        for c in t["custody"]:
            if c["outcome"] in (None, "attended", "answered", "reported", "closed"):
                key = (t["message"], t["to"], c["principal"])
                held.setdefault(key, set()).add(t["id"])
    for key, tids in held.items():
        if len(tids) > 1:
            bad.append("P1 capacity: %s holds %d copies of %s" % (key[2], len(tids), key[0]))
    from . import guards as G                          # P1, §6.7: the two halves of the cap on open tasks
    for key, count in (("unattended_cap", G.unattended), ("gated_cap", G.gated)):
        cap = w.counts.get(key)
        if cap is not None:
            for to in sorted({t["to"] for t in w.tasks.values()}, key=repr):
                if count(w, to) > cap:
                    bad.append("P1 line: %r has %d %s under a cap of %d" % (to, count(w, to), key[:-4], cap))
    # P3 authority
    for e in w.outside["took_effect"]:
        if not e["capacity_live"]:
            bad.append("P3 authority: %s took effect under a capacity that had ended" % e["task"])
    # P7 identity
    for key, tids in w.outside["task_ids"].items():
        if key != "_n" and len(tids) > 1:
            bad.append("P7 identity: %r opened %d tasks" % (key, len(tids)))
    if w.outside.get("retry_refused"):
        bad.append("P7 identity: a retry was refused though its first attempt landed")
    # P8 order
    if w.rev < w.outside["max_rev"]:
        bad.append("P8 order: the revision ran back from %d to %d" % (w.outside["max_rev"], w.rev))
    stamps = [(e["generation"], e["revision"]) for e in w.entries]
    if stamps != sorted(set(stamps)):
        bad.append("P8 order: entries are not in strictly increasing order")
    for kind, things in (("task", w.tasks), ("set", w.sets)):  # no end is recorded before its time
        for x in things.values():
            due = x["deadline"]
            if kind == "task" and x["parent"] and x["parent"] in w.sets:
                due = w.sets[x["parent"]]["deadline"]
            if x["ending"] == "expired" and due is not None and x.get("ended_at") is not None and x["ended_at"] < due:
                bad.append("P8 order: %s %s ended `expired` at %s, before its deadline %s" % (kind, x["id"], x["ended_at"], due))
    for (p, seat), taken in w.cursors.items():
        if taken > len(w.heads.get(seat, [])):
            bad.append("P8 order: a cursor of %s points past the head of %r" % (p, seat))
    for seat, place in w.places.items():
        if place > len(w.heads.get(seat, [])):
            bad.append("P8 order: the position shown at %r is past its head" % (seat,))
    # P9 projection
    for r in w.outside["reads"]:
        if not r["visible"]:
            bad.append("P9 projection: %s was served %s, which it may not see" % (r["reader"], r["fact"]))
    # P10 fencing
    for e in w.outside["effects"]:                     # P10: for chains of holds of one place each
        if not e["live"] and e["after_later_holder"] and e.get("one_place", True):
            bad.append("P10 fencing: a former holder (%s) acted at %s after a later holder" % (e["bid"], e["resource"]))
    issued = [t for t, one in w.outside["tokens_issued"] if one]
    if any(b <= a for a, b in zip(issued, issued[1:])) and w.sw["token_is_revision"]:
        bad.append("P10 fencing: a token was issued that is not larger than one issued before")
    # P13 distinct
    for f in w.evidence:
        if f["kind"] == "record" and not f.get("void") and f["witness"] in [c["principal"] for c in w.tasks[f["task"]]["custody"]]:
            bad.append("P13 distinct: %s witnessed a task it held" % f["witness"])
    # P14 eligibility
    for b in w.bindings.values():
        if not b["eligible"]:
            bad.append("P14 eligibility: %s holds %s without being eligible" % (b["principal"], b["role"]))
    return bad + conservation(w) + for_whom(w)


def for_whom(w):
    """§1.1: an entry declares `[for, <grantor>]`, once and last, its grant's grantor, exactly when its capacity is a
    grant: every entry made under a grant, and no other entry."""
    bad = []
    powers = getattr(w, "powers", {})
    for e in w.entries:
        cap = e["author"].get("capacity") if isinstance(e["author"], dict) else None
        fors = [d for d in e["declared"] if isinstance(d, list) and len(d) == 2 and d[0] == "for"]
        if isinstance(cap, str) and cap in powers:
            if len(fors) != 1 or e["declared"][-1] != ["for", powers[cap]["grantor"]]:
                bad.append("§1.1 for whom: the %s at revision %d, under grant %s, declares %r"
                           % (e["act"], e["revision"], cap, fors))
        elif fors:
            bad.append("§1.1 for whom: the %s at revision %d, in capacity %r, declares %r"
                       % (e["act"], e["revision"], cap, fors))
    return bad


GATED_STATES = ("waiting", "passing", "passed", "expired", "ended")


def conservation(w):
    """P20: every draw is held (a gated act waiting), given (a task) or given back (a gated act that ended without
    passing), exactly one of them, and what was drawn equals their sum on each meter; every gated act is in one state.
    A task made is open or has ended once: P2 and P4, within one generation of the space."""
    bad = []
    gated = getattr(w, "gated", {})
    m = getattr(w, "meters", None)
    if m is not None:
        drawn, now = {}, {}
        for meter, a in m.get("drawn", []):            # money is exact: summed as written
            drawn[meter] = drawn.get(meter, 0) + exact(a)
        for key, b in m["budgets"].items():
            g = gated.get(key)
            if key not in w.tasks and g is None:
                bad.append("P20 conservation: the draw under %s is neither held, given nor given back" % key)
            if g is not None and g["state"] == "passed":
                bad.append("P20 conservation: the draw under %s is both held and given" % key)
            for meter, a in b["amounts"].items():
                now[meter] = now.get(meter, 0) + exact(a)
        for meter in set(drawn) | set(now):
            if drawn.get(meter, 0) != now.get(meter, 0):
                bad.append("P20 conservation: %s drawn on %s, and %s held, given or given back"
                           % (shown(drawn.get(meter, 0)), meter, shown(now.get(meter, 0))))
    for gid, g in gated.items():
        if g["state"] not in GATED_STATES:
            bad.append("P20 conservation: gated act %s is in no state (%r)" % (gid, g["state"]))
    return bad
