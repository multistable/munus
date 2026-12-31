# SPDX-License-Identifier: Apache-2.0
"""The table of what each read returns (§13), generated from the reference model's surface: for each kind of read,
each field by its name, what it holds (its type, or its closed set of words, and its order where it is a list), and an
example the model gives in one run through the surface. `HOLDS` says what each field holds; the generator fails when
the surface gives a field `HOLDS` does not name, or names one the surface no longer gives, so the table stays whole.
Three fields are given to a reader in another form than the model's own return value; their rows say the reader's
form (`READER_FORM`). 
`tables/write.py` puts the table into the text. Run from `models/reference`: `uv run python tables/reads.py`"""
import os
import sys

MODEL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
sys.path.insert(0, MODEL)
from kernel import surface as S  # noqa: E402

ANA, BO, CY, DI = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")
REVIEW = ("review", "space")

# (read, field): what it holds
HOLDS = {
    ("task", "to"): "the seat it is addressed to",
    ("task", "position"): "one of `gated`, `waiting`, `taken`, `working`, `input-required`, `set aside`, `closed` (§4.5)",
    ("task", "generation"): "a number: 1, and one more at each `amend` that holds",
    ("task", "custodian"): "the principal that has it in hand, or none",
    ("task", "ending"): "none while open; else `completed`, `refused`, `canceled` or `expired`",
    ("task", "detail"): "none while open; else its word of §4.5's closed set: `answer`, `report` or `attention` for "
                        "`completed`; the reason (`declined`, `failed`, `gone`) for `refused`; `at the close` for a "
                        "copy its set's close canceled; none for a cancel by its sender or an expiry",
    ("task", "deadline"): "a time, with a question's pause added when the question ends",
    ("task", "parent"): "the task it was sent under (§10), or none",
    ("task", "set"): "the set it is a copy in, or none",
    ("task", "unattended"): "true while it is open, not gated, and the seat has not taken it on (a turn that showed it and ran to its end completed it by attention, so it is open no more); a task given back after a turn showed it is unattended again",
    ("task", "input_required"): "true while a question on it is open",
    ("task", "set_aside"): "true after the plane took it back at one of its two lines",
    ("task", "showings"): "a number: the showings that count towards the line of three",
    ("task", "releases"): "a number: the releases that count towards the line of twelve",
    ("task", "redrives"): "a number: the redrives it has had",
    ("task", "joined"): "a number: how many joined messages it holds, an answer's included",
    ("task", "hands"): "a map from each principal at whose door it was handed to how many times",
    ("task", "turn"): "the turn it was sent under, by its name, or none where it was sent under none; a send's own "
                      "`turn: none` is in its entry's `declared`",
    ("task", "offer"): "an earlier deadline its sender offered by `amend` and nobody has taken yet, or none",
    ("task", "custodies"): "a list, oldest first, of each custody it has had: its `seat` and `taken_at`; `handed_at` and "
                           "`shown_at`, each a time or none; `ended`, none while it lasts, else `released`, "
                           "`transferred`, `returned`, `taken_back` (at the 24-hour line, or set aside) or `ended`, with "
                           "the task; and `ended_at`, a time or none",
    ("set", "open"): "true until it closes",
    ("set", "ending"): "none while open; else `completed`, `refused`, `expired` or `canceled`",
    ("set", "detail"): "none while open or where it was canceled; else its word of §4.5's closed set: `line met` "
                       "where its line was met, or its default (`stop`, `proceed` or `escalate`)",
    ("set", "reason"): "`failed` where every copy ended and the line was not met; else none",
    ("set", "line"): "the line its send or ask stated, as `{n: ...}` with a number or `one`, `majority`, `all`, `none`",
    ("set", "rest"): "`cancel` or `detach`: what its close does to copies still open",
    ("set", "default"): "`stop`, `proceed` or `escalate`",
    ("set", "parent"): "the task it was made under, or none",
    ("set", "expected"): "for an ask, the list of member seats, in the order stated, with those added after; else none",
    ("set", "copies"): "for copies, the list of its tasks, in the order made; empty for an ask",
    ("set", "answers"): "for an ask, a map from each principal that answered to the kind of its latest answer",
    ("set", "counted"): "what counts towards the line, as a list in the order of their names: the principals; or, where a line counts each address apart (copies at more than one address), `[seat, principal]` for each. What it holds at the close stands: an ending served after it, such as a detached copy's, is not added",
    ("set", "late"): "the principals whose answers came after the close, as a list in the order they came: of an ask, its members'; of a set of copies, those to a copy that had already ended, such as one the close canceled. A detached copy's answer before its own ending is that ending, and is not late",
    ("set", "deadline"): "a time",
    ("hold", "seat"): "the seat held",
    ("hold", "holder"): "the principal, for a registration; else the agent's seat that holds it",
    ("hold", "live"): "true until it ends",
    ("hold", "ended"): "none while live; else how: `released`, `revoked`, `lapsed`, `expired` or `generation` (a "
                       "restore)",
    ("hold", "ended_at"): "none while live; else a time",
    ("hold", "generation"): "a number: its place among the holds begun at its seat, and one more at each new start",
    ("hold", "units"): "a number",
    ("hold", "token"): "while live, a map from each principal acting under it to its token: `{generation, revision}`, "
                       "with `orders: false` and no revision where it orders nothing",
    ("seat", "unattended"): "a number: its tasks whose `unattended` reads true",
    ("seat", "gated"): "a number: its tasks waiting at a cap",
    ("seat", "vacant"): "true while fewer places are held than the lower end of its `places`; never for `any`",
    ("seat", "waiting"): "its open tasks at the position `waiting` (§4.5), for a holder to take, in the order of its head",
    ("seat", "held"): "its open tasks in the custody of the registration the read is made as, in the order of its head; "
                      "none for a reader that holds none",
    ("seat", "sent"): "its open tasks that it sent, in the order they were opened: each its id, the seat it is addressed "
                      "to, its position (§4.5) and when it was opened",
    ("message", "author"): "the seat it was said as",
    ("message", "to"): "the party it is to; for a selection's message, the list of its seats, in the order stated; none "
                       "for a post",
    ("message", "about"): "the fact it is about, or none",
    ("message", "kind"): "`answer`, `post`, a declared kind's name, or none",
    ("message", "audience"): "for a post, the principals it is to, as a list in the order of their names; else none",
    ("gated", "state"): "`waiting`, `passed`, `ended` or `expired`",
    ("gated", "expires"): "a time",
    ("gated", "after"): "the set it waits after, for an act `--after` a set; else none",
    ("budget", "amount"): "the amount stated on that meter",
    ("budget", "drawn_on"): "the budget it was drawn on, on that meter, or none where nothing above carried one",
    ("budget", "allotted"): "a number (§1.5)",
    ("budget", "used"): "a number (§1.5)",
    ("budget", "left"): "a number (§1.5)",
    ("budget", "overrun"): "true once a cost passed it",
    ("turn", "open"): "true until it is attended, its hour passes, or its registration ends or starts again",
    ("turn", "fetched"): "the tasks its pulls fetched, as a list, each pull's in the order of the seat's head",
    ("door", "state"): "`present` or `unreached`",
    ("door", "outstanding"): "its hands awaiting a reply, as a list of `[task, attempt]`, in the order handed",
    ("door", "wait"): "a number of seconds",
    ("door", "push"): "true for a push, false for a bell",
    ("record", "task"): "the task it is over",
    ("record", "witness"): "the principal that made it",
    ("record", "counts"): "false once a revoke or a take of custody voided it",
    ("receipt", "outcome"): "the outcome recorded with the ref, `admitted` or `gated`: that of a send to one seat, for "
                            "the task, or the set of copies, it opened, or the gated act it made; of a selection only "
                            "where it waits as a gated act (`gated`); read again by a retry or a later take of it; "
                            "none for what a selection opened (its message, or its set under a line), the message of "
                            "several copies at one seat, an ask, a joined message or a copy under a line. A retry of a "
                            "gated send under its id is answered with its recorded outcome and what became of it "
                            "(§8.1 step 2): before its pass, and after it expired or ended, the gated act, `gated`; "
                            "after its pass, the task, or the root, the pass opened, which carries `gated` too",
    ("receipt", "wake"): "for a send that decided a wake: `{decision, why}`, the decision `granted`, `folded` or "
                         "`deferred`, with its reason as `why`; for a gated send that asked one, the gated act's reads "
                         "`{decision: at the pass, why: none}`, and the task or set its pass opened carries the "
                         "decision made at the pass, with its `why`",
    ("grant", "live"): "true until it is revoked or its source ends",
}
LISTS = {
    "head": "a list of `{word, fact}`, one for each thing served to the seat, in the order served; the words are those "
            "of the table of what a head holds (§4.6)",
    "news": "a list of what stands on the seat's head past the position shown at the seat (§4.6), in the order "
            "served, but the work there (its tasks, an ask, a judged gate): each its `word`, its `fact` and its "
            "`mark`; for a joined message, `about`, the task it joined; for a task's ending, `from` and `to`, "
            "`ending`, `detail` where it has one, `message`, the task's first, and `answer` where one ended it",
    "wakes": "a list of the facts a wake is owed for at the seat, in the order owed",
    "measure": "a list of `[value, count]`, one for each value of the field among the open tasks of the kind, in the "
               "order of their first opening; a task without the field is left out under `skip`, and counted under "
               "the value none under `own group`",
}
READER_FORM = {("hold", "token"), ("set", "counted"), "measure"}    # given to a reader as the rows say; see below


def show(v):
    if isinstance(v, tuple) and len(v) == 2 and all(isinstance(x, str) for x in v):
        return "%s/%s" % v
    if isinstance(v, (list, tuple)):
        return "[%s]" % ", ".join(show(x) for x in v)
    if isinstance(v, dict):
        return "{%s}" % ", ".join("%s: %s" % (show(k), show(x)) for k, x in v.items())
    if v is None:
        return "none"
    if isinstance(v, bool):
        return "true" if v else "false"
    return str(v)


def run():
    """One run through the surface that makes a thing of each kind, and its reads."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w = S.rule(w, "owner", "role", "lock")
    w = S.rule(w, "owner", "kind", "quote", fields={"line"})
    for p in ("ana", "bo", "cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "review", "space", as_seat=("agent", p))
    w, reg = S.take(w, "runtime", "agent", "run")
    w = S.card(w, "runtime", reg, wakeable=True, arrivals_wake=True)
    w = S.door(w, "runtime", reg)
    w, lock = S.take(w, "bo", "lock", "r", as_seat=BO)
    w, t = S.send(w, "ana", ANA, BO, "R", budget={"money": 10})
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.pull(w, "bo", BO, "u", fetch=[t])
    w, child = S.send(w, "bo", BO, CY, "a part", budget={"money": 4}, turn="u")
    w, s = S.ask(w, "ana", ANA, BO, "agree?", expected=[BO, CY], line={"n": "all"})
    w = S.answer(w, "bo", s, as_seat=BO, kind="yes")
    w, g = S.send(w, "ana", ANA, DI, "after the ask", gate=("set", s))
    w, ran = S.send(w, "ana", ANA, ("agent", "run"), "for the runtime")
    w = S.courier(w)
    w, m = S.post(w, "ana", ANA, ["bo", "cy"], "news")
    w = S.witness(w, "di", DI, t)
    w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=ANA)
    w, _ = S.send(w, "ana", ANA, BO, "a", kind="quote", fields={"line": "x"})
    w, b = S.send(w, "ana", ANA, CY, "b", kind="quote", fields={})
    reads = {
        "task": S.read(w, {"task": child}), "set": S.read(w, {"set": s}), "hold": S.read(w, {"hold": lock}),
        "seat": S.read(w, {"seat": BO}), "message": S.read(w, {"message": m}), "gated": S.read(w, {"gated": g}),
        "budget": S.read(w, {"budget": t, "meter": "money"}),
        "turn": S.read(w, {"turn": "u", "registration": [k for k, b in w.bindings.items() if b["holder"] == "bo"][0],
                           "incarnation": 1}),
        "door": S.read(w, {"door": reg}), "record": S.read(w, {"record": "r1"}), "receipt": S.read(w, {"receipt": ran}),
        "grant": S.read(w, {"grant": gr}), "head": S.read(w, {"head": BO}),
        "news": S.read(S.answer(w, "cy", b, as_seat=CY), {"news": ANA}), "wakes": S.read(w, {"wakes": ("agent", "run")}),
        "measure": S.read(w, {"measure": "quote", "by": "line", "absent": "own group"}),
    }
    return reads


QUERIES = {"task": "`{task}`", "set": "`{set}`", "hold": "`{hold}`", "seat": "`{seat}`", "message": "`{message}`",
           "gated": "`{gated}`", "budget": "`{budget, meter}`", "turn": "`{turn, registration, incarnation}`",
           "door": "`{door}`", "record": "`{record}`", "receipt": "`{receipt}`", "grant": "`{grant}`",
           "head": "`{head}`", "news": "`{news}`", "wakes": "`{wakes}`", "measure": "`{measure, by, absent}`"}


def generate():
    reads = run()
    given = {(k, f) for k, v in reads.items() if isinstance(v, dict) and k != "measure" for f in v}
    missing, stale = sorted(given - set(HOLDS)), sorted(set(HOLDS) - given)
    if missing or stale:
        sys.exit("reads: fields the table does not name %r; names the surface no longer gives %r" % (missing, stale))
    rows = ["| Read | Field | What it holds | In one run |", "|---|---|---|---|"]
    for kind, q in QUERIES.items():
        v = reads[kind]
        if kind in LISTS:
            if isinstance(v, dict):                       # the measure: given to a reader as a list of [value, count]
                example = show([[k, n] for k, n in v.items()])
            else:
                example = show([list(x) if isinstance(x, tuple) else x for x in v])
            rows.append("| %s | (the read is a list) | %s | %s |" % (q, LISTS[kind], example[:240]))
            continue
        for field in v:
            example = show(v[field])
            if (kind, field) == ("hold", "token"):
                example = show({p: {"generation": tk[0], "revision": tk[1]} for p, tk in v[field].items()})
            rows.append("| %s | `%s` | %s | %s |" % (q, field, HOLDS[(kind, field)], example[:60]))
    return {"reads": "\n".join(rows)}


if __name__ == "__main__":
    print(generate()["reads"])
