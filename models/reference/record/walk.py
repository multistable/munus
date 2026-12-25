# SPDX-License-Identifier: Apache-2.0
"""Walks this model from a seed, one step at a time, for a replayer that may withdraw a step.

    uv run python record/walk.py      # from `models/reference`: JSON lines on standard input and output

The replayer writes `{"walk": {"seed": s, "steps": n}}`. This answers with a vector's head, in the conformance kit's
format (`docs/kit.md`), and then one step at a time: a line drawn from the model's state, taken through the driver
(`record/driver.py`), its ids named as the recorder names them (`record/record.py`, `record/places.py`), with every
read that is new or has changed since the step before, as a recorded vector states its reads. To each step the
replayer answers one line:

    {"kept": true}                      the step stands; the next is drawn from the state it leaves
    {"kept": true, "unread": [q, ...]}  it stands, and the reads named by these queries are never stated again
    {"withdrawn": true}                 the step is dropped, as if never drawn, and the walk draws again

In place of a step, it may give `{"known": clause}`: a step drawn on which an implementation that keeps to the text
answers otherwise than this model, by a ruling on the text, which is never walked; the replayer counts it and answers
`{"withdrawn": true}`. After `steps` steps, or once the draws run out, it answers `{"end": true}`, and waits for the
next walk. A model is a
pure state machine, so a step withdrawn leaves the state as it was; the seed alone fixes every draw, so the same seed
against the same replayer walks the same way.

The draws reach every input that the driver takes, and the settings start at the specification's defaults or at
the driver's `NO_LINES`, one seed in two. What a replayer has not built it withdraws, so the walk keeps to what it has
built, and goes further as it builds more.
"""
import copy
import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
MODEL = os.path.dirname(HERE)
sys.path[:] = [MODEL] + [p for p in sys.path if os.path.abspath(p or os.curdir) not in (HERE, MODEL)]

from record import driver as DM  # noqa: E402
from record import places as P  # noqa: E402
from record import record as RC  # noqa: E402
from kernel import holds as H  # noqa: E402

PRINCIPALS = ("p1", "p2", "p3", "p4")
CONTENTS = ("a", "b", "c")
ROLES = ("review", "desk", "lock")
DRAWS = 8                                               # draws a walk may make for each step it keeps


def agent(p):
    return "agent/k" + p[1:]


def live_holds(w):
    return [k for k, b in w.bindings.items() if b.get("live")]


def open_tasks(w):
    return [k for k, t in w.tasks.items() if t.get("ending") is None]


def declaration(rng):
    out = {"eligible": rng.choice(["any", "any", list(PRINCIPALS[:3])]),
           "places": rng.choice([1, 2, [0, 3], "any"])}
    for field, value in (("lease", 100), ("term", 300), ("delay", 50)):
        if rng.random() < 0.1:
            out[field] = value
    return out


def acts(rng, w, p):
    """Each act a principal may be drawn to make now, as a step's input, by its weight."""
    seat = agent(p)
    out = [(3, {"do": "act", "act": "take", "by": p, "seat": seat, "as": None}),
           (1, {"do": "act", "act": "take", "by": p, "seat": agent(rng.choice(PRINCIPALS)), "as": None}),
           (3, {"do": "act", "act": "take", "by": p, "as": seat,
                "seat": "%s/%s" % (rng.choice(ROLES), rng.choice(["space", "x"]))}),
           (4 if len(w.roles) < 3 else 1, {"do": "act", "act": "rule", "by": rng.choice(["owner", p]),
                                            "declares": "role",
                "name": rng.choice(ROLES), "declaration": declaration(rng), "as": None})]
    send = {"do": "act", "act": "send", "by": p, "as": seat, "content": rng.choice(CONTENTS),
            "to": rng.choice([agent(rng.choice(PRINCIPALS)), "%s/space" % rng.choice(ROLES)])}
    if rng.random() < 0.4:
        send["budget"] = {"money": rng.randrange(0, 12)}
    if rng.random() < 0.2:
        send["deadline"] = w.now + rng.randrange(10, 1000)
    holds = [k for k in live_holds(w) if w.bindings[k].get("holder") == ("agent", "k" + p[1:])]
    if holds and rng.random() < 0.25:
        send["capacity"] = rng.choice(holds)
    if rng.random() < 0.1:
        send["copies"], send["line"] = 2, rng.choice(["all", {"k_of_n": 1}])
    out.append((6, send))
    out.append((1, {"do": "act", "act": "ask", "by": p, "as": seat, "to": "review/space", "content": "?",
                    "expected": [agent(q) for q in PRINCIPALS[:3]], "line": "majority", "deadline": w.now + 100}))
    out.append((1, {"do": "act", "act": "post", "by": p, "as": seat, "audience": [agent(rng.choice(PRINCIPALS))],
                    "content": rng.choice(CONTENTS)}))
    tasks = open_tasks(w)
    if tasks:
        t = rng.choice(tasks)
        for weight, act, fields in ((2, "take", {"task": t}), (1, "answer", {"to": t}),
                                    (1, "report", {"task": t, "kind": "completion"}), (1, "release", {"task": t}),
                                    (1, "refuse", {"task": t}), (1, "cancel", {"task": t}),
                                    (1, "amend", {"task": t, "deadline": w.now + rng.randrange(10, 500)})):
            out.append((weight, dict({"do": "act", "act": act, "by": p, "as": seat}, **fields)))
        out.append((1, {"do": "signal", "signal": "pull", "by": p, "as": seat, "turn": "u%d" % rng.randrange(1, 3),
                        "fetch": [t]}))
        out.append((1, {"do": "signal", "signal": "cursor", "by": p, "shown": t}))
    for s in w.sets:
        out.append((1, {"do": "act", "act": "answer", "by": p, "as": seat, "to": s}))
    holds = live_holds(w)
    if holds:
        h = rng.choice(holds)
        out.append((1, {"do": "act", "act": "release", "by": p, "as": seat, "hold": h}))
        out.append((1, {"do": "act", "act": "revoke", "by": "owner", "as": None, "hold": h}))
        out.append((1, {"do": "signal", "signal": "heartbeat", "by": p, "hold": h}))
    return out


def draw(rng, w, n):
    """One step drawn from the model's state."""
    if n == 0:
        return {"do": "act", "act": "rule", "by": "owner", "declares": "role", "name": "agent",
                "declaration": {"scope": "key", "eligible": "any"}, "as": None}
    choices = [(2, {"do": "time", "advance": rng.choice([1, 10, 60, 600])}), (1, {"do": "courier"})]
    choices.append((1, {"do": "backup"}))
    if "backup" in w.outside: choices.append((1, {"do": "restore"}))
    choices += acts(rng, w, rng.choice(PRINCIPALS))
    weights, steps = zip(*choices)
    return copy.deepcopy(rng.choices(steps, weights)[0])


# Where an implementation that keeps to the text gives another answer than this model, by a ruling on the text: each
# such step is given to the replayer as known, with its clause, and never walked.
RELEASE = ("§8.1, step 4: a release, a refuse, a cancel, an amend, a report on work and a cost apply first what is "
           "due on the fact they name and on their author's own chain, which the model does not")
# The acts on a task the walk draws, by the field that names the task.
ON_A_TASK = {"take": "task", "answer": "to", "report": "task", "release": "task", "refuse": "task"}


def unapplied(w, raw):
    """The facts that an act names, its author's own chain among them, on which the model applies nothing that is due,
    where the text applies it first (§8.1, step 4, with §2): the hold or the task of a release; the task of a refuse, a
    cancel, an amend or a report on work; the task a cost is recorded on; and with each, the registration by which its
    author attends the seat it acts as and the bindings of the task's seat that its act on the task is made under. Empty
    for any other act, which the model brings up to date as the text does."""
    if raw.get("do") != "act":
        return set()
    act = raw.get("act")
    if act == "release":
        named = raw.get("hold", raw.get("task"))
    elif act in ("refuse", "cancel", "amend") or (act == "report" and raw.get("kind") != "completion"):
        named = raw.get("task")
    elif act == "witness" and isinstance(raw.get("cost"), dict):
        named = raw["cost"].get("task")
    else:
        return set()
    return {named} | attending(w, raw) | bound(w, raw)


def attending(w, raw):
    """The live registrations by which an act's author attends the seat it acts as, the first link of its chain (§2).
    Empty for an act that names no seat it acts as, which no act the walk draws on a task or a hold is: a guard."""
    acting = seat_of(raw.get("as"))
    if acting is None:
        return set()
    role, point = acting
    return {k for k, b in w.bindings.items() if b["live"] and b["holder"] == raw.get("by") and b["role"] == role
            and H.covers(w.roles[role]["match"], b["region"], point)}


def bound(w, raw):
    """The bindings of a task's seat that the seat an act of the task's holder is made as holds, where its author
    attends that seat: the link of its chain the act is made under, at a seat that parties hold (§2, §3.1, §4.4; §3.3,
    rule 5). Empty for any other act, a sender's among them, and where its author attends no such seat. It takes every
    binding of the seat that covers the task's seat, where the kernel acts under the one of exactly that seat if there
    is one: the two differ only for a role that declares a `match`, and the walk draws none."""
    t = w.tasks.get(raw.get(ON_A_TASK.get(raw.get("act"), ""))) if raw.get("do") == "act" else None
    if t is None or not attending(w, raw):
        return set()
    acting, (role, point) = seat_of(raw["as"]), t["to"]
    return {k for k, b in w.bindings.items() if b["holder"] == acting and b["role"] == role
            and H.covers(w.roles[role]["match"], b["region"], point)}


def seat_of(text):
    """The model's seat of a step's `<role>/<point>`, or none."""
    if not isinstance(text, str) or "/" not in text:
        return None
    role, point = text.split("/", 1)
    return role, point


def known(w, raw):
    """The clause by which an implementation that keeps to the text answers `raw` otherwise than this model, or none."""
    named = unapplied(w, raw)
    if named:
        try:
            _, swept = DM.step(w, {"do": "courier"})
        except Exception:                               # nothing the courier could do here
            return None
        if any(effect.get("id") in named for entry in swept["entries"] for effect in entry.get("effects", [])):
            return RELEASE
    return None


class Walk:
    """One walk: the model's state, the names given so far, and the reads stated."""

    def __init__(self, seed, steps):
        self.rng = random.Random(seed)
        self.steps, self.made, self.draws = steps, 0, 0
        self.settings = {} if self.rng.random() < 0.5 else dict(DM.NO_LINES)
        self.w = DM.new(self.settings)
        self.namer = RC.Namer()
        self.principals = set(PRINCIPALS) | {"owner"}
        self.last, self.stated, self.unread, self.raw = {}, {}, set(), {}
        self.head = {"vector": "walk-%d" % seed, "scenario": "a seeded walk of the reference model, seed %d" % seed,
                     "settings": self.settings}
        self.pending = None

    def candidate(self):
        """The next step, taken on a copy of the state and held until the replayer answers; none at the end. A step
        on which the model and the text are known to differ is given as `{"known": clause}` in its place."""
        while self.made < self.steps and self.draws < self.steps * DRAWS:
            raw = draw(self.rng, self.w, self.made)
            self.draws += 1
            clause = known(self.w, raw)
            if clause is not None:
                self.pending = None
                return {"known": clause}
            kept = (copy.deepcopy(self.namer.names), dict(self.namer.count), copy.deepcopy(self.last),
                    dict(self.stated), dict(self.raw))
            try:
                line, w2 = self.take(raw)
            except (RC.Unrecordable, DM.NotOnSurface, ValueError):  # an input the driver does not take, or one naming no id seen
                self.namer.names, self.namer.count, self.last, self.stated, self.raw = kept
                continue
            self.pending = (w2, kept)
            return line
        return None

    def take(self, raw):
        known_before = RC._known(self.w, self.principals)
        step = RC._sub_step(raw, known_before, self.namer)
        w2, obs = DM.step(self.w, raw)
        for en in obs["entries"]:                       # a reaction's id is derived by the plane, as the recorder has it
            if "id" in en:
                RC.REACTION_IDS[en["id"]] = "reaction"
        known = RC._known(w2, self.principals)
        known.update({k: v for k, v in known_before.items() if k not in known})
        expect = {"outcome": obs["outcome"]}
        for part in ("refusal", "receipt"):
            if part in obs:
                expect[part] = RC._sub(obs[part], known, self.namer, False, (part,))
        expect["entries"] = [RC._sub(en, known, self.namer, False, ("entry",)) for en in obs["entries"]]
        expect["reads"] = self.reads(w2, known)
        return dict(step=self.made + 1, **step, expect=expect), w2

    def reads(self, w2, known):
        """Every read the state allows or a step stated, whose answer is new or has changed, named."""
        queries = {json.dumps(q, sort_keys=True): q for q in DM.things(w2)}
        for key, q in self.stated.items():
            queries.setdefault(key, q)
        changed = []
        for key, q in queries.items():
            if key in self.unread:
                continue
            answer = DM.read(w2, q)
            if self.last.get(key, "\0absent") != answer:
                self.last[key] = copy.deepcopy(answer)
                changed.append((key, q, answer))
        named, pending = [], changed
        for _ in range(4):                              # a read may name a thing that another read binds first
            left = []
            for key, q, answer in pending:
                try:
                    query = RC._sub_query(q, known, self.namer)
                except RC.Unrecordable:
                    left.append((key, q, answer))
                    continue
                named.append({"read": query, "answer": RC._sub(answer, known, self.namer, False,
                                                               ("answer", P.kind_of(q)))})
                self.stated[key] = q
                self.raw[json.dumps(query, sort_keys=True)] = key
            if not left or len(left) == len(pending):
                pending = left
                break
            pending = left
        for key, _, _ in pending:
            self.last.pop(key, None)                    # never stated: it stays unread until something binds it
        return named

    def answered(self, reply):
        """Applies the replayer's answer to the step held."""
        w2, kept = self.pending
        self.pending = None
        if reply.get("withdrawn"):
            self.namer.names, self.namer.count, self.last, self.stated, self.raw = kept
            return
        self.w, self.made = w2, self.made + 1
        for query in reply.get("unread", []):
            key = self.raw.get(json.dumps(query, sort_keys=True))
            if key is not None:
                self.unread.add(key)
                self.stated.pop(key, None)
                self.last.pop(key, None)


def say(line):
    sys.stdout.write(json.dumps(line) + "\n")
    sys.stdout.flush()


def main():
    walk = None
    for text in sys.stdin:
        asked = json.loads(text)
        if "walk" in asked:
            walk = Walk(asked["walk"]["seed"], asked["walk"]["steps"])
            say(walk.head)
        elif walk is not None:
            if walk.pending is not None:                # after a known step, nothing is held
                walk.answered(asked)
        else:
            say({"end": True})
            continue
        line = walk.candidate() if walk is not None else None
        say(line if line is not None else {"end": True})


if __name__ == "__main__":
    main()
