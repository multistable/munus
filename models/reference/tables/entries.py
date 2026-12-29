# SPDX-License-Identifier: Apache-2.0
"""The table of the forms of entry in §1.1, generated from the model's code: for each place the model records an entry,
the act's word (as `kernel/entry.py` gives it), who authors it, what it states, and the kinds of fact in its effects.
`tests/test_entries_and_marks_in_text.py` fails when the text differs, or when a form's word is not one of §7's or
§8.2's. `tables/write.py` puts the table into the text. Run from `models/reference`: `uv run python tables/entries.py`"""
import ast
import os
import pathlib
import sys

MODEL = pathlib.Path(os.path.dirname(os.path.abspath(__file__))).parent
KERNEL = MODEL / "kernel"

ID_KIND = [("tid", "task"), ('t["id"]', "task"), ("ref", "task or set"), ("about", "task"), ("gid", "gated act"),
           ('v["id_"]', "gated act"), ('p["gid"]', "gated act"), ("sid", "set"), ('s["id"]', "set"), ("nid", "set"),
           ("bid", "hold"), ('b["id"]', "hold"), ('o["task"]', "task"), ("fact_id", "fact"), ("fact", "fact"),
           ("mid", "message")]
NAMES = {'v["to"]': "to", "to": "to", "deadline": "deadline", "kind": "kind", "turn": "turn", "principal": "principal",
         "taker": "taker", "name": "role", "region": "region", "ending": "ending", "how": "how", "why": "why",
         "r.code": "code", "meter": "meter", "gated": "line", "reader": "reader", "seat": "seat", 'd["principal"]': "principal",
         'd["decision"]': "decision", "since": "since", "grantee": "grantee", "digest": "digest",
         "clause": "clause", "attr": "attribute", "w.G": "generation", 'n["epoch"]': "epoch"}


SHOWN = {}   # each form's States as the table writes it: bare things as words, named pairs as `[name, …]` by name


def _forms():
    return sorted({k for keys in sites().values() for k in keys})


def _splatted(value):
    """The names a `**` keyword of an entry states: `_said`'s, what it said of its turn; or the keys of a dict stated
    where a condition holds (`**({"name": …} if … else {})`)."""
    if isinstance(value, ast.Call) and getattr(value.func, "id", None) == "_said":
        return ["turn"]
    if isinstance(value, ast.IfExp) and isinstance(value.body, ast.Dict) \
            and all(isinstance(k, ast.Constant) for k in value.body.keys):
        return [k.value for k in value.body.keys]
    raise ValueError("an entry's `**` keyword the table cannot name: %s" % ast.unparse(value))


def sites():
    """Each place in the model's code that records an entry, (module, first line, last line), with its forms."""
    sys.path.insert(0, str(MODEL))
    from kernel.entry import _word
    by_site = {}
    for p in sorted(KERNEL.glob("*.py")):
        src = p.read_text()
        tree = ast.parse(src)
        added = appended(tree)
        for node in ast.walk(tree):
            if not (isinstance(node, ast.Call) and getattr(node.func, "attr", None) == "entry" and len(node.args) >= 2):
                continue
            author, act = ast.get_source_segment(src, node.args[0]), node.args[1]
            if not isinstance(act, ast.Tuple) or not isinstance(act.elts[0], ast.Constant):
                continue
            plane = author in ("PLANE", '"plane"')
            parts = [e.value if isinstance(e, ast.Constant) else ast.get_source_segment(src, e) for e in act.elts]
            literal = [x if isinstance(e, ast.Constant) else "?" for x, e in zip(parts, act.elts)]
            word, rest = _word(plane, tuple(literal))
            skip = len(parts) - 1 - len(rest)          # what the word itself consumed (§1.1: the entry states the rest)
            facts, stated = [], []
            for x, e in zip(parts[1 + skip:], act.elts[1 + skip:]):
                if isinstance(e, ast.Constant):
                    stated.append("`%s`" % x)
                    continue
                kind = next((k for s, k in ID_KIND if x == s), None)
                if kind:
                    facts.append(kind)
                else:
                    stated.append(NAMES.get(x, x))
            bare = len(stated)                          # §1.1: what the act states bare, in its own order; the rest are
            stated += [k.arg for k in node.keywords if k.arg and k.arg not in ("due", "outcome")]   # named pairs
            stated += [n for k in node.keywords if k.arg is None for n in _splatted(k.value)]
            shown = ", ".join(stated[:bare] + ["[%s, …]" % n for n in sorted(stated[bare:])]) or "nothing"
            if p.stem == "grants" and word in ("grant", "revoke", "end"):
                facts = ["grant" if f == "gated act" else f for f in facts]
            if word == "send" and stated[:1] == ["to"]:      # the facts it makes, added to its entry after it begins
                facts = ["gated act"] if "waits" in stated else ["message", "task (each)", "set (under a line)"]
            if word == "take" and stated[:2] == ["role", "region"]:
                facts = ["hold"]
            facts += [k for k in added.get(id(node), []) if k not in facts]   # §1.1: what it names, then what it made
            site = by_site.setdefault((p.stem, node.lineno, node.end_lineno), [])
            if author == "author":                        # a fact's end, made by the plane or by a party's own act
                ends = {"end": [("end", "the plane"), ("refuse", "a party"), ("cancel", "a party")],
                        "close": [("close", "the plane"), ("cancel", "a party")]}[parts[0]]
                if p.stem == "holds":
                    ends = [("end", "the plane"), ("release", "a party"), ("revoke", "a party")]
                for word2, who2 in ends:
                    site.append((word2, who2, ", ".join(stated) or "nothing", ", ".join(facts) or "none"))
                    SHOWN[site[-1]] = shown
                continue
            who = "the plane" if plane else "a party"
            site.append((word, who, ", ".join(stated) or "nothing", ", ".join(facts) or "none"))
            assert SHOWN.setdefault(site[-1], shown) == shown, ("one form written two ways", site[-1])
    return by_site


def appended(tree):
    """For each entry made as `<name> = w.entry(...)`, the kinds of fact its function adds to its effects after it
    begins (`<name>["effects"].append(dict(kind=...))`), in the order of the code."""
    out = {}
    for fn in ast.walk(tree):
        if not isinstance(fn, ast.FunctionDef):
            continue
        made = {}
        for node in ast.walk(fn):
            if (isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name)
                    and isinstance(node.value, ast.Call) and getattr(node.value.func, "attr", None) == "entry"):
                made[node.targets[0].id] = id(node.value)
        calls = sorted((n for n in ast.walk(fn) if isinstance(n, ast.Call)), key=lambda n: (n.lineno, n.col_offset))
        for node in calls:
            target = node.func.value if getattr(node.func, "attr", None) == "append" else None
            if not (isinstance(target, ast.Subscript) and isinstance(target.value, ast.Name)
                    and target.value.id in made and isinstance(target.slice, ast.Constant)
                    and target.slice.value == "effects" and node.args and isinstance(node.args[0], ast.Call)):
                continue
            kind = next((k.value.value for k in node.args[0].keywords
                         if k.arg == "kind" and isinstance(k.value, ast.Constant)), None)
            if kind is not None and kind not in out.setdefault(made[target.value.id], []):
                out[made[target.value.id]].append(kind)
    return out


SHAPES = ("a party at its agent's seat", "a party with a capacity: a seat that parties hold, or a grant",
          "the scope's owner", "the plane")


def shapes():
    """For each form, every shape of author that stands there in the runs the suite makes through the surface
    (`tests/test_surface_reaches_every_entry_form.py`): which of the four, and nothing else."""
    tests = MODEL / "tests"
    sys.path.insert(0, str(MODEL))
    sys.path.insert(0, str(tests))
    import test_surface_reaches_every_entry_form as F
    out = {}
    by_place = sites()
    real = F.World.entry
    for name, fn in F.runs().items():                  # each recorded entry, back to its form, as the forms test does
        made = []
        def entry(self, author, act, *a, _made=made, **k):
            f = sys._getframe(1)
            while f is not None and (pathlib.Path(os.path.realpath(f.f_code.co_filename)).parent != F.KERNEL or f.f_code.co_name == "entry"):
                f = f.f_back
            o = real(self, author, act, *a, **k)
            _made.append((pathlib.Path(f.f_code.co_filename).stem, f.f_lineno, self.entries[-1]))
            return o
        F.World.entry = entry
        try:
            fn()
        except F.Refused:
            pass
        finally:
            F.World.entry = real
        for stem, line, e in made:
            site = next((k for (m, a, b), k in by_place.items() if m == stem and a <= line <= b), ())
            a = e["author"]
            shape = SHAPES[3] if a == "plane" else SHAPES[2] if a["principal"] == "owner" and a["seat"] is None \
                else SHAPES[1] if a["capacity"] else SHAPES[0]
            who = "the plane" if a == "plane" else "a party"
            for form in site:
                if form[0] == e["act"] and form[1] == who:
                    out.setdefault(form, set()).add(shape)
    for form, more in structural().items():            # and every shape the code allows, run or not
        out.setdefault(form, set()).update(more)
    return out


TASK_SEATS = ('t["to"]', 'w.tasks[tid]["to"]',  # a sender is always an agent's seat (§2)
              '_recorded_as(t, principal)', 'seat or t["to"]',   # the task's seat, or the agent's seat a successor named
              'held', 'held or t["to"]')                # a late act's: the seat its author held the task as
CAPACITY = ("send", "witness")                         # the surface's acts that may name a capacity (§2)


def structural():
    """The shapes the code itself allows at each place: a party's entry whose author is a task's or a set's seat stands
    at an agent's seat or at a seat that parties hold, as the task does (§1.1, §2); an act that may name a capacity
    stands with one as well. With the suite's runs, this is every shape: a party's entry is authored either by the seat
    of the thing it acts on, or by the seat the act names, and a capacity comes only from the act or from that seat."""
    out = {}
    for p in sorted(KERNEL.glob("*.py")):
        src = p.read_text()
        for node in ast.walk(ast.parse(src)):
            if not (isinstance(node, ast.Call) and getattr(node.func, "attr", None) == "entry" and len(node.args) >= 2):
                continue
            author = ast.get_source_segment(src, node.args[0])
            if author in ("PLANE", '"plane"'):
                continue
            key = (p.stem, node.lineno, node.end_lineno)
            for form in sites().get(key, ()):
                if form[1] != "a party":
                    continue
                if author in TASK_SEATS or author == "author":
                    out.setdefault(form, set()).update(SHAPES[:2])
                if form[0] in CAPACITY:
                    out.setdefault(form, set()).add(SHAPES[1])
    return out


def generate():
    seen = shapes()
    rows = ["| Act | Author | States | Its effects name | Its author, as the surface records it |", "|---|---|---|---|---|"]
    rows += ["| `%s` | %s | %s | %s | %s |" % ((k[0], k[1], SHOWN[k], k[3]) + ("; ".join(s for s in SHAPES if s in seen.get(k, ())) or
                                                   "made by no input of the unmarked text",)) for k in _forms()]
    return {"forms": "\n".join(rows)}


if __name__ == "__main__":
    print(generate()["forms"])
