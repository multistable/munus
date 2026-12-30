# SPDX-License-Identifier: Apache-2.0
"""The model's whole surface: one function for each act of §7 that the unmarked text states, each signal of §1.3,
each answer of a seam, each part of a registration (its door, its card), one courier, the clock, and the reads. Each
does what the text states for its act, whole. A driver calls this module and nothing else.

Every act sets who acts (the principal, the seat it acts as, the capacity it names) before anything is decided, and
takes an `id`: a retry under it is answered with what was recorded (§8.1 step 2, §9 clause 3)."""
import functools
import inspect

from . import custody as C, door as D, grants as GR, guards as G, holds as H, judged as J, meters as M, names as N, rules as R
from . import tasks as T, wakes as W
from .world import Refused, World  # noqa: F401  (a driver catches Refused, and makes a World)

# §6.7's names for the lines, and the model's own key for each
LINES = {"rate": "rate", "burst": "burst", "limit for a pair": "pair", "hops": "hops", "unattended": "unattended_cap",
         "gated": "gated_cap", "share": "share", "selections": "selection_cap", "showings": "showings",
         "releases": "releases", "turns": "turn_line", "taken, not fetched": "unfetched_line", "wakes": "wakes",
         "fold": "fold", "wakes share": "wake_share", "repeats": "repeats", "spend on wakes": "spend"}


def _as(w, principal, seat=None, capacity=None, agent_seat=None):
    w = w.clone()
    w._author, w._seat, w._capacity, w._agent_seat = principal, seat, capacity, agent_seat
    return w


def _done(out):
    """Who acted is the act's alone (§1.1, §2): once it is recorded, nothing later is authored by it."""
    w = out[0] if isinstance(out, tuple) else out
    w._author = w._seat = w._capacity = w._agent_seat = None
    w.__dict__.pop("_for", None)
    w.__dict__.pop("after_due", None)                 # what a step kept, were it refused, is that step's alone
    return out


def root(w, ref):
    """§4.7, §13: the one id a receipt names for what an act answered: several copies by their message, their root;
    anything else as it is."""
    return T.root(w, ref)


def _agent_seat(w, principal, seat):
    """The agent's seat a principal acts as at a seat: the seat itself, or the agent's seat that holds it."""
    b = T._binding(w, principal, seat)
    return b["holder"] if b is not None and not isinstance(b["holder"], str) else seat


def _author_seat(fn, w, principal, a, kw):
    """§9 clause 3: the seat an act is made as, which with its principal is its author: the seat it names, a take
    in its principal's own name the seat it takes, the owner none."""
    b = inspect.signature(fn).bind(w, principal, *a, **kw).arguments
    seat = b.get("as_seat", b.get("seat") if fn.__name__ == "attend" else None)
    if seat is None and fn.__name__ == "take" and not b.get("task") and b.get("what") not in w.tasks:
        seat = (b.get("what"), b.get("region"))
    return seat


def _with_id(fn):
    """§8.1 step 2, §9 clause 3: every write carries an id; a retry under it with the same act is answered with what
    was recorded, decided before anything else, and another act under it is refused."""
    @functools.wraps(fn)
    def act(w, principal, *a, id=None, **kw):
        if id is None:
            return _done(fn(w, principal, *a, **kw))
        if fn.__name__ == "send" and len(a) > 1 and not isinstance(a[1], list) and not kw.get("plan"):
            return _done(fn(w, principal, *a, id=id, **kw))   # a send keeps its id where the model's own ids are kept
        key = (principal, _author_seat(fn, w, principal, a, kw), id)   # one map: the author and the id
        digest = repr((fn.__name__, a, sorted(kw.items(), key=str)))    # the act's word is part of the act
        known = w.ids.get(key)
        if known is not None:
            if known[0] != digest:
                w.refuse("id_conflict", recorded=known[2])
            return (w, known[2]) if known[1] != "act" else w
        out = _done(fn(w, principal, *a, **kw))
        w2, ref, pair = (out[0], out[1], True) if isinstance(out, tuple) else (out, None, False)
        w2.ids[key] = (digest, "pair" if pair else "act", T.root(w2, ref))   # several copies by their root (§4.7)
        return out
    sig = inspect.signature(fn)                        # the act's own inputs, and its id
    params = [p for p in sig.parameters.values() if p.kind != p.VAR_KEYWORD]
    params += [inspect.Parameter("id", inspect.Parameter.KEYWORD_ONLY, default=None)]
    params += [p for p in sig.parameters.values() if p.kind == p.VAR_KEYWORD]
    act.__signature__ = sig.replace(parameters=params)
    return act


def space(**settings):
    """A fresh space with the grammar's default guards (§6.7), and any line set by the name §6.7 gives it."""
    w = World()
    G.default_guards(w)
    for name, value in settings.items():
        w.counts[LINES.get(name, name)] = value
    return w


# ---------------------------------------------------------------- the acts of §7
@_with_id
def take(w, principal, what, region=None, as_seat=None, amend=False, presenting=None, units=1, task=False):
    """`take`: of a seat (§3.1, §3.3), of a task (§4.4), or of an amendment offered (§7). Which it is, is the form's
    (§1.1: `task` or `seat`), and not what the plane holds: a take of a task that names no task is refused
    `not_holder`, as a take of a task its author is no party to is, so that it tells nothing of which ids exist (§8.1)."""
    if task and what not in w.tasks and not amend:
        _attends(w, principal, as_seat)
        w = w.clone()
        T.apply_due(w, {("principal", principal)})
        w.refuse("not_holder", task=what)              # §8.1: whose before what state, an id that names nothing included
    if what in w.tasks:
        if amend:
            return T.take_amend(_on_task(w, principal, what, as_seat), principal, what), what
        return T.take_task(_at_task(w, principal, what, as_seat), principal, what, via="agent", as_seat=as_seat), what
    w = _as(w, principal, as_seat)
    kw = {"presenting": presenting} if presenting is not None else {}
    return H.take(w, principal, what, region, as_seat=as_seat, units=units, **kw)


def _at_task(w, principal, tid, as_seat):
    """§2: an act on a task names the agent's seat it is made as, which its author attends; at a seat that parties
    hold, the task's seat is then its capacity (§1.1)."""
    _attends(w, principal, as_seat)
    return _as(w, principal, w.tasks[tid]["to"], agent_seat=as_seat)


def _on_task(w, principal, tid, as_seat):
    """As `_at_task`; then what is due on the facts the act names is recorded before it is judged (§8.1, step 4): its
    author's chain, the task, and the hold it acts under. A take of a task, an answer of one and a completion report
    take that step in their own code, where a door's reply or a test reaches them too, and come through `_at_task`
    alone, so that every act takes the step once."""
    w = _at_task(w, principal, tid, as_seat)
    T.apply_due(w, {("principal", principal), tid})
    return w


def _due(w, principal, as_seat, *named):
    """§8.1, step 4, for every other act alike: once the seat it is made as is attended (step 3), what is due on its
    author's chain and on the facts it names is recorded before it is judged; then the seat again, since what fell
    due may have ended the hold by which its author attended it. `w` is the act's own copy."""
    T.apply_due(w, {("principal", principal)} | {n for n in named if n is not None})
    _attends(w, principal, as_seat)
    return w


@_with_id
def transfer(w, principal, tid, taker, as_seat=None):
    """`transfer` to a successor: an offer, which makes the one it names eligible to take the task (§3.3)."""
    seat = w.tasks[tid]["to"]
    return R.hand_task(_on_task(w, principal, tid, as_seat), principal, tid, seat, taker)


def _judged_clause(w):
    clauses = getattr(w, "judged", {}).get("clauses", {})
    on = [n for n, c in clauses.items() if c.get("aim", "send") == "send"]
    return on or None                                  # §6.4: every clause in force covers the act


@_with_id
def send(w, principal, as_seat, to, content, wake=False, budget=None, plan=False, grant=None, capacity=None,
         kind=None, fields=None, synopsis=None, **kw):
    """`send` (§4.2, §4.7): to a seat, with copies or a line; to a selection; as a plan; with a budget (§1.5); under a
    grant (§10) or a capacity (§2); of a declared kind (§6.6); covered by a judged clause in force (§6.4); and its wake
    decided (§8.4 rule 7)."""
    w = _as(w, principal, as_seat, capacity if capacity is not None else grant)   # §1.1, §2: a grant is a capacity
    if capacity is not None:
        kw["capacity"] = capacity
    g = GR.check(w, principal, as_seat, grant) if grant is not None else None
    w._for = [T.counted_as(w, g["grantor"], None)] if g is not None else []   # §10: the grantor, as herself
    before = len(w.entries)                            # what the act itself records comes after this
    if plan:                                           # §5: a plan to one seat is a plan of a selection of that seat
        seats = [to] if isinstance(to, tuple) and len(to) == 2 and isinstance(to[0], str) else list(to)
        own = {k: kw[k] for k in ("turn", "parent", "expires") if k in kw}   # the plan's own, read when it is made
        # §5: a plan of a selection keeps the whole of what the selection states; `asserted` is the identity seam's
        stated = {k: v for k, v in kw.items() if k not in own and k != "asserted"}
        w, made = T.plan_send(w, principal, as_seat, seats, content, budget=budget, grant=grant, **own, **stated)
        _made_for(w, g, grant, before, w.plans[(as_seat, made["plan"])]["gid"])   # its act keeps its grant
        return w, made
    if isinstance(to, list):                           # §6.4: a selection says something; §10: for whom, as any send
        w, ref = T.send_each(w, principal, as_seat, to, content, budget=budget,
                             clause=_judged_clause(w), **kw)
        _made_for(w, g, grant, before, ref)
        return w, ref
    if kind is not None:
        w, ref = N.send_kind(w, principal, as_seat, to, kind, fields or {}, content, synopsis=synopsis,
                             clause=_judged_clause(w), **kw)   # §6.4: a declared kind says something too
    elif budget is not None:                           # §6.4: a send with a budget says something too
        w, ref = M.send_under(w, principal, as_seat, to, content, budget,
                              clause=_judged_clause(w), **kw)
    elif _judged_clause(w) is not None:
        w, ref = J.send(w, principal, as_seat, to, content, _judged_clause(w), **kw)
    else:
        w, ref = T.send(w, principal, as_seat, to, content, **kw)
    _made_for(w, g, grant, before, ref)
    return W.decide_after(w, principal, to, ref, wake, kw.get("asserted"))


def _made_for(w, g, grant, before, ref):
    """§1.1, §10: an act under a grant records for whom on the last entry it made itself, never on the plane's after it;
    a retry answered from its id makes none, and marks none, for an entry never changes."""
    made = [e for e in w.entries[before:] if e["author"] != "plane"]
    if g is not None and made:
        GR.made_for(w, g, grant, made[-1], ref)


@_with_id
def apply(w, principal, as_seat, digest):
    """`apply`: its author's own pass of a plan (§5), made in the capacity the plan was made in, a grant among them."""
    capacity = T.plan_capacity(w, principal, as_seat, digest)
    return T.apply_plan(_as(w, principal, as_seat, capacity), principal, as_seat, digest)


@_with_id
def ask(w, principal, as_seat, to=None, content=None, add_to=None, members=None, **kw):
    """`ask` (§4.7); with `add_to`, the asker adds members to its expected set until the close."""
    w = _as(w, principal, as_seat)
    if add_to is not None:
        _attends(w, principal, as_seat)                # §2: the asker adds as the seat it asked as, which it attends
        return T.add_to_ask(_due(w, principal, as_seat, add_to), principal, add_to, members), add_to
    return T.ask(w, principal, as_seat, to, content, **kw)


@_with_id
def post(w, principal, as_seat, audience, content, **kw):
    """`post` (§7): a message to an audience, as a seat its author attends; as every act, what is due on its author's
    chain is recorded first (§8.1, step 4), and the seat is checked again."""
    _attends(w, principal, as_seat)
    return T.post(_due(_as(w, principal, as_seat), principal, as_seat), principal, as_seat, audience, content, **kw)


@_with_id
def answer(w, principal, ref, as_seat=None, kind="answer"):
    """`answer` (§4.3, §4.7): of a task, as the seat it is made as, or of an ask as a member seat."""
    if ref in w.tasks:
        return T.answer(_at_task(w, principal, ref, as_seat), principal, ref, kind=kind, as_seat=as_seat)
    _attends(w, principal, as_seat)                   # §8.1, step 3: the seat first, whatever the id names
    return T.answer(_as(w, principal, as_seat), principal, ref, kind=kind, as_seat=as_seat)


@_with_id
def report(w, principal, tid, completion=False, as_seat=None):
    """`report` on a task (§4.4), or a completion `report` (§4.5)."""
    if completion:
        return T.complete(_at_task(w, principal, tid, as_seat), principal, tid, as_seat=as_seat)
    return T.take_on(_on_task(w, principal, tid, as_seat), principal, tid)


@_with_id
def attend(w, principal, seat, turn):
    """`attend`, naming the turn (§4.6, §7), and so the tasks it would complete: what is due on them is recorded first
    (§8.1, step 4), so that one whose deadline has passed has ended before the attend, courier or none: a task
    `expired`, and a copy under a line as its set's close at the set's deadline ends it (§8.2)."""
    _attends(w, principal, seat)
    named = D.completes(w, principal, seat, turn)
    return D.turn_ended(_due(_as(w, principal, seat), principal, seat, *named), principal, seat, turn)


@_with_id
def release(w, principal, ref, as_seat=None):
    """`release`: of a task, counted towards its line of releases (§4.5); or of a hold, as the seat that holds it, or
    as the seat a registration is of (§3.3)."""
    if ref in w.tasks:
        return D.release(_on_task(w, principal, ref, as_seat), principal, ref)
    _attends(w, principal, as_seat)
    b = w.bindings.get(ref)
    if b is not None and as_seat not in (b["holder"], (b["role"], b["region"])):
        w.refuse("not_holder", seat=as_seat)
    return H.release(_due(_as(w, principal, as_seat), principal, as_seat, ref), principal, ref)


@_with_id
def refuse(w, principal, tid, reason="declined", as_seat=None):
    """`refuse`, by act: it lands the take first (§4.5)."""
    return T.refuse_task(_on_task(w, principal, tid, as_seat), principal, tid, reason=reason)


@_with_id
def cancel(w, principal, ref, as_seat=None):
    """`cancel`, by the sender, as the seat it sent as (§4.7). A cancel that names a message names its copies."""
    _attends(w, principal, as_seat)
    copies = [k for k, t in w.tasks.items() if t.get("message") == ref] if ref in w.messages else []
    return T.cancel(_due(_as(w, principal, as_seat), principal, as_seat, ref, *copies), principal, ref)


@_with_id
def amend(w, principal, tid, deadline, as_seat=None):
    """`amend`, by the party the task is owed to, as the seat it sent as (§7)."""
    _attends(w, principal, as_seat)
    return T.amend(_due(_as(w, principal, as_seat), principal, as_seat, tid), principal, tid, deadline)


@_with_id
def assign(w, by, what, region=None, principal=None, as_seat=None):
    """`assign`: of a task set aside, a redrive (§4.5), which names the task alone and no taker; or of a seat, an offer
    to a principal (§3.2), which names the seat's role and region and the principal. Each is told by its form, as the
    wire tells them. A redrive naming a task its author may not see as the seat it is made as is answered as one naming
    an id that names no fact, as one naming nothing is: a stranger learns nothing of which ids name a task (§8.1,
    "Whose before what"). Sight is judged once what is due on its author's chain and on the holds sight rests on is
    recorded, as a message's is (§8.1, step 4; §8.3): a hold past its term or lease lets nothing be seen, and its end is
    the author's own fact."""
    _attends(w, by, as_seat)
    w = _as(w, by, as_seat)
    if region is None and principal is None:                 # a redrive names no taker (§4.5)
        return _redrive(w, by, what, as_seat)
    return _offer(w, by, what, region, principal, as_seat)


def _redrive(w, by, tid, as_seat):
    """An `assign` of a task: sight first, after what falls due on its way, then the redrive's own checks."""
    sight = T.sight_holds(w, as_seat, tid) if tid in w.tasks else set()
    looked = _due(w.clone(), by, as_seat, *sight)
    seen = tid in looked.tasks and T.sees_task(looked, by, as_seat, looked.tasks[tid])
    w = _due(w, by, as_seat, *sight, tid if seen else None)
    if not seen:
        w.refuse("no_such_fact", task=tid)
    return D.redrive(w, by, tid)


def _offer(w, by, role, region, principal, as_seat):
    """An `assign` of a seat: its role declared, then the offer's own checks."""
    w = _due(w, by, as_seat)
    if role not in w.roles:
        w.refuse("undeclared", name=role, candidates=N.nearest(role, w.roles))
    return H.assign(w, by, role, region, principal)


@_with_id
def revoke(w, by, target, ground=None, since=0, as_seat=None):
    """`revoke`: of a hold, with its ground (§3.3); of a grant, by its grantor as a seat it attends; or of a principal
    (§10)."""
    _attends(w, by, as_seat)
    named = target if target in w.bindings or target in getattr(w, "powers", {}) else None   # a principal is no fact
    w = _due(_as(w, by, as_seat), by, as_seat, named)
    if target in w.bindings:
        return H.revoke(w, by, target, ground)
    if target in getattr(w, "powers", {}):
        return GR.revoke(w, by, target, as_seat=as_seat)
    return R.revoke_principal(w, by, target, since)


_attends = H.attends                                   # §2: a principal acts only as a seat that it attends


@_with_id
def grant(w, grantor, grantee, acts, as_seat=None, capacity=None):
    """`grant` (§10): by a principal, as a seat that it attends, in the capacity it names, if any."""
    w = _as(w, grantor, as_seat, capacity)
    _attends(w, grantor, as_seat)
    return GR.grant(_due(w, grantor, as_seat), grantor, grantee, acts, as_seat=as_seat, capacity=capacity)


@_with_id
def witness(w, principal, as_seat, ref=None, meter=None, amount=None, kind=None, digest=None, belief=None, by=None,
            settles=None, reason=None, capacity=None):
    """`witness`, which leaves a record (§1.2): an approval of a gated act (§5); a cost (§1.5); a record over a task
    (§6.3); a judged record (§6.4), or one that settles it."""
    w = _as(w, principal, as_seat, capacity)
    approval = ref in w.gated or ref not in w.tasks and T.of_kind(ref, "g")   # §8.1: by the form it names
    if ref is not None and approval and meter is None and kind is None:
        _attends(w, principal, as_seat)                # §2: a witness approves as a seat it attends; the owner, as none
        return R.approve(w, principal, ref, as_seat)
    if meter is not None:                              # §2, §1.5: a cost is recorded acting as a seat attended
        if as_seat is None or not H.acts_as(w, principal, as_seat):
            w.refuse("not_holder", seat=as_seat)
        return M.record_cost(_due(w, principal, as_seat, ref), principal, as_seat, ref, meter, amount)
    if kind is not None and settles is not None:
        return J.override(w, principal, as_seat, kind, digest, settles, reason)
    if kind is not None:
        return J.record(w, principal, as_seat, kind, digest, belief, by)
    return R.witness(w, principal, as_seat, ref, capacity=capacity)


@_with_id
def rule(w, by, what, name=None, as_seat=None, **decl):
    """`rule` (§6.1): a role declared, or amended by its declarer or the owner (§3.2, §12); a meter (§1.5) and who
    records on it; a kind, a field's readers, a field required from an epoch (§6.6); the attribute the guards count by
    (§6.7); a judged kind, a judged clause and its enforcing (§6.4); a confidential clause (§6.5); an epoch applied
    (§6.1); and an owner's limit: a line of §6.7, by its name. A party other than the owner makes it as a seat it
    attends (§2)."""
    _attends(w, by, as_seat)
    w = _due(_as(w, by, as_seat), by, as_seat)
    if what == "role":
        if name in w.roles:
            if by not in (w.roles[name]["declared_by"], "owner"):
                w.refuse("no_power")
            return H.amend_role(w, by, name, **decl)
        return H.declare(w, name, by, **decl)
    if what == "limit":
        if by != "owner":
            w.refuse("no_power")
        for line in decl:                              # §6.7's names, and no other: a switch of the model is no line
            if line not in LINES:
                w.refuse("undeclared", name=line, candidates=N.nearest(line, LINES))
        for line, value in decl.items():
            if LINES[line] == "spend":                 # §6.7: the spend on wakes, for each send and for each 24 hours
                W.spend_line(w, **(value or {}))
            else:
                w.counts[LINES[line]] = value
        w.entry(by, ("rule", "limit"), lines={k: v for k, v in decl.items()})   # §6.7: by the names it gives
        return w
    if what == "meter":
        return M.declare_meter(w, by, name, decl.get("unit", name), decl.get("recorders", ()))
    if what == "recorders":
        return M.name_recorders(w, by, name, decl["recorders"])
    if what == "kind":
        return N.declare_kind(w, by, name, decl.get("fields", ()), decl.get("required", ()), decl.get("synopsis"))
    if what == "reader":
        return N.reads(w, by, decl["reader"], name, decl["field"], decl.get("effect", "log"), decl.get("binds"))
    if what == "required":
        return N.require_from_epoch(w, by, name, decl["field"])
    if what == "count_by":
        T.count_by(w, by, name)                        # on the clone `_as` made
        return w
    if what == "judged kind":
        return J.declare_kind(w, by, name, decl["statement"], decl["planted"], decl.get("role", "judge"),
                              decl.get("vacant", "reviewer"))
    if what == "judged clause":
        return J.declare_clause(w, by, name, decl["kind"], decl.get("reads_for"), decl["accepts"], decl.get("floor"),
                                decl.get("wait", 60), decl.get("on_silence", "stop"), decl.get("aim", "send"))
    if what == "enforce":
        return J.enforce(w, by, name)
    if what == "clause":
        return N.declare_clause(w, by, name, decl["effect"], decl.get("confidential", False))
    if what == "apply":
        return N.apply_rules(w, by, decl["digest"], decl.get("commit"))
    raise ValueError(what)


# ---------------------------------------------------------------- a registration's door and card (§3.4, §8.4, §12)
def door(w, principal, bid, push=False, wait=None, at_once=1):
    """The door a registration states: a bell or a push, its wait, how many hands at once (§8.4)."""
    return D.open_door(w, principal, bid, push=push, wait=wait, at_once=at_once)


def card(w, principal, bid, wakeable=False, arrivals_wake=False, wake_cost=None, repeat_safe=False, wait=None):
    """What a registration's card says (§12): whether it may be woken, whether arrivals wake it, a wake's cost, whether
    a repeated hand is safe, its wait."""
    return W.card(w, principal, bid, wakeable=wakeable, arrivals_wake=arrivals_wake, wake_cost=wake_cost,
                  repeat_safe=repeat_safe, wait=wait)


# ---------------------------------------------------------------- the signals of §1.3, and a token shown (§3.3)
def heartbeat(w, principal, bid):
    return H.heartbeat(w, principal, bid)


def pull(w, principal, seat, turn, fetch=None, as_seat=None):
    """A pull at `seat`, made as `as_seat` (§4.6): by default the seat itself, an agent's seat."""
    return D.pull(_as(w, principal, as_seat or seat), principal, seat, turn, fetch=fetch, as_seat=as_seat)


def cursor(w, principal, tid):
    """The cursor that names a task (§4.6), after it was shown: it counts for that task alone, and moves no position."""
    return T.show(w, principal, tid)


def news(w, principal, seat, mark):
    """The cursor for what came back (§4.6), made as `seat`, after the showing: `mark` is that of the last item of the
    seat's news shown, as a read of it gave it."""
    return R.through(w, principal, seat, mark)


def show_token(w, principal, bid, resource):
    """A runtime shows its token at a resource that keeps the largest it has seen (§3.3 rule 3)."""
    return H.effect(w, principal, bid, resource)


# ---------------------------------------------------------------- the seams' answers
def reply(w, bid, tid, answer):
    """A door's reply to a hand (§8.4 rule 2). `taken` is the runtime's take, at the seat the task is at; `refused`
    and `gone` end the task as the plane's own reaction, since a reply is no act."""
    seat = w.tasks[tid]["to"] if tid in w.tasks else None
    return _done(D.reply(_as(w, w.doors[bid]["principal"], seat), bid, tid, answer))


def unsent(w, bid):
    """A push that could not be sent (§8.4 rule 2)."""
    return D.unsent(w, bid)


def wake_reply(w, bid, ref, answer):
    return D.wake_reply(w, bid, ref, answer)


# ---------------------------------------------------------------- the courier, the clock, failures
def courier(w):
    """One pass of the courier: everything due, in §8.2's order, then the doors."""
    return _done(D.react(_as(w, None)))


def tick(w, n=1):
    return _done(H.tick(_as(w, None), n))


def outage(w, n):
    return H.outage(w, n)


def backup(w):
    return H.backup(w)


def restore(w):
    return H.restore(w)


# ---------------------------------------------------------------- the reads (§13)
def _position(t):
    """§4.5: a task's position."""
    if not t["open"]:
        return "closed"
    if t.get("gated"):
        return "gated"
    if t.get("aside"):
        return "set aside"
    if t.get("paused"):
        return "input-required"
    c = T._custodian(t)
    if c is None:
        return "waiting"
    return "working" if c["taken_on"] else "taken"


# §4.5: the closed set of detail words, a task's and a set's, as the text writes them; the model's own by-words are
# translated here and go no further. Any other by-word is a mistake, and the read fails on it.
DETAIL = {None: None, "answer": "answer", "report": "report", "attention": "attention", "declined": "declined",
          "failed": "failed", "gone": "gone", "set_closed": "at the close", "line": "line met", "stop": "stop",
          "proceed": "proceed", "escalate": "escalate"}


def _new(w, seat, n, word, fact):
    """An item of a seat's news as a read of it gives it (§13): what a head holds of it, `about` for a joined message,
    what a task's ending is, and its mark."""
    item = dict(word=word, fact=fact)
    if word == "joined":
        item["about"] = w.messages[fact]["about"]
    if word == "ending" and fact in w.tasks:
        t = w.tasks[fact]
        item.update({"from": t["sender"], "to": t["to"], "ending": t["ending"]})
        if DETAIL[t["by"]] is not None:
            item["detail"] = DETAIL[t["by"]]
        item["message"] = t["message"]
        if t["by"] == "answer":                        # §4.3: an answer is the last message that joined its task
            item["answer"] = t["joined"][-1]
    item["mark"] = R.mark(w, seat, n)
    return item


def _in_custody_of(w, t, reader):
    """Is the task in the custody of the registration that `reader`, a hold's id, names?"""
    c = T._custodian(t)
    return c is not None and c["binding"] == reader


def read(w, query, reader=None):
    """What a party may read of one thing (§13). The projection's grades await the model, so `reader` is taken and
    not yet applied. None for a thing that does not exist."""
    if "task" in query:
        t = w.tasks.get(query["task"])
        if t is None:
            return None
        c = T._custodian(t)
        return dict(to=t["to"], position=_position(t), generation=t.get("gen", 1), custodian=c and c["principal"],
                    ending=t["ending"], detail=DETAIL[t["by"]], deadline=t["deadline"], parent=t.get("cause"),
                    set=t.get("parent"), unattended=bool(t["open"] and not t.get("gated") and not t["attended"]),
                    input_required=bool(t["open"] and t.get("paused")), set_aside=bool(t.get("aside")),
                    showings=D.counts(w, t["id"])["showings"], releases=t.get("releases", 0),
                    redrives=t.get("redrives", 0), joined=len(t.get("joined", [])), hands=dict(t.get("hands", {})),
                    turn=t.get("turn_claim") if t.get("turn_claim") != "none" else None,   # one form for no turn:
                    offer=t.get("offer"), custodies=C.read(w, t))      # `none` said stays in `declared`
    if "set" in query:
        s = w.sets.get(query["set"])
        if s is None:
            return None
        return dict(open=s["open"], ending=s["ending"], detail=DETAIL[s.get("by")], reason=s.get("reason"), line=s["line"],
                    rest=s.get("rest"),
                    default=s.get("default"), parent=s.get("cause"), expected=s["expected"], copies=s["copies"],
                    answers=dict(s["answers"]), counted=sorted(([list(k) for k in T._results(w, s)] if any(isinstance(k, tuple) for k in T._results(w, s)) else list(T._results(w, s))), key=str),
                    late=list(s.get("late", [])), deadline=s["deadline"])
    if "hold" in query:
        b = w.bindings.get(query["hold"])
        if b is None:
            return None
        out = dict(seat=(b["role"], b["region"]), holder=b["holder"], live=b["live"], ended=b["how"],
                   ended_at=b["ended_at"], generation=b["gen"], units=b["units"])
        if b["live"]:                                  # §3.3 rule 3, §13: its token for each principal acting under it
            acting = ([x["principal"] for x in w.bindings.values() if x["live"] and isinstance(x["holder"], str)
                       and (x["role"], x["region"]) == b["holder"]] if not isinstance(b["holder"], str) else [b["holder"]])
            out["token"] = {p: H.token(w, b, p) for p in acting}
        return out
    if "seat" in query:
        seat = query["seat"]
        if seat[0] not in w.roles:                     # §8.1: a seat of a role not declared is an address that does not exist
            return None
        head = list(dict.fromkeys(fact for word, fact in w.heads.get(seat, []) if word == "task"))
        here = [w.tasks[i] for i in head if i in w.tasks and w.tasks[i]["open"] and w.tasks[i]["to"] == seat]
        waiting = [t["id"] for t in here if _position(t) == "waiting"]
        held = [t["id"] for t in here if reader is not None and _in_custody_of(w, t, reader)]
        sent = [t for t in w.tasks.values() if t["open"] and t.get("sender") == seat]
        return dict(unattended=G.unattended(w, seat), gated=G.gated(w, seat), vacant=H.vacant(w, seat),
                    waiting=waiting, held=held,
                    sent=[dict(id=t["id"], to=t["to"], position=_position(t), opened_at=t["opened"])
                          for t in sorted(sent, key=lambda t: (t["opened"], int(t["id"][1:])))])
    if "message" in query:
        m = w.messages.get(query["message"])
        if m is None:                                  # §13: a post has an audience in place of a party it is to
            return None
        return dict(author=m["author"], to=m.get("to"), about=m.get("about"), kind=m.get("kind"),
                    audience=sorted(m["audience"]) if m.get("kind") == "post" else None)
    if "gated" in query:
        g = w.gated.get(query["gated"])
        if g is None:
            return None
        gate = g.get("gate")
        return dict(state=g["state"], expires=g.get("expires"),
                    after=gate[1] if isinstance(gate, tuple) and gate[0] == "set" else None)
    if "budget" in query:
        k, m = query["budget"], query["meter"]
        b = M._m(w)["budgets"].get(k)
        if b is None:
            return None
        a = b["amounts"].get(m)                         # a held sum is kept exact; every number is shown as read
        return dict(amount=None if a is None else G.shown(G.exact(a)), drawn_on=b.get("source", {}).get(m),
                    allotted=G.shown(M.allotted(w, k, m)), used=G.shown(M.used(w, k, m)),
                    left=G.shown(M.left(w, k, m)), overrun=(k, m) in M._m(w)["overruns"])
    if "turn" in query:
        reg, inc = query["registration"], query["incarnation"]
        tu = w.__dict__.get("turns", {}).get(((reg, inc), query["turn"]))
        if tu is None:
            return None
        b = w.bindings.get(reg)                        # §4.6: past its hour, or its registration ended or started
        live = (tu["open"] and b is not None and b["live"] and b["gen"] == inc   # again, it has ended unfinished
                and w.now < tu["opened"] + w.counts.get("turn_line", D.TURN_LINE))
        return dict(open=live, fetched=list(tu.get("fetched", [])))
    if "head" in query:
        return [dict(word=word, fact=fact) for word, fact in w.heads.get(query["head"], [])]   # §4.6: named fields
    if "news" in query:
        seat = query["news"]
        return [_new(w, seat, *item) for item in R.news(w, seat, w.places.get(seat, 0))]
    if "door" in query:
        d = getattr(w, "doors", {}).get(query["door"])
        if d is None:
            return None
        return dict(state=D.state(w, query["door"]), outstanding=[[o["task"], o["n"]] for o in d["out"].values()],
                    wait=d["wait"], push=d["push"])
    if "record" in query:
        r = next((f for f in w.evidence if f.get("id") == query["record"]), None)
        return None if r is None else dict(task=r.get("task"), witness=r.get("witness"), counts=not r.get("void", False))
    if "receipt" in query:                             # §8.1 step 2: the outcome recorded with the act, and its wake
        ref = query["receipt"]
        r, o = w.__dict__.get("receipts", {}).get(ref), w.__dict__.get("outcomes", {}).get(ref)
        return None if r is None and o is None else dict(r or {}, outcome=o)
    if "wakes" in query:
        return W.owed(w, query["wakes"])
    if "grant" in query:
        g = getattr(w, "powers", {}).get(query["grant"])
        return None if g is None else dict(live=GR.alive(w, g))
    if "measure" in query:                             # §6.6: a measure grouped by a field says how it treats absence
        return N.measure_by(w, query["measure"], query["by"], query.get("absent"))
    return None
