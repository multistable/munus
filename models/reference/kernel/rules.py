# SPDX-License-Identifier: Apache-2.0
"""Waiting, witnessing, serving and reading (specification §5, §6, §8)."""
from . import custody as C
from .holds import apply_due
from .tasks import _binding, _custodian, _is_custodian, _open, _recorded_as, _void_records, approvers, read_again
from .world import PLANE, Refused


# ---- a gated act and its pass ----
DISTINCT, NAMED = "distinct", "named"                # §6.3: an approval gate's mode, a closed sum


def _mode(gate):
    """Who an approval gate asks (§5, §6.3): `distinct`, a witness that is neither the act's author's principal nor a
    principal it is made for, unless the gate says otherwise; `named`, one of the principals it names, the grantor among
    them. A gate of another mode is refused when the act is made, so none reaches here."""
    if isinstance(gate, tuple) and gate[0] == "approval" and len(gate) > 2:
        if gate[2] == NAMED:
            return NAMED
        if gate[2] == DISTINCT:
            return DISTINCT
        raise ValueError(gate[2])
    return DISTINCT


def approve(w, principal, gid, as_seat=None):
    """An approval lets a gated act pass (§5). §8.1: the caller's own chain is brought up to date first, whatever it
    names, and the seat checked again; then whose before what (the gate's mode; an id naming no gated act is a stranger's);
    only then is the act itself brought up to date, and its state read. At the pass, a meet: capacity, then repeats."""
    from .holds import acts_as
    w = w.clone()
    apply_due(w, {("principal", principal)})           # §8.1 step 4 for the caller, independent of the target
    if not (principal == "owner" and as_seat is None) and not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)           # §8.1: the seat again, as the kernel does
    known = gid in w.gated
    g = w.gated[gid] if known else {}
    gate = g.get("gate")
    if principal == g.get("principal") or (_mode(gate) == DISTINCT and principal == g.get("for_")):
        w.refuse("not_distinct")                      # §5, §6.3
    witnesses = approvers(g) if isinstance(gate, tuple) and gate[0] == "approval" else {"owner"}
    if not known or g.get("kind") == "plan" or (isinstance(gate, tuple) and gate[0] != "approval") \
            or principal not in witnesses:
        w.refuse("no_power")
    src = getattr(w, "powers", {}).get(g.get("grant"), {}).get("source")
    apply_due(w, {("principal", principal), gid} | ({src} if src not in (None, "owner") else set()))
                                                      # the act itself and its grant's source, once its caller may see it
    g = w.gated[gid]
    if g["state"] != "waiting":
        w.refuse("closed", state=g["state"])
    w.entry(principal, ("witness", gid, "approved"))
    if not read_again(w, g, gid):
        return w
    g["state"] = "passed"
    w.entry(PLANE, ("pass", gid))
    _open(w, g)
    return w


def revoke_principal(w, by, principal, since=0):
    """§10: `revoke` naming a principal and an entry: it ends the principal's registrations and gated acts, and voids
    its records since that entry, for what is still open. A task that one of them closed stays closed (§6.3)."""
    from .holds import end_binding
    w = w.clone()
    if by != "owner":
        w.refuse("no_power")
    w.entry(by, ("revoke", principal, since))
    w.__dict__.setdefault("revoked", set()).add(principal)
    j = getattr(w, "judged", None)
    if j is not None:                                  # its judged records stop counting too, since that entry (§6.4, §10)
        for key, r in j["records"].items():
            if r["witness"] == principal and r["rev"] >= since:
                j["voided"].add(key)
    from .grants import alive, end_grant
    for gid, g in getattr(w, "powers", {}).items():   # §10: its grants end, given or held, each the plane's entry
        if alive(w, g) and principal in (g["grantor"], g["grantee"]):
            g["revoked"] = True
            end_grant(w, gid, "revoked")
    for b in list(w.bindings.values()):
        if b["live"] and b["holder"] == principal:
            end_binding(w, b, "revoked", by)
    from .tasks import _custodian, ended_with
    for t in w.tasks.values():                         # every task it held, at a seat that parties hold too (§10):
        c = _custodian(t)                              # the binding stays with its seat, and the task returns there
        if t["open"] and c is not None and c["principal"] == principal:
            C.ended(w, c, "returned")
    for gid, g in w.gated.items():
        if g["state"] == "waiting" and g.get("principal") == principal:
            g["state"] = "ended"
            w.entry(PLANE, ("end", gid, "revoked"))
            w.serve(g["as_seat"], "ending", gid)        # §5: every ending that is not a pass tells its author
            ended_with(w, gid, "revoked")
    for f in w.evidence:
        if (f["kind"] == "record" and f["witness"] == principal and f.get("rev", 0) >= since   # since that entry
                and w.tasks[f["task"]]["open"]):
            f["void"] = True
    return w


# ---- custody that moves ----
def hand_task(w, principal, tid, to_seat, taker):
    """A custodian hands a task to a successor, which takes it. Custody is counted by the seat the transfer is made
    as, as for any act on the task (§2, §4.4)."""
    w = w.clone()
    t = w.tasks[tid]
    mine = _custodian(t)
    if not _is_custodian(w, t, mine, principal) or to_seat != t["to"] or taker == principal:
        w.refuse("cannot_hand")
    w.entry(_recorded_as(t, principal), ("transfer", tid, taker))        # §3.3 rule 1: the offer; it moves nothing until it is taken
    t.setdefault("offers", set()).add(taker)           # and it makes the one it names eligible to take the task
    return w


# ---- a witness, and distinct_from ----
def _carries(w, as_seat, power, capacity=None):
    """§2, §12: a power is used only where it is named: the seat acted as, or the hold named as the capacity. The
    plane never searches for one that fits."""
    if power in w.roles[as_seat[0]].get("carries", ()):
        return True
    b = w.bindings.get(capacity) if capacity else None
    return bool(b and b["live"] and b["holder"] == as_seat and power in w.roles[b["role"]].get("carries", ()))


def witness(w, principal, as_seat, tid, capacity=None):
    """A record over a task (§6.3), made as a seat its author attends. The power to witness lets a seat act on every
    task, so it sees them (§8.3); a task its author may not see as that seat, nor in the capacity it names, is refused
    as an id that names no task, and records nothing of it, only what fell due on its author's own facts (§8.1, "Whose
    before what"). Sight is judged once the holds it rests on are brought up to date (§8.3)."""
    w = w.clone()
    from .holds import acts_as
    from .tasks import sees_task, sight_holds
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    sight = sight_holds(w, as_seat, tid) if tid in w.tasks else set()   # and the holds its sight of the task rests on
    apply_due(w, {("principal", principal), tid} | ({capacity} if capacity else set()) | sight)   # §8.1 step 4
    if not acts_as(w, principal, as_seat):             # and the seat again, once what fell due is recorded
        w.refuse("not_holder", seat=as_seat)
    if tid not in w.tasks or not sees_task(w, principal, as_seat, w.tasks[tid], capacity):
        w.refuse("no_such_fact", task=tid)
    t = w.tasks[tid]
    if not _carries(w, as_seat, "witness", capacity):
        w.refuse("no_power", power="witness")        # §8.1 step 5: a power must exist for an act that needs one
    if w.sw["distinct_by_principal"]:                   # §6.3: over the thing and whatever was opened under it
        from .tasks import under
        if principal in [c["principal"] for k in under(w, tid) for c in w.tasks[k]["custody"]]:
            w.refuse("not_distinct")
    else:                                               # an earlier design: it compares parties, at the last step
        last = t["custody"][-1] if t["custody"] else None
        if last and as_seat == (w.bindings[last["binding"]]["role"], w.bindings[last["binding"]]["region"]):
            w.refuse("not_distinct")
    e = w.entry(as_seat, ("witness", tid))
    from .tasks import _made
    rid = _made(w, "r")
    w.evidence.append(dict(kind="record", task=tid, witness=principal, id=rid, audience=set(), rev=w.rev))
    e["effects"].append(dict(kind="record", id=rid))   # §1.1: every fact the entry made, so the record can be read
    return w


# ---- heads, cursors and the brief ----
WORK = ("task", "ask", "judged-gate")                   # §4.6: what a head serves to be done, which no news holds


def _pass(w, seat, n):
    """The position shown at a seat moves to past the `n`-th item of its head, and never back (§4.6)."""
    w.places[seat] = max(w.places.get(seat, 0), n)


def mark(w, seat, n):
    """The mark of the `n`-th item of a seat's head (§4.6): the space's generation, the seat and the position."""
    return "mark:%d:%s/%s:%d" % (w.G, seat[0], seat[1], n)


def news(w, seat, after=0):
    """Each item of a seat's head past the `after`-th that is not work, with its position (§4.6)."""
    return [(n, word, fact) for n, (word, fact) in enumerate(w.heads.get(seat, []), 1) if n > after and word not in WORK]


def through(w, principal, seat, shown):
    """A signal, a cursor for what came back (§4.6): the seat's news was shown through the item whose mark it gives.
    Whose before what: made as a seat its author does not attend it moves nothing, whatever its mark, so that nobody
    learns of another seat's head."""
    from .holds import acts_as
    w = w.clone()
    if not acts_as(w, principal, seat):
        return w
    at = next((n for n, _, _ in news(w, seat) if mark(w, seat, n) == shown), None)
    if at is None:
        w.refuse("malformed", mark=shown)              # another seat's, an earlier generation's (§9), or no mark
    _pass(w, seat, at)
    return w


def take_in(w, principal, seat):
    """The runtime takes in what waits at its door. Nothing is shown yet."""
    w = w.clone()
    head = w.heads.get(seat, [])
    w.memory.setdefault(principal, []).extend(head[w.cursors.get((principal, seat), 0):])
    w.cursors[(principal, seat)] = len(head)
    if not w.sw["cursor_after_show"]:
        _pass(w, seat, len(head))                       # an earlier design: the cursor is saved when a notice is taken in
    return w


def show_all(w, principal, seat):
    """A turn opens with what was taken in. The cursor that counts moves now."""
    w = w.clone()
    w.seen.setdefault(seat, set()).update(w.memory.get(principal, []))
    w.memory[principal] = []
    _pass(w, seat, w.cursors.get((principal, seat), 0))
    return w


def crash(w, principal, seat):
    """The process dies and comes back. It resumes from the position the plane has."""
    w = w.clone()
    w.memory[principal] = []
    w.cursors[(principal, seat)] = w.places.get(seat, 0)
    return w


def brief(w, principal, seat):
    """A newcomer is handed what is open, and the endings past the position shown at the seat, which moves only once
    its runtime reports them shown."""
    w = w.clone()
    head = w.heads.get(seat, [])
    items = [it for it in head if it[0] == "task" and it[1] in w.tasks and w.tasks[it[1]]["open"]]
    items += [it for it in head if it[0] == "joined" and w.tasks[w.messages[it[1]]["about"]]["open"]]   # what was said about open work
    if w.sw["brief_has_endings"]:
        items += [it for it in head[w.places.get(seat, 0):] if it[0] == "ending"]
    w.seen.setdefault(seat, set()).update(items)
    w.cursors[(principal, seat)] = len(head)
    return w


def untold(w, seat):
    """Endings served to a seat that no agent there has been shown (the bounded form of L1)."""
    return [it for it in w.heads.get(seat, []) if it[0] == "ending" and it not in w.seen.get(seat, set())]


# ---- reading ----
def _facts(w):
    return {f["id"]: f for f in list(w.evidence) + [m for m in w.messages.values() if isinstance(m, dict) and "id" in m]}


def visible(w, reader, fact):
    return reader in fact["audience"] or reader in w.grants.get(fact["id"], set())


def grant(w, fact_id, reader):
    w = w.clone()
    w.grants.setdefault(fact_id, set()).add(reader)
    w.entry(PLANE, ("grant", fact_id, reader))
    return w


def revoke_grant(w, fact_id, reader):
    w = w.clone()
    w.grants.get(fact_id, set()).discard(reader)
    w.entry(PLANE, ("revoke", fact_id, reader))
    return w


def reindex(w):
    """The indexer follows the ledger, and lags it."""
    w = w.clone()
    w.index = {fid: set(f["audience"]) | set(w.grants.get(fid, ())) for fid, f in _facts(w).items()}
    return w


def search(w, reader):
    w = w.clone()
    facts = _facts(w)
    hits = [fid for fid, audience in w.index.items() if reader in audience]
    if w.sw["reread_hits"]:
        hits = [fid for fid in hits if visible(w, reader, facts[fid])]
    for fid in hits:
        w.outside["reads"].append(dict(reader=reader, fact=fid, visible=visible(w, reader, facts[fid])))
    return w, hits
