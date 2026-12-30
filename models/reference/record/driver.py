# SPDX-License-Identifier: Apache-2.0
"""Drives this model through the conformance kit's three calls, the one part of the recorder that knows the model.

`docs/kit.md` gives the calls a driver of the kit answers:

    new(settings) -> state          a fresh space under these settings
    step(state, step) -> (state, observation)
    read(state, query) -> answer    one read, as the page gives its query and answer
    (ids in steps, observations and answers are the implementation's own values)

This one maps each step of the format onto the model's surface (`kernel/surface.py`), and each entry and read of the
model onto the format's words. `things` and `fingerprint` serve the recorder and are no part of the three calls.
"""
import ast
import os
import sys

MODEL = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
if MODEL not in sys.path:
    sys.path.insert(0, MODEL)

from kernel import surface as S  # noqa: E402  (every step goes through the surface: `_act`, `_do`)
S_SURFACE = S
# The internals below are reached only for what the surface lacks (SURFACE_LACKS: the settings of a fresh space), for
# the parts a digest is taken over (`DIGESTS`), and by the recorder's fingerprint; every step and read is the surface's.
from kernel import door as D, guards as G, holds as H, judged as J, meters as M, names as N  # noqa: E402
from kernel import rules as R, tasks as T, wakes as W  # noqa: E402
from kernel.world import OWNER, PLANE, Refused, World  # noqa: E402

# ---- settings: the format's names, the model's keys, and what the model does with nothing set ----
# The settings a vector may state: the lines of §6.7 by the names §6.7 gives them, the attribute the charter names
# (§6.7, §10) and the line on spend on wakes (§6.7), and no other name.
SPEC_DEFAULTS = {"rate": [30, 3600], "burst": [10, 60], "limit for a pair": [20, 86400], "hops": 4, "unattended": 20,
                 "gated": 100, "share": 0.5, "selections": 10000, "showings": 3, "releases": 12, "turns": 3600,
                 "taken, not fetched": 86400, "wakes": 12, "fold": 900, "wakes share": 0.5, "repeats": 86400,
                 "task deadline": 1209600, "attribute": None, "spend on wakes": None}
MODEL_KEY = {"rate": "rate", "burst": "burst", "limit for a pair": "pair", "hops": "hops", "unattended": "unattended_cap",
             "gated": "gated_cap", "share": "share", "selections": "selection_cap", "showings": "showings",
             "releases": "releases", "turns": "turn_line", "taken, not fetched": "unfetched_line", "wakes": "wakes",
             "fold": "fold", "wakes share": "wake_share", "repeats": "repeats", "task deadline": "task_deadline",
             "attribute": "count_by"}
SPEC_NAME = {v: k for k, v in MODEL_KEY.items()}
# No line on the rate, the burst, the limit for a pair, hops, the caps of unattended and of gated tasks, and a
# principal's share of one. Every other setting keeps the value it has when nothing sets it: the limit on a selection's
# size, the repeats guard, the guards on wakes and the rest of `MODEL_ABSENT` below.
NO_LINES = {"rate": None, "burst": None, "limit for a pair": None, "hops": None, "unattended": None, "gated": None,
            "share": None}
# what the model does when a key is absent: None is "no line"
MODEL_ABSENT = {**NO_LINES, "selections": 10000, "showings": 3, "releases": 12, "turns": 3600,
                "taken, not fetched": 86400, "wakes": 12, "fold": 900, "wakes share": 0.5, "repeats": 86400,
                "task deadline": 1209600, "attribute": None, "spend on wakes": None}
TUPLES = ("rate", "burst", "limit for a pair")


def model_settings(w):
    """The settings in force in a model world, by the format's names."""
    out = {}
    for name in SPEC_DEFAULTS:
        if name == "spend on wakes":
            spend = getattr(w, "wakes", {}).get("spend")
            out[name] = None if not spend else {"per_send": dict(spend["per_send"]), "per_day": dict(spend["per_day"])}
            continue
        v = w.counts.get(MODEL_KEY[name], MODEL_ABSENT[name])
        out[name] = list(v) if isinstance(v, tuple) else v
    return out


def _apply_settings(w, settings):
    for name, v in settings.items():
        if name == "spend on wakes":
            if v is None:
                if hasattr(w, "wakes"):
                    w.wakes.pop("spend", None)
            else:
                W._wk(w)
                W.spend_line(w, per_send=dict(v.get("per_send") or {}), per_day=dict(v.get("per_day") or {}))
            continue
        key = MODEL_KEY[name]
        if v is None or v == MODEL_ABSENT[name]:
            w.counts.pop(key, None)
        else:
            w.counts[key] = tuple(v) if name in TUPLES else v


def new(settings):
    """A fresh space. `settings` are the vector's, read over the specification's defaults."""
    w = S.space()
    full = dict(SPEC_DEFAULTS)
    full.update(settings or {})
    _apply_settings(w, full)
    return w


# ---- values: seats, ids and digests ----
def seat_s(x):
    if isinstance(x, tuple) and len(x) == 2 and x[0] == "set" and isinstance(x[1], str):
        return {"set": x[1]}                            # a set's own head: the set's id, named like any id
    if isinstance(x, tuple) and len(x) == 2 and isinstance(x[0], str):
        if isinstance(x[1], tuple):
            return {"role": x[0], "interval": list(x[1])}
        return "%s/%s" % x
    return x


def seat_t(s):
    if isinstance(s, dict) and "interval" in s:
        return (s["role"], tuple(s["interval"]))
    if isinstance(s, str) and "/" in s:
        role, point = s.split("/", 1)
        return (role, point)
    return s


def region_t(r):
    return tuple(r["interval"]) if isinstance(r, dict) and "interval" in r else r


def _is_seat(w, x):
    return (isinstance(x, tuple) and len(x) == 2 and isinstance(x[0], str) and (x[0] in w.roles or x[0] == "set")
            and isinstance(x[1], (str, tuple)))


def _digests():
    """What the model takes a digest of an act over, read from its own source (`kernel/tasks.py`): each `_digest(...)`
    that it keeps as an act's `digest` (what a witness judges, §6.4, and a judged record is over). By the number of
    its parts: a send's, over `to`, `content`, `copies`, `about`; a selection's, over its seats, written `to`, and
    `content`. The digest of a whole act that an id is kept with (§8.1 step 2) is another, never written in a vector."""
    import inspect
    tree = ast.parse(inspect.getsource(T))
    out = {}
    for node in ast.walk(tree):
        call = None
        if isinstance(node, ast.Assign) and [getattr(t, "id", None) for t in node.targets] == ["digest"]:
            call = node.value
        elif isinstance(node, ast.keyword) and node.arg == "digest":
            call = node.value
        if isinstance(call, ast.Call) and getattr(call.func, "id", None) == "_digest":
            names = tuple("to" if a.id == "seats" else a.id for a in call.args)
            out[len(names)] = names
    return out


DIGESTS = _digests()                                    # {4: ("to", "content", "copies", "about"), 2: ("to", "content")}


def digest_of(x):
    """The model writes an act's digest as the text of a tuple of its parts; the format names the act it is the
    digest of, by the parts the model takes it over (`DIGESTS`)."""
    if isinstance(x, str) and x.startswith("(") and x.endswith(")"):
        try:
            v = ast.literal_eval(x)
        except (ValueError, SyntaxError):
            return None
        if isinstance(v, tuple) and len(v) in DIGESTS:
            out = {}
            for name, part in zip(DIGESTS[len(v)], v):
                if name == "to":
                    part = ([seat_s(s) for s in part] if isinstance(part, (tuple, list)) and part and isinstance(part[0], tuple)
                            else seat_s(part))
                out[name] = part
            return {"digest_of": out}
    return None


def digest_t(d):
    a = d["digest_of"]
    names = next(n for n in DIGESTS.values() if set(n) == set(a))
    parts = []
    for name in names:
        v = a[name]
        if name == "to":
            v = (list if len(names) == 2 else tuple)(seat_t(s) for s in v) if isinstance(v, list) else seat_t(v)
        parts.append(v)
    return T._digest(*parts)


def ids(w):
    """Every id the model has made, by kind."""
    out = {}
    for k in w.tasks:
        out[k] = "task"
    for k in w.sets:
        out[k] = "set"
    for k in w.gated:
        out[k] = "gated"
    for k in w.bindings:
        out[k] = "hold"
    for k in getattr(w, "powers", {}):
        out[k] = "grant"
    for k, m in w.messages.items():
        out[k] = "post" if isinstance(m, dict) and m.get("kind") == "post" else "message"
    for f in w.evidence:
        out[f["id"]] = f["kind"]
    for (_, digest) in getattr(w, "plans", {}):
        out[digest] = "plan"
    for seat in filter(_has_news, w.heads):             # §4.6: the mark of each item a seat's news may hold
        out.update((R.mark(w, seat, n), "mark") for n, _, _ in R.news(w, seat))
    return out


def _has_news(seat):
    """Does the head's key name an agent's or a party's seat? A set and a scope's owner attend none, and read no news."""
    return isinstance(seat, tuple) and seat[0] != "set"


def tr(w, x, known=None):
    """A model value as the format writes it; ids stay the model's own (the recorder names them)."""
    known = known if known is not None else ids(w)
    if isinstance(x, tuple) and _is_seat(w, x):
        return seat_s(x)
    if isinstance(x, (list, tuple)):
        return [tr(w, y, known) for y in x]
    if isinstance(x, (set, frozenset)):
        return sorted((tr(w, y, known) for y in x), key=repr)
    if isinstance(x, dict):
        return {str(k): tr(w, v, known) for k, v in x.items()}
    if isinstance(x, str):
        d = digest_of(x)
        if d is not None:
            return d
    return x


# ---- entries ----
def _entry(w, e, known):
    """An entry as the model writes it (§1.1's record). Nothing is renamed; only values are written as the format
    writes values: a seat as text, an id as the model's id (named by the recorder), a digest as the act it digests."""
    out = {}
    for k, v in e.items():
        if k == "author" and isinstance(v, dict):
            out[k] = {ak: tr(w, av, known) for ak, av in v.items()}
        elif k == "effects":
            out[k] = [{"kind": f["kind"], "id": f["id"]} for f in v]
        else:
            out[k] = tr(w, v, known)
    return out


# ---- the step: every input through the model's surface ----
# Inputs of the format that the surface has no function for, each reached through the internal named here: holes in
# the surface.
SURFACE_LACKS = {
    "settings": "the world's counts: a test that sets a line directly, with no entry (the surface's `rule` of a "
                "`limit` sets it with one)",
}


class NotOnSurface(Exception):
    """A step that the model's surface has no function for, and that no internal named here takes."""


def _line(x):
    if x is None:
        return None
    if isinstance(x, dict) and "k_of_n" in x:
        return {"n": x["k_of_n"]}
    return {"n": x}


def _gate(x):
    if x is None or x == "approval":
        return x
    if "approval" in x:
        return ("approval", set(x["approval"])) + ((x["mode"],) if "mode" in x else ())
    if "after" in x:
        return ("set", x["after"])
    raise ValueError(x)


def _decl(d):
    out = dict(d)
    if "places" in out:
        p = out["places"]
        out["places"] = None if p == "any" else tuple(p) if isinstance(p, list) else p
    if "capacity" in out and isinstance(out["capacity"], list):
        out["capacity"] = tuple(out["capacity"])
    if isinstance(out.get("eligible"), list):
        out["eligible"] = set(out["eligible"])
    return out


def _seats(xs):
    return [seat_t(s) for s in xs]


def _over(x):
    return digest_t(x) if isinstance(x, dict) and "digest_of" in x else x


RULE_WHAT = {"role": "role", "role amendment": "role", "meter": "meter", "recorders": "recorders", "attribute": "count_by",
             "judged kind": "judged kind", "judged clause": "judged clause", "enforce": "enforce", "kind": "kind",
             "reader": "reader", "required field": "required", "clause": "clause", "epoch": "apply"}


def _rule(w, by, f, at=None):
    """`rule`, through the surface's one `rule(by, what, name, **declaration)`."""
    what = f.pop("declares")
    idk = {"id": f.pop("id")} if "id" in f else {}
    if at is not None:
        idk["as_seat"] = at
    if what in ("role", "role amendment"):
        return S.rule(w, by, "role", f["name"], **_decl(f.get("declaration", {})), **idk), None
    if what == "meter":
        return S.rule(w, by, "meter", f["name"], unit=f["unit"], recorders=f["recorders"], **idk), None
    if what == "recorders":
        return S.rule(w, by, "recorders", f["meter"], recorders=f["recorders"], **idk), None
    if what == "attribute":
        return S.rule(w, by, "count_by", f["attribute"], **idk), None
    if what == "judged kind":
        return S.rule(w, by, "judged kind", f["name"], statement=f["statement"], planted=[tuple(p) for p in f["planted"]],
                      **{k: f[k] for k in ("role", "vacant") if k in f}, **idk), None
    if what == "judged clause":
        return S.rule(w, by, "judged clause", f["name"], kind=f["kind"], reads_for=f["reads_for"], accepts=f["accepts"],
                      **{k: f[k] for k in ("floor", "wait", "on_silence", "aim") if k in f}, **idk), None
    if what == "enforce":
        return S.rule(w, by, "enforce", f["name"], **idk), None
    if what == "kind":
        return S.rule(w, by, "kind", f["name"], fields=f["fields"], **{k: f[k] for k in ("required", "synopsis") if k in f},
                      **idk), None
    if what == "reader":
        return S.rule(w, by, "reader", f["kind"], reader=f["reader"], field=f["field"],
                      **{k: f[k] for k in ("effect", "binds") if k in f}, **idk), None
    if what == "required field":
        return S.rule(w, by, "required", f["kind"], field=f["field"], **idk), None
    if what == "clause":
        return S.rule(w, by, "clause", f["name"], effect=f["effect"], **{k: f[k] for k in ("confidential",) if k in f},
                      **idk), None
    if what == "epoch":
        return S.rule(w, by, "apply", None, digest=f["digest"], **{k: f[k] for k in ("commit",) if k in f}, **idk), None
    if what == "limit":
        lines = {k: tuple(v) if isinstance(v, list) else v for k, v in f.get("lines", {}).items()}
        return S.rule(w, by, "limit", None, **lines, **idk), None
    raise ValueError(what)


SEND_KEYS = ("copies", "deadline", "default", "rest", "reply_by", "asserted", "parent", "turn", "expires", "about",
             "kind", "fields", "synopsis")


class _WithId:
    """The surface, with an act's id passed to whichever act it calls (§9 clause 3: every write carries an id)."""
    def __init__(self, ident):
        self.ident = ident

    def __getattr__(self, name):
        fn = getattr(S_SURFACE, name)
        return lambda *x, **kw: fn(*x, id=self.ident, **kw)


def _act(w, s):
    a, by, at = s["act"], s.get("by"), seat_t(s.get("as"))
    f = {k: v for k, v in s.items() if k not in ("do", "act", "by", "as")}
    if "id" in f and a not in ("send", "rule"):
        global S
        S = _WithId(f.pop("id"))
        try:
            return _act_body(w, a, by, at, f)
        finally:
            S = S_SURFACE
    return _act_body(w, a, by, at, f)


def _act_body(w, a, by, at, f):
    if a == "rule":
        return _rule(w, by, f, at)
    if a == "take":
        if "task" in f:
            return S.take(w, by, f["task"], as_seat=at, task=True)
        if "amend" in f:
            return S.take(w, by, f["amend"], amend=True, as_seat=at)
        role, region = seat_t(f["seat"]) if isinstance(f["seat"], str) else (f["seat"]["role"], tuple(f["seat"]["interval"]))
        kw = {k2: f[k1] for k1, k2 in (("units", "units"), ("incarnation", "presenting")) if k1 in f}
        return S.take(w, by, role, region, as_seat=at, **kw)
    if a == "transfer":
        return S.transfer(w, by, f["task"], f["taker"], as_seat=at)
    if a == "send":
        kw = {k: f[k] for k in SEND_KEYS if k in f}
        if "line" in f:
            kw["line"] = _line(f["line"])
        if "gate" in f:
            kw["gate"] = _gate(f["gate"])
        to = _seats(f["to"]) if isinstance(f["to"], list) else seat_t(f["to"])
        grant = f.get("grant")
        if "id" in f:
            kw["id"] = f["id"]
        for k, v in (("wake", bool(f.get("wake"))), ("budget", f.get("budget")), ("plan", bool(f.get("plan"))),
                     ("grant", grant), ("capacity", f.get("capacity"))):
            if v:                                       # only what the step states: an id's digest is of the call
                kw[k] = v
        return S.send(w, by, at, to, f["content"], **kw)
    if a == "apply":
        return S.apply(w, by, at, f["plan"])
    if a == "ask":
        if "add" in f:
            return S.ask(w, by, at, add_to=f["set"], members=_seats(f["add"]) if f["add"] and "/" in str(f["add"][0]) else f["add"])
        kw = {k: f[k] for k in ("deadline", "default", "asserted", "turn", "budget") if k in f}
        if "escalation" in f:
            kw["escalation"] = [seat_t(x) for x in f["escalation"]]
        return S.ask(w, by, at, seat_t(f["to"]), f["content"], expected=[seat_t(x) for x in f["expected"]],
                     line=_line(f["line"]), **kw)
    if a == "post":
        return S.post(w, by, at, [seat_t(x) for x in f["audience"]], f["content"],
                      **({"asserted": f["asserted"]} if "asserted" in f else {}))
    if a == "answer":
        return S.answer(w, by, f["to"], as_seat=at, **({"kind": f["kind"]} if "kind" in f else {}))
    if a == "report":
        return S.report(w, by, f["task"], completion=f.get("kind") == "completion", as_seat=at)
    if a == "attend":
        if "turn" not in f:
            raise NotOnSurface("`attend` naming a task, not a turn")
        return S.attend(w, by, at, f["turn"])
    if a == "release":
        return S.release(w, by, f.get("task", f.get("hold")), as_seat=at)
    if a == "refuse":
        return S.refuse(w, by, f["task"], **({"reason": f["reason"]} if "reason" in f else {}), as_seat=at)
    if a == "cancel":
        return S.cancel(w, by, f.get("task", f.get("set")), as_seat=at)
    if a == "amend":
        return S.amend(w, by, f["task"], f["deadline"], as_seat=at)
    if a == "assign":
        if "task" in f:
            return S.assign(w, by, f["task"], as_seat=at)
        role, region = seat_t(f["seat"])
        return S.assign(w, by, role, region, f["to"], as_seat=at)
    if a == "revoke":
        target = f.get("hold", f.get("grant", f.get("principal")))
        return S.revoke(w, by, target, ground=f.get("ground"), since=f.get("since", 0), as_seat=at)
    if a == "grant":
        return S.grant(w, by, f["to"], f["acts"], as_seat=at, **({"capacity": f["capacity"]} if "capacity" in f else {}))
    if a == "witness":
        if "gated" in f:
            return S.witness(w, by, at, ref=f["gated"])
        if "cost" in f:
            c = f["cost"]
            return S.witness(w, by, at, ref=c["task"], meter=c["meter"], amount=c["amount"])
        if "settles" in f:
            return S.witness(w, by, at, kind=f["judged"], digest=_over(f["over"]), settles=f["settles"], reason=f["reason"])
        if "belief" in f:
            return S.witness(w, by, at, kind=f["judged"], digest=_over(f["over"]), belief=f["belief"], by=f["answerer"])
        return S.witness(w, by, at, ref=f["task"], **({"capacity": f["capacity"]} if "capacity" in f else {}))
    raise ValueError("no such act: %s" % a)


def _done(out):
    """The surface answers a world, or a world and a result."""
    return out if isinstance(out, tuple) else (out, None)


def _do(w, s):
    k = s["do"]
    if k == "act":
        return _done(_act(w, s))
    if k == "signal":
        sig = s["signal"]
        if sig == "heartbeat":
            return _done(S.heartbeat(w, s["by"], s["hold"]))
        if sig == "pull":
            return _done(S.pull(w, s["by"], seat_t(s.get("seat", s["as"])), s["turn"], fetch=list(s["fetch"]),
                                as_seat=seat_t(s["as"])))
        if sig == "cursor":
            return _done(S.cursor(w, s["by"], tid=s["shown"]))
        if sig == "news":
            return _done(S.news(w, s["by"], seat_t(s["as"]), s["mark"]))
        raise ValueError(sig)
    if k == "time":
        return _done(S.tick(w, s["advance"]))
    if k == "courier":
        return _done(S.courier(w))
    if k == "reply":
        if "wake" in s:
            return _done(S.wake_reply(w, s["door"], s["wake"], s["answer"]))
        return _done(S.reply(w, s["door"], s["task"], s["answer"]))
    if k == "outage":
        return _done(S.outage(w, s["length"]))
    if k == "backup":
        return _done(S.backup(w))
    if k == "restore":
        return _done(S.restore(w))
    # what the surface lacks (SURFACE_LACKS)
    if k == "unsent":
        return _done(S.unsent(w, s["door"]))
    if k == "door":
        kw = {x: s[x] for x in ("push", "wait", "at_once") if x in s}
        return _done(S.door(w, s["by"], s["registration"], **kw))
    if k == "card":
        kw = {x: s[x] for x in ("wakeable", "arrivals_wake", "wake_cost", "repeat_safe", "wait") if x in s}
        return _done(S.card(w, s["by"], s["registration"], **kw))
    if k == "resource":
        return _done(S.show_token(w, s["by"], s["hold"], s["resource"]))
    if k == "read":                                     # a read as a step: only a refused one is a vector's step
        S.read(w, _query(s["read"]))
        return w, None
    if k == "settings":
        w = w.clone()
        _apply_settings(w, s["set"])
        return w, None
    raise ValueError("no such step: %s" % k)


def receipt(w, result, sent=True):
    """What an act answers its author: what it opened or holds, and, of a send, its wake's decision (§8.4, rule 7): an
    act that is not one, as a take of the task a send opened, answers none."""
    if result is None:
        return None
    if isinstance(result, bool):
        return {"accepted": result}
    if isinstance(result, dict) and "plan" in result:
        return {"plan": result["plan"], "count": result["count"], "epoch": result["epoch"], "selection": result["selection"]}
    result = S.root(w, result)                          # several copies by their message, their root (§4.7)
    out = {"ref": tr(w, result)}
    rr = _receipt_read(w, result)
    if rr:                                              # §8.1 step 2: the outcome recorded with the act, and its wake
        for k in ("outcome", "wake") if sent else ("outcome",):
            if rr.get(k) is not None:
                out[k] = dict(rr[k]) if isinstance(rr[k], dict) else rr[k]
    return out


def _receipt_read(w, result):
    """The surface's read of an act's receipt: the outcome recorded with the act (a retry answers the first's), and
    its wake's decision."""
    if not isinstance(result, str):
        return None
    try:
        return S.read(w, {"receipt": result})
    except Exception:
        return None


def _last(w):
    """The place of a state's last entry in the order: (generation, revision)."""
    return max(((e["generation"], e["revision"]) for e in w.entries), default=(0, 0))


def step(w, s):
    """Apply one step. Returns the new state and the observation: outcome, refusal, receipt, entries. A refused act
    leaves the state the refusal carries, which holds the ends recorded on its way (§1.1), or the state it was given."""
    before = _last(w)                                   # a step's entries are those after this place, by revision
    try:
        w2, result = _do(w, s)
    except Refused as r:
        ref = {"code": r.code}
        if getattr(r, "rule", None) is not None:
            ref["rule"] = r.rule
        d = r.details
        if "candidates" in d:
            ref["nearest"] = list(d["candidates"])
        if "recorded" in d:
            ref["recorded"] = tr(w, d["recorded"])
        if "left" in d:
            ref["left"] = d["left"]
        if "holders" in d:
            ref["holders"] = list(d["holders"])
        if r.code == "plan_ended" and "state" in d:     # §5: how the plan stopped waiting
            ref["state"] = d["state"]
        after = getattr(r, "world", None) or w
        known = ids(after)
        new = [e for e in after.entries if (e["generation"], e["revision"]) > before]
        return after, {"outcome": "refused", "refusal": ref, "entries": [_entry(after, e, known) for e in new]}
    known = ids(w2)
    new = [e for e in w2.entries if (e["generation"], e["revision"]) > before]
    entries = [_entry(w2, e, known) for e in new]
    if s["do"] == "act":
        rr = _receipt_read(w2, result)
        if new:                                         # the act's own outcome, as its entries record it
            outcome = "gated" if any(e["outcome"] == "gated" for e in new) else "admitted"
        elif rr and rr.get("outcome") in ("gated", "admitted"):
            outcome = rr["outcome"]                     # a retry makes no entry: it answers the first's (§8.1 step 2)
        else:
            outcome = "admitted"
    else:
        outcome = "ok"
    obs = {"outcome": outcome, "entries": entries}
    rc = receipt(w2, result, sent=s.get("act") == "send")
    if rc is not None:
        obs["receipt"] = rc
    return w2, obs


# ---- reads ----
def _query(q):
    """A read's query as the surface takes it: seats as the model's pairs, a set's head as the model keys it."""
    out = dict(q)
    for k in ("seat", "news", "wakes"):
        if k in out:
            out[k] = seat_t(out[k])
    if "head" in out:
        h = out["head"]
        out["head"] = ("set", h["set"]) if isinstance(h, dict) and "set" in h else seat_t(h)
    return out


def read(w, q):
    """One read, through the surface's `read` alone (§13). Only values are written as the format writes them: a seat as
    text, an id as the model's id (named by the recorder). Two answers are given in the reader's form that §13's table
    states where the model returns another value: a hold's `token`, `{generation, revision}` or
    `{generation, orders: false}` for the model's pair; a measure, a list of `[value, count]` for the model's map, in
    its order."""
    mq = _query(q)
    try:
        a = S.read(w, mq)
    except Refused as r:                                 # a measure that does not say how it treats absence
        return {"refused": r.code}
    if a is None:
        return None
    if "measure" in q:
        return [[tr(w, k), n] for k, n in a.items()]
    if "head" in q:                                     # §4.6, §13: each item `{word, fact}`
        return [{"word": i["word"], "fact": tr(w, i["fact"])} for i in a]
    if "hold" in q and "token" in a:
        a = dict(a)
        a["token"] = {p: ({"generation": g, "orders": False} if since is None else {"generation": g, "revision": since})
                      for p, (g, since) in a["token"].items()}
    if "set" in q:
        a = dict(a)
        a["counted"] = [tr(w, x) if not isinstance(x, list) else [seat_s(x[0]), x[1]] for x in a["counted"]]
    return tr(w, a)


# ---- for the recorder: what can be read, and a state's fingerprint ----
def things(w):
    """Every read the model's state allows now, as queries."""
    qs = []
    for seat in sorted(w.heads, key=repr):
        qs.append({"head": {"set": seat[1]} if seat[0] == "set" and seat[1] in w.sets else seat_s(seat)})
        if _has_news(seat):
            qs.append({"news": seat_s(seat)})
    for k in w.sets:
        qs.append({"set": k})
    for (reg, turn) in sorted(w.__dict__.get("turns", {}), key=repr):
        qs.append({"turn": turn, "registration": reg[0], "incarnation": reg[1]})
    for k in w.tasks:
        qs.append({"task": k})
    for k in w.bindings:
        qs.append({"hold": k})
    for k in w.gated:
        qs.append({"gated": k})
    if hasattr(w, "meters"):
        for k, b in w.meters["budgets"].items():
            for m in sorted(b["amounts"]):
                qs.append({"budget": k, "meter": m})
    for k in getattr(w, "doors", {}):
        qs.append({"door": k})
    seats = set()
    for t in w.tasks.values():
        seats.add(t["to"])
    for b in w.bindings.values():
        if isinstance(b["region"], str):
            seats.add((b["role"], b["region"]))
    for s in sorted(seats, key=repr):
        qs.append({"seat": seat_s(s)})
    if hasattr(w, "wakes"):
        for s in sorted({to for to, _ in w.wakes.get("owed", [])} | {to for to, _, _ in w.wakes.get("granted", [])}, key=repr):
            qs.append({"wakes": seat_s(s)})
    for k in getattr(w, "powers", {}):
        qs.append({"grant": k})
    for kind, d in sorted(getattr(w, "names", {}).get("kinds", {}).items()):   # a measure by each declared field
        for field in sorted(d.get("fields", ())):
            for absent in ("skip", "own group"):
                qs.append({"measure": kind, "by": field, "absent": absent})
    for f in w.evidence:
        if f.get("kind") == "record":
            qs.append({"record": f["id"]})
    for k in w.messages:
        qs.append({"message": k})
    return qs


LAZY = {"meters": lambda: dict(declared={k: dict(unit=k, recorders=set()) for k in M.BUILT_IN}, budgets={}, costs=[],
                               overruns=set()),
        "wakes": lambda: dict(owed=[], granted=[], estimates=[]), "receipts": dict, "doors": dict,
        "judged": lambda: dict(kinds={}, clauses={}, records={}, waits={}, breaches=[], overrides=0, voided=set()),
        "names": lambda: dict(epoch=1, kinds={}, readers=[], clauses={}), "powers": dict, "turns": dict,
        "pulls": dict, "sent": list, "plans": dict, "offers": set}
COUNTS_DEFAULT = {"selection_cap": 10000, "repeats": 86400, "turn_line": 3600, "unfetched_line": 86400,
                  "task_deadline": 1209600, "wait_ceiling": 300, "showings": 3, "releases": 12, "wakes": 12, "fold": 900,
                  "wake_share": 0.5}


def _canon(x):
    if isinstance(x, dict):
        return "{" + ",".join("%s:%s" % (_canon(k), _canon(v)) for k, v in sorted(x.items(), key=lambda kv: repr(kv[0]))) + "}"
    if isinstance(x, (set, frozenset)):
        return "set(" + ",".join(sorted(_canon(v) for v in x)) + ")"
    if isinstance(x, (list, tuple)):
        return ("[" if isinstance(x, list) else "(") + ",".join(_canon(v) for v in x) + ("]" if isinstance(x, list) else ")")
    return repr(x)


def _normal(state):
    """A state's attributes, with what a lazy start or a default setting leaves aside."""
    d = {}
    for k, v in state.items():
        if k in ("refusals", "log", "_author", "_seat", "_capacity", "_agent_seat", "after_due"):
            continue
        if k == "entries":
            v = [dict(e, author="plane" if e.get("author") == "plane" else "party") for e in v]
        if k == "wakes" and isinstance(v, dict):
            v = {wk: wv for wk, wv in v.items() if not (wk in ("inflight", "calls") and not wv)}
        if k in LAZY and _canon(v) == _canon(LAZY[k]()):
            continue
        if k == "outside" and "backup" in v:
            v = dict(v, backup=_normal(v["backup"]))
        if k == "counts":
            v = {ck: cv for ck, cv in v.items() if not (ck in OWNER and cv == OWNER[ck])
                 and not (ck in COUNTS_DEFAULT and cv == COUNTS_DEFAULT[ck])
                 and not (cv is None and ck in SPEC_NAME and MODEL_ABSENT[SPEC_NAME[ck]] is None)}
        d[k] = v
    return d


def fingerprint(w, parts=False):
    """The model's whole state, written canonically (`_normal`)."""
    d = _normal(w.__dict__)
    if parts:
        return {k: _canon(v) for k, v in d.items()}
    return _canon(d)
