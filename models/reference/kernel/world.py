# SPDX-License-Identifier: Apache-2.0
"""The state of one space, and the switches that turn a rule of the contract off.

A reference model of the kernel specification, by the specification's author. It is a pure state
machine: every event returns a new World, and time is an input.
"""
import copy

PLANE = "plane"

# Each switch is one rule of the specification. True is the rule. False is what an earlier design left open.
SWITCHES = {
    "serialisable": True,          # C1: an act is judged and committed in one step
    "recheck_at_pass": True,       # C2: a gated act's capacity is read again when it passes
    "token_is_revision": True,     # C3: a token is (space generation, revision of the take)
    "chain_token": True,           # E2: the revision is that of the latest take in the chain of holds
    "distinct_later": True,        # E6: a record stops counting when its witness later takes custody
    "restart_live_only": True,     # E7: after an interruption only a lease that had not run out starts again
    "restore_advances_G": True,    # C4: a restore advances the space's generation
    "id_first": True,              # C5: the id is looked up before any rule
    "id_forever": True,            # C5: an id outlives its task
    "cursor_after_show": True,     # C6: the cursor that counts is reported after showing
    "brief_has_endings": True,     # C6: a brief includes what ended since the last cursor
    "registrant_only": True,       # C7: only an eligible principal takes an agent's seat
    "distinct_by_principal": True, # C8: distinct_from compares principals over the whole custody
    "reread_hits": True,           # C9: a search hit is read again through the projection
    "message_kind": True,          # H2: a send records a message and a task that refers to it
    # rules that version 3 of the specification added
    "detach_deadline": True,       # a detached copy keeps the set's deadline, so it ends
    "unmet_ends_refused": True,    # every copy ended, the line unmet: the set ends `refused`, never `expired` early
    "pause_bounded": True,         # the pauses of a task never exceed its own length
    "overrun_recorded": True,      # a cost past the budget is recorded as an overrun, in the same step
    "judged_never_confers": True,  # a judged clause never gates a take, an assign or a grant
    # what version 4 of the specification adds
    "door_owns_unanswered": True,  # a hand that carried no content and got no answer counts towards no line of the task
    # what version 5 of the specification adds
    "line_distinct_at_a_seat": True,  # §4.7: a line counts distinct principals at one seat, and each address of a
                                      # selection on its own; False is version 4's rule, a distinct principal always
}


# The form the text states of each setting that a model test may set otherwise (`w.counts[name]`). With nothing set,
# the model takes these. Each is held by `test_with_nothing_set_the_model_takes_the_form_the_text_states`.
OWNER = {
    "pair_unit": "seats",            # §6.7: the limit for a pair counts the seat acted as and the party sent to
    "rate_selection": "each_address",  # §4.7, §6.7: a selection counts once for each address against the rate
    "showings_count": "in_a_row",    # §4.5: showings in a row, cleared by a turn that finished
    "pool_mixed": "declined",        # §8.4 rule 2: a pool's mixed noes end `declined`
    "notices_wake": True,            # §8.4 rule 7: a notice wakes a subscriber whose card says arrivals wake it
    "unordered_mark": "accepted",    # §3.3 rule 3: a token that orders nothing is accepted within its generation
    "parent_by": "turn",             # §10: a send's parent is the task its turn fetched
    "turn_while_open": "say",        # §10: with a turn open, a send names it or says `turn: none`
    "ended_child_budgets": "kept",   # §1.5: an ended task's open children stay allotted above it
}

# §8.1: the rule a refusal names, where one of the grammar's default guards refused (§6.7)
RULE_OF = {"rate": "rate", "burst": "burst", "pair": "limit for a pair", "repeat": "repeats", "cap": "open tasks",
           "share": "open tasks", "hops": "hops", "selection_cap": "selections"}


class Refused(Exception):
    def __init__(self, code, world=None, rule=None, **details):
        super().__init__(code)
        self.code = code
        self.rule = rule            # §8.1: the rule that refused it, where a rule did
        self.details = details
        self.world = world          # §1.1: the ends that admission recorded on its way to the refusal, which stay


class World:
    def __init__(self, **switches):
        self.sw = dict(SWITCHES)
        self.sw.update(switches)
        self.G = 1                 # the space's generation
        self.rev = 0               # the revision
        self.now = 0               # ledger time
        self.entries = []          # the ledger
        self.ids = {}              # (principal, seat or none, id) -> (digest, kind, ref)
        self.roles = {}            # declared names: agents, kinds of claim, roles
        self.bindings = {}         # holds on seats
        self.tasks = {}            # what is owed
        self.sets = {}             # copies that a line closes together, and asks
        self.messages = {}         # what was said (when message_kind)
        self.evidence = []         # answers, posts, reports, records
        self.gated = {}            # acts that wait
        self.heads = {}            # seat -> list of things served
        self.cursors = {}          # (principal, seat) -> n: how far each runtime has taken a seat's head in (signals)
        self.places = {}           # seat -> n: the position shown at a seat, how many items of its head are passed (§4.6)
        self.memory = {}           # principal -> what its process took in and has not shown (lost on a crash)
        self.seen = {}             # seat -> set of things an agent at that seat was shown
        self.grants = {}           # fact -> set of extra readers
        self.index = {}            # the search index: fact -> the audience as last indexed
        self.pending = {}          # acts judged and not yet committed (only when not serialisable)
        self.counts = {}           # measures, kept in the admitting step
        self.refusals = {}         # refusals, counted by code (signals)
        self.log = []              # a trace of events, for a failure report
        # what lies outside the ledger and survives a restore
        self.outside = {"resource_max": {}, "effects": [], "tokens_issued": [], "max_rev": 0,
                        "task_ids": {}, "reads": [], "took_effect": []}

    def clone(self):
        w = World.__new__(World)
        refusals = self.__dict__.pop("refusals")
        after_due = self.__dict__.pop("after_due", None)
        try:
            w.__dict__ = copy.deepcopy(self.__dict__)
        finally:
            self.refusals = refusals
            if after_due is not None:
                self.after_due = after_due
        w.refusals = refusals                         # §1.1: counted outside the revision, so a refused act's count stays
        if after_due is not None:                     # §8.1 step 4: what the act's step kept so far, were it refused,
            w.after_due = after_due                   # stays with it however often the step copies the state
        return w

    def acting(self):
        """The seat the act under way is made as, and the seat it acts at, a task's seat for an act on a task (§2)."""
        at = self.__dict__.get("_seat")
        return self.__dict__.get("_agent_seat") or at, at

    # ---- the ledger ----
    def entry(self, author, act, outcome="admitted", **effects):
        if author == PLANE and outcome == "admitted":
            outcome = "applied"                       # §1.1: a reaction of the plane is applied, with when it was due
            if effects.get("due") is None:            # made in an act's own step: due then
                effects["due"] = self.now
            seen = self.outside.setdefault("reactions", {})
            k = (act[0], act[1] if len(act) > 1 else None, self.G)
            seen[k] = seen.get(k, 0) + 1
            effects.setdefault("id", "%s:%s:%d:%d" % (act[0], act[1] if len(act) > 1 else "", self.G, seen[k]))   # §8.2
        elif author != PLANE:
            effects.pop("due", None)                  # §1.1: only a reaction says when it was due; an act says nothing else
            self.__dict__.pop("after_due", None)      # §1.1: an act recorded is admitted; what fell due on its way stands
        self.rev += 1
        self.outside["max_rev"] = max(self.outside["max_rev"], self.rev)
        from .entry import shape
        e = shape(self, author, act, outcome, effects, PLANE)   # §1.1: the record in the text's own words
        self.entries.append(e)
        return e

    def refuse(self, code, rule=None, author=None, **details):
        rule = rule if rule is not None else RULE_OF.get(code)
        self.refusals[code] = self.refusals.get(code, 0) + 1   # counted; no entry, no revision
        author = author if author is not None else self.__dict__.get("_author")
        key = (code, rule, author)                    # §1.1: by code, by the rule, and by author
        self.refusals[key] = self.refusals.get(key, 0) + 1
        raise Refused(code, world=self.__dict__.get("after_due"), rule=rule, **details)

    def serve(self, seat, kind, ref):
        """Advance a seat's head in the step that records the thing."""
        self.heads.setdefault(seat, []).append((kind, ref))

    def key(self):
        """A hashable summary of the state, for the explorer's visited set."""
        d = dict(self.__dict__)
        d.pop("after_due", None)
        d.pop("log", None)
        return repr(sorted((k, repr(v)) for k, v in d.items()))
