# SPDX-License-Identifier: Apache-2.0
"""Saying and owing (specification §4).

A message is what was said. A task is one address's copy of it: what is owed, with one custodian.
A message about an open task, by one of its two parties, joins that task and opens none.
A send may ask for several copies at a seat, and may carry a line that closes them as one set.
"""
import inspect

from . import guards as G
from .entry import _kind
from .holds import acts_as, admitted, apply_due, attends, work
from .world import PLANE, Refused, OWNER

FINAL = ("attended", "answered", "reported")          # how a custodian's part ends well



def _void_records(w, t, principal):
    """A record stops counting in the step in which its witness's principal takes custody (specification §6): of the
    thing, or of anything opened under it (§6.3), so a record about each open task above this one stops counting."""
    if not w.sw["distinct_later"]:
        return
    above, k = set(), t["id"]
    while k is not None and k in w.tasks and k not in above:
        above.add(k)
        k = w.tasks[k].get("cause")
    for f in w.evidence:
        if f["kind"] == "record" and f["task"] in above and f["witness"] == principal and w.tasks[f["task"]]["open"]:
            f["void"] = True


def under(w, tid):
    """§6.3: the thing, and whatever was opened under it: every task whose chain of parents (§10) reaches it."""
    out, grew = {tid}, True
    while grew:
        grew = False
        for k, t in w.tasks.items():
            if k not in out and t.get("cause") in out:
                out.add(k)
                grew = True
    return out

def _made(w, kind):
    """§9 clause 3: an id the plane makes, the next of its kind's count, kept outside the revision as a refusal's count
    is, so that no restore makes one twice."""
    made = w.outside.setdefault("made", {})
    made[kind] = made.get(kind, 0) + 1
    return "%s%d" % (kind, made[kind])


def of_kind(ref, kind):
    """Is `ref` of the form of an id the plane makes for `kind` (§1.1, §9 clause 3), whether it names a fact or not?
    An act that names a fact of one of two kinds reads which by the id's form, never by what the plane holds (§8.1)."""
    return isinstance(ref, str) and ref.startswith(kind) and ref[len(kind):].isdigit()


def _digest(*parts):
    return repr(parts)


def _binding(w, principal, seat):
    """The live hold that covers a seat and under which this principal acts: the seat itself, or a region of its role
    that holds it (§3.1). A hold held by a seat is acted under by whichever principal attends that seat now, and no
    longer by the principal that took it (§3.1: "the next principal to attend that seat acts under it"). An act on a
    task is made as the agent's seat it names (§2): at that seat, under the principal's own registration; elsewhere,
    under a hold that seat holds; never under one that another of the principal's seats holds."""
    from .holds import covers
    acting = w.__dict__.get("_agent_seat")

    def mine(b):
        if acting is not None:
            return b["holder"] == (principal if acting == seat else acting)
        return b["holder"] == principal or (not isinstance(b["holder"], str) and acts_as(w, principal, b["holder"]))
    for b in w.bindings.values():
        if b["live"] and mine(b) and (b["role"], b["region"]) == seat:
            return b
    for b in w.bindings.values():
        if (b["live"] and mine(b) and b["role"] == seat[0] and isinstance(b["region"], str)
                and isinstance(seat[1], str) and covers(w.roles[b["role"]]["match"], b["region"], seat[1])):
            return b
    return None


def _custodian(t):
    live = [c for c in t["custody"] if c["outcome"] is None]
    return live[0] if live else None


def _is_custodian(w, t, c, principal):
    """Is the custody `c` of task `t` this principal's, as the seat the act is made as? Custody is counted by seat
    (§2, §4.4): it was taken as the agent's seat that holds the hold it was taken under, or, at an agent's seat, as
    that seat. An act that names no agent's seat, a door's reply, counts it by principal."""
    if c is None or c["principal"] != principal:
        return False
    acting = w.__dict__.get("_agent_seat")
    if acting is None:
        return True
    return acting == custody_seat(w, t, c)


def custody_seat(w, t, c):
    """The agent's seat a custody is held as (§2, §4.4): the seat its take was made as. At the task's own seat that
    seat; under a hold that an agent's seat holds, that agent's seat; a successor's, the agent's seat it named."""
    if c.get("seat") is not None:
        return c["seat"]
    holder = w.bindings[c["binding"]]["holder"]
    return t["to"] if isinstance(holder, str) else holder


def _recorded_as(t, principal):
    """The seat an act of `principal` on the task `t` is recorded as (§2, §4.4): a successor holds the custody as the
    agent's seat its take named, and acts on the task only as that seat; any other act is recorded at the task's seat,
    as the agent's seat that holds it where parties hold it (`entry.shape`)."""
    for x in reversed(t["custody"]):
        if x["principal"] == principal:
            return x.get("seat") or t["to"]
    return t["to"]


def _held_as(w, t, principal):
    """The seat a late act of `principal` on the task `t` is recorded as (§4.5, §8.1), where it held the task's custody
    as the seat the act is made as, as every act on a custody is decided (§2, §4.4); None where it never held it as
    that seat. A custody held as another of its principal's seats does not count."""
    for x in reversed(t["custody"]):
        if _is_custodian(w, t, x, principal):
            return x.get("seat") or t["to"]
    return None


def _party(w, t, principal, as_seat):
    """§4.3: which of a task's two parties is the seat this act is made as: the sender's seat, or the seat it is
    addressed to (directly, or as an agent's seat that holds a hold that covers it)? By seat, not by principal."""
    if as_seat == t["sender"]:
        return "sender"
    if at_seat(w, as_seat, t["to"]):
        return "custodian" if _binding(w, principal, t["to"]) is not None else None
    return None


# ---- who sees a fact (§8.3) ----
# One rule, derived from what the plane already lets a seat do: as the seat an act is made as, a party sees a fact
# exactly when the plane would let it, as that seat, act on the fact or read it. Every act that judges sight asks here.
def _seats_of(to):
    """The seats a message is to: one seat, or each seat of a selection; none for a post."""
    if to is None:
        return []
    if isinstance(to, tuple) and len(to) == 2 and isinstance(to[0], str):
        return [to]
    return list(to)


def held_by(w, as_seat, seat):
    """The live holds the seat `as_seat` holds that cover `seat` (§3.1): what lets it take a task there, hold it, and
    read what is said to it."""
    from .holds import _covers_seat
    return [b["id"] for b in w.bindings.values() if b["live"] and b["holder"] == as_seat and _covers_seat(w, b, seat)]


def at_seat(w, as_seat, seat):
    """Is `as_seat` the seat `seat`, or one that holds a hold that covers it?"""
    return as_seat is not None and (as_seat == seat or bool(held_by(w, as_seat, seat)))


def _thread_seats(w, ref):
    """The seats whose holders sight of the thread `ref` may rest on: a task's seat; an ask's seat and its members'; a
    set of copies' copies' seats; a message's addresses, and the seats of the tasks it opened or joined."""
    if ref in w.tasks:
        return [w.tasks[ref]["to"]]
    if ref in w.sets:
        s = w.sets[ref]
        if s["expected"] is not None:
            m = w.messages.get(s["message"])
            return list(s["expected"]) + _seats_of(m.get("to") if isinstance(m, dict) else None)
        return [w.tasks[c]["to"] for c in s["copies"] if c in w.tasks]
    m = w.messages.get(ref)
    if not isinstance(m, dict):
        return []
    return _seats_of(m.get("to")) + [t["to"] for t in w.tasks.values()
                                     if t.get("message") == ref or ref in t.get("joined", ())]


def sight_holds(w, as_seat, ref):
    """The holds `as_seat` holds that sight of the thread `ref` rests on, each to be brought up to date before sight is
    judged (§8.1, step 4: what is due comes first): a hold past its term or lease lets nothing be seen by it."""
    return {b for seat in _thread_seats(w, ref) for b in held_by(w, as_seat, seat)}


def sees_task(w, principal, as_seat, t, capacity=None):
    """A task is seen as its sender's seat; as a seat that may take it, its own or one that holds a hold that covers
    it; as the seat a custody of it was held as, now or before; as a seat that may witness it, by its role or in the
    capacity it names (§6.3, §12: the power to witness); as any seat of a principal a meter names as its recorder,
    which may record a cost on it (§1.5); and as any seat of the owner or of the principal that declared the role of
    its seat, which may assign it again once it is set aside (§4.5, §12)."""
    if as_seat == t["sender"] or at_seat(w, as_seat, t["to"]):
        return True
    from .rules import _carries
    if as_seat is not None and as_seat[0] in w.roles and _carries(w, as_seat, "witness", capacity):
        return True
    from .meters import records
    if principal == "owner" or (as_seat is not None and (records(w, principal)
                                                         or principal == w.roles[t["to"][0]]["declared_by"])):
        return True                                    # the owner, in no seat or any
    return any(c["principal"] == principal and custody_seat(w, t, c) == as_seat for c in t["custody"])


def sees_set(w, principal, as_seat, s, capacity=None):
    """A set is seen as the seat it was sent as; for an ask, as the seat it is served at or a member seat of its
    expected set, or one that holds either; for a set of copies, as any seat that sees one of its copies, in the
    capacity the act names. The seats of an ask's escalation see it only once the escalation puts it to them (§4.7)."""
    if as_seat is None:
        return False
    if as_seat == s["sender"]:
        return True
    if s["expected"] is not None:
        m = w.messages.get(s["message"])
        asked = _seats_of(m.get("to") if isinstance(m, dict) else None)
        return any(at_seat(w, as_seat, x) for x in list(s["expected"]) + asked)
    return any(sees_task(w, principal, as_seat, w.tasks[c], capacity) for c in s["copies"] if c in w.tasks)


def sees_message(w, principal, as_seat, mid, capacity=None):
    """A message is seen as the seat it was said as; as a seat it is to, or one that holds it; as a seat of its
    audience; and as any seat that sees a task it opened or joined (§4.2: a copy's stakeholders may read its
    message), in the capacity the act names. An ask's message is to the seat it is served at: its members see the ask,
    and not its message."""
    m = w.messages[mid]
    if as_seat is None:
        return False
    if as_seat == m.get("author") or as_seat in m.get("audience", ()):
        return True
    if any(at_seat(w, as_seat, x) for x in _seats_of(m.get("to"))):
        return True
    return any((t.get("message") == mid or mid in t.get("joined", ())) and sees_task(w, principal, as_seat, t, capacity)
               for t in w.tasks.values())


def approvers(g):
    """Whose approval lets the gated act `g`, which waits on an approval gate `("approval", …)`, pass (§5): the
    principals the gate names; or, where it names no one, the scope's owner, never the act's author's principal
    (§6.3), so that no one's approval passes a gate that names no one on an act the owner made."""
    named = set(g["gate"][1])
    return named or ({"owner"} - {g.get("principal")})


def _sees(w, principal, as_seat, fid):
    """A fact that is no thread is seen by the same rule, as the seat an act is made as: a hold, as the seat that holds
    it or the seat it is a registration of, the seats that may release it; a gated act, as its author's seat, which
    may apply or revoke it, and, as any seat they attend, by the principals whose approval passes an approval gate
    `("approval", …)` (`approvers`), or else by the scope's owner, an act that waits on a bare approval or on a judged
    clause among them; and by no one else for a plan, which its author's `apply` alone passes, or for an act that waits
    on a set, which the set's close passes (§5); a grant, by its grantor and its grantee, which act on it as any seat
    they attend; a record, by its author, its witness and its audience. None, for an id that names nothing."""
    if fid in w.bindings:
        b = w.bindings[fid]
        return as_seat is not None and (b["holder"] == as_seat
                                        or (b["holder"] == principal and (b["role"], b["region"]) == as_seat))
    if fid in w.gated:
        g = w.gated[fid]
        gate = g.get("gate")
        witnesses = approvers(g) if isinstance(gate, tuple) and gate[0] == "approval" else {"owner"}
        if g.get("kind") == "plan" or (isinstance(gate, tuple) and gate[0] == "set"):
            witnesses = ()                            # §5: no approval passes a plan, or an act after a set
        return (principal == g.get("principal") and as_seat == g.get("as_seat")) or principal in witnesses
    grant = getattr(w, "powers", {}).get(fid)
    if grant is not None:
        return principal in (grant["grantor"], grant["grantee"])
    f = next((f for f in w.evidence if f.get("id") == fid), None)
    return f is not None and (principal in (f.get("author"), f.get("witness")) or as_seat == f.get("author")
                              or as_seat in f.get("audience", ()) or principal in f.get("audience", ()))


def sees_thread(w, principal, as_seat, ref, capacity=None):
    """Whether a principal, as the seat it is made as and in the capacity it names, may see the thread `ref` names: a
    task, a set or a message, as above. True for an id that names no thread, which is judged as one."""
    if ref in w.tasks:
        return sees_task(w, principal, as_seat, w.tasks[ref], capacity)
    if ref in w.sets:
        return sees_set(w, principal, as_seat, w.sets[ref], capacity)
    if isinstance(w.messages.get(ref), dict):
        return sees_message(w, principal, as_seat, ref, capacity)
    return True


def counted_as(w, principal, asserted=None):
    """What the guards on a rate or a share count an act's author as: its principal, or, where the charter names an
    attribute of identity, the principal together with the value asserted for the act. No value, an empty one
    included, is none. Two principals are never one, whatever is asserted for them."""
    attr = w.counts.get("count_by")
    value = asserted.get(attr) if attr and asserted else None
    return (principal, value) if value not in (None, "") else principal


# ---- send ----
def recorded_under(w, principal, as_seat, id):
    """What an act under `id`, by this principal as this seat, recorded, or None: a retry is answered with it before
    anything else is decided (§8.1, step 2; §9, clause 3)."""
    return w.ids.get((principal, as_seat, id)) if id else None


def made_as_unless_retried(w, principal, as_seat, kw):
    """What a send with a budget, or one under a judged clause, does first, as a plain send does (`send`): a retry under
    its id is answered before anything else and records nothing, what is due included (§8.1, step 2; §9, clause 3);
    any other send checks the seat it is made as, and then records what has fallen due on its author's own chain and on
    what it names."""
    if recorded_under(w, principal, as_seat, kw.get("id")):
        return
    attends(w, principal, as_seat)
    about = kw.get("about")
    sight = sight_holds(w, as_seat, about) if about is not None else set()   # §8.1 step 4: what its sight rests on
    apply_due(w, {("principal", principal)} | {x for x in (about, kw.get("capacity")) if x} | sight)


def _looked_up(w, seats):
    """§6.6, §8.1: the lookup of each address an act names, once and in the act's order. What is no seat names none
    (§4.7), and a seat of a role that is not declared is a lookup that missed, refused with the nearest declared
    names."""
    from .names import nearest
    for seat in seats:
        _seats_only(w, [seat])
        if seat[0] not in w.roles:
            w.refuse("undeclared", name=seat[0], candidates=nearest(seat[0], w.roles))


def _made_as(w, principal, as_seat, *named):
    """§8.1, steps 3 and 4, as an act's making takes them: an act made as a seat its author does not attend records
    nothing; then what has fallen due on its author's own chain, and on each fact the act names, its capacity among
    them, is recorded first."""
    attends(w, principal, as_seat)
    sight = {b for x in named if x for b in sight_holds(w, as_seat, x)}   # and the holds its sight of a thread rests on
    apply_due(w, {("principal", principal)} | {x for x in named if x} | sight)


def _made_as_attended(w, principal, as_seat, *named):
    """§8.1, steps 3 and 4, as `_made_as` takes them, then the seat again: what fell due on the way may have ended the
    registration by which its author attended it, and the act is then refused `not_holder`."""
    _made_as(w, principal, as_seat, *named)
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)


def _in_capacity(w, capacity, as_seat):
    """§2, §8.1 step 5: a send in a capacity names a live hold of the seat it is made as; one under a hold that has
    ended is refused, a send to one seat or to a selection alike."""
    if capacity and (capacity not in w.bindings or not w.bindings[capacity]["live"]
                     or w.bindings[capacity]["holder"] != as_seat):
        w.refuse("capacity_ended")


def judge_send(w, principal, as_seat, to, content, id=None, copies=1, line=None, deadline=None, about=None,
               gate=None, capacity=None, default="stop", rest="cancel", reply_by=None, asserted=None, parent=None,
               turn=None, expires=None, budgeted=False, budget_part=None):
    # §8.1: the id first; then the seat acted as; the lookups; the act's own shape; its parent and turn (§10); the
    # guards on messages (repeats, rate, burst, the limit for a pair); the caps; and, for a send with a budget, the
    # budget (`meters.send_under`). Admission stops at the first that refuses.
    digest = _digest(to, content, copies, about)       # what was said, about what: the state a witness judges
    act_digest = _digest(to, content, copies, about, line, deadline, gate, default, rest, reply_by, expires, turn, parent,
                         capacity, budget_part)            # §1.1, §8.1 step 2: the digest of the whole act, for its id
    known = recorded_under(w, principal, as_seat, id)   # §9 clause 3: the principal and the seat
    if known and w.sw["id_first"]:
        if known[0] != act_digest:
            w.refuse("id_conflict", recorded=known[2])    # an author that retries may reword: it is told what landed
        return dict(known=known)
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    sender_key = counted_as(w, principal, asserted)   # a task counts, until it ends, as the act that opened it was counted
    _looked_up(w, [to])                               # an exact lookup that missed answers with candidates
    if about is not None and about not in w.tasks and about not in w.sets and about not in w.messages:
        # §4.3: a message is about a task, a set or a message; about any other fact it may see, refused `not_a_thread`,
        # and about one it may not see, as about an id that names nothing (§8.1, whose before what)
        w.refuse("not_a_thread" if _sees(w, principal, as_seat, about) else "no_such_fact", about=about)
    if about is not None and not sees_thread(w, principal, as_seat, about, capacity):
        w.refuse("no_such_fact", about=about)           # §4.3, §8.1: a thread its sender may not see, as no fact
    _in_capacity(w, capacity, as_seat)
    if isinstance(gate, tuple) and gate[:1] == ("approval",) and len(gate) > 2 and gate[2] not in APPROVALS:
        from .names import nearest                    # §5, §6.3: an approval's mode is one of a closed few
        w.refuse("undeclared", name=gate[2], candidates=nearest(gate[2], list(APPROVALS)))
    joins = False                                     # a message joins a task only by one of its parties, to the other
    if about and w.sw["message_kind"] and about in w.tasks and w.tasks[about]["open"]:
        side = _party(w, w.tasks[about], principal, as_seat)
        other = {"sender": w.tasks[about]["to"], "custodian": w.tasks[about]["sender"]}.get(side)
        joins = side is not None and to == other
    if joins and (copies != 1 or line):               # §4.7: a joined message takes no copies and no line
        w.refuse("joined_takes_no_copies")
    if not joins:                                     # the act's own shape, before its parent
        role = w.roles.get(to[0])
        upper = role["places"][1] if role is not None and isinstance(role["places"], tuple) else (None if role is not None and role["places"] == "any" else (role or {}).get("places"))
        if copies < 1:
            w.refuse("no_copies")                     # §4.7: an address is given at least one task
        if copies > 1 and (role is None or (upper is not None and upper < copies)):
            w.refuse("more_copies_than_places")       # two copies at a seat with one place could never both be taken
        if line and copies == 1:
            w.refuse("line_over_one_copy")
        _line_within(w, line, copies)
    parent = None if joins else _parent(w, principal, as_seat, parent, turn, budget=budgeted)   # a joined message opens no task

    decided = {}

    def guards():
        if not joins:
            _repeats(w, as_seat, [to], (content, about), retry=bool(known))
        # the rate, the burst and the pair count a joined message as any message (§4.3); an answer counts against nothing
        decided["sent"] = G.message(w, sender_key, principal, as_seat, [to], reach=copies)
        if not joins:                                 # what is open: only a send that opens a task is counted or gated
            for_ = [f for f in w.__dict__.get("_for", []) if f != sender_key]   # §10: and each it is made for
            positions, why, whose = G.place(w, sender_key, [to] * copies, for_)
            if why:
                w.refuse(why, sender=whose or sender_key, to=to)   # the unit whose share is full, where one is
            decided.update(positions=positions, units=[sender_key] + for_)

    if not w.sw["id_first"]:
        guards()
    if known:
        if known[0] != act_digest:
            w.refuse("id_conflict", recorded=known[2])    # an author that retries may reword: it is told what landed
        return dict(known=known)
    if w.sw["id_first"]:
        guards()
    return dict(principal=principal, as_seat=as_seat, to=to, content=content, id=id, digest=digest, act_digest=act_digest, copies=copies,
                line=line, deadline=deadline, about=about, gate=gate, capacity=capacity, default=default, rest=rest,
                reply_by=reply_by, joins=joins, sender_key=sender_key, cause=parent, expires=expires, turn=turn,
                **decided)


def _registration(w, principal, seat):
    """The registration a principal acts under at a seat: its own, or, at a seat that parties hold, its registration of
    the agent's seat that holds it (§4.6: a turn belongs to the registration that pulls it)."""
    b = _binding(w, principal, seat)
    if b is not None and not isinstance(b["holder"], str):
        b = _binding(w, principal, b["holder"])
    return b


def _open_turns(w, reg, seat):
    line = w.counts.get("turn_line", 3600)
    from .holds import _covers_seat                  # §4.6: open at the registration's seat and every seat it covers
    return [k for k, tu in w.__dict__.get("turns", {}).items() if k[0] == (reg["id"], reg["gen"]) and tu["open"]
            and w.now < tu["opened"] + line and _covers_seat(w, reg, seat)]


def _parent(w, principal, as_seat, parent, turn, budget=False):
    """The task a send is made under, for its budget and the guard on hops (§1.5, §6.7, §10). The text's form
    (`turn`): a send made in a turn names it, which only the registration that pulled it may (§4.6); its parent is the
    task that turn fetched, whether or not its author still holds it; where it fetched several the send names which;
    a send in a turn that has ended is refused, as a pull is; a send that names no turn has no parent. A budget is
    drawn only on a parent its author still holds, acting as the seat that holds it. A form the text does not take
    (`named`): the send names its parent."""
    if w.counts.get("parent_by", OWNER["parent_by"]) == "turn":
        reg = _registration(w, principal, as_seat)
        form = w.counts.get("turn_while_open", OWNER["turn_while_open"])    # §10: `say` is the text's; `free` and `required` are not
        if turn == "none":                               # the act says that it is under no turn: no parent
            if parent is not None:
                w.refuse("parent_without_turn", task=parent)
            if form == "required" and reg is not None and _open_turns(w, reg, as_seat):
                w.refuse("turn_unnamed", open=_open_turns(w, reg, as_seat))
            return None
        if turn is None:
            if parent is not None:
                w.refuse("parent_without_turn", task=parent)   # a parent comes from a turn, and from nothing else
            if form in ("say", "required") and reg is not None and _open_turns(w, reg, as_seat):
                w.refuse("turn_unnamed", open=_open_turns(w, reg, as_seat),   # the fix names both ways
                         fix=["name one of the open turns"] + (["say turn: none"] if form == "say" else []))
            return None
        key = ((reg["id"], reg["gen"]), turn) if reg else None
        tu = w.__dict__.get("turns", {}).get(key)
        if tu is None:
            w.refuse("no_such_turn", turn=turn)           # a turn's name is the registration's that pulled it
        if not tu["open"] or w.now >= tu["opened"] + w.counts.get("turn_line", 3600):
            w.refuse("turn_ended", turn=turn)
        fetched = [x for x in tu.get("fetched", []) if x in w.tasks]
        if parent is not None and parent not in fetched:
            w.refuse("not_fetched", task=parent)
        if parent is None and len(fetched) > 1:
            w.refuse("parent_unnamed", fetched=fetched)   # the send says which
        parent = parent if parent is not None else (fetched[0] if fetched else None)
        if parent is None:
            return None
        if budget:
            _holds_parent(w, principal, as_seat, parent)
        hops = w.counts.get("hops")
        if hops is not None and _depth(w, parent) + 1 > hops:
            w.refuse("hops", limit=hops)
        return parent
    if parent is None:
        return None
    _holds_parent(w, principal, as_seat, parent)
    hops = w.counts.get("hops")
    if hops is not None and _depth(w, parent) + 1 > hops:
        w.refuse("hops", limit=hops)
    return parent


def _holds_parent(w, principal, as_seat, parent):
    t = w.tasks[parent]
    c = _custodian(t)
    seat = custody_seat(w, t, c) if c else t["to"]
    if not t["open"] or c is None or c["principal"] != principal or as_seat != seat:
        w.refuse("not_custodian", task=parent)        # the runtime that took it, acting as the seat that holds it


def _depth(w, tid):
    n, t = 1, w.tasks.get(tid)
    while t is not None and t.get("cause"):
        n, t = n + 1, w.tasks.get(t["cause"])
    return n


def _line_within(w, line, n):
    """§4.7: a line whose number is above the copies, or above the expected set, could never be crossed."""
    k = line.get("n") if isinstance(line, dict) else None
    if isinstance(k, int) and k > n:
        w.refuse("line_past_copies", n=k, of=n)
    if isinstance(k, int) and k < 1:
        w.refuse("line_below_one", n=k)               # a line of no number is `none`


def _repeats(w, as_seat, tos, digest, retry=False):
    """The same message, from the same seat to the same address, sent within 24 hours and still unattended: refused."""
    window = w.counts.get("repeats", G.DAY)
    for t in w.tasks.values():
        if (t["open"] and t["sender"] == as_seat and t["to"] in tos and t.get("repeat_key") == digest
                and not t["attended"] and t["opened"] > w.now - window):
            if retry:
                w.outside["retry_refused"] = True     # a retry refused though its first attempt landed
            w.refuse("repeat", task=t["id"])
    for gid, g in getattr(w, "gated", {}).items():    # §6.7: a send that waits at its gate counts from its admission
        tos_g = g["to"] if isinstance(g["to"], tuple) and g["to"] and isinstance(g["to"][0], tuple) else (g["to"],)
        if (g["state"] == "waiting" and g["as_seat"] == as_seat and set(tos_g) & set(tos)
                and (g["content"], g["about"]) == digest and g.get("admitted_at", 0) > w.now - window):
            w.refuse("repeat", gated=gid)


def read_again(w, g, gid, repeats=True):
    """§5: at every pass, before the pass is recorded, the capacity the act named and then the repeats guard, the act
    itself left out. What either stops ends the act, and its author is told. Says whether the act may pass. A plan's
    pass reads the repeats guard among its selection's own checks (§8.1), and so not here."""
    cap = g.get("capacity")
    why = None
    gr = getattr(w, "powers", {}).get(g.get("grant"))
    if w.sw["recheck_at_pass"] and gr is not None:
        from .grants import bring_due, confers
        bring_due(w, gr)
        if not confers(w, gr, "send"):
            why = "capacity_gone"
    if w.sw["recheck_at_pass"] and cap in w.bindings and not w.bindings[cap]["live"]:
        why = "capacity_gone"
    if why is None and repeats:
        was, g["state"] = g["state"], "passing"
        tos = list(g["to"]) if isinstance(g["to"], tuple) and g["to"] and isinstance(g["to"][0], tuple) else [g["to"]]
        try:
            _repeats(w, g["as_seat"], tos, (g["content"], g["about"]))
        except Refused as r:
            why = r.code
        g["state"] = was
    if why:
        g["state"] = "ended"
        w.entry(PLANE, ("end", gid, why))
        w.serve(g["as_seat"], "ending", gid)
        ended_with(w, gid, why)
    return why is None


def ended_with(w, gid, code):
    """§5: the record of a plan whose act ended keeps the code it ended with; the act's own state stays `ended`."""
    for p in getattr(w, "plans", {}).values():
        if p["gid"] == gid:
            p["code"] = code


def _expiry(w, expires, deadline):
    """§5: when a gated act expires: at the time its author stated as its expiry, or else at the deadline it stated
    for what it would open, or else after 24 hours."""
    return expires if expires is not None else deadline if deadline is not None else w.now + 86400


def commit_send(w, v):
    if "known" in v:
        return v["known"][2]
    G.count(w, v.get("sent"))                         # counted when admitted, gated or not
    if v["gate"]:                                     # gated: recorded, and not in effect
        gid = _made(w, "g")
        named_no_one = v["gate"][:2] == ("approval", set()) and v["gate"][2:] in ((), ("distinct",))
        waits = "approval" if named_no_one else v["gate"]   # §5: a gate that names no one, in the default mode, says `approval`
        gated_entry = w.entry(v["as_seat"], ("send", v["to"]), outcome="gated", waits=waits, **_said(v.get("turn")))
        w.gated[gid] = dict(v, id_=gid, state="waiting", expires=_expiry(w, v.get("expires"), v["deadline"]),
                            admitted_at=w.now, task_deadline=_deadline(w, v["deadline"]))   # §4.2: from admission
        if v["id"]:                                   # §9 clause 3: a gated act is remembered from its admission
            w.ids[(v["principal"], v["as_seat"], v["id"])] = (v.get("act_digest", v["digest"]), "gated", gid)
        gated_entry["effects"].append(dict(kind="gated act", id=gid))
        _receipt(w, gid, "gated")
        return gid
    if v["joins"]:
        return _join(w, v)
    ref = _open(w, v)
    _receipt(w, ref, "admitted")
    return ref


def _receipt(w, ref, outcome):
    """§8.1 step 2: the outcome recorded with the act, which a retry under its id is answered with."""
    if ref is not None and not isinstance(ref, list):
        w.__dict__.setdefault("outcomes", {}).setdefault(ref, outcome)


def root(w, ref):
    """§4.7, §13: the one id a receipt names for what an act opened or holds. The model holds the copies a send opened
    with no line, at one seat, across a selection or at a plan's apply, as the list of their tasks; their root is the
    message they carry. Any other ref is its own, and so is the list in a world that keeps no message as a kind of fact
    (H2's), where the copies carry their content and have no root to name."""
    if not isinstance(ref, list):
        return ref
    return w.tasks[ref[0]].get("message", ref)


def _became(w, gid, ref):
    """§8.1 step 2: a gated act, once it passed, is recorded under the id it was made under as what its pass opened,
    `ref`, so that a retry under that id is answered with it, and another act under it is refused naming it."""
    for key, (digest, kind, recorded) in list(w.ids.items()):
        if recorded == gid:
            w.ids[key] = (digest, kind, ref)


def _said(turn):
    """§1.1, §10: what an act that opens a task said of its turn, a turn's name or `none`, is in its entry's
    `declared`; an act that said nothing of it states nothing."""
    return {} if turn is None else {"turn": turn}


def _say(w, author, to, about, content):
    """Record what was said, once."""
    if not w.sw["message_kind"]:
        return None
    mid = _made(w, "m")                                # §9 clause 3: never made twice
    w.messages[mid] = dict(author=author, to=to, about=about, content=content)
    return mid


APPROVALS = ("distinct", "named")                    # §6.3: who an approval gate asks: a distinct witness, or one it names


TASK_DEADLINE = 14 * 86400                             # §4.2: a task's deadline where its kind states none, fourteen days


def _deadline(w, deadline):
    return deadline if deadline is not None else w.now + w.counts.get("task_deadline", TASK_DEADLINE)


def _new_task(w, v, to, message, parent=None, gated=None):
    tid = "t%d" % (len(w.outside["task_ids"].get("_n", [])) + 1)
    w.outside["task_ids"].setdefault("_n", []).append(tid)
    task = dict(id=tid, to=to, sender=v["as_seat"], sender_principal=v["principal"], thread=v["about"] or tid,
                about=v["about"], parent=parent, places=1, deadline=v.get("task_deadline") or _deadline(w, v["deadline"]), open=True, ending=None, by=None,
                custody=[], hands={}, attended=False, closes=0, content_digest=v["digest"], capacity=v["capacity"],
                paused=None, joined=[], answers={}, counted_at_close=None,
                opened=w.now, first_deadline=v.get("task_deadline") or _deadline(w, v["deadline"]), paused_total=0, ended_at=None,
                repeat_key=(v["content"], v["about"]),
                sender_key=v.get("sender_key", v["principal"]), units=list(v.get("units") or [v.get("sender_key", v["principal"])]),
                gated=gated, cause=v.get("cause"),
                turn_claim=v.get("turn"))                 # §10: what the act said of its turn, a field an owner's rule may read
    if message is not None:
        task["message"] = message
    else:
        task["content"] = v["content"]
    w.tasks[tid] = task
    w.counts[("open", to)] = w.counts.get(("open", to), 0) + 1
    if not gated:
        w.serve(to, "task", tid)                      # a gated task is served when it starts (guards.start_gated)
    else:
        w.entry(PLANE, ("gated", tid, gated))
    return tid


def _open(w, v, seats=None, passing=False):
    """At a gated act's pass, a plan's apply among them (`passing`), what it opens is its own author's act, whoever let
    it pass: recorded as the seat the act was made as, in the capacity it named, which a plan's apply is made in; and
    under a grant its `send` records for whom (§1.1, §2, §5, §10)."""
    if not (v.get("id_") or passing):
        return _open_now(w, v, seats)
    was = tuple(w.__dict__.get(k) for k in ("_author", "_seat", "_capacity", "_agent_seat"))
    cap = (v.get("capacity") or v.get("grant")) if v.get("id_") else w.__dict__.get("_capacity")
    w._author, w._seat, w._capacity, w._agent_seat = v["principal"], v["as_seat"], cap, None
    held = getattr(w, "powers", {}).get(cap) if isinstance(cap, str) else None
    try:
        return _open_now(w, v, seats, for_=held["grantor"] if held else None)
    finally:
        w._author, w._seat, w._capacity, w._agent_seat = was


def _open_now(w, v, seats=None, for_=None):
    """One entry: the message, a task at each address, and a set where a line closes them together. A plan's apply
    declares the plan it applies; under a grant, the entry declares last for whom it is made (§1.1)."""
    seats = seats or (list(v["to"]) if v.get("selection") else [v["to"]] * v["copies"])   # a selection: each address
    positions = v.get("positions")
    if v.get("id_"):
        w.outside.setdefault("passes", []).append((w.G, v["id_"]))   # P5 holds within one generation of the space
    if v.get("id_") or positions is None:             # at a gated act's pass, every measure is read again (§5), each
        positions, why, _ = G.place(w, v["sender_key"], seats, v.get("units", [])[1:])   # share it counted against too
        if why:
            v["state"] = "ended"                      # a line that refuses fails at the pass: the act ends, and its
            w.entry(PLANE, ("end", v["id_"], why))    # author is told
            w.serve(v["as_seat"], "ending", v["id_"])
            return None
    sent = w.entry(v["as_seat"], ("send", v["to"]), **({"selection": v["selection"]} if v.get("selection") else {}),
                   **({"plan": v["plan"]} if v.get("plan") else {}), **_said(v.get("turn")))
    if for_ is not None:
        sent["declared"].append(["for", for_])
    mid = _say(w, v["as_seat"], v["to"], v["about"], v["content"])
    sid = None
    if v["line"]:
        sid = _made(w, "s")
        w.sets[sid] = dict(id=sid, sender=v["as_seat"], sender_principal=v["principal"], message=mid, copies=[],
                           line=v["line"], expected=None, default=v["default"], rest=v["rest"], deadline=v.get("task_deadline") or _deadline(w, v["deadline"]),
                           open=True, ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None,
                           opened_at=w.now)
    tids = [_new_task(w, v, to, mid, parent=sid, gated=why) for to, why in zip(seats, positions)]
    if v.get("declared_kind"):                        # §5, §6.6: a send of a declared kind, stamped as it opens
        from .names import stamp
        for tid in tids:
            stamp(w, tid, v["declared_kind"])
    if v.get("id_") and v["id_"] in getattr(w, "meters", {}).get("budgets", {}):
        held = w.meters["budgets"].pop(v["id_"])      # §1.5: at the pass each task carries the budget drawn at admission
        for tid in tids:
            w.meters["budgets"][tid] = dict(parent=held["parent"], amounts=dict(held.get("each", held["amounts"])),
                                            source=dict(held.get("source", {})))
    sent["effects"] += ([dict(kind="message", id=mid)] if mid else []) + [dict(kind="task", id=x) for x in tids] \
        + ([dict(kind="set", id=sid)] if sid else [])    # §1.1: every fact the entry made
    if sid:
        w.sets[sid]["copies"] = tids
    opened = sid or (tids[0] if len(tids) == 1 else tids)   # its set under a line, its one task, or its copies
    ref = root(w, opened)                             # by one id: the root of several copies (§4.7)
    if v.get("id_"):                                  # §8.1 step 2: what a gated act became carries its recorded outcome
        _receipt(w, ref, "gated")
        _became(w, v["id_"], ref)
    if v.get("id_") and v.get("wake_asked"):          # §8.4 rule 7: a wake asked on a gated send is decided at its pass
        from .wakes import decide_at_pass
        decide_at_pass(w, v, sid or tids[0])
    if v["id"]:
        w.ids[(v["principal"], v["as_seat"], v["id"])] = (v.get("act_digest", v["digest"]), "task", ref)
        w.outside["task_ids"].setdefault((v["principal"], v["as_seat"], v["id"]), []).append(ref)
    if v["capacity"]:
        work(w, v["capacity"])
    w.outside["took_effect"].append(dict(act="send", task=sid or tids[0], capacity_live=(not v["capacity"]) or w.bindings[v["capacity"]]["live"]))
    return opened


def _join(w, v):
    """A message about an open task, by one of its two parties: it opens no task."""
    t = w.tasks[v["about"]]
    side = _party(w, t, v["principal"], v["as_seat"])
    landed = False
    if side == "custodian":
        if _landed(w, t, v["principal"]) is None:     # a holder of the seat lands the take first (§8.4 rule 3),
            side = "waiting"                          # recorded before the act; held by another: it joins, and waits
        else:
            landed = True
    w.entry(v["as_seat"], ("send", "about", t["id"]))
    if landed:
        _acted(w, t, v["principal"])
    other = t["sender"] if side in ("custodian", "waiting") else t["to"]   # §4.1: the envelope holds the party it is to
    mid = _say(w, v["as_seat"], other, t["id"], v["content"])
    t["joined"].append(mid)
    if side == "custodian":
        c = _custodian(t)
        c["taken_on"], t["attended"] = True, True     # the addressee's first message about a task lays the debt
        work(w, c["binding"])
        w.serve(t["sender"], "joined", mid)
        if v["reply_by"] is not None:                 # a question back: the task's own clock stops
            at = t["paused"]["at"] if t["paused"] else w.now   # a later question replaces the time to reply by
            room = None
            if w.sw["pause_bounded"] and t["first_deadline"] is not None:
                room = (t["first_deadline"] - t["opened"]) - t["paused_total"]
            if room is None:                          # `rev`: the revision of the question, which orders its clock (§8.2)
                t["paused"] = dict(at=at, until=v["reply_by"], rev=w.rev)
            elif room > 0:
                t["paused"] = dict(at=at, until=min(v["reply_by"], at + room), rev=w.rev)
            # past its own length a question is a message, and stops no clock
    elif side == "waiting":
        w.serve(t["sender"], "joined", mid)             # the addressed seat's message, to the sender
    else:
        w.serve(t["to"], "joined", mid)
        _resume(w, t)                                 # the sender's reply ends the pause
    return mid


def _resume(w, t, at=None):
    if t["paused"]:
        at = max(w.now if at is None else at, t["paused"]["at"])   # a time to reply by already past stopped no clock
        if t["deadline"] is not None:
            t["deadline"] += at - t["paused"]["at"]   # the time was the sender's
        t["paused_total"] += at - t["paused"]["at"]
        t["paused"] = None


def send(w, principal, as_seat, to, content, **kw):
    w = w.clone()
    if recorded_under(w, principal, as_seat, kw.get("id")):   # §8.1 step 2 before step 4: a retry is answered first
        return w, commit_send(w, judge_send(w, principal, as_seat, to, content, **kw))
    _made_as(w, principal, as_seat, kw.get("about"), kw.get("capacity"))   # §8.1 step 3, then step 4
    return w, commit_send(w, judge_send(w, principal, as_seat, to, content, **kw))


def count_by(w, by, attr):
    """The space names the attribute of identity that its guards count by. It never reaches `distinct_from`."""
    w.counts["count_by"] = attr
    w.entry(by, ("rule", "count_by", attr))


SELECTION_CAP = 10000                                  # the default line on a selection's size (§6.7); an owner's limit sets another


def selection_digest(seats):
    return "sel:%d" % hash(tuple(seats))


_UNREAD = object()


def send_each(w, principal, as_seat, seats, content, line=None, deadline=None, default="stop", rest="cancel", asserted=None,
              counted=False, turn=None, parent=None, fixed=_UNREAD, budget=None, clause=None, copies=1, about=None,
              capacity=None, plan=None):
    """One message, and a task at each address of a selection: an explicit list, frozen by digest, applied as exactly that.
    It may name a capacity, as a send to one seat may (§2); it states no copies but one, and is about no fact (§4.7).
    At a plan's pass the capacity is the plan's: it was looked up when the plan was made, and the pass has read it
    again as a gated act's is (§5), so nothing due on it is applied here, and it is not looked up again; and its `send`
    declares the plan's digest, `plan` (§1.1)."""
    w = w.clone()
    passing = fixed is not _UNREAD                    # a plan's pass, which fixed its parent and turn when it was made
    named = None if passing else capacity             # the capacity this act itself names: none at a plan's pass
    _made_as_attended(w, principal, as_seat, named)   # §8.1 step 3, then step 4, then the seat again
    _looked_up(w, seats)                              # §8.1: the lookups, after the seat acted as
    _in_capacity(w, named, as_seat)
    if about is not None:                                # a joined message joins one task, and a selection opens many
        w.refuse("about_on_a_selection")
    _each_once(w, seats)                              # a selection is a set of seats
    if not seats:
        w.refuse("empty_selection")                      # §4.7: a selection of no seats is refused
    cap = w.counts.get("selection_cap", SELECTION_CAP)
    if len(seats) > cap:
        w.refuse("selection_cap", cap=cap, size=len(seats))   # refused whole: no part of a selection is sent
    if copies != 1:
        w.refuse("copies_on_a_selection")                # §4.7: copies above one are for a send to a single seat
    if line and len(seats) == 1:
        w.refuse("line_over_one_copy")                   # a selection of one seat is one copy (§4.7)
    if line:
        _line_within(w, line, len(seats))
    # §10: a send to a selection opens tasks, so its turn is read as any such act's; a plan's apply does not read it again
    cause, said = (_parent(w, principal, as_seat, parent, turn, budget=bool(budget)), turn) if fixed is _UNREAD else fixed
    unit = counted_as(w, principal, asserted)
    _repeats(w, as_seat, list(seats), (content, None))
    sent = G.message(w, unit, principal, as_seat, list(seats), again=counted)   # each address; a plan's apply reads again
    for_ = [f for f in w.__dict__.get("_for", []) if f != unit]   # §10: and each it is made for
    positions, why, whose = G.place(w, unit, list(seats), for_)   # each address's cap and share; refused whole past one
    if why:
        w.refuse(why, sender=whose or unit)               # the unit whose share is full, where one is
    v = dict(selection=selection_digest(seats), principal=principal, as_seat=as_seat, to=tuple(seats), content=content, id=None, digest=_digest(seats, content),
             copies=len(seats), line=line, deadline=deadline, about=None, gate=None, capacity=capacity, default=default,
             rest=rest, reply_by=None, joins=False, sender_key=unit, units=[unit] + for_, positions=positions, cause=cause,
             turn=said,
             **({"plan": plan} if plan else {}))
    G.count(w, sent)
    after = None
    if clause is not None:                            # §6.4: a judged clause in force covers it, as any send
        from .judged import cover
        after = cover(w, v, clause, principal)
    drawn = None
    if budget:                                        # §1.5: each task carries it; the send draws their sum, or nothing
        from .meters import draw
        drawn = draw(w, cause, budget, len(seats))
    if v["gate"]:                                     # gated: it waits, holding the sum; its pass opens each address
        gid = commit_send(w, dict(v, sent=None))
        if budget:
            from .meters import hold
            hold(w, gid, budget, drawn, len(seats))
        after(gid)
        return w, gid
    out = _open(w, v, seats=list(seats), passing=passing)
    if budget:
        from .meters import give
        give(w, out if isinstance(out, list) else (w.sets[out]["copies"] if out in w.sets else [out]), budget, drawn)
    if after is not None:
        after(out if not isinstance(out, list) else out[0])
    return w, out


def _carries_no_budget(w, budget):
    """§1.5: an ask carries no budget. It opens only its set, its members answer under their seats and get no tasks,
    so nothing of it holds a custody under which a cost could be recorded."""
    if budget:
        w.refuse("budget_without_task", budget=dict(budget))


def _seats_only(w, members):
    """§4.7: an ask's members, its escalation and what is added to it are seats; a principal's name is none."""
    for m in members:
        if not (isinstance(m, tuple) and len(m) == 2):
            w.refuse("undeclared", name=m, candidates=[])


def _each_once(w, seats):
    """§4.7: a selection, an expected set with its escalation, and what is added to one are sets of seats: none names
    a seat twice."""
    if len(set(seats)) != len(seats):
        w.refuse("selection_repeats")


def ask(w, principal, as_seat, to, content, expected, line, deadline=None, default="stop", asserted=None,
        escalation=None, turn=None, budget=None):
    """An ask: no copies. Each member is told, any member may answer, and a line closes it."""
    w = w.clone()
    _made_as_attended(w, principal, as_seat)          # §8.1 step 3, then step 4, then the seat again
    members = list(expected) + list(escalation or [])
    _seats_only(w, members)                           # §4.7: an expected set of seats, each once
    _each_once(w, members)
    _looked_up(w, [to] + list(expected))              # §6.6, §8.1
    _line_within(w, line, len(expected))
    cause = _parent(w, principal, as_seat, None, turn)   # §10: any act that opens a task takes its parent so
    sent = G.message(w, counted_as(w, principal, asserted), principal, as_seat, [to], reach=len(expected))   # each member
    _carries_no_budget(w, budget)                       # §8.1: a budget is checked last
    G.count(w, sent)
    w.entry(as_seat, ("ask", to), **_said(turn))
    mid = _say(w, as_seat, to, None, content)
    sid = _made(w, "s")
    w.sets[sid] = dict(id=sid, sender=as_seat, sender_principal=principal, message=mid, copies=[], line=line,
                       expected=list(expected), default=default, rest="cancel", deadline=_deadline(w, deadline), open=True,
                       escalation=list(escalation or []), opened_at=w.now, cause=cause,
                       ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None)
    w.serve(to, "ask", sid)
    return w, sid


def judge(w, key, principal, as_seat, to, content, **kw):
    w = w.clone()
    w.pending[key] = judge_send(w, principal, as_seat, to, content, **kw)
    return w


def commit(w, key):
    w = w.clone()
    return w, commit_send(w, w.pending.pop(key))


def post(w, principal, as_seat, audience, content, asserted=None):
    w = w.clone()
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    G.count(w, G.message(w, counted_as(w, principal, asserted), principal, as_seat, []))   # the rate; a post has no pair
    e = w.entry(as_seat, ("post",))
    fact = dict(kind="post", author=as_seat, audience=set(audience), content=content, rev=e["revision"], id=_made(w, "p"))
    (w.messages.__setitem__(fact["id"], fact) if w.sw["message_kind"] else w.evidence.append(fact))
    return w, fact["id"]


# ---- custody ----
def take_task(w, principal, tid, via="door", as_seat=None):
    """A take moves custody. At a door it lays no duty. An agent's own take is a taking on. Its caller checks the seat
    it is made as before anything is brought up to date; once what fell due is recorded, the take checks that seat
    again, first (§8.1)."""
    w = w.clone()
    apply_due(w, {("principal", principal), tid})
    if as_seat is not None:
        attends(w, principal, as_seat)                # what fell due on the way may have ended its attending
    t = w.tasks[tid]
    b = _binding(w, principal, t["to"])
    t["noes"], t["round"] = {}, set()                 # §8.4 rule 2: a take ends the round of hands and its noes
    if b is None and principal not in t.get("offers", ()):
        w.refuse("not_holder", task=tid)              # §8.1: whose before what state; a stranger learns no seat
    if not t["open"]:
        w.refuse("closed", ending=t["ending"])
    if t.get("gated"):
        w.refuse("gated", line=t["gated"])            # it has not started (§4.5)
    c = _custodian(t)
    if _is_custodian(w, t, c, principal):
        return admitted(w)                             # a repeated hand: taken once
    if c and principal in t.get("offers", ()):         # §3.3 rule 1: a transfer's offer, landed by its taker's take
        c["outcome"] = "handed"
        t["offers"].discard(principal)
        seat = None
        if b is None:                                  # no place at the task's seat: held as the seat it names,
            seat = as_seat                             # which the surface has checked it attends
            b = _binding(w, principal, as_seat)
        w.entry(seat or t["to"], ("take", tid, principal))   # made as the seat it names, which holds the custody
        _settled(w, b["id"], tid)
        t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=c["taken_on"], outcome=None,
                                 seat=seat))
        _void_records(w, t, principal)
        return w
    if c:
        w.refuse("taken", by=c["principal"])
    _one_copy_each(w, t, principal)
    w.entry(t["to"], ("take", tid, principal))
    _settled(w, b["id"], tid)
    on = via == "agent" and not isinstance(b["holder"], str)   # §4.4: only a take at a seat that parties hold takes on
    t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=on, outcome=None))
    _void_records(w, t, principal)
    if on:
        t["attended"] = True
    work(w, b["id"])
    return w


def _settled(w, bid, tid):
    """§8.4 rules 2 and 3: an act that takes a task under a door's registration ends the hand out for it there."""
    from .door import settle
    settle(w, bid, tid)


def _landed(w, t, principal):
    """§8.4 rule 3: an act by a holder of the task's seat on a task that nobody holds lands the take first, in the same
    step. Returns the custody, or None where the principal holds neither the task nor its seat."""
    c = _custodian(t)
    if c is not None:
        return c if _is_custodian(w, t, c, principal) else None
    b = _binding(w, principal, t["to"])
    if b is not None and t["open"] and t.get("gated"):
        w.refuse("gated", line=t["gated"])            # §4.5, §8.1: any act on a task that waits at a cap, one code
    if b is None or not t["open"]:
        return None
    _one_copy_each(w, t, principal)
    w.entry(t["to"], ("take", t["id"], principal))
    _settled(w, b["id"], t["id"])
    on = not isinstance(b["holder"], str)             # §4.4: at a seat that parties hold, its holder's act takes it on
    t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=on, outcome=None))
    if on:
        t["attended"] = True                          # and from then the task is open in the seat's name, as any take's
    _void_records(w, t, principal)
    return t["custody"][-1]


def _acted(w, t, principal):
    """The custodian's own act on the task (§4.5: `answer`, `refuse`, `release`, a report, a message about it), kept
    with the registration it was made under, so that only the turn's own runtime finishes a turn for the task."""
    c = _custodian(t)
    b = _registration(w, principal, custody_seat(w, t, c) if c and c["principal"] == principal else t["to"])
    if b is not None:
        t.setdefault("acts", []).append(dict(rev=w.rev, time=w.now, reg=(b["id"], b["gen"])))


def _one_copy_each(w, t, principal):
    """One principal takes one copy of what was said, however the take lands."""
    for other in w.tasks.values():
        if other["id"] != t["id"] and other.get("message") is not None and other.get("message") == t.get("message") \
                and other["to"] == t["to"] and principal in [x["principal"] for x in other["custody"] if x["outcome"] in (None, "closed") + FINAL]:
            w.refuse("one_copy_each")


def show(w, principal, tid):
    """A signal: a turn opened with the task in it."""
    w = w.clone()
    c = _custodian(w.tasks[tid])
    if c and c["principal"] == principal:
        c["shown"] = True
    return w


def take_on(w, principal, tid):
    """The seat's own act on the task: a report on it."""
    w = w.clone()
    t = w.tasks[tid]
    c = _landed(w, t, principal) if t["open"] else None
    if c is None:
        w.refuse("not_custodian", task=tid)           # neither its custodian nor a holder of its seat
    c["taken_on"], t["attended"] = True, True
    w.entry(_recorded_as(t, principal), ("report", tid))
    _acted(w, t, principal)
    work(w, c["binding"])
    return w


def answer(w, principal, ref, kind="answer", as_seat=None):
    """The reply that discharges: it ends a task, or counts in an ask."""
    w = w.clone()
    if ref not in w.tasks:                             # a set, or an id that names nothing
        sight = sight_holds(w, as_seat, ref) if ref in w.sets else set()   # §8.1 step 4: and what its sight rests on
        apply_due(w, {("principal", principal)} | sight)
        if as_seat is not None:
            attends(w, principal, as_seat)            # §8.1: the seat, once its own chain is brought up to date
        if ref not in w.sets or not sees_set(w, principal, as_seat, w.sets[ref]):
            w.refuse("not_custodian", task=ref)       # §8.1: whose before what, answered as a task it may not read
        apply_due(w, {ref})
        return _answer_ask(w, principal, w.sets[ref], kind, as_seat)
    apply_due(w, {("principal", principal), ref})
    if as_seat is not None:
        attends(w, principal, as_seat)                # §8.1: the seat again, before the task's own checks
    t = w.tasks[ref]
    if not t["open"]:                                  # late: recorded as evidence, and counts for nothing
        held = _held_as(w, t, principal)
        if held is None and _binding(w, principal, t["to"]) is None:
            w.refuse("not_custodian", task=ref)       # §8.1: of a task its author neither held nor could hold, as this seat
        w.entry(held or t["to"], ("answer", ref, "late"))
        (w.sets[t["parent"]]["late"] if t["parent"] else t.setdefault("late", [])).append(principal)
        return w
    c = _custodian(t)
    if not _is_custodian(w, t, c, principal) and (c or _binding(w, principal, t["to"]) is None):
        w.refuse("not_custodian", task=ref)           # §8.1: whose before what state, told as of a closed task
    if t.get("gated"):
        w.refuse("gated", line=t["gated"])
    if not _is_custodian(w, t, c, principal):         # an act by a holder on a task handed to it lands the take
        c = _landed(w, t, principal)                  # the take, an entry of its own before the act, as for any act
        c["shown"] = True
    e = w.entry(_recorded_as(t, principal), ("answer", ref, kind))
    _acted(w, t, principal)
    work(w, c["binding"])
    c["outcome"] = "answered"
    t["attended"] = True
    said_as = e["author"]["seat"] or t["to"]           # §4.1: its author is the seat it was said as, as the entry's
    mid = _say(w, said_as, t["sender"], ref, kind)
    if mid is None:
        w.evidence.append(dict(kind="answer", task=ref, author=principal, id=_made(w, "a"), audience={t["sender"]}))
    else:
        w.messages[mid].update(id=mid, audience={t["sender"]}, kind="answer")
        t["joined"].append(mid)                       # §4.3: an answer is a joined message that also discharges,
        w.serve(t["sender"], "joined", mid)           # served to the other party by notice
    _end(w, t, "completed", "answer", PLANE)
    return w


def _answer_ask(w, principal, s, kind, as_seat=None):
    if s["expected"] is None:
        w.refuse("answer_a_copy")                      # a set of copies is answered on a copy
    member = as_seat in s["expected"] and acts_as(w, principal, as_seat)   # §4.7: as a member seat it attends
    if not member:
        w.refuse("not_asked")
    if not s["open"]:
        w.entry(as_seat or principal, ("answer", s["id"], "late"))
        s["late"].append(principal)
        return w
    w.entry(principal, ("answer", s["id"], kind))
    s["answers"][principal] = kind                     # a later answer replaces the earlier one, until the close
    _set_progress(w, s)
    return w


def complete(w, principal, tid, as_seat=None):
    """A completion report on work that was taken on. Made as a seat, it checks that seat again once what fell due
    on its way is recorded, before the task's own checks (§8.1)."""
    w = w.clone()
    apply_due(w, {("principal", principal), tid})
    if as_seat is not None:
        attends(w, principal, as_seat)
    t = w.tasks[tid]
    c = _custodian(t)
    if not t["open"]:                                  # the set closed first: recorded, and counts for nothing
        held = _held_as(w, t, principal)
        if held is None:
            w.refuse("not_custodian", task=tid)       # §8.1: of a task its author never held as this seat
        w.entry(held, ("complete", tid, "late"))
        return w
    c = _landed(w, t, principal)
    if c is None:
        w.refuse("not_custodian", task=tid)           # neither its custodian nor a holder of its seat
    c["outcome"] = "reported"                         # §4.5: a completion report completes, taken on or not
    c["taken_on"] = True
    w.entry(_recorded_as(t, principal), ("complete", tid, "report"))
    _acted(w, t, principal)
    work(w, c["binding"])
    _end(w, t, "completed", "report", PLANE)
    return w


def release_task(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    c = _landed(w, t, principal) if t["open"] else None
    if c is None:
        w.refuse("not_custodian", task=tid)           # neither its custodian nor a holder of its seat
    t["releases"] = t.get("releases", 0) + 1         # §4.5: counted towards the line of 12, however it is made
    if True:
        c["outcome"] = "released"                      # the task is back at its seat, with the plane
        w.entry(_recorded_as(t, principal), ("release", tid))
        _acted(w, t, principal)
        work(w, c["binding"])
    return w


def refuse_task(w, principal, tid, reason="declined", via="act"):
    w = w.clone()
    if reason not in ("declined", "failed", "gone"):
        w.refuse("reason_class", reason=reason)       # §4.5: a reason of one of three classes
    t = w.tasks[tid]
    c = _custodian(t)
    b = _binding(w, principal, t["to"])
    at_its_own_seat = b is not None and isinstance(b["holder"], str)   # an agent's seat: the refusal lands the take
    whose = _is_custodian(w, t, c, principal) or (not c and at_its_own_seat)
    may = t["open"] and not t.get("gated") and whose
    if may:
        if not c and via == "act":                    # §4.5: the act lands the take first
            _one_copy_each(w, t, principal)           # §4.7: however its take lands
            w.entry(t["to"], ("take", tid, principal))
            _settled(w, b["id"], tid)
            t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=False, outcome=None))
        if via == "act":                              # §3.2: an act under the custody is work under its hold
            work(w, (c or t["custody"][-1])["binding"])
        _end(w, t, "refused", reason, _recorded_as(t, principal) if via == "act" else PLANE)   # §8.4: a door's reply is no act
    elif via == "act":                                # a door's reply is the plane's; an act that would do nothing is refused
        w.refuse("gated" if whose and t["open"] and t.get("gated") else "not_custodian", task=tid)   # §8.1
    return w


def cancel(w, principal, ref):
    """By the party it is owed to. Cancelling a set ends every copy. A cancel that names the message of copies under a
    line cancels their set, which is their root (§4.7)."""
    w = w.clone()
    mid = None
    if ref in w.messages and ref not in w.sets and ref not in w.tasks:   # §4.7: the root names the message
        copies = [t for t in w.tasks.values() if t.get("message") == ref]
        lined = [t["parent"] for t in copies if t.get("parent")]
        if lined:
            mid, ref = ref, lined[0]                   # under a line the root is the set, and the cancel ends it
        else:
            if not copies or principal != copies[0]["sender_principal"]:
                w.refuse("not_owed")
            if not any(t["open"] for t in copies):
                w.refuse("closed")
            for t in copies:
                if t["open"]:
                    _end(w, t, "canceled", None, t["sender"])
            return w
    thing = w.sets.get(ref) or w.tasks[ref]
    if principal != thing["sender_principal"]:
        w.refuse("not_owed")
    if ref not in w.sets and thing.get("parent"):
        w.refuse("cancel_the_root", set=thing["parent"])   # a copy under a line is owed to the plane, which holds the set
    if not thing["open"]:
        w.refuse("closed", ending=thing["ending"])    # §8.1: an act that would change nothing is refused
    if ref in w.sets and mid is not None:
        sid, ending = ref, "canceled"                 # §1.1: its entry names the message it names, then the set it ends
        w.entry(thing["sender"], ("close", mid, sid, ending))
        _close_set(w, thing, ending, None, thing["sender"], entry=False)
    elif ref in w.sets:
        _close_set(w, thing, "canceled", None, thing["sender"])
    else:
        _end(w, thing, "canceled", None, thing["sender"])
    return w


def return_custody(w, bid):
    """Custody's source is the binding it was taken under: when that ends, the task returns to the seat."""
    for t in w.tasks.values():
        c = _custodian(t)
        if c and c["binding"] == bid:
            c["outcome"] = "returned"


def tasks_due(w, names=None):
    """What has fallen due on tasks, sets and gated acts, in §8.2's order: everything for the courier, and for an act
    only what it names (a task names its set, and a set its copies)."""
    if names is not None:
        names = set(names)
        names |= {w.tasks[k]["parent"] for k in list(names) if k in w.tasks and w.tasks[k].get("parent")}
        names |= {c for k in list(names) if k in w.sets for c in w.sets[k]["copies"]}
    seen = (lambda k: True) if names is None else (lambda k: k in names)
    for gid, g in w.gated.items():                     # a gated act that never passed ends at its expiry
        if not seen(gid):
            continue
        if g["state"] == "waiting" and g.get("expires") is not None and w.now >= g["expires"]:
            g["state"] = "expired"
            w.entry(PLANE, ("end", gid, "expired"), due=g["expires"])
            w.serve(g["as_seat"], "ending", gid)       # its author is told (§5)
    if names is None and hasattr(w, "judged"):         # §8.2 step 2: a judged clause's on_silence
        from .judged import on_silence_due
        on_silence_due(w)
    ran_out = [t for t in w.tasks.values() if seen(t["id"]) and t["open"] and t["paused"]
               and w.now >= t["paused"]["until"]]
    for t in sorted(ran_out, key=lambda t: t["paused"]["rev"]):   # §8.2 step 3: every question's clock, before any
        at = t["paused"]["until"]                     # deadline, in the order the questions were asked, not their tasks
        _resume(w, t, at=at)                          # the question's own deadline passed: the clock runs again
        w.entry(PLANE, ("question", t["id"], "unanswered"), due=at)
        w.serve(t["to"], "unanswered", t["id"])       # §5: the custodian is told
    for t in w.tasks.values():                         # §8.2 step 4: then the deadlines of tasks
        if (seen(t["id"]) and t["open"] and not t["paused"] and t["deadline"] is not None and w.now >= t["deadline"]
                and not t["parent"]):
            _end(w, t, "expired", None, PLANE, due=t["deadline"])
    for s in list(w.sets.values()):
        if seen(s["id"]) and s["open"] and s["deadline"] is not None and w.now >= s["deadline"]:
            _close_set(w, s, "expired", s["default"], PLANE, due=s["deadline"])
    for t in w.tasks.values():                         # a detached copy never outlives the set's deadline
        if not seen(t["id"]):
            continue
        s = w.sets.get(t["parent"]) if t["parent"] else None
        if (t["open"] and s is not None and not s["open"] and w.sw["detach_deadline"]
                and s["deadline"] is not None and w.now >= s["deadline"]):
            _end(w, t, "expired", None, PLANE, due=s["deadline"], tell=False)
    if names is None:
        G.start_gated(w)                              # the courier's: a gated task starts at its pass, not at an act


# ---- endings ----
def _end(w, t, ending, by, author, due=None, tell=True):
    t["open"], t["ending"], t["by"] = False, ending, by
    t["closes"] += 1
    t["ended_at"] = w.now
    c = _custodian(t)
    if c:
        c["outcome"] = "closed"
    for d in getattr(w, "doors", {}).values():         # §8.4 rule 5: noticed at every door at which it was handed
        if d["principal"] in t.get("hands", {}):
            d.setdefault("notices", []).append(t["id"])
    w.counts[("open", t["to"])] = w.counts.get(("open", t["to"]), 1) - 1
    w.entry(author, ("end", t["id"], ending), due=due)
    w.outside.setdefault("endings", []).append((w.G, t["id"]))   # P4 holds within one generation of the space
    _serve_ending(w, t)
    if hasattr(w, "meters"):                          # §1.5: a child's ending moves its costs into its parent's used,
        from .meters import settle                    # and what it passes is recorded right after its end, before
        settle(w)                                     # its set's close and the endings that close makes
    s = w.sets.get(t["parent"]) if t["parent"] else None
    if s is not None and tell and s["open"]:
        _set_progress(w, s)                           # under a line the sender is told one ending: the set's


def _serve_ending(w, t):
    """The ending is served to the party the task is owed to, in the step that records it: its sender; or, for a copy
    under a line, the set, which the plane holds (§4.7)."""
    w.serve(("set", t["parent"]) if t["parent"] else t["sender"], "ending", t["id"])


def _threshold(s):
    n = s["line"].get("n", "all")
    size = len(s["expected"]) if s["expected"] is not None else len(s["copies"])
    return {"all": size, "majority": size // 2 + 1, "none": float("inf")}.get(n, n)


def _results(w, s):
    """What counts towards a set's line, by distinct principal."""
    if s.get("counted_at_close") is not None:         # §4.7: an ending counts only before the close; what counted stands
        return dict(s["counted_at_close"])
    if s["expected"] is not None:
        return dict(s["answers"])
    out = {}
    apart = w.sw["line_distinct_at_a_seat"] and len({w.tasks[c]["to"] for c in s["copies"]}) > 1
    for tid in s["copies"]:
        t = w.tasks[tid]
        if t["ending"] == "completed" and t["by"] in ("answer", "report", "attention"):
            who = [c["principal"] for c in t["custody"] if c["outcome"] in ("closed",) + FINAL]
            # §4.7: at one seat a line counts distinct principals; across addresses, each address
            out[(t["to"], who[-1]) if apart else who[-1]] = t["by"]
    return out


def _set_progress(w, s):
    if s["open"] and len(_results(w, s)) >= _threshold(s):
        _close_set(w, s, "completed", "line", PLANE)
    elif s["open"] and s["copies"] and all(not w.tasks[t]["open"] for t in s["copies"]):
        if s["line"].get("n") == "none":
            return                                      # `none` closes on no number: the set runs to its deadline
        if w.sw["unmet_ends_refused"]:
            s["reason"] = "failed"                      # every copy ended and the line was never met
            _close_set(w, s, "refused", s["default"], PLANE)
        else:
            _close_set(w, s, "expired", s["default"], PLANE)


def _close_set(w, s, ending, by, author, due=None, entry=True):
    """Closes a set, once (§4.7); with `entry` false, the act that closes it has recorded its own entry."""
    s["open"], s["ending"], s["by"] = False, ending, by
    s["closes"] += 1
    s["ended_at"] = w.now
    s["counted_at_close"] = _results(w, s)
    if entry:
        w.entry(author, ("close", s["id"], ending), due=due)
    w.outside.setdefault("closings", []).append((w.G, s["id"]))   # P6 holds within one generation of the space
    if s["rest"] == "cancel" or ending == "canceled":
        for tid in s["copies"]:
            if w.tasks[tid]["open"]:
                _end(w, w.tasks[tid], "canceled", "set_closed", PLANE, tell=False)
    w.serve(s["sender"], "ending", s["id"])
    _defaults(w, s, ending)


def _defaults(w, s, ending):
    """§4.7: an act gated on a set passes when the set completes; when it ends `refused` or `expired`, its default
    says what follows: `proceed` passes the act, `stop` ends it, `escalate` puts the same ask to the next party of
    the ask's escalation, with the same length of deadline, and the act waits on that. For copies, `escalate` is `stop`."""
    for gid, g in list(w.gated.items()):
        if g["state"] != "waiting" or g.get("gate") != ("set", s["id"]):
            continue
        rule = "proceed" if ending == "completed" else ("stop" if ending == "canceled" else s["default"])   # §4.7
        k = s["line"].get("n") if isinstance(s.get("line"), dict) else None
        if rule == "escalate" and s.get("escalation") and not (isinstance(k, int) and k > 1):
            nid = _made(w, "s")
            length = s["deadline"] - s.get("opened_at", w.now) if s["deadline"] is not None else None
            w.sets[nid] = dict(s, id=nid, expected=[s["escalation"][0]], escalation=s["escalation"][1:], open=True,
                               ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None,
                               deadline=w.now + length if length is not None else None, opened_at=w.now)
            w.entry(PLANE, ("ask", "escalate", nid))
            w.serve(w.sets[nid]["expected"][0], "ask", nid)   # §4.7: put to the next party
            g["gate"] = ("set", nid)
        elif rule == "proceed":
            if not read_again(w, g, gid):              # §5: its capacity, then repeats, the act itself left out
                continue
            g["state"] = "passed"
            w.entry(PLANE, ("pass", gid))
            _open(w, g)
        else:
            g["state"] = "ended"
            w.entry(PLANE, ("end", gid, "stop"))
            w.serve(g["as_seat"], "ending", gid)


def amend(w, principal, tid, deadline):
    """§7: by the party a task is owed to. A later deadline asks less, and holds at once with a new generation; an
    earlier one asks more, and is an offer that the custodian takes or leaves."""
    w = w.clone()
    t = w.tasks[tid]
    if principal != t["sender_principal"]:
        w.refuse("not_owed")
    if t.get("parent"):
        w.refuse("cancel_the_root", set=t["parent"])   # a copy under a line is owed to the plane, as for a cancel of it
    if not t["open"]:
        w.refuse("closed", state=t["ending"])          # §8.1: an act on a thing that has closed
    if deadline == t["deadline"]:
        w.refuse("no_change")                         # §8.1: an act that would change nothing is refused
    G.count(w, G.message(w, counted_as(w, principal, None), principal, t["sender"], [t["to"]]))   # §6.7: it leaves a message
    e = w.entry(t["sender"], ("amend", tid, deadline))
    mid = _say(w, t["sender"], t["to"], tid, "amend")   # §1.2, §4.2: an amend leaves a message
    if mid:
        e["effects"].append(dict(kind="message", id=mid))
    if deadline >= t["deadline"]:
        t["deadline"], t["gen"] = deadline, t.get("gen", 1) + 1
    else:
        t["offer"] = deadline
    return w


def take_amend(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    if not _is_custodian(w, t, c, principal) or "offer" not in t:
        w.refuse("no_offer")
    t["deadline"], t["gen"] = t.pop("offer"), t.get("gen", 1) + 1
    w.entry(_recorded_as(t, principal), ("take", tid, "amend"))   # as the seat it holds the custody as (§4.4)
    work(w, c["binding"])
    return w


def retire(w, tid):
    """A closed task leaves storage. Its id and its ending stay, or (switch off) go with it."""
    w = w.clone()
    w.tasks.pop(tid)
    for key, val in list(w.ids.items()):
        if val[1] in ("task", "gated") and val[2] == tid and not w.sw["id_forever"]:
            del w.ids[key]
    return w


# ---- a plan and its apply (specification §5) ----
def add_to_ask(w, principal, sid, members, asserted=None):
    """§4.7: the asker adds to the expected set until the close; each member added counts against the rate then. Its
    lookups come first (§8.1): the id it names, which finds an ask, a set of copies having no expected set, and then
    each member it adds, once; whose ask it is, its close and its shape follow."""
    w = w.clone()
    if _kind(w, sid) is None:
        w.refuse("no_such_fact", about=sid)            # §8.1: a lookup that missed
    s = w.sets[sid]
    if s["expected"] is None:
        w.refuse("not_an_ask")                         # §4.7: a set of copies has no expected set to add to
    _looked_up(w, members)                             # §6.6, §8.1: each member, as the expected set's are looked up
    if principal != s["sender_principal"]:
        w.refuse("not_owed")
    if not s["open"]:
        w.refuse("closed", state=s["ending"])          # §8.1: an act on a thing that has closed
    _each_once(w, members)                             # its shape: a set of seats, as a selection is
    G.count(w, G.message(w, counted_as(w, principal, asserted), principal, s["sender"], [s["sender"]], reach=len(members)))
    s["expected"] += list(members)
    w.entry(s["sender"], ("ask", "add", sid))
    return w


def _stated(shape):
    """What a selection states beside its seats and its content (§4.7): each word a selection takes, a line, copies,
    a capacity or what it is about among them, whose value is not the one a selection has where it says nothing. A
    default stated is nothing stated, and a word a selection does not take is not kept."""
    silent = inspect.signature(send_each).parameters
    return {k: v for k, v in shape.items() if k in silent and v != silent[k].default}


def plan_send(w, principal, as_seat, seats, content, turn=None, parent=None, budget=None, expires=None, grant=None,
              **shape):
    """A send to a selection, recorded as a plan: an entry that is not in effect. Its answer holds the plan's digest,
    how many tasks it would open, the selection's digest and the epoch it was made against. Each address is
    decided when the plan passes, not when it is made, and so is its shape: the plan keeps the whole of what the
    selection states, which is part of what the plan is, and its pass checks it as a selection's is (§5, §8.1). Its
    capacity is a gated act's: what has fallen due on it is recorded and it is looked up when the plan is made, after
    its seat, and it is read again at its pass; and so is its expiry (§5). The capacity it is made in, a hold or a
    grant, is part of what it is, and so of its digest: the same send planned in another capacity, or in none, is
    another plan, and its digest never applies this one (§5)."""
    w = w.clone()
    _made_as_attended(w, principal, as_seat, shape.get("capacity"))   # §8.1 steps 3 and 4, as any send's making
    _in_capacity(w, shape.get("capacity"), as_seat)      # §8.1: a lookup, after the seat acted as
    cause = _parent(w, principal, as_seat, parent, turn, budget=bool(budget))   # §5, §10: read when made, not at its pass
    _repeats(w, as_seat, list(seats), (content, None))      # §8.1: the guards on messages, repeats first
    epoch = getattr(w, "names", {}).get("epoch", 1)
    stated = _stated(shape)                           # what else it states is part of what it is
    bound = dict(stated, grant=grant) if grant is not None else stated   # §5: a grant is a capacity, digested as a hold is
    digest = "sha:%d" % hash((as_seat, tuple(seats), content, epoch) + ((_digest(*sorted(bound.items())),) if bound else ()))
    G.count(w, G.message(w, counted_as(w, principal, None), principal, as_seat, list(seats)))   # counted when made
    drawn = None
    if budget:                                        # §1.5: a plan draws when it is made, as it is counted then
        from .meters import draw
        drawn = draw(w, cause, budget, len(seats))
    w.entry(as_seat, ("send", "plan"), outcome="gated", waits="apply", plan=digest, **_said(turn))
    gid = _made(w, "g")                  # a plan is a gated act: it waits, and may expire (§5)
    w.gated[gid] = dict(id_=gid, state="waiting", kind="plan", as_seat=as_seat, principal=principal, to=tuple(seats),
                        content=content, about=None, admitted_at=w.now, capacity=stated.get("capacity"),
                        expires=_expiry(w, expires, stated.get("deadline")))
    if budget:
        from .meters import hold
        hold(w, gid, budget, drawn, len(seats))
    w.__dict__.setdefault("plans", {})[(as_seat, digest)] = dict(principal=principal, seats=list(seats), content=content,
                                                                cause=cause, turn=turn, gid=gid, budget=budget,
                                                                task_deadline=_deadline(w, stated.get("deadline")),
                                                                stated=stated, code=None)   # made again: replaced
    return w, dict(plan=digest, count=len(seats), epoch=epoch, selection=selection_digest(seats))


def plan_capacity(w, principal, as_seat, digest):
    """The capacity a plan was made in, a hold or a grant, which its `apply` is made in (§5); None where the digest is
    no plan of this author's."""
    p = getattr(w, "plans", {}).get((as_seat, digest))
    g = w.gated.get(p["gid"]) if p is not None and p["principal"] == principal else None
    return None if g is None else g.get("capacity") or g.get("grant")


def apply_plan(w, principal, as_seat, digest):
    """The author's own `apply` of exactly that digest. A plan's record stays once it no longer waits, and an apply
    after that is told how it stopped: `passed`, `expired`, or the code it ended with (§5)."""
    w = w.clone()
    p = getattr(w, "plans", {}).get((as_seat, digest))
    if p is not None and p["principal"] != principal:  # another's plan is as none (§8.1, "Whose before what")
        p = None
    # §8.1, "Which refusal": the seat it is made as before any lookup. Step 3 before step 4, where an expiry due is not
    # recorded for the plan; then the seat again, the apply its author's act; then the plan it names (step 5)
    _made_as_attended(w, principal, as_seat, p and p.get("gid"))
    if p is None:
        w.refuse("plan_digest", digest=digest)
    g = w.gated.get(p.get("gid"))
    if g is not None and g["state"] != "waiting":     # what it held was released, or given to its tasks
        w.refuse("plan_ended", state=p.get("code") if g["state"] == "ended" else g["state"])
    if g is not None and not read_again(w, g, p["gid"], repeats=False):   # §5: its capacity, as at any gated act's pass
        return admitted(w), None
    if g is not None:
        g["state"] = "passing"                        # its own pass is no repeat of it
        if g.get("for_") is not None:                 # §10: made in a grant, for its grantor: her share too, as herself
            w._for = [counted_as(w, g["for_"], None)]
    try:
        # §4.2: its tasks' deadlines count from the plan's admission; §8.1: its shape is checked at its pass, the whole
        # of what it states by the selection's own checks
        w2, tids = send_each(w, principal, as_seat, p["seats"], p["content"],
                             **dict(p["stated"], deadline=p["task_deadline"], counted=True, fixed=(p["cause"], p["turn"]),
                                    plan=digest))
    except Refused as r:                              # §5: a check that fails at the pass ends the act, and tells its author
        if g is not None:
            g["state"] = "ended"
            w.entry(PLANE, ("end", p["gid"], r.code))
            w.serve(as_seat, "ending", p["gid"])      # what it held is released with it (§1.5)
            p["code"] = r.code
        return admitted(w), None
    w = w2
    if g is not None:
        w.gated[p["gid"]]["state"] = "passed"
        held = getattr(w, "meters", {}).get("budgets", {}).pop(p["gid"], None)
        if held is not None:                           # §1.5: each task carries what the plan drew; nothing drawn again
            for tid in (tids if isinstance(tids, list) else [tids]):
                w.meters["budgets"][tid] = dict(parent=held["parent"], amounts=dict(held["each"]),
                                                source=dict(held["source"]))
    return w, tids
