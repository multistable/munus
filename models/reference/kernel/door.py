# SPDX-License-Identifier: Apache-2.0
"""The door (specification §8.4): how the plane reaches a runtime.

The plane makes two calls at a door, `hand` and `wake`, and a runtime makes none back: it pulls, acts and
signals through the public interface. Only a registration has a door.
"""
from . import custody as C
from .holds import apply_due, attends, covers
from .tasks import _custodian
from .world import PLANE, OWNER, Refused

CALLS = ("hand", "wake")
WAIT_CEILING = 300                                     # the ceiling on a card's stated wait, which the grammar publishes (§8.4)
TURN_LINE = 3600                                       # a turn not attended within this ends unfinished (§4.6, §6.7)
SCHEDULE = (60, 3600)                                  # a door's default: a minute, doubling, to an hour


def _doors(w):
    if not hasattr(w, "doors"):
        w.doors = {}
    return w.doors


def open_door(w, principal, bid, push=False, wait=None, at_once=1, order="head"):
    """A registration's door. A push carries the task's content with the hand; otherwise the hand is a bell (§8.4)."""
    w = w.clone()
    b = w.bindings.get(bid)
    if b is None or b["principal"] != principal:
        w.refuse("not_holder", hold=bid)               # §3.4: one answer, whether or not the id names a hold
    if not isinstance(b["holder"], str):
        w.refuse("not_a_registration", hold=bid)       # §3.4: only a registration has a door
    wait = wait if wait is not None else b.get("card", {}).get("wait") or 30   # §8.4 rule 2: the card's, 30 s by default
    wait = min(wait, w.counts.get("wait_ceiling", WAIT_CEILING))   # under the ceiling the grammar publishes (§6.7)
    kept = _doors(w).get(bid) or dict(calls=[], outstanding=None, unanswered=0, unreached=False, attempts={},
                                      prev_answered=None, pending=[], out={}, schedule=SCHEDULE)
    _doors(w)[bid] = dict(kept, principal=principal, role=b["role"], region=b["region"], push=push, wait=wait,
                          at_once=at_once, order=order)   # §8.4 rules 2 and 4: opened again, it keeps its hands and attempts
    return w


def call(w, bid, kind, request):
    if kind not in CALLS:
        w.refuse("no_such_call", call=kind)
    w.doors[bid]["calls"].append(dict(call=kind, **request))


def _covers(w, d, seat):
    return seat[0] == d["role"] and covers(w.roles[d["role"]]["match"], d["region"], seat[1])


def doors_at(w, seat):
    """§8.4 rule 2: the live doors that serve an address."""
    return [bid for bid, d in sorted(_doors(w).items()) if w.bindings[bid]["live"] and _covers(w, d, seat)]


def _hand(w, bid, t):
    d = w.doors[bid]
    if not w.sw["door_owns_unanswered"]:                # version 3: every hand counts, whatever followed it
        if t.get("showings", 0) >= w.counts.get("showings", SHOWINGS):
            return _set_aside(w, t)
        t["showings"] = t.get("showings", 0) + 1
    t["hands"][d["principal"]] = t["hands"].get(d["principal"], 0) + 1
    t.setdefault("round", set()).add(d["principal"])   # the doors handed since the task was last taken
    a = d["attempts"].setdefault(_akey(d, t), dict(n=0, last=None))   # the state of an attempt
    a["n"], a["last"] = a["n"] + 1, w.now
    t["last_hand"] = w.now
    e = w.entry(PLANE, ("hand", t["id"], d["principal"]))      # the hand is recorded before the call
    d["out"][t["to"]] = dict(task=t["id"], at=w.now, until=w.now + d["wait"], push=d["push"], n=a["n"],
                             rev=e["revision"])        # one for each key, and the time by which a reply to it counts
    _sync(d)
    request = dict(hand=e["revision"], task=t["id"], address=t["to"], attempt=a["n"], reply_by=w.now + d["wait"])
    if d["push"]:                                       # a push carries the task's content with the hand
        request["content"] = w.messages[t["message"]]["content"] if t.get("message") else t.get("content")
    call(w, bid, "hand", request)


def _sync(d):
    """`outstanding` is the oldest hand outstanding at the door; `out` holds one for each key."""
    d["outstanding"] = min(d["out"].values(), key=lambda o: (o["at"], o["task"])) if d["out"] else None


def outstanding(w, bid):
    return dict(w.doors[bid]["out"])


def _akey(d, t):
    """A bell's attempt is kept for its key: the endpoint is what failed. Under the order of the head a push's attempt
    is kept for its task, since a push fails for each task."""
    return ("task", t["id"]) if d["push"] and d["order"] == "head" else t["to"]


def turn_ended(w, principal, seat, turn):
    """`attend`, naming the turn: the act a runtime makes at the end of a turn (§7), as an agent's seat that its author
    attends (§2). It ends the turn for the count of showings, and completes `by: attention` each task the turn fetched
    that the seat has not taken on."""
    from .tasks import _binding, _end
    w = w.clone()
    attends(w, principal, seat)                        # §2: a seat that parties hold is never acted as, nor searched for
    from .tasks import _registration
    reg = _registration(w, principal, seat)
    key = ((reg["id"], reg["gen"]), turn) if reg else None   # §4.6: the registration at its incarnation
    turns = w.__dict__.setdefault("turns", {})
    if key not in turns or not turns[key]["open"]:
        w.refuse("no_such_turn", turn=turn)             # only the registration that pulled a turn attends it, and once
    if w.now >= turns[key]["opened"] + w.counts.get("turn_line", TURN_LINE):
        turns[key] = dict(turns[key], open=False, end=None)
        w.refuse("turn_ended", turn=turn)               # §4.6: past its hour it has ended unfinished
    e = w.entry(seat, ("attend", turn))
    turns[key] = dict(turns[key], open=False, end=e["revision"])   # what it fetched stays its own (§4.6)
    for tid in completes(w, principal, seat, turn):
        t = w.tasks[tid]
        c = _custodian(t)
        if c is None:
            continue                                   # an earlier completion's close of its set ended it (§4.7)
        C.ended(w, c, "attended")
        t["attended"] = True
        _end(w, t, "completed", "attention", PLANE)
    return w


def completes(w, principal, seat, turn):
    """The tasks an attend of `turn` completes, as they stand: each open, in its principal's custody at the seat, that
    the turn fetched, that the cursor shows was shown, and that the seat has not taken on (§4.6, §7). An attend names
    them, so what is due on them is recorded before it is judged (§8.1, step 4)."""
    from .tasks import _registration
    reg = _registration(w, principal, seat)
    key = ((reg["id"], reg["gen"]), turn) if reg else None
    out = []
    for tid in sorted(w.tasks):
        t = w.tasks[tid]
        c = _custodian(t)
        if (t["open"] and c and c["principal"] == principal and not c["taken_on"] and c["shown"]
                and any((r.get("reg"), r.get("turn")) == key for r in t.get("shown_turns", []))):
            out.append(tid)
    return out


def attempts(w, bid):
    return w.doors[bid]["attempts"]


def state(w, bid):
    return "unreached" if w.doors[bid]["unreached"] else "present"


def counts(w, tid):
    """The task's two counts towards being set aside."""
    t = w.tasks[tid]
    return dict(showings=_showings(w, t), releases=t.get("releases", 0))


def _turn_state(w, t, r):
    """A showing's turn, for the task: `finished` by its own runtime in that turn (`attend`, or an act on the task by the
    same registration at the same incarnation while the turn was open); `unfinished` once it has ended otherwise (its
    hour, its registration's end or new start); `open` until then. A push showing has no turn: it is unfinished (§4.5)."""
    if r.get("push"):
        return "unfinished"
    turn = w.__dict__.get("turns", {}).get((r["reg"], r["turn"]), {})
    end, opened = turn.get("end"), turn.get("opened", r.get("time", 0))
    until = opened + w.counts.get("turn_line", TURN_LINE)
    if end is not None and end > r["rev"]:
        return "finished"
    if any(a["reg"] == r["reg"] and a["rev"] > r["rev"] and a["time"] < until and (end is None or a["rev"] <= end)
           for a in t.get("acts", [])):
        return "finished"
    reg = w.bindings.get(r["reg"][0])
    if not turn.get("open", False) or w.now >= until or reg is None or not reg["live"] or reg["gen"] != r["reg"][1]:
        return "unfinished"
    return "open"


def _showings(w, t):
    """The line's count (§4.5): `in_a_row`, the text's, the showings since the last that a turn finished; or `ever`,
    which the text does not take, every showing whose turn ended unfinished. An open turn counts for nothing until it ends."""
    n = 0
    for r in _since_offered(t):
        state = _turn_state(w, t, r)
        if state == "finished" and w.counts.get("showings_count", OWNER["showings_count"]) == "in_a_row":
            n = 0
        elif state == "unfinished":
            n += 1
    return n


def _since_offered(t):
    """The task's showings since it was last offered again (§4.5), in the order of their pulls: one for each turn, by the
    first pull it made since, and one for each push. The records before it are kept, and count no more."""
    seen, out = set(), []
    for r in sorted(t.get("shown_turns", []), key=lambda r: r["rev"]):
        key = (r.get("reg"), r.get("turn"))
        if r["rev"] < t.get("offered", 0) or not r.get("push") and key in seen:
            continue
        seen.add(key)
        out.append(r)
    return out


def _charge(w, t, rnd):
    """A push that left with the task and no turn finished after it: a showing. At most once for each task and
    round of hands, however many doors of a pool pushed it in that round."""
    if not t["open"] or t.get("aside") or rnd in t.setdefault("charged", set()):
        return
    t["charged"].add(rnd)
    t.setdefault("shown_turns", []).append(dict(push=True, rev=w.rev, time=w.now))   # read at each push showing too
    if counts(w, t["id"])["showings"] >= w.counts.get("showings", SHOWINGS):
        _set_aside(w, t)


def unsent(w, bid):
    """The call could not be made: nothing was delivered, so it is the door's."""
    w = w.clone()
    d = w.doors[bid]
    o = d["outstanding"]
    if o is not None:
        w.entry(PLANE, ("hand", o["task"], "unsent"))
        d["unanswered"] += 1
        d["pending"], d["prev_answered"] = [], False
        d["out"].pop(w.tasks[o["task"]]["to"], None)
        _sync(d)
    return w


def _lapse_hands(w):
    """A hand with no reply within the door's wait reads `unknown`. A bell carried no content, so it is the door's."""
    lapsed = [(o["rev"], bid, key, o["until"]) for bid, d in _doors(w).items() for key, o in d["out"].items()
              if w.now >= o["until"]]
    for _, bid, key, due in sorted(lapsed):            # §8.2 step 8: in the order of the hands, at every door
        _unknown(w, bid, due, key)


ANSWERS = ("taken", "refused", "gone")


def _unknown(w, bid, due, key):
    """The hand's outcome reads `unknown`: no reply within the wait, or a reply that is none of the three."""
    d = w.doors[bid]
    o = d["out"].get(key)
    if o is not None:
            w.entry(PLANE, ("hand", o["task"], "unknown"), due=due)
            d["unanswered"] += 1                       # charged to the door, never to the task
            # a push that was sent and got no answer is a showing only where the door answered on both sides of it
            d["pending"] = [(o["task"], o["at"])] if (o.get("push") and d["prev_answered"] and not o.get("interrupted")) else []
            d["prev_answered"] = False
            a = d["attempts"].get(_akey(d, w.tasks[o["task"]]))
            if a is not None and o.get("push"):
                a["sent_unanswered"] = True                # repeated only where the card says a repeat is safe
            if a is not None:
                first, cap = d["schedule"]               # the key is not tried again until its next attempt is due
                a["next_at"] = o["until"] + min(first * 2 ** (a["n"] - 1), cap)
            if not d["unreached"]:                     # `unreached` is read off the door's hands; its registrant is told once
                d["unreached"] = True
                w.entry(PLANE, ("status", bid, "unreached"))
                w.serve((d["role"], d["region"]), "unreached", bid)
            d["out"].pop(key)                          # the next hand at that door may go
            _sync(d)


UNFETCHED = 86400                                      # the line on the time a task stays taken and not fetched (§4.4, §6.7)


def _take_back_unfetched(w):
    """A task taken at a door and never fetched returns to the plane. No content left with a bell: the door's."""
    line = w.counts.get("unfetched_line", UNFETCHED)
    unfetched = []
    for t in w.tasks.values():
        c = _custodian(t)
        if t["open"] and c and "door" in c and c["shown_at"] is None and w.now >= c["taken_at"] + line:
            unfetched.append((t, c))
    for t, c in sorted(unfetched, key=lambda tc: tc[1]["taken_rev"]):   # §8.2: in the order of the takes, not of
        C.ended(w, c, "taken_back")                                     # the tasks
        w.entry(PLANE, ("taken back", t["id"]), due=c["taken_at"] + line)
        if c.get("push"):                             # its content left with the push: a showing with no finished turn
            _charge(w, t, c["round"])
        elif c["door"] in _doors(w):
            w.doors[c["door"]]["unanswered"] += 1


def react(w):
    """One pass of the courier over what is due at doors."""
    w = w.clone()
    apply_due(w)
    _lapse_hands(w)
    _take_back_unfetched(w)
    def turn(tid):                                     # the order of the head (§8.4, rule 4); or, not the text's, by last hand
        t = w.tasks[tid]
        if any(d["order"] == "last_hand" for d in _doors(w).values()):
            return (t.get("last_hand", t["opened"]), tid)
        return (t["opened"], tid)
    for tid in sorted(w.tasks, key=turn):
        t = w.tasks[tid]
        if not t["open"] or _custodian(t) is not None or t.get("aside") or t.get("gated"):
            continue
        serving = doors_at(w, t["to"])
        noes = t.get("noes", {})
        if noes and serving and {w.doors[b]["principal"] for b in serving} <= set(noes):   # none serving: it waits
            from .tasks import refuse_task
            w = refuse_task(w, w.doors[serving[0]]["principal"], tid, reason=_pool_reason(w, noes), via="door")
            continue                                   # a door that left: every live door has now said no
        if t["paused"]:
            continue                                   # with a question open it reads `input-required`, not `waiting` (§4.5)
        for bid in serving:
            d = w.doors[bid]
            if d["principal"] in noes:
                continue                               # §8.4 rule 2: not handed again until the task is taken
            a = d["attempts"].get(_akey(d, t), {})
            due = a.get("next_at")
            if a.get("sent_unanswered") and not w.bindings[bid].get("card", {}).get("repeat_safe"):
                continue                               # a push is repeated only where the card says that is safe
            if len(d["out"]) < d["at_once"] and t["to"] not in d["out"] and (due is None or w.now >= due):
                _hand(w, bid, t)
    from . import wakes as W
    k = W._wk(w)
    for seat in dict.fromkeys(s for s, _ in k["owed"]):    # §8.4 rule 7: one call at an address for all that is owed there
        for r in [r for s, r in k["owed"] if s == seat and W.over(w, r)]:
            W.forget(w, r)
        may = W.comes(w, seat)
        if not any(at <= w.now for at, _, _ in may):
            continue
        last = k["calls"].get(seat)
        anew = last is None or any(m <= w.now and f["rev"] > last["rev"] for _, m, f in may)
        newest, attempt = may[-1][2], 1 if anew else last["n"] + 1   # the schedule starts again only for a new request
        named, ref, doors = newest["ref"], W.about(w, newest["ref"]), W.doors(w, seat)
        for bid in doors:
            d = w.doors[bid]
            w.entry(PLANE, ("wake", seat, ref, attempt))   # recorded before the call, as a hand is
            call(w, bid, "wake", dict(wake=named, address=seat, attempt=attempt, reply_by=w.now + d["wait"]))
        first, cap = w.doors[doors[0]]["schedule"]
        until = w.now + max(w.doors[b]["wait"] for b in doors)
        k["calls"][seat] = dict(ref=named, rev=newest["rev"], n=attempt, until=until, at=doors,
                                again=until + min(first * 2 ** (attempt - 1), cap),
                                pays=next(f["units"] for _, m, f in may if m <= w.now),   # the first the guard allows
                                cost=dict(w.bindings[doors[0]]["card"].get("wake_cost") or {}))
    return w


def wake_reply(w, bid, ref, answer):
    """`ok`: the runtime will take a turn, which answers what was asked at the address before the call, whatever became of the
    registration it was made at. Anything else, or an `ok` after the time by which a reply counts, is no answer, and the wake
    is called again on the door's schedule until it is a day old."""
    from . import wakes as W
    w = w.clone()
    k = W._wk(w)
    seat = next((s for s, c in k["calls"].items() if c["ref"] == ref and bid in c["at"]), None)
    if answer == "ok" and seat is not None and W.outstanding(w, seat):   # after its time a reply counts for nothing
        made = k["calls"].pop(seat)
        k["granted"].append((seat, w.now, made["pays"]))
        k["estimates"].append((made["cost"], w.now))   # its cost counts where the wake does (§6.7)
        for r in [r for r, f in k["inflight"].items() if f["seat"] == seat and not W.unstarted(w, r) and f["rev"] <= made["rev"]]:
            W.forget(w, r)
        ref = W.about(w, ref)
        w.entry(PLANE, ("wake", ref, "ok"))
    return w


# ---- the reply to a hand, the pull, and the two lines on a task (§4.5, §4.6, §8.4) ----
SHOWINGS, RELEASES = 3, 12                               # the two lines, by default


def reply(w, bid, tid, answer):
    """The door's reply to a hand, which ends it (§8.4 rule 2): where the task still waits for that door, `taken` moves
    custody, and `refused` and `gone` end the task; elsewhere the plane records what the door said, and moves nothing."""
    from . import tasks as T
    d = w.doors[bid]
    w = w.clone()
    if answer not in ANSWERS:                          # §8.4 rule 2: anything else is no reply, and the hand waits on
        return w
    o = w.doors[bid]["out"].get(w.tasks[tid]["to"])
    if o is None or o["task"] != tid or w.now > o["until"]:   # §8.4 rule 2: a reply after the time by which it counts is none
        return w
    settle(w, bid, tid)
    if w.doors[bid]["unreached"]:                       # any reply: the door is reached again
        w.doors[bid]["unreached"] = False
        w.entry(PLANE, ("status", bid, "present"))
    waits = _waits(w, bid, tid)
    if answer == "taken":                              # the runtime's take, made as the seat its door is on (§2)
        try:
            taken = _taken(w, bid, tid, o["at"])
            if waits:
                return taken
            w.refuse("taken", by=_custodian(w.tasks[tid])["principal"])   # a reply lands no transfer: its taker's act does
        except Refused as r:
            if not waits:                              # the take is refused, and its hand has ended all the same
                r.world = _said(r.world or w, tid, answer)
            raise
    if not waits:                                      # the reply ends its hand alone, and the task stays as it was
        return _said(w, tid, answer)
    serving = doors_at(w, w.tasks[tid]["to"])
    if len(serving) > 1:                               # a pool
        t = w.tasks[tid]
        noes = t.setdefault("noes", {})               # kept until the task is taken
        noes[d["principal"]] = answer
        if not {w.doors[b]["principal"] for b in serving} <= set(noes):
            return w                                   # every live door that serves the address has not yet said no
        return T.refuse_task(w, d["principal"], tid, reason=_pool_reason(w, noes), via="door")
    return T.refuse_task(w, d["principal"], tid, reason="declined" if answer == "refused" else "gone", via="door")


def settle(w, bid, tid):
    """§8.4 rules 2 and 4: ends the hand of a task outstanding at a door, and its attempt, where one is: by its reply,
    or by an act that takes the task under the door's registration."""
    d = _doors(w).get(bid)
    o = d["out"].get(w.tasks[tid]["to"]) if d else None
    if o is None or o["task"] != tid:
        return
    d["out"].pop(w.tasks[tid]["to"])
    _sync(d)
    d["attempts"].pop(_akey(d, w.tasks[tid]), None)    # a reply settles the attempt
    for p, rnd in d["pending"]:                        # the door answered after an unanswered push: it was the task
        _charge(w, w.tasks[p], rnd)
    d["pending"], d["prev_answered"] = [], True


def _waits(w, bid, tid):
    """§8.4 rule 2: whether a task still waits for a door, once what is due is counted: the door's registration is
    live, the task is open and nobody has it."""
    now = w.clone()
    apply_due(now)
    return now.bindings[bid]["live"] and now.tasks[tid]["open"] and _custodian(now.tasks[tid]) is None


def _said(w, tid, reply):
    """§8.4 rule 2: the plane's `hand` that states a reply which ends its hand and moves no task."""
    w = w.clone()
    w.entry(PLANE, ("hand", tid, reply))
    return w


def _taken(w, bid, tid, handed):
    """The runtime's take of a task by its door's `taken`, under the door's own registration (§8.4 rule 2): a custody
    whose milestone `handed` is the time of the hand it answers (§4.5)."""
    from . import tasks as T
    hold, d = w.bindings[bid], w.doors[bid]
    if not hold["live"]:
        w.refuse("not_holder", task=tid)               # another registration of the same principal is another door's
    seat = hold["holder"] if not isinstance(hold["holder"], str) else (hold["role"], hold["region"])
    attends(w, d["principal"], seat)                   # §8.1, step 3: before anything is brought up to date
    had = len(w.tasks[tid]["custody"])
    w = T.take_task(w, d["principal"], tid, via="door", as_seat=seat)
    c = _custodian(w.tasks[tid])
    if len(w.tasks[tid]["custody"]) == had:
        w.refuse("taken", by=c["principal"])           # it has the task already, by an act under another registration
    c.update(handed_at=handed, taken_rev=w.rev,        # the revision of the take, which orders its line (§8.2 step 9)
             door=bid, push=d["push"], round=w.now)
    return w


def _pool_reason(w, noes):
    """Where a pool's doors say no differently (§8.4 rule 2): `declined` unless every door said `gone`."""
    mixed = w.counts.get("pool_mixed", OWNER["pool_mixed"])
    return "gone" if all(v == "gone" for v in noes.values()) or (mixed == "gone" and "gone" in noes.values()) \
        else "declined"


def _set_aside(w, t):
    """The plane takes the task back. It stays open, with the plane, and is not handed again by itself."""
    c = _custodian(t)
    if c:
        C.ended(w, c, "set_aside")
    t["aside"] = True
    w.entry(PLANE, ("aside", t["id"]))
    w.serve(t["sender"], "aside", t["id"])
    w.serve("owner", "aside", t["id"])


def pull(w, principal, seat, turn, fetch=None, as_seat=None):
    """A runtime fetches what it will show, as a turn opens, and names the turn and the tasks it fetches; a pull that
    names none is refused (§4.6). A pull is made as the agent's seat it names, as every act is (§2): its turn is that
    seat's registration's, and each task it fetches must be held at `seat` as a seat that registration covers, or the
    pull is refused whole. Nothing is derived from the tasks named. A pull is a signal: it takes no revision, lands no
    take, and reports no cursor. The first under a custody is its milestone `shown` (§4.5). The plane keeps, beside the
    ledger, one showing for each turn of each task it fetches (§1.3), in the order of the seat's head (§4.6), whatever
    the order named; and, where another custody holds a task the turn fetched before, that pull too."""
    w = w.clone()
    as_seat = seat if as_seat is None else as_seat
    if not fetch:
        w.refuse("fetch_unnamed")                      # a pull that names no task, an empty list included
    from . import wakes as W
    from .tasks import _binding, custody_seat
    from .holds import _covers_seat
    reg = _binding(w, principal, as_seat)
    if reg is None or reg["holder"] != principal:
        w.refuse("not_holder", seat=as_seat)           # the seat it is made as is a registration of its own
    key = ((reg["id"], reg["gen"]), turn)            # a turn's name is its registration's, at its incarnation (§4.6)
    turns = w.__dict__.setdefault("turns", {})
    if key in turns and turns[key]["open"] and w.now >= turns[key]["opened"] + w.counts.get("turn_line", TURN_LINE):
        turns[key] = dict(open=False, end=None, opened=turns[key]["opened"])   # not attended in time: ends unfinished
    if key in turns and not turns[key]["open"]:
        w.refuse("turn_ended", turn=turn)               # a turn that has ended fetches nothing more

    def held(x):                                       # per fact: held by the puller at the seat, as a seat reg covers
        t = w.tasks.get(x)
        c = _custodian(t) if t is not None else None
        return (c is not None and c["principal"] == principal and t["to"] == seat
                and _covers_seat(w, reg, custody_seat(w, t, c)))
    if not all(held(x) for x in fetch):
        w.refuse("not_held", fetch=list(fetch))        # §4.6: refused whole, so no turn fetches nothing
    turns.setdefault(key, dict(open=True, end=None, opened=w.now))
    at = w.rev                                         # a signal: it takes no revision, and its place is the revision it saw
    shown = w.__dict__.setdefault("pulls", {}).setdefault(turn, [])
    head = [ref for kind, ref in w.heads.get(seat, [])]
    place = {ref: i for i, ref in reversed(list(enumerate(head)))}
    for tid in sorted(set(fetch), key=lambda x: (place.get(x, len(head)), x)):   # §4.6: the head's order
        t = w.tasks[tid]
        c = _custodian(t)
        if not t["open"] or t.get("aside"):
            continue
        records = t.setdefault("shown_turns", [])
        record = dict(turn=turn, rev=at, time=w.now, reg=(reg["id"], reg["gen"]))
        if any((r.get("reg"), r.get("turn")) == key for r in _since_offered(t)):
            last = max(r["rev"] for r in records if (r.get("reg"), r.get("turn")) == key)
            if c["shown_at"] is None or W.asked_since(w, tid, last):   # the same turn fetched it again: counted once, and
                records.append(record)                 # kept where another custody holds it by then, or a wake was asked since
            C.fetched(w, c)
            shown.append(tid)
            continue
        if counts(w, tid)["showings"] >= w.counts.get("showings", SHOWINGS):       # read at each pull, before this turn's showing
            _set_aside(w, t)
            continue
        records.append(record)
        if tid not in turns[key].setdefault("fetched", []):   # each task once, though a redrive offered it again
            turns[key]["fetched"].append(tid)          # §10: what a send made in this turn takes as its parent
        C.fetched(w, c)
        shown.append(tid)
    return w


def shown_in(w, turn):
    return w.__dict__.get("pulls", {}).get(turn, [])


def release(w, principal, tid):
    """The runtime gives the task back, as no fault of the task. It counts once towards the line of 12."""
    from . import tasks as T
    w = T.release_task(w, principal, tid)            # it counts the release (§4.5)
    t = w.tasks[tid]
    if t["releases"] >= w.counts.get("releases", RELEASES):
        _set_aside(w, t)
    return w


def redrive(w, by, tid, reset=True):
    """`assign` of a task that was set aside, by a party with the power: the owner, in the model.
    With `reset`, as §4.5 says, a redrive starts both of the task's counts again; without it, which is not the
    text's, the counts are kept."""
    w = w.clone()
    t = w.tasks[tid]
    if by not in (w.roles[t["to"][0]]["declared_by"], "owner"):   # §12
        w.refuse("no_power")
    if not t["open"] or not t.get("aside"):
        w.refuse("not_set_aside")
    t["aside"] = False
    t["redrives"] = t.get("redrives", 0) + 1            # the record keeps how often, so a rule may line it
    w.entry(by, ("assign", tid, "redrive"))
    if reset:
        t["offered"], t["releases"] = w.rev, 0        # what was shown before is kept, and counts no more
    return w
