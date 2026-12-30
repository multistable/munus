# SPDX-License-Identifier: Apache-2.0
"""The table of refusal codes in §8.1, generated from the model: every code the model can refuse with, the section whose
rule it refuses under, and, for each act that makes several, the order in which it checks them (the order of the
`refuse` calls in its own code, those of a function of its module where it calls it). `tables/write.py` puts the
tables into the text;
`tests/test_refusals_in_text.py` fails when a code has no section, or when the text differs. Run from
`models/reference`: `uv run python tables/refusals.py`"""
import ast
import os
import pathlib

KERNEL = pathlib.Path(os.path.dirname(os.path.abspath(__file__))).parent / "kernel"

SECTION = {
    "about_on_a_selection": "§4.7", "absence_unstated": "§6.6", "answer_a_copy": "§4.7, §8.1", "binding_unstated": "§6.6",
    "budget_without_task": "§1.5", "built_in": "§1.5", "cancel_the_root": "§4.7", "cannot_hand": "§3.3",
    "capacity_ended": "§2, §8.1", "closed": "§4.5, §8.1", "confidential_refuse_only": "§6.5",
    "copies_on_a_selection": "§4.7", "empty_selection": "§4.7", "fetch_unnamed": "§4.6", "field_required": "§6.6",
    "floor_needed": "§6.4", "full": "§3.3", "gated": "§4.5", "grant_ended": "§10", "hops": "§6.7",
    "id_conflict": "§8.1, §9", "joined_takes_no_copies": "§4.7", "judged_confers": "§6.4", "line_below_one": "§4.7",
    "line_over_one_copy": "§4.7", "line_past_copies": "§4.7", "malformed": "§4.6, §9", "more_copies_than_places": "§4.7", "negative_cost": "§1.5",
    "no_change": "§8.1, §10", "no_copies": "§4.7",
    "no_offer": "§7", "no_power": "§8.1, §10, §12", "no_such_call": "§8.4", "no_such_fact": "§4.3", "no_such_turn": "§4.6, §10",
    "not_a_registration": "§3.4", "not_a_thread": "§4.3", "not_an_ask": "§4.7",
    "not_asked": "§4.7, §8.1", "not_custodian": "§1.5, §8.1, §10", "not_distinct": "§6.3", "not_eligible": "§3.1, §3.2",
    "not_fetched": "§10", "not_granted": "§10", "not_held": "§4.6", "not_holder": "§2, §8.1", "not_owed": "§7",
    "not_set_aside": "§4.5", "one_copy_each": "§4.7", "over_budget": "§1.5",
    "overrun": "§1.5", "pair": "§6.7", "parent_unnamed": "§10", "parent_without_turn": "§10",
    "plan_digest": "§5", "plan_ended": "§5", "planted_case_fails": "§6.4", "planted_cases_needed": "§6.4",
    "reason_class": "§4.5", "reason_needed": "§6.4", "repeat": "§6.7", "revoked": "§10", "selection_cap": "§6.7",
    "selection_repeats": "§4.7", "superseded": "§3.3", "synopsis_malformed": "§1.2", "synopsis_required": "§1.2",
    "synopsis_unread": "§6.6", "taken": "§3.3", "turn_ended": "§4.6, §10", "turn_unnamed": "§10",
    "undeclared": "§5, §6.6, §8.1, §10", "undeclared_meter": "§1.5", "unknown_effect": "§6.5",
    "rate": "§6.7", "burst": "§6.7", "cap": "§6.7", "share": "§6.7",
}
DYNAMIC = {"rate": "guards.message", "burst": "guards.message", "cap": "guards.place", "share": "guards.place"}
ORDERED = {"a take of a seat": ("holds.attends", "holds.judge_take"), "a pull": "door.pull",
           "a cost": "meters.record_cost", "an approval": "rules.approve", "a record": "rules.witness",
           "an assign of a seat": ("holds.attends", "surface._offer", "holds.assign"),
           "an addition to an ask": ("holds.attends", "tasks.add_to_ask"), "a grant": ("holds.attends", "grants.grant")}
# each act that opens no task, and the functions whose checks it makes, in turn: §8.1's order


def _in_turn(steps, name, within=()):
    """A function's codes in the order it checks them: its own, and, where it calls a function of its module, that
    function's. A function already under way adds nothing where it is called again."""
    codes = []
    for step in steps[name]:
        if not isinstance(step, tuple):
            found = [step]
        elif step[0] in within + (name,):
            found = []
        else:
            found = _in_turn(steps, step[0], within + (name,))
        for code in found:
            if not codes or codes[-1] != code:
                codes.append(code)
    return codes


def scan():
    made, steps = {}, {}
    for p in sorted(KERNEL.glob("*.py")):
        tree = ast.parse(p.read_text())
        own = {fn.name for fn in tree.body if isinstance(fn, ast.FunctionDef)}
        for fn in ast.walk(tree):
            if not isinstance(fn, ast.FunctionDef):
                continue
            name = "%s.%s" % (p.stem, fn.name)
            seq = []
            for node in sorted((n for n in ast.walk(fn) if isinstance(n, ast.Call)), key=lambda n: (n.lineno, n.col_offset)):
                if isinstance(node.func, ast.Name) and node.func.id in own:
                    seq.append(("%s.%s" % (p.stem, node.func.id),))   # a call into its module: that function's checks, here
                if getattr(node.func, "attr", None) != "refuse" or not node.args:
                    continue
                a = node.args[0]
                vals = [a.value] if isinstance(a, ast.Constant) else [v.value for v in (getattr(a, "body", None), getattr(a, "orelse", None)) if isinstance(v, ast.Constant)]
                for v in vals:
                    made.setdefault(v, set()).add(name)
                    seq.append(v)
            steps[name] = seq
    order = {name: _in_turn(steps, name) for name in steps}
    for code, fn in DYNAMIC.items():
        made.setdefault(code, set()).add(fn)
    return made, order


CASE = {                                               # the codes that no sentence ties to a case, and theirs
    "absence_unstated": "no act: a read of a measure grouped by a field that states no `absent`, where an open task "
                        "of the kind lacks the field",
    "cannot_hand": "a `transfer` not made by the task's custodian as the seat it holds the custody as, to another "
                   "seat, or to its own principal",
    "unknown_effect": "a judged clause whose `reads_for` is none of `gate`, `log` or `objective`",
    "field_required": "a send of a declared kind that leaves out a field the kind requires at its epoch",
}


def generate():
    made, order = scan()
    rows = ["| Code | Refused under | Its case, where no sentence says |", "|---|---|---|"]
    for code in sorted(made):
        rows.append("| `%s` | %s | %s |" % (code, SECTION[code], CASE.get(code, "")))
    orders = ["| Act | Its checks, in order |", "|---|---|"]
    for act, fns in ORDERED.items():
        codes = []
        for fn in (fns if isinstance(fns, tuple) else (fns,)):
            codes += [c for c in order[fn] if c not in codes]
        orders.append("| %s | %s |" % (act, ", ".join("`%s`" % c for c in codes)))
    return {"codes": "\n".join(rows), "orders": "\n".join(orders)}


if __name__ == "__main__":
    for k, v in generate().items():
        print("==", k)
        print(v)
