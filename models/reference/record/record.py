# SPDX-License-Identifier: Apache-2.0
"""Records the conformance kit's vectors from this model's own suite: a pytest plugin, and the command that runs it.

    uv run python record/record.py      # from `models/reference`: writes `spec/vectors/` and `spec/recorded.json`

First, during each test, every call the test makes to one of the model's inputs is recorded as an edge from the state
it was given to the state it returned, with what it was given and what came back. A change to a state made outside
such a call is caught by comparing the state's fingerprint with the one the last call left: a change to a setting
becomes a `settings` step, and any other change makes the scenario unrecordable.

Then, when the test has passed, the tree of states is cut into paths from a fresh space. Each path is replayed through
the driver (`record/driver.py`) into a fresh model. At every step the replay must answer as the test's call did and
leave the same state, fingerprint for fingerprint, or the path is cut there. The observations and reads are taken from
that replay, and the model's ids are given names in the order they first appear (`record/places.py`).

Every test of the suite is in the report, `spec/recorded.json`: recorded, with its vectors, or not, with why. The tests
that are no scenarios (`EXCLUDED`) are left out by name, each with its reason: those that hold the recorded vectors
against the model (`HOLDERS`), those that walk the model for the replayer (`WALKERS`), and those that hold a property over
walks drawn from a seed (`SEEDED`).
"""
import copy
import functools
import inspect
import json
import os
import re
import sys

import pytest

HERE = os.path.dirname(os.path.abspath(__file__))
MODEL = os.path.dirname(HERE)
ROOT = os.path.dirname(os.path.dirname(MODEL))
# Run as a script, this file's folder comes first on the path, where `record` would name this file and not the package.
sys.path[:] = [MODEL] + [p for p in sys.path if os.path.abspath(p or os.curdir) not in (HERE, MODEL)]

from record import driver as DM  # noqa: E402
from record import places as P  # noqa: E402
from kernel import door as D, grants as GR, holds as H, judged as J, meters as M, names as N  # noqa: E402
from kernel import rules as R, tasks as T, wakes as W  # noqa: E402
from kernel import surface as SURF  # noqa: E402
from kernel import world as WORLD  # noqa: E402
from kernel.world import OWNER, SWITCHES, Refused, World  # noqa: E402

# Where the vectors and the report are written; a run that records elsewhere, to compare, names other places.
OUT = os.environ.get("RECORD_VECTORS", os.path.join(ROOT, "spec", "vectors"))
REPORT = os.environ.get("RECORD_REPORT", os.path.join(ROOT, "spec", "recorded.json"))

# The tests that hold the recorded vectors against the model: no scenarios, so never recorded.
HOLDERS = frozenset("tests/test_vectors.py::" + name for name in (
    "test_every_committed_vector_replays_through_the_surface",
    "test_a_vector_edited_by_one_value_differs_from_the_model_at_that_value",
    "test_the_comparison_finds_each_kind_of_difference_where_it_is",
    "test_the_comparison_passes_what_the_page_calls_the_same",
    "test_the_report_accounts_for_every_test_of_the_suite",
    "test_every_section_of_the_text_carries_a_vector_or_a_mark",
    "test_a_refusal_carries_the_values_the_kit_records_for_its_code_and_no_other",
))

# The tests that walk the model for the replayer (`record/walk.py`): no scenarios, so never recorded.
WALKERS = frozenset("tests/test_walk.py::" + name for name in (
    "test_a_seed_walked_twice_gives_the_same_lines",
    "test_a_recorded_walk_is_what_its_seed_gives_today",
    "test_a_step_withdrawn_leaves_the_names_the_reads_and_the_state_as_they_were",
    "test_a_read_named_unread_is_never_stated_again",
    "test_a_heartbeat_on_a_binding_from_one_that_attends_its_seat_and_did_not_take_it_is_walked",
    "test_a_release_with_something_due_on_what_it_names_is_known",
    "test_an_act_on_a_task_made_as_another_seat_its_principal_attends_is_walked",
    "test_a_take_that_ends_a_hold_whose_term_ran_out_before_its_lease_is_walked",
    "test_a_step_while_a_hold_whose_lease_presence_breaks_is_past_its_term_is_walked",
    "test_a_step_beside_a_hold_past_its_term_outside_its_chain_and_its_place_is_walked_and_so_is_one_inside",
    "test_a_step_the_model_refuses_right_after_an_act_that_ended_a_hold_is_walked",
    "test_a_send_or_a_take_refused_for_its_seat_is_walked_whatever_falls_due_on_its_way",
    "test_an_act_that_names_a_task_past_its_deadline_is_known_where_the_model_applies_nothing",
    "test_an_act_whose_own_chain_holds_a_hold_past_its_term_is_known_where_the_model_applies_nothing",
    "test_an_act_the_model_brings_nothing_up_to_date_for_is_walked_where_only_a_hold_outside_its_own_chain_is_due",
    "test_an_act_on_a_task_that_ends_the_binding_it_is_made_under_is_walked_and_so_is_one_beside_another_seat_s_binding",
    "test_a_step_whose_answer_made_a_message_no_entry_names_is_walked_as_a_send_s_is",
    "test_an_answer_naming_a_set_made_as_a_seat_its_author_does_not_attend_is_walked",
    "test_an_end_of_a_task_under_a_hold_whose_lease_work_breaks_is_walked_as_a_take_and_a_report_on_work_are",
    "test_a_pass_of_the_courier_or_a_restore_that_ends_a_hold_is_walked",
    "test_every_step_the_walk_gives_as_known_is_under_release",
    "test_no_answer_that_known_can_return_is_a_clause_but_release",
    "test_a_take_of_a_task_made_as_another_seat_its_principal_attends_is_walked",
    "test_an_answer_of_a_task_made_as_another_seat_its_principal_attends_is_walked",
    "test_a_completion_report_made_as_another_seat_its_principal_attends_is_walked",
    "test_a_release_of_a_task_made_as_another_seat_its_principal_attends_is_walked",
    "test_an_act_is_not_known_where_the_courier_s_pass_fails",
))

# The tests that hold a property over walks drawn from a seed: each is many histories and no scenario, so never recorded.
SEEDED = frozenset("tests/test_wake_walks.py::" + name for name in (
    "test_no_two_calls_are_made_at_an_address_within_a_doors_wait_unless_an_ok_came_between",
    "test_every_ok_that_ends_a_request_is_counted_once_to_one_who_asked",
))

# Each test that is no scenario, with the reason the report gives for it.
EXCLUDED = {**{test: "holds the recorded vectors against the model: it is no scenario" for test in HOLDERS},
            **{test: "walks the model for the replayer: it is no scenario" for test in WALKERS},
            **{test: "holds a property over walks drawn from a seed: it is no scenario" for test in SEEDED}}

# ---- the model's inputs, and what each is in the specification's terms ----
INPUTS = {
    H: ["declare", "take", "assign", "release", "revoke", "heartbeat", "amend_role", "tick", "courier", "outage",
        "effect", "backup", "restore", "judge", "commit"],
    T: ["send", "send_each", "ask", "post", "hand", "take_task", "show", "end_turn", "take_on", "answer", "complete",
        "release_task", "refuse_task", "cancel", "amend", "take_amend", "retire", "add_to_ask", "plan_send",
        "apply_plan", "count_by", "judge", "commit"],
    D: ["open_door", "turn_ended", "react", "reply", "unsent", "wake_reply", "pull", "release", "redrive"],
    R: ["approve", "revoke_principal", "hand_task", "witness", "take_in", "show_all", "crash", "brief", "grant",
        "revoke_grant", "reindex", "search"],
    M: ["declare_meter", "name_recorders", "send_under", "record_cost"],
    J: ["declare_kind", "declare_clause", "enforce", "record", "override", "revoke_judge", "send", "due"],
    N: ["declare_kind", "reads", "require_from_epoch", "declare_clause", "apply_rules", "send_kind"],
    W: ["card", "send", "spend_line", "serve_notice"],
    GR: ["grant", "revoke", "send_for"],
    SURF: ["take", "transfer", "send", "apply", "ask", "post", "answer", "report", "attend", "release", "refuse",
           "cancel", "amend", "assign", "revoke", "grant", "witness", "rule", "heartbeat", "pull", "cursor", "news",
           "reply", "wake_reply", "courier", "tick", "outage", "backup", "restore", "door", "card", "show_token", "unsent"],
}
MODNAME = {SURF: "surface", H: "holds", T: "tasks", D: "door", R: "rules", M: "meters", J: "judged", N: "names", W: "wakes", GR: "grants"}

# inputs with no form in the specification's terms, each with why
NOT_SPEC = {
    "holds.judge": "judges a take apart from its commit: the switch `serialisable` off",
    "holds.commit": "commits a take judged earlier: the switch `serialisable` off",
    "tasks.judge": "judges a send apart from its commit: the switch `serialisable` off",
    "tasks.commit": "commits a send judged earlier: the switch `serialisable` off",
    "tasks.hand": "the plane's hand made by the test, outside the courier",
    "tasks.retire": "retires a task from storage, which the model does by a call with no act",
    "rules.take_in": "moves a runtime's process memory, which has no observation",
    "rules.show_all": "moves a runtime's process memory, which has no observation",
    "rules.crash": "a runtime's process dies: its memory has no observation",
    "rules.brief": "hands a brief by a call that sets cursors directly",
    "rules.grant": "a read grant on one fact, made with no author",
    "rules.revoke_grant": "a read grant on one fact, revoked with no author",
    "rules.reindex": "runs the search index, which is not an input",
    "rules.search": "searches through the index, a read that no vector holds",
    "wakes.serve_notice": "serves a subscription's notice the model has no subscription for",
}


def to_step(mod, fn, a):
    """One call of the model as a step of the format. `a` holds the call's arguments by name, the world left out.
    Values stay the model's own: the recorder names ids afterwards."""
    s = seat_or
    key = "%s.%s" % (mod, fn)
    if key in NOT_SPEC:
        raise Unrecordable("calls `%s`: %s" % (key, NOT_SPEC[key]))
    act = lambda _act, _by, _at=None, **f: dict(do="act", act=_act, by=_by, **({"as": s(_at)} if _at is not None else {}), **f)
    if mod == "surface":
        return _surface_step(fn, a, act, s)
    if key == "holds.declare":
        decl = dict(a["decl"])
        return act("rule", a["by"], declares="role", name=a["name"], declaration=_decl(decl))
    if key == "holds.amend_role":
        return act("rule", a["by"], declares="role amendment", name=a["name"], declaration=_decl(dict(a["changes"])))
    if key == "holds.take":
        kw = dict(a["kw"])
        f = {"seat": s((a["name"], a["region"]))}
        at = kw.pop("as_seat", None)
        if kw.get("units", 1) != 1:
            f["units"] = kw["units"]
        kw.pop("units", None)
        if kw.get("presenting") is not None:
            f["incarnation"] = kw["presenting"]
        kw.pop("presenting", None)
        if kw.pop("offered", False):
            raise Unrecordable("a take told it is offered (`offered=True`), with no `assign` behind it")
        if kw:
            raise Unrecordable("a take with %s" % sorted(kw))
        return act("take", a["principal"], at, **f)
    if key == "holds.assign":
        return act("assign", a["by"], seat=s((a["name"], a["region"])), to=a["principal"])
    if key == "holds.release":
        return act("release", a["principal"], hold=a["bid"])
    if key == "holds.revoke":
        return act("revoke", a["by"], hold=a["bid"], ground=a["ground"])
    if key == "holds.heartbeat":
        return dict(do="signal", signal="heartbeat", by=a["principal"], hold=a["bid"])
    if key == "holds.tick":
        return dict(do="time", advance=a["n"])
    if key == "holds.courier":
        return dict(do="courier")
    if key == "holds.outage":
        return dict(do="outage", length=a["n"])
    if key == "holds.effect":
        return dict(do="resource", by=a["principal"], hold=a["bid"], resource=a["resource"])
    if key == "holds.backup":
        return dict(do="backup")
    if key == "holds.restore":
        return dict(do="restore")
    if key in ("tasks.send", "wakes.send", "meters.send_under", "names.send_kind", "grants.send_for", "judged.send"):
        kw = dict(a.get("kw", {}))
        f = {"to": s(a["to"]), "content": a["content"]}
        if key == "wakes.send" and a.get("wake"):
            f["wake"] = True
        if key == "meters.send_under":
            f["budget"] = dict(a["budget"])
            if a.get("parent") is not None:
                f["parent"] = a["parent"]
        if key == "names.send_kind":
            f["kind"], f["fields"] = a["kind"], dict(a["fields"])
            if a.get("synopsis") is not None:
                f["synopsis"] = a["synopsis"]
        if key == "grants.send_for":
            f["grant"] = a["gid"]
            if a.get("gate") is not None:
                kw["gate"] = a["gate"]
        if key == "judged.send":
            pass                                        # the clause in force covers it; the act names none
        if key == "tasks.send":
            if kw.pop("budgeted", False):
                raise Unrecordable("a send told it carries a budget (`budgeted=True`) without one")
        _send_fields(f, kw)
        return act("send", a["principal"], a["as_seat"], **f)
    if key == "tasks.send_each":
        if a.get("counted") or a.get("fixed") is not T._UNREAD:
            raise Unrecordable("a selection told it was counted or fixed (`counted`, `fixed`): the plan's own pass")
        f = {"to": [s(x) for x in a["seats"]], "content": a["content"]}
        _send_fields(f, {k: a[k] for k in ("line", "deadline", "default", "rest", "asserted", "turn", "parent", "budget")})
        return act("send", a["principal"], a["as_seat"], **f)
    if key == "tasks.plan_send":
        f = {"to": [s(x) for x in a["seats"]], "content": a["content"], "plan": True}
        _send_fields(f, {k: a[k] for k in ("turn", "parent", "budget", "expires")})
        return act("send", a["principal"], a["as_seat"], **f)
    if key == "tasks.apply_plan":
        return act("apply", a["principal"], a["as_seat"], plan=a["digest"])
    if key == "tasks.ask":
        f = {"to": s(a["to"]), "content": a["content"], "expected": [s(x) for x in a["expected"]], "line": _line(a["line"])}
        for k in ("deadline", "asserted", "turn", "budget"):
            if a.get(k) is not None:
                f[k] = a[k]
        if a.get("default", "stop") != "stop":
            f["default"] = a["default"]
        if a.get("escalation"):
            f["escalation"] = [s(x) for x in a["escalation"]]
        return act("ask", a["principal"], a["as_seat"], **f)
    if key == "tasks.add_to_ask":
        f = {"set": a["sid"], "add": [s(x) for x in a["members"]]}
        if a.get("asserted") is not None:
            f["asserted"] = a["asserted"]
        return act("ask", a["principal"], **f)
    if key == "tasks.post":
        f = {"audience": [s(x) for x in a["audience"]], "content": a["content"]}
        if a.get("asserted") is not None:
            f["asserted"] = a["asserted"]
        return act("post", a["principal"], a["as_seat"], **f)
    if key == "tasks.take_task":
        return act("take", a["principal"], task=a["tid"])
    if key == "tasks.show":
        return dict(do="signal", signal="cursor", by=a["principal"], shown=a["tid"])
    if key == "tasks.end_turn":                         # no form on the surface: the driver cuts the path here
        return act("attend", a["principal"], task=a["tid"])
    if key == "tasks.take_on":
        return act("report", a["principal"], task=a["tid"])
    if key == "tasks.answer":
        f = {"to": a["ref"]}
        if a.get("kind", "answer") != "answer":
            f["kind"] = a["kind"]
        return act("answer", a["principal"], a.get("as_seat"), **f)
    if key == "tasks.complete":
        return act("report", a["principal"], task=a["tid"], kind="completion")
    if key == "tasks.release_task":
        return act("release", a["principal"], task=a["tid"])
    if key == "tasks.refuse_task":
        f = {"task": a["tid"]}
        if a.get("reason", "declined") != "declined":
            f["reason"] = a["reason"]
        return act("refuse", a["principal"], **f)
    if key == "tasks.cancel":
        return act("cancel", a["principal"], **{_kind_key(a["ref"]): a["ref"]})
    if key == "tasks.amend":
        return act("amend", a["principal"], task=a["tid"], deadline=a["deadline"])
    if key == "tasks.take_amend":
        return act("take", a["principal"], amend=a["tid"])
    if key == "tasks.count_by":
        return act("rule", a["by"], declares="attribute", attribute=a["attr"])
    if key == "door.open_door":
        if a.get("order", "head") != "head":
            raise Excluded("a door that hands by its last hand (`order`), a form the text does not take")
        f = dict(do="door", by=a["principal"], registration=a["bid"])
        if a.get("push"):
            f["push"] = True
        if a.get("wait") is not None:
            f["wait"] = a["wait"]
        if a.get("at_once", 1) != 1:
            f["at_once"] = a["at_once"]
        return f
    if key == "door.turn_ended":
        return act("attend", a["principal"], a["seat"], turn=a["turn"])
    if key == "door.react":
        return dict(do="courier")
    if key == "door.reply":
        return dict(do="reply", door=a["bid"], task=a["tid"], answer=a["answer"])
    if key == "door.unsent":
        return dict(do="unsent", door=a["bid"])
    if key == "door.wake_reply":
        return dict(do="reply", door=a["bid"], wake=a["ref"], answer=a["answer"])
    if key == "door.pull":
        return dict(do="signal", signal="pull", by=a["principal"], **{"as": s(a.get("as_seat") or a["seat"])},
                    **({"seat": s(a["seat"])} if a.get("as_seat") not in (None, a["seat"]) else {}), turn=a["turn"],
                    fetch=list(a["fetch"]) if a.get("fetch") is not None else [])
    if key == "door.release":
        return act("release", a["principal"], task=a["tid"])
    if key == "door.redrive":
        if not a.get("reset", True):
            raise Excluded("a redrive that keeps the task's counts (`reset=False`), a form the text does not take")
        return act("assign", a["by"], task=a["tid"])
    if key == "rules.approve":
        return act("witness", a["principal"], gated=a["gid"])
    if key == "rules.revoke_principal":
        return act("revoke", a["by"], principal=a["principal"], since=a.get("since", 0))
    if key == "rules.hand_task":
        if a["to_seat"] != CURRENT["w"].tasks[a["tid"]]["to"]:
            raise Unrecordable("a transfer to another seat than the task's: the surface's `transfer` stays at the seat")
        return act("transfer", a["principal"], task=a["tid"], taker=a["taker"])
    if key == "rules.witness":
        return act("witness", a["principal"], a["as_seat"], task=a["tid"])
    if key == "meters.declare_meter":
        return act("rule", a["by"], declares="meter", name=a["name"], unit=a["unit"], recorders=sorted(a["recorders"]))
    if key == "meters.name_recorders":
        return act("rule", a["by"], declares="recorders", meter=a["meter"], recorders=sorted(a["recorders"]))
    if key == "meters.record_cost":
        return act("witness", a["principal"], cost={"task": a["tid"], "meter": a["meter"], "amount": a["amount"]})
    if key == "judged.declare_kind":
        return act("rule", a["by"], declares="judged kind", name=a["kind"], statement=a["statement"],
                   planted=[list(p) for p in a["planted"]], role=a["role"], vacant=a["vacant"])
    if key == "judged.declare_clause":
        f = dict(declares="judged clause", name=a["name"], kind=a["kind"], reads_for=a["reads_for"],
                 accepts=dict(a["accepts"]) if isinstance(a["accepts"], dict) else list(a["accepts"]),
                 wait=a["wait"], on_silence=a["on_silence"], aim=a["aim"])
        if a.get("floor") is not None:
            f["floor"] = a["floor"]
        return act("rule", a["by"], **f)
    if key == "judged.enforce":
        return act("rule", a["by"], declares="enforce", name=a["name"])
    if key == "judged.record":
        return act("witness", a["principal"], a["as_seat"], judged=a["kind"], over=a["digest"], belief=a["belief"],
                   answerer=a["by"])
    if key == "judged.override":
        return act("witness", a["principal"], a["as_seat"], judged=a["kind"], over=a["digest"], settles=a["passes"],
                   reason=a["reason"])
    if key == "judged.revoke_judge":
        return act("revoke", a["by"], principal=a["principal"])
    if key == "judged.due":
        return dict(do="courier")
    if key == "names.declare_kind":
        f = dict(declares="kind", name=a["kind"], fields=sorted(a["fields"]))
        if a.get("required"):
            f["required"] = sorted(a["required"])
        if a.get("synopsis") is not None:
            f["synopsis"] = a["synopsis"]
        return act("rule", a["by"], **f)
    if key == "names.reads":
        f = dict(declares="reader", reader=a["reader"], kind=a["kind"], field=a["field"], effect=a["effect"])
        if a.get("binds") is not None:
            f["binds"] = a["binds"]
        return act("rule", a["by"], **f)
    if key == "names.require_from_epoch":
        return act("rule", a["by"], declares="required field", kind=a["kind"], field=a["field"])
    if key == "names.declare_clause":
        f = dict(declares="clause", name=a["name"], effect=a["effect"])
        if a.get("confidential"):
            f["confidential"] = True
        return act("rule", a["by"], **f)
    if key == "names.apply_rules":
        f = dict(declares="epoch", digest=a["digest"])
        if a.get("commit") is not None:
            f["commit"] = a["commit"]
        return act("rule", a["by"], **f)
    if key == "wakes.card":
        f = dict(do="card", by=a["principal"], registration=a["bid"])
        for k in ("wakeable", "arrivals_wake", "repeat_safe"):
            if a.get(k):
                f[k] = True
        for k in ("wake_cost", "wait"):
            if a.get(k) is not None:
                f[k] = a[k]
        return f
    if key == "wakes.spend_line":
        return dict(do="settings", set={"spend on wakes": {"per_send": dict(a.get("per_send") or {}),
                                                          "per_day": dict(a.get("per_day") or {})}})
    if key == "grants.grant":
        return act("grant", a["grantor"], to=a["grantee"], acts=sorted(a["acts"]))
    if key == "grants.revoke":
        return act("revoke", a["by"], grant=a["gid"])
    raise Unrecordable("calls `%s`, which the recorder does not translate" % key)


def _surface_step(fn, a, act, s):
    """A call of the model's surface, as a step: one to one. An act's `id`, where the call gives one, is the step's."""
    step = _surface_step_body(fn, a, act, s)
    if step.get("do") == "act" and a.get("id") is not None:
        step["id"] = a["id"]
    if fn == "witness" and "as" not in step:
        step["as"] = None                               # the surface's witness takes the seat as the call names it,
    if step.get("do") == "act" and "as" not in step and fn != "rule":
        step["as"] = None                               # any act as its call names its seat, none included
    return step                                         # none included: never guessed


SURFACE_RULE = {"role": "role", "meter": "meter", "recorders": "recorders", "count_by": "attribute",
                "judged kind": "judged kind", "judged clause": "judged clause", "enforce": "enforce", "kind": "kind",
                "reader": "reader", "required": "required field", "clause": "clause", "apply": "epoch",
                "limit": "limit"}


def _surface_step_body(fn, a, act, s):
    w = CURRENT["w"]
    kw = dict(a.get("kw", {}))
    if fn == "take":
        if a["what"] in w.tasks or a.get("task"):
            step = act("take", a["principal"], **({"amend": a["what"]} if a.get("amend") else {"task": a["what"]}))
            step["as"] = s(a["as_seat"]) if a.get("as_seat") is not None else None   # the seat its call named
            return step
        f = {"seat": s((a["what"], a["region"]))}
        units, presenting = a.get("units", kw.get("units", 1)), a.get("presenting", kw.get("presenting"))
        if units != 1:
            f["units"] = units
        if presenting is not None:
            f["incarnation"] = presenting
        if set(kw) - {"units", "presenting"}:
            raise Unrecordable("a take with %s" % sorted(set(kw) - {"units", "presenting"}))
        return act("take", a["principal"], a.get("as_seat"), **f)
    if fn == "transfer":
        return act("transfer", a["principal"], a.get("as_seat"), task=a["tid"], taker=a["taker"])
    if fn == "send":
        to = a["to"]
        f = {"to": [s(x) for x in to] if isinstance(to, list) else s(to), "content": a["content"]}
        for k in ("wake", "plan"):
            if a.get(k):
                f[k] = True
        for k in ("budget", "grant", "capacity", "kind", "fields", "synopsis"):
            if a.get(k) is not None:
                f[k] = a[k]
        _send_fields(f, kw)
        return act("send", a["principal"], a["as_seat"], **f)
    if fn == "apply":
        return act("apply", a["principal"], a["as_seat"], plan=a["digest"])
    if fn == "ask":
        if a.get("add_to") is not None:
            return dict(act("ask", a["principal"], set=a["add_to"], add=[s(x) for x in a["members"]]),
                        **{"as": s(a.get("as_seat")) if a.get("as_seat") is not None else None})   # as the call names it
        f = {"to": s(a["to"]), "content": a["content"], "expected": [s(x) for x in kw.pop("expected")],
             "line": _line(kw.pop("line"))}
        if kw.get("escalation"):
            f["escalation"] = [s(x) for x in kw.pop("escalation")]
        if kw.get("default", "stop") == "stop":
            kw.pop("default", None)
        f.update({k: v for k, v in kw.items() if v is not None})
        return act("ask", a["principal"], a["as_seat"], **f)
    if fn == "post":
        return act("post", a["principal"], a["as_seat"], audience=[s(x) for x in a["audience"]], content=a["content"], **kw)
    if fn == "answer":
        f = {"to": a["ref"]}
        if a.get("kind", "answer") != "answer":
            f["kind"] = a["kind"]
        return act("answer", a["principal"], a.get("as_seat"), **f)
    if fn == "report":
        return act("report", a["principal"], a.get("as_seat"), task=a["tid"], **({"kind": "completion"} if a.get("completion") else {}))
    if fn == "attend":
        return act("attend", a["principal"], a["seat"], turn=a["turn"])
    if fn == "release":
        return act("release", a["principal"], a.get("as_seat"), **({"task": a["ref"]} if a["ref"] in w.tasks else {"hold": a["ref"]}))
    if fn == "refuse":
        return act("refuse", a["principal"], a.get("as_seat"), task=a["tid"], **({"reason": a["reason"]} if a.get("reason", "declined") != "declined" else {}))
    if fn == "cancel":
        return act("cancel", a["principal"], a.get("as_seat"), **{_kind_key(a["ref"]): a["ref"]})
    if fn == "amend":
        return act("amend", a["principal"], a.get("as_seat"), task=a["tid"], deadline=a["deadline"])
    if fn == "assign":
        if a.get("region") is None and a.get("principal") is None:     # a redrive names its task alone (§4.5)
            return act("assign", a["by"], a.get("as_seat"), task=a["what"])
        return act("assign", a["by"], a.get("as_seat"), seat=s((a["what"], a["region"])), to=a["principal"])
    if fn == "revoke":
        t = a["target"]
        if t in w.bindings:
            return act("revoke", a["by"], a.get("as_seat"), hold=t, ground=a.get("ground"))
        if t in getattr(w, "powers", {}):
            return act("revoke", a["by"], a.get("as_seat"), grant=t)
        return act("revoke", a["by"], a.get("as_seat"), principal=t, since=a.get("since", 0))
    if fn == "grant":
        return act("grant", a["grantor"], a.get("as_seat"), to=a["grantee"], acts=sorted(a["acts"]),
                   **({"capacity": a["capacity"]} if a.get("capacity") is not None else {}))
    if fn == "witness" and a.get("capacity") is not None:
        a = dict(a)
        cap = a.pop("capacity")
        st = _surface_step_body("witness", a, act, s)
        st["capacity"] = cap
        return st
    if fn == "witness":
        if a.get("ref") is not None and a.get("meter") is None and a.get("kind") is None \
                and (a["ref"] in w.gated or a["ref"] not in w.tasks and T.of_kind(a["ref"], "g")):   # by its form
            return act("witness", a["principal"], a.get("as_seat"), gated=a["ref"])
        if a.get("meter") is not None:
            return act("witness", a["principal"], a.get("as_seat"), cost={"task": a["ref"], "meter": a["meter"], "amount": a["amount"]})
        if a.get("kind") is not None and a.get("settles") is not None:
            return act("witness", a["principal"], a.get("as_seat"), judged=a["kind"], over=a["digest"], settles=a["settles"], reason=a["reason"])
        if a.get("kind") is not None:
            return act("witness", a["principal"], a.get("as_seat"), judged=a["kind"], over=a["digest"], belief=a["belief"], answerer=a["by"])
        return act("witness", a["principal"], a.get("as_seat"), task=a["ref"])
    if fn == "rule" and a.get("as_seat") is not None:
        a = dict(a)
        seat = a.pop("as_seat")
        st = _surface_step_body("rule", a, act, s)
        st["as"] = s(seat)
        return st
    if fn == "rule":
        what, name, decl = a["what"], a.get("name"), dict(a["decl"])
        d = SURFACE_RULE[what]
        if d == "role":
            return act("rule", a["by"], declares="role", name=name, declaration=_decl(decl))
        if d == "meter":
            return act("rule", a["by"], declares="meter", name=name, unit=decl.get("unit", name),
                       recorders=sorted(decl.get("recorders", ())))
        if d == "recorders":
            return act("rule", a["by"], declares="recorders", meter=name, recorders=sorted(decl["recorders"]))
        if d == "attribute":
            return act("rule", a["by"], declares="attribute", attribute=name)
        if d == "judged kind":
            return act("rule", a["by"], declares="judged kind", name=name, statement=decl["statement"],
                       planted=[list(p) for p in decl["planted"]], role=decl.get("role", "judge"),
                       vacant=decl.get("vacant", "reviewer"))
        if d == "judged clause":
            f = dict(declares="judged clause", name=name, kind=decl["kind"], reads_for=decl.get("reads_for"),
                     accepts=dict(decl["accepts"]) if isinstance(decl["accepts"], dict) else list(decl["accepts"]),
                     wait=decl.get("wait", 60), on_silence=decl.get("on_silence", "stop"), aim=decl.get("aim", "send"))
            if decl.get("floor") is not None:
                f["floor"] = decl["floor"]
            return act("rule", a["by"], **f)
        if d == "enforce":
            return act("rule", a["by"], declares="enforce", name=name)
        if d == "kind":
            f = dict(declares="kind", name=name, fields=sorted(decl.get("fields", ())))
            if decl.get("required"):
                f["required"] = sorted(decl["required"])
            if decl.get("synopsis") is not None:
                f["synopsis"] = decl["synopsis"]
            return act("rule", a["by"], **f)
        if d == "reader":
            f = dict(declares="reader", reader=decl["reader"], kind=name, field=decl["field"], effect=decl.get("effect", "log"))
            if decl.get("binds") is not None:
                f["binds"] = decl["binds"]
            return act("rule", a["by"], **f)
        if d == "required field":
            return act("rule", a["by"], declares="required field", kind=name, field=decl["field"])
        if d == "clause":
            f = dict(declares="clause", name=name, effect=decl["effect"])
            if decl.get("confidential"):
                f["confidential"] = True
            return act("rule", a["by"], **f)
        if d == "epoch":
            f = dict(declares="epoch", digest=decl["digest"])
            if decl.get("commit") is not None:
                f["commit"] = decl["commit"]
            return act("rule", a["by"], **f)
        return act("rule", a["by"], declares="limit", lines={k: list(v) if isinstance(v, tuple) else v
                                                            for k, v in decl.items()})
    if fn == "door":
        f = dict(do="door", by=a["principal"], registration=a["bid"])
        if a.get("push"):
            f["push"] = True
        if a.get("wait") is not None:
            f["wait"] = a["wait"]
        if a.get("at_once", 1) != 1:
            f["at_once"] = a["at_once"]
        return f
    if fn == "card":
        f = dict(do="card", by=a["principal"], registration=a["bid"])
        for k in ("wakeable", "arrivals_wake", "repeat_safe"):
            if a.get(k):
                f[k] = True
        for k in ("wake_cost", "wait"):
            if a.get(k) is not None:
                f[k] = a[k]
        return f
    if fn == "show_token":
        return dict(do="resource", by=a["principal"], hold=a["bid"], resource=a["resource"])
    if fn == "unsent":
        return dict(do="unsent", door=a["bid"])
    if fn == "heartbeat":
        return dict(do="signal", signal="heartbeat", by=a["principal"], hold=a["bid"])
    if fn == "pull":
        return dict(do="signal", signal="pull", by=a["principal"], **{"as": s(a.get("as_seat") or a["seat"])},
                    **({"seat": s(a["seat"])} if a.get("as_seat") not in (None, a["seat"]) else {}), turn=a["turn"],
                    fetch=list(a["fetch"] or []))
    if fn == "cursor":
        return dict(do="signal", signal="cursor", by=a["principal"], shown=a["tid"])
    if fn == "news":
        return dict(do="signal", signal="news", by=a["principal"], **{"as": s(a["seat"])}, mark=a["mark"])
    if fn == "reply":
        return dict(do="reply", door=a["bid"], task=a["tid"], answer=a["answer"])
    if fn == "wake_reply":
        return dict(do="reply", door=a["bid"], wake=a["ref"], answer=a["answer"])
    if fn == "courier":
        return dict(do="courier")
    if fn == "tick":
        return dict(do="time", advance=a["n"])
    if fn == "outage":
        return dict(do="outage", length=a["n"])
    if fn in ("backup", "restore"):
        return dict(do=fn)
    raise Unrecordable("calls `surface.%s`, which the recorder does not translate" % fn)


def seat_of(step, w):
    """The seat an act is made as, where the call does not name it, by the surface's own rule (`surface._as`,
    `surface._agent_seat`): a party's act on a task is made as the agent's seat it acts through at the task's address;
    a take in its own name names no seat, as the surface's entry for it does; a cancel or an amend, as the task's or the set's sender; an ask's
    added members, as the seat it asked as; a hold's release, as the seat that holds it, or the hold's own seat where a
    principal holds it. The owner's acts are made
    as no seat (`null`)."""
    by, act = step.get("by"), step["act"]
    task = step.get("task") or step.get("amend")
    if act == "answer" and step.get("to") in w.tasks:
        task = step["to"]
    if task in w.tasks and act in ("take", "transfer", "report", "release", "refuse", "answer"):
        return DM.seat_s(SURF._agent_seat(w, by, w.tasks[task]["to"]))
    if act == "witness" and "cost" in step and step["cost"]["task"] in w.tasks:
        return DM.seat_s(SURF._agent_seat(w, by, w.tasks[step["cost"]["task"]]["to"]))
    if act in ("amend", "cancel"):
        thing = w.tasks.get(task) or w.tasks.get(step.get("task")) or w.sets.get(step.get("set"))
        return DM.seat_s(thing["sender"]) if thing else None
    if act == "ask" and "add" in step and step.get("set") in w.sets:
        return DM.seat_s(w.sets[step["set"]]["sender"])   # the asker adds members as the seat it asked as (§4.7)
    if act == "release" and "hold" in step and step["hold"] in w.bindings:
        b = w.bindings[step["hold"]]
        return DM.seat_s(b["holder"] if not isinstance(b["holder"], str) else (b["role"], b["region"]))
    return None


CURRENT = {}


def _kind_key(ref):
    return "set" if ref in CURRENT["w"].sets else "task"


def seat_or(x):
    if isinstance(x, tuple) and len(x) == 2 and isinstance(x[0], str) and isinstance(x[1], (str, tuple)):
        return DM.seat_s(x)
    return x


def _line(line):
    if line is None:
        return None
    if not isinstance(line, dict):
        raise Unrecordable("a line the format has no word for: %r" % (line,))
    n = line.get("n")
    if set(line) != {"n"}:
        raise Unrecordable("a line with %s" % sorted(line))
    return {"k_of_n": n} if isinstance(n, int) else n


def _gate(g):
    if g is None or g == "approval":
        return g
    if isinstance(g, tuple) and g[0] == "approval" and g[2:] in ((), ("distinct",)):
        return {"approval": sorted(g[1])}
    if isinstance(g, tuple) and g[0] == "approval" and len(g) == 3 and isinstance(g[2], str):
        return {"approval": sorted(g[1]), "mode": g[2]}   # §6.3: only `named` is marked; another, as stated
    if isinstance(g, tuple) and g[0] == "set":
        return {"after": g[1]}
    raise Unrecordable("a gate the format has no word for: %r" % (g,))


def _send_fields(f, kw):
    for k, v in kw.items():
        if v is None:
            continue
        if k == "line":
            f["line"] = _line(v)
        elif k == "gate":
            f["gate"] = _gate(v)
        elif k == "copies" and v == 1:
            continue
        elif k in ("default",) and v == "stop":
            continue
        elif k == "rest" and v == "cancel":
            continue
        elif k == "turn" or k in ("id", "copies", "deadline", "about", "capacity", "default", "rest", "reply_by",
                                  "asserted", "parent", "expires", "budget"):
            f[k] = dict(v) if isinstance(v, dict) else v
        else:
            raise Unrecordable("a send with `%s`" % k)


def _decl(d):
    out = {}
    for k, v in d.items():
        if k == "places":
            v = "any" if v is None else list(v) if isinstance(v, tuple) else v
        elif k == "capacity" and isinstance(v, tuple):
            v = list(v)
        elif k == "eligible" and isinstance(v, (set, frozenset, list, tuple)):
            v = sorted(DM.seat_s(x) if isinstance(x, tuple) else x for x in v)
        out[k] = v
    return out


class Unrecordable(Exception):
    pass


class Excluded(Exception):
    pass


class Cut(Unrecordable):
    """A path whose replay diverges at a step: the steps before it are faithful, and are kept. `via` is the model's
    entry point the test called at that step."""
    def __init__(self, lines, reason, via=None):
        super().__init__(reason)
        self.lines = lines
        self.via = via


REACTION_IDS = {}


def _authors(want, entries):
    """An entry's author, compared apart from the rest of the state: an internal entry point does not say who acts,
    so where the test's entry left the principal, the seat or the capacity unset, the surface's may fill it; every
    field the test's entry set must be the same."""
    if len(want) != len(entries):
        return False
    for a, e in zip(want, entries):
        b = e.get("author")
        if a == "plane" or b == "plane":
            if a != b:
                return False
            continue
        for k, v in a.items():
            if v is not None and b.get(k) != v:
                if os.environ.get("RECORD_DEBUG"):
                    sys.stderr.write("AUTHOR test %r replay %r in %r\n" % (a, b, e.get("act")))
                return False
    return True


# ---- first, during each test: its edges ----
class Recording:
    def __init__(self, nodeid):
        self.nodeid = nodeid
        self.active = True
        self.depth = 0
        self.keep = []          # strong references, so that no id is reused
        self.obj = {}           # id(world) -> node
        self.nodes = []         # node -> dict(fp, parent edge)
        self.edges = []         # dict(src, dst, step, result, refused)
        self.problem = None     # (kind, reason): "unrecordable" or "excluded"
        self.seq = 0

    def flag(self, kind, reason):
        if self.problem is None or (self.problem[0] == "unrecordable" and kind == "excluded"):
            self.problem = (kind, reason)

    def root(self, w, switches):
        off = {k: v for k, v in switches.items() if SWITCHES.get(k, object()) != v}
        if off:
            self.flag("excluded", "runs with the switch %s off" % ", ".join("`%s`" % k for k in sorted(off)))
        n = len(self.nodes)
        self.nodes.append(dict(fp=None, root=True, settings=None))
        self.keep.append(w)
        self.obj[id(w)] = n
        return n

    def settle_root(self, n, w):
        self.nodes[n]["fp"] = DM.fingerprint(w)
        self.nodes[n]["settings"] = DM.model_settings(w)

    def node_of(self, w):
        """The node this world stands at now, with a settings step for any change to a setting made since."""
        if id(w) not in self.obj:
            self.flag("unrecordable", "acts on a state the recorder never saw made (a copy, or one made outside the test)")
            return None
        n = self.obj[id(w)]
        node = self.nodes[n]
        if node.get("root") and node["fp"] is None:
            self.settle_root(n, w)
            return n
        fp = DM.fingerprint(w)
        if fp == node["fp"]:
            return n
        before, after = node["parts"], DM.fingerprint(w, parts=True)
        changed = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
        if node.get("root_like"):
            pass
        if changed != ["counts"] and not (set(changed) <= {"counts", "wakes"} and self._spend_only(node, w)):
            self.flag("unrecordable", "changes the model's state directly (%s)" % ", ".join(changed))
            return None
        diff = self._settings_diff(node["world_settings"], DM.model_settings(w), node["counts"], dict(w.counts))
        if diff is None:
            return None
        return self.add_edge(n, w, dict(do="settings", set=diff), None, False)

    def _spend_only(self, node, w):
        return True

    def _settings_diff(self, before, after, cb, ca):
        for k in set(cb) | set(ca):
            if cb.get(k) == ca.get(k):
                continue
            if k in OWNER:
                if ca.get(k, OWNER[k]) != OWNER[k]:
                    self.flag("excluded", "sets `%s` to `%s`, a form the text does not take" % (k, ca.get(k)))
                    return None
                continue
            if k not in DM.SPEC_NAME and not (isinstance(k, tuple) and k[0] == "open"):
                self.flag("unrecordable", "sets the model's `%s`, which is no setting of the specification" % (k,))
                return None
            if isinstance(k, tuple):
                self.flag("unrecordable", "changes the model's count %r directly" % (k,))
                return None
        diff = {k: after[k] for k in after if after[k] != before.get(k)}
        return diff

    def snapshot(self, n, w):
        node = self.nodes[n]
        node["fp"] = DM.fingerprint(w)
        node["parts"] = DM.fingerprint(w, parts=True)
        node["world_settings"] = DM.model_settings(w)
        node["counts"] = copy.deepcopy(dict(w.counts))
        node["authors"] = [copy.deepcopy(e.get("author")) for e in w.entries]

    def add_edge(self, src, w_out, step, result, refused, test_result=None, fn=None):
        """A step from `src`. A refused step leaves a state only where it recorded what fell due on its way (§1.1):
        the refusal's world, from which a test may go on."""
        dst = None
        if w_out is not None:
            dst = len(self.nodes)
            self.nodes.append(dict(fp=None))
            self.keep.append(w_out)
            self.obj[id(w_out)] = dst
            self.snapshot(dst, w_out)
        self.seq += 1
        self.edges.append(dict(src=src, dst=dst, step=step, result=test_result, refused=refused, seq=self.seq, fn=fn))
        return dst


REC = {"r": None}


def _wrap(mod, name):
    f = getattr(mod, name)
    sig = inspect.signature(f)

    @functools.wraps(f)
    def wrapper(*args, **kwargs):
        rec = REC["r"]
        if rec is None or not rec.active or rec.depth > 0:
            return f(*args, **kwargs)
        w = args[0]
        if not isinstance(w, World):
            rec.flag("unrecordable", "calls `%s.%s` on something that is not a state" % (MODNAME[mod], name))
            return f(*args, **kwargs)
        src = rec.node_of(w)
        if src is not None and rec.nodes[src].get("parts") is None:
            rec.snapshot(src, w)
        bound = sig.bind(*args, **kwargs)
        a = {k: v for k, v in bound.arguments.items() if k != "w"}
        for p in sig.parameters.values():                       # defaults, for the translation
            if p.name not in a and p.default is not inspect.Parameter.empty and p.kind != p.VAR_KEYWORD:
                a[p.name] = p.default
            if p.kind == p.VAR_KEYWORD and p.name not in a:
                a[p.name] = {}
        step = None
        if src is not None and rec.problem is None:
            CURRENT["w"] = w
            try:
                step = to_step(MODNAME[mod], name, copy.deepcopy(a, {id(T._UNREAD): T._UNREAD}))
                if step.get("do") == "act" and "as" not in step:
                    step["as"] = seat_of(step, w)       # every act states its seat, `null` where it is made as none
            except Unrecordable as e:
                rec.flag("unrecordable", str(e))
            except Excluded as e:
                rec.flag("excluded", str(e))
            except Exception as e:                      # a fault of the recorder: reported, never a failed test
                rec.flag("unrecordable", "the recorder could not translate `%s.%s`: %r" % (MODNAME[mod], name, e))
        rec.depth += 1
        try:
            out = f(*args, **kwargs)
        except Refused as r:
            rec.depth -= 1
            if step is not None and rec.problem is None:
                kept = r.world if isinstance(r.world, World) else None   # what the refusal recorded, which stays
                rec.add_edge(src, kept, step, None, True, test_result=("refused", r.code), fn="%s.%s" % (MODNAME[mod], name))
            raise
        except BaseException:
            rec.depth -= 1
            if rec.problem is None:
                rec.flag("unrecordable", "a call of `%s.%s` raised an error other than a refusal" % (MODNAME[mod], name))
            raise
        rec.depth -= 1
        if isinstance(out, tuple) and out and isinstance(out[0], World):
            w_out, result = out[0], out[1] if len(out) > 1 else None
        elif isinstance(out, World):
            w_out, result = out, None
        else:
            w_out, result = w, out                    # changed in place (count_by, spend_line)
        if step is not None and rec.problem is None:
            rec.add_edge(src, w_out, step, result, False, test_result=("ok", copy.deepcopy(result)),
                         fn="%s.%s" % (MODNAME[mod], name))
        return out
    return wrapper


def _read_query(q):
    """A read's query as the format writes it: seats as text, a set's head as `{"set": s}`."""
    out = {}
    for k, v in q.items():
        if isinstance(v, tuple) and len(v) == 2 and v[0] == "set":
            out[k] = {"set": v[1]}
        else:
            out[k] = DM.seat_s(v) if isinstance(v, tuple) else v
    return out


def _wrap_read(f):
    """The surface's `read`: a read that answers is a standing read, and no step; a read that is refused is a step of
    its own, `do: read`, refused with its code (`docs/kit.md`, "Steps"). Only a refusal is recorded."""
    @functools.wraps(f)
    def wrapper(w, query, *args, **kwargs):
        rec = REC["r"]
        if rec is None or not rec.active or rec.depth > 0 or not isinstance(w, World):
            return f(w, query, *args, **kwargs)
        try:
            return f(w, query, *args, **kwargs)
        except Refused as r:
            src = rec.node_of(w)
            if src is not None and rec.problem is None:
                if rec.nodes[src].get("parts") is None:
                    rec.snapshot(src, w)
                rec.add_edge(src, None, {"do": "read", "read": _read_query(query)}, None, True,
                             test_result=("refused", r.code), fn="surface.read")
            raise
    return wrapper


def _install():
    for mod, names in INPUTS.items():
        for name in names:
            if hasattr(mod, name):                      # an input a later model removed is simply not wrapped
                setattr(mod, name, _wrap(mod, name))
    SURF.read = _wrap_read(SURF.read)
    real_init = World.__init__

    def init(self, **switches):
        real_init(self, **switches)
        rec = REC["r"]
        if rec is not None and rec.active and rec.depth == 0:
            rec.root(self, switches)
    World.__init__ = init
    real_clone = World.clone

    def clone(self):
        """A copy a test makes itself is the same state as its source: the recorder knows it as that node, and the change
        the test then makes to it is caught as any change made outside a call."""
        out = real_clone(self)
        rec = REC["r"]
        if rec is not None and rec.active and rec.depth == 0 and id(self) in rec.obj:
            rec.obj[id(out)] = rec.obj[id(self)]
            rec.keep.append(out)
        return out
    World.clone = clone


# ---- then, once it has passed: its paths, replayed ----
def paths(rec):
    """Cut the tree of states into paths from a fresh space: one for each node with no step after it."""
    out_edges = {}
    for e in rec.edges:
        out_edges.setdefault(e["src"], []).append(e)

    def onward(e):                                      # a refused step whose kept state a test went on from
        return e["refused"] and e["dst"] is not None and e["dst"] in out_edges

    for e in rec.edges:
        e["onward"] = onward(e)
    roots = [i for i, n in enumerate(rec.nodes) if n.get("root")]
    result = []
    placed = set()

    stack = [(r, r, []) for r in reversed(roots)]
    while stack:                                        # depth first, without recursion: a walk may be long
        rootn, n, prefix = stack.pop()
        es = sorted(out_edges.get(n, []), key=lambda e: e["seq"])
        refused = [e for e in es if e["refused"] and not onward(e) and e["seq"] not in placed]
        moves = [e for e in es if not e["refused"] or onward(e)]
        here = list(prefix)
        for e in refused:
            placed.add(e["seq"])
            here.append(e)
        if not moves:
            if here:
                result.append((rootn, here))
            continue
        for i, e in reversed(list(enumerate(moves))):
            stack.append((rootn, e["dst"], (here if i == 0 else prefix) + [e]))
    return result


DIGEST = re.compile(r"^(sel|sha):-?[0-9]+$")


class Namer:
    """Names for the ids the model made, in the order they first appear, by kind."""
    def __init__(self):
        self.names, self.count = {}, {}

    def name(self, raw, kind):
        if raw not in self.names:
            self.count[kind] = self.count.get(kind, 0) + 1
            self.names[raw] = "@%s%d" % (kind, self.count[kind])
        return self.names[raw]


def _sub(x, known, namer, strict, path):
    """Replace the model's ids in a value by names, at the places that hold an id (`places.REFERENCE`) and nowhere
    else: a string elsewhere is a literal, though it have an id's text. `strict`: every id must already be named (an
    input). `path` is the value's place."""
    if isinstance(x, str):
        made = DIGEST.match(x)
        if made and x not in known:                     # a plan's or a selection's digest: the plane makes it
            known[x] = "plan" if made.group(1) == "sha" else "selection"
        if x in known and P.is_reference(path):
            if strict and x not in namer.names:
                raise Unrecordable("an input names `%s`, which no observation showed before" % x)
            return namer.name(x, known[x])
        if x.startswith("@"):
            raise Unrecordable("a literal that starts with @: %r" % x)
        if x in known:
            LITERALS.add((".".join(path), x))           # a literal with an id's text, kept a literal
        return x
    if isinstance(x, list):
        if path and path[-1] == "declared":
            return [[y[0], _sub(y[1], known, namer, strict, path + ("=" + y[0],))] if P.is_pair(y)
                    else _sub(y, known, namer, strict, path + ("*",)) for y in x]
        return [_sub(y, known, namer, strict, path + ("*",)) for y in x]
    if isinstance(x, dict):
        return {k: _sub(v, known, namer, strict, path + (k,)) for k, v in x.items()}
    return x


def _sub_query(q, known, namer):
    kind = P.kind_of(q)
    return {k: _sub(v, known, namer, True, ("read", kind) if k == kind else ("read", kind, k)) for k, v in q.items()}


LITERALS = set()


def _known(w, principals):
    k = DM.ids(w)
    k.update(REACTION_IDS)
    clash = set(k) & principals
    for c in clash:
        k.pop(c)                                    # a principal's name that happens to look like an id
    return k


def _sub_step(step, known, namer):
    """A step with its names. A mark given back is named though its generation or its item is gone (§4.6, §9): it is
    what an earlier read showed."""
    known = {**known, **{raw: "mark" for raw, name in namer.names.items() if name.startswith("@mark")}}
    out = {}
    for k, v in step.items():
        if k in ("do", "act", "by", "as", "signal", "step"):
            out[k] = v
        elif k == "over":
            d = DM.digest_of(v)
            out[k] = _sub(d if d is not None else v, known, namer, True, ("input", k))
        else:
            out[k] = _sub(v, known, namer, True, ("input", k))
    return out


def _result_matches(test_result, obs, w):
    if test_result is None:
        return obs["outcome"] != "refused"
    kind, val = test_result
    if kind == "refused":
        return obs["outcome"] == "refused" and obs["refusal"]["code"] == val
    if obs["outcome"] == "refused":
        return False
    return True


def replay_path(rec, rootn, edges):
    """Replay one path through the driver; the vector's lines, or Unrecordable."""
    settings = rec.nodes[rootn]["settings"]
    header = {k: v for k, v in settings.items() if v != DM.SPEC_DEFAULTS[k]}
    w = DM.new(header)
    if DM.fingerprint(w) != rec.nodes[rootn]["fp"]:
        raise Unrecordable("a fresh space under the scenario's settings is not the state it starts from")
    namer = Namer()
    principals = set()
    lines = [{"vector": None, "settings": header}]
    last = {}
    stated = {}
    for i, e in enumerate(edges, 1):
        for x in (e["step"].get("by"), e["step"].get("taker"), e["step"].get("to") if e["step"].get("act") in ("assign", "grant") else None):
            if isinstance(x, str):
                principals.add(x)
        known_before = _known(w, principals)
        step = _sub_step(e["step"], known_before, namer)
        via = e.get("fn") or "settings"
        if e["step"].get("do") == "settings":   # no input of the text sets a line with no entry: cut here
            raise Cut(lines, "step %d sets a line with no entry, which no input of the text makes (the text's input is "
                      "the owner's `rule` of a `limit`)" % i, "settings")
        try:
            w2, obs = DM.step(w, _raw_step(e["step"]))
        except DM.NotOnSurface as x:
            raise Cut(lines, "step %d (%s) has no function on the surface: %s" % (i, via, x), via)
        if not _result_matches(e["result"], obs, w2):
            raise Cut(lines, "step %d (%s) answers otherwise through the surface (%s against %s)"
                      % (i, via, obs.get("refusal", {}).get("code", obs["outcome"]), e["result"]), via)
        if not e["refused"] or e.get("onward"):
            want = rec.nodes[e["dst"]]
            got = DM.fingerprint(w2, parts=True)
            bad = sorted(k for k in set(want["parts"]) | set(got) if want["parts"].get(k) != got.get(k))
            if not bad and not _authors(want["authors"], w2.entries):
                bad = ["the author of an entry"]
            if bad and os.environ.get("RECORD_DEBUG"):
                for k in bad:
                    a, b = want["parts"].get(k, ""), got.get(k, "")
                    j = next((j for j in range(min(len(a), len(b))) if a[j] != b[j]), min(len(a), len(b)))
                    sys.stderr.write("DIFF %s at %d:\n test:   %s\n replay: %s\n" % (k, j, a[max(0, j - 150):j + 150], b[max(0, j - 150):j + 150]))
            if bad:
                raise Cut(lines, "step %d (%s) leaves another state through the surface (%s)"
                          % (i, via, ", ".join(bad)), via)
        for en in obs["entries"]:                       # a reaction's id is derived by the plane: a made-up id too
            if "id" in en:
                REACTION_IDS[en["id"]] = "reaction"
        known = _known(w2, principals)
        known.update({k: v for k, v in known_before.items() if k not in known})
        line = dict(step=i, **step)
        exp = {"outcome": obs["outcome"]}
        if "refusal" in obs:
            exp["refusal"] = _sub(obs["refusal"], known, namer, False, ("refusal",))
        if "receipt" in obs:
            exp["receipt"] = _sub(obs["receipt"], known, namer, False, ("receipt",))
        exp["entries"] = [_sub(en, known, namer, False, ("entry",)) for en in obs["entries"]]
        reads = []
        queries = {json.dumps(q, sort_keys=True): q for q in DM.things(w2)}
        for key, q in stated.items():                   # a read stated before stands, though its thing is gone
            queries.setdefault(key, q)
        for q in queries.values():
            ans = DM.read(w2, q)
            key = json.dumps(q, sort_keys=True)
            if last.get(key, "\0absent") != ans:
                last[key] = copy.deepcopy(ans)
                reads.append((q, ans))
        named = []
        pending = reads
        for _ in range(4):                              # a read may name a thing that another read binds first
            left = []
            for q, ans in pending:
                try:
                    nq = _sub_query(q, known, namer)
                except Unrecordable:
                    left.append((q, ans))
                    continue
                named.append({"read": nq, "answer": _sub(ans, known, namer, False, ("answer", P.kind_of(q)))})
                stated[json.dumps(q, sort_keys=True)] = q
            if not left or len(left) == len(pending):
                pending = left
                break
            pending = left
        for q, ans in pending:
            for k in list(last):
                if k == json.dumps(q, sort_keys=True):
                    del last[k]                         # never stated: it stays unread until something binds it
        exp["reads"] = named
        line["expect"] = exp
        lines.append(line)
        w = w2
    return lines


def _raw_step(step):
    s = dict(step)
    if "over" in s and isinstance(s["over"], str):
        pass
    return s


def step_form(step):
    """A step's form: what it does, and which fields it states."""
    head = step["do"] + (" " + step["act"] if "act" in step else "") + (" " + step["signal"] if "signal" in step else "")
    if step.get("act") == "rule":
        head += " " + step["declares"]
    keys = sorted(k for k in step if k not in ("do", "act", "signal", "by", "as", "declares", "step", "expect"))
    return head + " {" + ", ".join(keys) + "}"


def finish(rec, outcome):
    report = dict(nodeid=rec.nodeid, outcome=outcome)
    if outcome != "passed":
        report.update(status="not run", reason="the test did not pass: %s" % outcome)
        return report
    if rec.problem:
        report.update(status=rec.problem[0], reason=rec.problem[1])
        return report
    if not rec.edges:
        report.update(status="unrecordable", reason="calls no input of the model")
        return report
    ps = paths(rec)
    vectors, left_out, cut_via = [], [], []
    REACTION_IDS.clear()
    LITERALS.clear()
    for k, (rootn, edges) in enumerate(ps, 1):          # each path stands alone: one that diverges is left out alone
        try:
            vectors.append(replay_path(rec, rootn, edges))
        except Cut as e:
            cut_via.append(e.via)
            if len(e.lines) > 1:
                vectors.append(e.lines)
                left_out.append("path %d of %d: cut before its step %d: %s" % (k, len(ps), len(e.lines), e))
            else:
                left_out.append("path %d of %d: %s" % (k, len(ps), e))
        except Unrecordable as e:
            left_out.append("path %d of %d: %s" % (k, len(ps), e))
        except Exception as e:                          # a fault of the recorder: reported, never hidden
            left_out.append("path %d of %d: recorder fault: %r" % (k, len(ps), e))
    if not vectors:
        report.update(status="unrecordable", reason=left_out[0].split(": ", 1)[1] if len(left_out) == 1 else
                      "every path left out; the first: %s" % left_out[0])
        report["left_out"] = left_out
        report["cut_via"] = sorted({c for c in cut_via if c})
        return report
    if left_out:
        report["left_out"] = left_out
    if LITERALS:                                        # literals with an id's text, kept literals (places.py)
        report["literals_with_an_ids_text"] = sorted("%s = %s" % x for x in LITERALS)
    nodeid = rec.nodeid
    base = re.sub(r"[^A-Za-z0-9_.-]+", "_", nodeid.replace("tests/", "").replace(".py::", "__"))
    names = {}                                          # each vector's name, with its count of steps
    for k, lines in enumerate(vectors, 1):
        name = base if len(vectors) == 1 else "%s.%d" % (base, k)
        lines[0]["vector"] = name
        lines[0]["scenario"] = nodeid
        with open(os.path.join(OUT, name + ".jsonl"), "w") as f:
            for line in lines:
                f.write(json.dumps(line, sort_keys=False, separators=(",", ":")) + "\n")
        names[name] = len(lines) - 1
    report["cut_via"] = sorted({c for c in cut_via if c})
    report.update(status="recorded", vectors=names, steps=sum(len(v) - 1 for v in vectors),
                  calls=sorted({(e["fn"] or "settings", step_form(e["step"])) for e in rec.edges}))
    return report


# ---- the plugin ----
RESULTS = []
OUTCOME = {}


def pytest_configure(config):
    os.makedirs(OUT, exist_ok=True)
    _install()


def pytest_collection_modifyitems(config, items):
    """Leaves the tests that are no scenarios out of the run, the holders since they read what the run writes, the walkers
    since they walk the model for the replayer and the seeded since each is many histories, and puts each in the report
    with its reason."""
    for item in [item for item in items if item.nodeid in EXCLUDED]:
        items.remove(item)
        RESULTS.append(dict(nodeid=item.nodeid, status="excluded", reason=EXCLUDED[item.nodeid]))


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item, nextitem):
    nodeid = item.nodeid
    REC["r"] = Recording(nodeid)
    OUTCOME[item.nodeid] = "passed"
    yield
    rec = REC["r"]
    REC["r"] = None
    RESULTS.append(finish(rec, OUTCOME[item.nodeid]))


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_call(item):
    yield
    mp = getattr(item, "funcargs", None) or {}
    mp = mp.get("monkeypatch")
    rec = REC["r"]
    if mp is not None and rec is not None and getattr(mp, "_setattr", None):
        rec.flag("excluded", "makes a deliberate mistake in the model (monkeypatch): it tests a checker, not the model")


def pytest_runtest_logreport(report):
    if report.failed:
        OUTCOME[report.nodeid] = "failed in %s" % report.when


def pytest_sessionfinish(session):
    """Writes the report: each test of the run by its id, in order, recorded with its vectors, each with its count of
    steps, and the paths it left out, or not, with why."""
    rows = []
    for r in sorted(RESULTS, key=lambda r: r["nodeid"]):
        row = dict(test=r["nodeid"], status=r["status"])
        row.update({k: r[k] for k in ("vectors", "reason", "left_out") if k in r})
        rows.append(row)
    with open(REPORT, "w") as f:
        f.write(json.dumps(rows, indent=1) + "\n")


if __name__ == "__main__":
    import subprocess
    env = dict(os.environ, PYTHONDONTWRITEBYTECODE="1", PYTHONHASHSEED="0", PYTHONPATH=MODEL)
    for f in os.listdir(OUT) if os.path.isdir(OUT) else []:
        if f.endswith(".jsonl"):
            os.remove(os.path.join(OUT, f))
    r = subprocess.run([sys.executable, "-m", "pytest", "-q", "-p", "no:cacheprovider", "-p", "record.record"]
                       + sys.argv[1:], cwd=MODEL, env=env)
    sys.exit(r.returncode)
