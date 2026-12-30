# SPDX-License-Identifier: Apache-2.0
"""Lists where a name stands in a vector (`docs/kit.md`, "Names"): the places that hold an id the plane made.

A value is a name only at one of these places. Anywhere else a string is a literal, written as the scenario or the
model gave it, even where it has the same text as an id the model made (a turn's name `t1` beside the task `t1`, an
answerer's name `m1` beside the message `m1`): a literal is what the scenario stated; a name is what the run produced.
The recorder names only here.

A place is written as a path: the part of the step (`input`, `receipt`, `refusal`, `entry`, `read`, `answer`), then
the keys down to the value, `*` for any item of a list. In an entry's `declared`, a `[name, value]` pair's value is at
`=name`. A read's query is at `read.<kind>`, its other keys at `read.<kind>.<key>`; its answer at `answer.<kind>`.
"""

REFERENCE = frozenset("""
input.hold input.task input.set input.gated input.registration input.door input.parent input.about input.capacity
input.plan input.to input.to.* input.shown input.mark input.amend input.grant input.wake input.fetch.* input.cost.task
input.gate.after input.over input.over.digest_of.about input.read.task input.read.set input.read.hold input.read.gated
input.read.door input.read.grant input.read.message input.read.record input.read.budget input.read.head.set
input.read.registration
receipt.ref receipt.ref.* receipt.plan receipt.selection
refusal.recorded
entry.id entry.effects.*.id entry.author.capacity entry.declared.=plan entry.declared.=selection entry.declared.=waits.set
entry.declared.*.digest_of.about
read.task read.set read.hold read.gated read.door read.grant read.message read.record read.budget read.head.set
read.turn.registration
answer.task.parent answer.task.set answer.set.copies.* answer.set.parent answer.budget.drawn_on
answer.door.outstanding.*.* answer.gated.after answer.message.about answer.head.*.fact answer.head.*.fact.set
answer.news.*.fact answer.news.*.about answer.news.*.message answer.news.*.answer answer.news.*.mark
answer.seat.waiting.* answer.seat.held.* answer.seat.sent.*.id
answer.wakes.* answer.record.task answer.turn.fetched.*
""".split())

KINDS = ("task", "set", "hold", "gated", "budget", "head", "news", "door", "turn", "seat", "wakes", "grant", "record", "message",
         "measure")
STEP_PARTS = ("step", "do", "expect")


def kind_of(query):
    return next(k for k in KINDS if k in query)


def is_reference(path):
    return ".".join(path) in REFERENCE


def is_pair(item):
    """A `[name, value]` pair of an entry's `declared`: what the author stated by its name."""
    return (isinstance(item, list) and len(item) == 2 and isinstance(item[0], str) and "/" not in item[0]
            and not item[0].startswith("@"))


def walk(x, path, out):
    """Every string of a value, with its place."""
    if isinstance(x, str):
        out.append((path, x))
    elif isinstance(x, list):
        for item in x:
            if path and path[-1] == "declared" and is_pair(item):
                walk(item[1], path + ("=" + item[0],), out)
            else:
                walk(item, path + ("*",), out)
    elif isinstance(x, dict):
        for k, v in x.items():
            walk(v, path + (k,), out)
    return out


def strings(line):
    """Every string of a step line, with its place; the head's are none of the format's values."""
    if "vector" in line:
        return []
    out = []
    for k, v in line.items():
        if k not in STEP_PARTS:
            walk(v, ("input", k), out)
    e = line.get("expect", {})
    for part in ("receipt", "refusal"):
        if part in e:
            walk(e[part], (part,), out)
    for en in e.get("entries", []):
        walk(en, ("entry",), out)
    for r in e.get("reads", []):
        kind = kind_of(r["read"])
        for k, v in r["read"].items():
            walk(v, ("read", kind) if k == kind else ("read", kind, k), out)
        walk(r["answer"], ("answer", kind), out)
    return out
