# SPDX-License-Identifier: Apache-2.0
"""Holding a seat: one mechanism, driven only by what a declaration says (specification §3).

No function here is told what a seat is *for*. An agent, a kind of claim and a role differ only
in the declaration that `declare` records. A take asks one thing of it: whether the role's seats are
its keys, which decides whether a principal or a seat holds it (§3.1).
"""
import copy

from .world import PLANE, Refused, OWNER

DEFAULTS = dict(scope=None, match="exact", places=1, capacity=None, on_full="refuse", eligible="any", lease=None,
                keepalive=True, by_presence=False, term=None, vacant=None, delay=0, cooloff=0, carries_party=False)


def declare(w, name, by, quiet=False, **decl):
    d = dict(DEFAULTS, declared_by=by)
    d.update(decl)
    if "eligible" not in decl and d.get("scope") == "key":
        d["eligible"] = "registrant"                  # §3.2: an agent's default, its declarer and whom it offers
    w.roles[name] = d
    if not quiet:
        w.entry(by, ("rule", name))
    return w


# ---- regions ----
def overlaps(match, a, b):
    if match == "exact":
        return a == b
    if match == "prefix":
        return a == b or a.startswith(b + "/") or b.startswith(a + "/")
    return a[0] == b[0] and a[1] < b[2] and b[1] < a[2]          # interval: (parent, lo, hi)


def covers(match, region, point):
    if match == "exact":
        return region == point
    if match == "prefix":
        return point == region or point.startswith(region + "/")
    return region[0] == point[0] and region[1] <= point[1] < region[2]


def points(match, region, others):
    if match == "interval":
        return [(region[0], region[1])] + [(o[0], o[1]) for o in others if region[1] <= o[1] < region[2] and o[0] == region[0]]
    return [region] + [o for o in others if overlaps(match, region, o)]


LAPSES = ("lapsed", "expired", "revoked", "generation")   # §3.2: every end that is not the holder's own act


def occupied(w, name):
    """Bindings that still take a place: live ones, and lapsed ones inside their delay."""
    d = w.roles[name]
    out = []
    for b in w.bindings.values():
        if b["role"] != name:
            continue
        if b["live"] or (b["how"] in LAPSES and w.now < b["ended_at"] + d["delay"]):
            out.append(b)
    return out


def depth(w, name, region, units, skip=None):
    """The most holders (or units) at any point of `region`, were this take to land."""
    d = w.roles[name]
    held = [b for b in occupied(w, name) if b["id"] != skip and overlaps(d["match"], b["region"], region)]
    worst = 0
    for p in points(d["match"], region, [b["region"] for b in held]):
        worst = max(worst, units + sum(b["units"] for b in held if covers(d["match"], b["region"], p)))
    return worst, held


def eligible(w, name, principal, holder, offered):
    rule = w.roles[name]["eligible"]
    if rule == "any":
        return True
    if rule == "registrant":
        return principal == w.roles[name]["declared_by"] or offered
    return holder in rule or principal in rule


def attended(w, holder):
    """Is this holder present (§3.2): a principal always is; a seat is while some principal attends it, by a live hold
    of the seat or of a region of its role that covers it (§2, §3.1). A seat that holds it attends nothing, as no
    principal acts as a seat through a seat it holds."""
    if isinstance(holder, str):
        return True
    return any(b["live"] and isinstance(b["holder"], str) and _covers_seat(w, b, holder) for b in w.bindings.values())


def party_of(w, scope):
    """Everyone who holds a seat in a scope, but only through a role that carries membership."""
    return {b["holder"] for b in w.bindings.values()
            if b["live"] and b["region"] == scope and w.roles[b["role"]]["carries_party"]}


def holds(w, principal, seat):
    """Does this principal hold this seat, directly?"""
    return any(b["live"] and b["holder"] == principal and (b["role"], b["region"]) == seat for b in w.bindings.values())


def _covers_seat(w, b, seat):
    """Does this hold cover a seat: the seat itself, or a region of its role that holds it (§3.1)?"""
    if seat is None or b["role"] != seat[0]:
        return False
    return b["region"] == seat[1] or (isinstance(b["region"], str) and isinstance(seat[1], str)
                                      and covers(w.roles[b["role"]]["match"], b["region"], seat[1]))


def acts_as(w, principal, seat):
    """May this principal act as this seat? Only as a seat that it attends itself: the seat, or a region of its role
    that covers it (specification §2, §3.1). A seat that one of its seats holds is named as a capacity, and is never
    acted as. Every act that names the seat it is made as asks this, and nothing else."""
    return any(b["live"] and b["holder"] == principal and _covers_seat(w, b, seat) for b in w.bindings.values())


def _acted_under_by(w, b, principal):
    """Is hold `b` acted under by this principal: by its taker, where a principal holds it; where a seat holds it, by
    any principal that attends that seat, and no longer by the one that took it (§3.1)?"""
    return b["principal"] == principal if isinstance(b["holder"], str) else acts_as(w, principal, b["holder"])


def attends(w, principal, seat):
    """Refuses `not_holder` an act made as a seat its principal does not attend (§2): §8.1's step 3, which comes before
    anything is brought up to date (step 4), so that such an act records nothing. The scope's owner alone acts with no
    seat (§1.1). An act checks the seat again after step 4, which may have ended the hold by which its principal
    attended it."""
    if principal == "owner" and seat is None:
        return
    if seat is None or not acts_as(w, principal, seat):
        w.refuse("not_holder", author=principal, seat=seat)   # §1.1: counted under the act's own author


def chain_since(w, b, principal=None):
    """The revision of the latest take in the chain a principal acts under: the hold itself, and
    that principal's own hold of the seat that holds (specification §3.3, rule 3)."""
    since = b["since"]
    holder = b["holder"]
    if principal is not None and not isinstance(holder, str):
        mine = [x["since"] for x in w.bindings.values()
                if x["holder"] == principal and (x["role"], x["region"]) == holder]
        if mine:
            since = max(since, max(mine))
    return since


def acts_under(w, b, principal=None):
    """Is this principal still acting under this hold: the hold is live, and it attends the seat that holds."""
    if not (b["live"] and b["G"] == w.G):
        return False
    holder = b["holder"]
    if principal is None or isinstance(holder, str):
        return True
    return holds(w, principal, holder)


def _limit(d):
    """The upper end of `places`; a range is (lower, upper) (§3.1)."""
    p = d["capacity"] if d["capacity"] is not None else d["places"]
    p = p[1] if isinstance(p, tuple) else p
    return None if p == "any" else p                  # §3.1: `any` has no upper end


def vacant(w, seat):
    """§3.1: below the lower end of `places` a seat reads as vacant. A number n is the range 1 to n; `any`, 0 upwards."""
    d = w.roles[seat[0]]
    p = d["places"]
    lower = p[0] if isinstance(p, tuple) else (0 if p in (None, "any") else 1)   # `any`: never vacant (§3.1)
    units = sum(b["units"] for b in w.bindings.values() if b["live"] and b["role"] == seat[0]
                and isinstance(b["region"], str) and isinstance(seat[1], str) and covers(d["match"], b["region"], seat[1]))
    return units < lower


def _of_one_place(w, b):
    """Was this hold taken under one place? The places in force when it began (P1), so a later change to its role
    moves no token (§3.3 rule 3)."""
    return (b["limit"] if "limit" in b else _limit(w.roles[b["role"]])) == 1


def one_place(w, b, principal=None):
    """Does the chain's token order holders: is the hold it acts under of one place (§3.3 rule 3)?"""
    return token(w, b, principal)[1] is not None


def token(w, b, principal=None):
    """§3.3 rule 3: a token orders only what holds of one place order. It is fixed by the latest take among the chain's
    holds of one place; a chain whose hold has more places has no token, and shows none. So the runtimes of a pool
    whose seat holds a hold of one place show one token, and nothing fences among them."""
    if not w.sw["token_is_revision"]:
        return (0, b["gen"])
    if not _of_one_place(w, b):
        return (b["G"], None)                         # the space's generation, marked as ordering nothing
    if not w.sw["chain_token"]:
        return (b["G"], b["since"])
    since = b["since"]
    if principal is not None and not isinstance(b["holder"], str):
        mine = [x["since"] for x in w.bindings.values() if x["holder"] == principal
                and (x["role"], x["region"]) == b["holder"] and _of_one_place(w, x)]
        since = max([since] + mine)
    return (b["G"], since)


# ---- acts ----
def _named_hold(w, b, names):
    """Is this hold among what an act names: by its id; a link of the act's own chain (§2), the hold by which its
    principal attends the seat it acts as or the one that seat holds of the task's seat it acts at; or covering a place
    that a take would take? Any other hold of its principal falls due to the courier (§8.1, step 4)."""
    if b["id"] in names:
        return True
    acting, at = w.acting()
    for n in names:
        if not isinstance(n, tuple):
            continue
        if n[0] == "principal" and acting is not None:
            if b["holder"] == n[1] and _covers_seat(w, b, acting):
                return True
            if b["holder"] == acting and _covers_seat(w, b, at):
                return True
        if n[0] == "place" and b["role"] == n[1] and overlaps(w.roles[n[1]]["match"], b["region"], n[2]):
            return True
    return False


def admitted(w):
    """Returns `w`, an act's world that it returns admitted with no entry of its own, without what fell due on its way
    (§1.1): a later act refused on it carries none of that."""
    w.__dict__.pop("after_due", None)
    return w


def _its_own(w, principal, n):
    """Is the name `n`, among what an act names, one of its author's own facts (§8.1, "Whose before what")? Its own
    chain, by its principal, and a hold that it or a seat it attends holds, are; a task, a set, a gated act and a
    message are what it acts on. Of the holds of a place a take would take, see `apply_due`."""
    if isinstance(n, tuple):
        return n[0] == "principal"
    b = w.bindings.get(n)
    if b is not None:
        return b["holder"] == principal or (not isinstance(b["holder"], str) and acts_as(w, principal, b["holder"]))
    return not (n in w.tasks or n in w.sets or n in w.gated or n in w.messages)


def apply_due(w, names=None):
    """Record what has fallen due on what an act names (§8.1, step 4), its holds until none is left to end, each pass
    in the order of their takes (`_apply_due`). Were the act refused, only what fell due on its author's own facts
    stays (§1.1): what a refused act commits depends only on what its author may see, and what fell due on what it
    acts on is the plane's own step to record. Of the holds of a place a take would take, its own are those held as
    exactly what the take is made as, the seat it names or, naming none, its principal: a hold of another seat of the
    same principal is not."""
    prior = w.__dict__.pop("after_due", None)        # what an earlier pass of the same step kept, were it refused
    principal = None
    for n in names or ():                             # §1.1: a refusal is counted by its author
        if isinstance(n, tuple) and n[0] == "principal":
            w._author = principal = n[1]
    before = len(w.entries)
    if names is None:
        _apply_due(w)
        return
    own = {n for n in names if _its_own(w, principal, n)}
    places = {n for n in names if isinstance(n, tuple) and n[0] == "place"}
    made_as = w.acting()[0] or principal
    own |= {b["id"] for b in w.bindings.values()      # a hold it holds, as what it acts as, of a place it would take
            if b["live"] and places and b["holder"] == made_as and _named_hold(w, b, places)}
    mine = w.clone() if own != set(names) else w
    _apply_due(mine, own if mine is not w else names)
    kept = mine.clone() if len(mine.entries) > before else None   # §1.1: what stays, were the act refused
    if mine is not w:
        _apply_due(w, names)
    if kept is not None:
        w.after_due = kept
    elif prior is not None:
        w.after_due = prior                           # nothing more fell due: what the step kept stands


def _last_attended(w, b):
    """The instant the seat that holds `b` was last attended: the later of `b`'s take and the last end of a hold of
    exactly that seat by a principal (§3.2)."""
    return max([b["began"]] + [x["ended_at"] for x in w.bindings.values() if not x["live"]
                               and isinstance(x["holder"], str) and (x["role"], x["region"]) == b["holder"]])


def _ran_out(w, b, d):
    """When a hold's lease ran out, or None while it runs (§3.2): its silence counts from the take or the last renewal,
    or, where presence breaks it, from the instant the seat that holds it was last attended."""
    if d["by_presence"]:                              # the silence is broken by the holder's own presence
        if attended(w, b["holder"]):
            return None
        if d["lease"] is None:
            return w.now                              # no silence: it lapses when it is looked at
        due = _last_attended(w, b) + d["lease"]       # §3.2: a silence of the lease's length, then it lapses
    elif d["lease"] is not None:
        due = b["renewed"] + d["lease"]
    else:
        return None
    return due if w.now >= due else None


def _apply_due(w, names=None):
    """Record what has already fallen due (specification §8.1, step 4; §8.2). An act passes `names`, and only what it
    names is brought up to date: its author's chain of holds, the holds covering a place it would take, and the tasks,
    sets and gated acts it names. The courier passes none, and brings everything up to date, its step 1 over every
    live hold. Either way the holds are brought until none is left to end: a pass over them in the order of their
    takes, then another while a pass records an end, since one end may make another due: the end of a principal's
    hold of a seat leaves the seat unattended, and a hold the seat holds whose lease presence breaks lapses (§3.2).
    An end never un-ends, so no more passes record one than there are holds, and the pass after the last of them
    records none. Then the tasks, after the holds (§8.2), so that a hold that one end lapses returns its task to its
    seat before the task's deadline is met."""
    while _ends_due(w, names):
        pass
    from .tasks import tasks_due
    tasks_due(w, names)


def _ends_due(w, names):
    """One pass over the live holds `names` names, or over every live hold where it names none, in the order of their
    takes: the end of each whose lease or term has run out by now (§5; §8.1, step 4). Returns whether it ended one."""
    ended = False
    for b in list(w.bindings.values()):
        d = w.roles[b["role"]]
        if not b["live"]:
            continue
        if names is not None and not _named_hold(w, b, names):
            continue
        lapsed = _ran_out(w, b, d)
        expired = b["began"] + d["term"] if d["term"] is not None and w.now >= b["began"] + d["term"] else None
        if expired is not None and (lapsed is None or expired < lapsed):   # §5: a hold ends at the first of its ends
            end_binding(w, b, "expired", PLANE, at=expired)
            ended = True
        elif lapsed is not None:                      # §5: at its instant, and the lease's where both end at once
            end_binding(w, b, "lapsed", PLANE, at=lapsed)
            ended = True
    return ended


def end_binding(w, b, how, author, at=None):
    b["live"], b["how"], b["ended_at"] = False, how, (w.now if at is None else at)
    w.entry(author, ("end", b["id"], how), due=b["ended_at"])
    from .grants import end_grant
    for gid, g in getattr(w, "powers", {}).items():   # §2: a grant ends with its source, as the plane's entry
        if not g["revoked"] and g["source"] == b["id"]:
            end_grant(w, gid, "source", at=b["ended_at"])
    from .tasks import return_custody
    return_custody(w, b["id"])                      # what was owed stays at the thing


def _holder_by_scope(w, name, as_seat):
    """§3.1: a principal holds the seats of a role whose seats are its keys (`scope="key"`), and nothing else; any
    other seat is held by the seat its taker acted as, and never by the principal."""
    if (w.roles[name]["scope"] == "key") != (as_seat is None):
        w.refuse("not_eligible", role=name)


def judge_take(w, principal, name, region, as_seat=None, units=1, offered=False, presenting=None):
    if as_seat:
        attends(w, principal, as_seat)                # §8.1: the seat it is made as, then the role, then the incarnation
    if name not in w.roles:
        from .names import nearest
        w.refuse("undeclared", name=name, candidates=nearest(name, w.roles))   # §6.6, §8.1
    d = w.roles[name]
    holder = as_seat or principal
    current = [b for b in w.bindings.values() if b["live"] and b["holder"] == holder and b["role"] == name and b["region"] == region]
    if presenting is not None and current and presenting < current[0]["gen"]:
        w.refuse("superseded", by_generation=current[0]["gen"])   # the old runtime is fenced and told
    if principal in w.__dict__.get("revoked", set()):
        w.refuse("revoked")                           # §10: a revoked principal takes nothing in that scope again
    _holder_by_scope(w, name, as_seat)
    offered = offered or (name, region, principal) in w.__dict__.get("offers", set())
    ok = eligible(w, name, principal, holder, offered)
    if not ok and w.sw["registrant_only"]:
        w.refuse("not_eligible", role=name)
    mine = [b for b in w.bindings.values() if b["live"] and b["holder"] == holder and b["role"] == name and b["region"] == region]
    limit = _limit(d)
    worst, held = depth(w, name, region, units, skip=mine[0]["id"] if mine else None)
    if limit is not None and worst > limit and not mine:     # a take that renews a hold adds no unit (§3.3 rule 2)
        w.refuse("full", holders=sorted(b["holder"] if isinstance(b["holder"], str) else "/".join(map(str, b["holder"])) for b in held))
    return dict(principal=principal, name=name, region=region, holder=holder, units=units, eligible=ok, presenting=presenting, limit=limit,
                renew=mine[0]["id"] if mine else None, crossings=[b["id"] for b in held] if limit is None else [])


def commit_take(w, v):
    name, region = v["name"], v["region"]
    seat_gen = 1 + sum(1 for b in w.bindings.values() if (b["role"], b["region"]) == (name, region))
    was = (w.__dict__.get("_seat"), w.__dict__.get("_capacity"))
    if isinstance(v["holder"], str):                  # §2: a take in a principal's own name is made as the seat it takes
        w._seat, w._capacity = (name, region), None
    e = w.entry(v["holder"], ("take", name, region))
    w._seat, w._capacity = was                        # for this entry alone
    if v["renew"]:
        e["effects"].append(dict(kind="hold", id=v["renew"]))   # §1.1: the hold a renewal or a new start changed
    if v["renew"] and v.get("presenting") is not None and v["presenting"] == w.bindings[v["renew"]]["gen"]:
        w.bindings[v["renew"]]["renewed"] = w.now      # the same runtime, a replica among them: the lease, and nothing else
        return v["renew"]
    if v["renew"] and not isinstance(v["holder"], str):   # §3.3 rule 1: a seat's renewal changes no generation
        w.bindings[v["renew"]]["renewed"] = w.now
        return v["renew"]
    if v["renew"]:                                    # a principal's take that presents no incarnation: a new start (§3.3)
        b = w.bindings[v["renew"]]
        b.update(since=e["revision"], G=w.G, gen=b["gen"] + 1, renewed=w.now, principal=v["principal"])
    else:
        bid = "b%d" % (len(w.bindings) + 1)
        b = dict(id=bid, holder=v["holder"], principal=v["principal"], role=name, region=region, units=v["units"],
                 since=e["revision"], G=w.G, gen=seat_gen, live=True, how=None, ended_at=None, began=w.now,
                 renewed=w.now, eligible=v["eligible"], limit=v.get("limit"), first=e["revision"])
        w.bindings[bid] = b
        e["effects"].append(dict(kind="hold", id=bid))  # §1.1: the hold the take made
    if token(w, b)[1] is not None:                    # P10: a take that fixes a token of one place
        w.outside["tokens_issued"].append((token(w, b), True))
    for other in v["crossings"]:                      # an advisory crossing is told to both holders
        w.serve(w.bindings[other]["holder"], "crossing", b["id"])
        w.serve(b["holder"], "crossing", other)
    return b["id"]


def assign(w, by, name, region, principal):
    """§3.2, §7: the principal that declared a role, or the owner, assigns one of its seats to a principal. That is
    the offer that `eligible`'s default names; it moves nothing until the principal takes the seat."""
    w = w.clone()
    if by not in (w.roles[name]["declared_by"], "owner"):
        w.refuse("no_power")
    w.__dict__.setdefault("offers", set()).add((name, region, principal))
    w.entry(by, ("assign", name, region, principal))
    return w


def take(w, principal, name, region, **kw):
    """One serialisable step: the seat it is made as, then what is due, then the verdict and its commit. The seat is
    asked again in the verdict, where what fell due on the way has ended the author's attending (§8.1, steps 3 to 5)."""
    w = w.clone()
    if kw.get("as_seat"):
        attends(w, principal, kw["as_seat"])
    declarers = {role["declared_by"] for role in w.roles.values()}
    own = name not in w.roles and not kw.get("as_seat") and not declarers & {"owner", principal}
    if own:                                           # §3.2: a `register` declares a role of its own, in the same step
        declare(w, name, principal, quiet=True, scope="key")
    apply_due(w, {("principal", principal), ("place", name, region)})
    bid = commit_take(w, judge_take(w, principal, name, region, **kw))
    if own:
        w.entries[-1]["declared"].append(["declared", name])
    return w, bid


def judge(w, key, principal, name, region, **kw):
    """Not serialisable (switch C1 off): the verdict is reached against this state and kept."""
    w = w.clone()
    w.pending[key] = judge_take(w, principal, name, region, **kw)
    return w


def commit(w, key):
    w = w.clone()
    return w, commit_take(w, w.pending.pop(key))


def amend_role(w, by, name, **changes):
    """A change to a role revokes nobody (§3.3). Where `places` shrinks, takes are refused until the count is
    within it. The model has no notice period: what a change does to takes it does at once."""
    w = w.clone()
    if by not in (w.roles[name]["declared_by"], "owner"):
        w.refuse("no_power")                          # §12: the role's declarer and the scope's owner
    w.roles[name].update(changes)
    w.entry(by, ("rule", name, "amend"))
    return w


def release(w, principal, bid):
    w = w.clone()
    b = w.bindings[bid]
    if not b["live"] or not _acted_under_by(w, b, principal):   # §3.1: by whoever attends its seat now
        w.refuse("not_holder")
    end_binding(w, b, "released", b["holder"])
    return w


def revoke(w, by, bid, ground):
    w = w.clone()
    b = w.bindings[bid]
    if by not in (w.roles[b["role"]]["declared_by"], "owner"):   # §12: the role's declarer, or the scope's owner
        w.refuse("no_power")
    if not b["live"]:
        w.refuse("closed", how=b["how"])              # §8.1: an act that would change nothing is refused
    end_binding(w, b, "revoked", by)                  # effective at its entry
    return w


def heartbeat(w, principal, bid):
    """A signal: it moves a time and takes no revision. A hold that a principal holds takes it from that principal; one
    that a seat holds, from any principal that attends that seat, as a release of it does (§3.1, §3.2)."""
    w = w.clone()
    b = w.bindings[bid]
    if b["live"] and _acted_under_by(w, b, principal) and w.roles[b["role"]]["keepalive"]:
        b["renewed"] = w.now
    return w


def work(w, bid):
    """Any admitted act made under a hold renews its lease, while the lease runs: one that has run out by the act's
    time has ended then, whether or not its end is yet recorded (§3.2, §5)."""
    b = w.bindings[bid]
    if _ran_out(w, b, w.roles[b["role"]]) is None:
        b["renewed"] = w.now


def tick(w, n=1):
    w = w.clone()
    w.now += n
    return w


def courier(w):
    w = w.clone()
    apply_due(w)
    return w


def outage(w, n):
    """The plane itself is away for n ticks: silence does not count, and every lease starts again."""
    w = w.clone()
    if w.sw["restart_live_only"]:
        apply_due(w)                                  # what had run out before the interruption ended at its time
    before = w.now
    w.now += n
    for b in w.bindings.values():
        if b["live"]:
            b["renewed"] = w.now
    line = w.counts.get("turn_line", 3600)            # §5: a turn's time, as a lease's silence, starts again after it
    for t in w.__dict__.get("turns", {}).values():
        if t["open"] and before < t["opened"] + line:
            t["opened"] = w.now
    for d in getattr(w, "doors", {}).values():        # §5: a hand outstanding across an interruption is the door's
        for o in d["out"].values():
            o["interrupted"] = True
    if hasattr(w, "wakes"):                           # §8.4 rule 7: a wake's fold that had not ended starts again
        from .wakes import FOLD
        for f in w.wakes.get("inflight", {}).values():
            if before < f["granted"] + FOLD:
                f["granted"] = w.now
    return w


# ---- outside the ledger ----
def effect(w, principal, bid, resource):
    """A resource that keeps the largest token it has seen."""
    w = w.clone()
    b = w.bindings[bid]
    t = token(w, b, principal)
    seen = w.outside["resource_max"].setdefault(resource, dict(G=0, top=None))
    if t[0] < seen["G"]:
        return w, False                               # older than a restore, of either kind
    if t[0] > seen["G"]:
        seen.update(G=t[0], top=None)
    if t[1] is None:                                  # §3.3 rule 3: the mark is accepted where a token of one
        return w, seen["top"] is None or w.counts.get("unordered_mark", OWNER["unordered_mark"]) == "accepted"   # place was seen
    accepted = seen["top"] is None or t >= seen["top"]
    if accepted:
        seen["top"] = t
        mine = (b["G"], chain_since(w, b, principal))        # when this chain of holds was last taken
        later = [e for e in w.outside["effects"] if e["resource"] == resource
                 and (e["bid"], e["principal"]) != (bid, principal) and e["taken_at"] > mine]
        w.outside["effects"].append(dict(bid=bid, principal=principal, resource=resource, token=t, taken_at=mine,
                                         one_place=one_place(w, b, principal),
                                         live=acts_under(w, b, principal), after_later_holder=bool(later)))
    return w, accepted


def backup(w):
    w = w.clone()
    snap = copy.deepcopy({k: v for k, v in w.__dict__.items() if k != "outside"})
    w.outside["backup"] = snap
    return w


def restore(w):
    w = w.clone()
    outside, old_G, now, refusals = w.outside, w.G, w.now, w.refusals
    w.__dict__ = copy.deepcopy(outside["backup"])     # §9 clause 4: the whole state is the backup's, nothing made after
    w.outside = outside
    w.now = now                                       # the ledger's time never runs back
    w.refusals = refusals                             # §1.1: kept as a signal is, outside the revision
    if w.sw["restore_advances_G"]:
        w.G = old_G + 1
        w.rev = outside["max_rev"]                    # jump past every revision ever issued
        w.cursors = {}                                # every older cursor is refused; its holder gets a brief
        w.entry(PLANE, ("restore", w.G))
        for b in list(w.bindings.values()):           # and every older token: the hold must be taken again
            if b["live"]:
                end_binding(w, b, "generation", PLANE)   # §9 clause 4: what was in hand returns to its seat
    return w
