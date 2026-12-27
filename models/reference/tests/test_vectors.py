# SPDX-License-Identifier: Apache-2.0
"""The conformance kit's vectors, as `record/record.py` recorded them into `spec/vectors/`, held against this model, its
suite and the text: each replays through the surface; the comparison finds each kind of difference and passes what is
the same; the report accounts for every test and every vector's steps; and every section of the text is carried by a
vector or marked as awaiting the model (§13). The recorder leaves these tests out by name."""
import ast
import json
import re

from record import check

import spec

ROOT = spec.MODEL.parent.parent
VECTORS = ROOT / "spec" / "vectors"
REPORT = ROOT / "spec" / "recorded.json"
TESTS = spec.MODEL / "tests"
CITE = re.compile(r"§(\d+(?:\.\d+)?)")
HEADING = re.compile(r"^#{2,3} (\d+(?:\.\d+)?)\.? ", re.M)
CODE_ROW = re.compile(r"^\| `([a-z_]+)` \| (§[^|]*)\|", re.M)
STATUSES = ("recorded", "excluded", "unrecordable")


def vectors():
    """Returns each committed vector, by its file's name, as its list of lines."""
    return {path.name: [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
            for path in sorted(VECTORS.glob("*.jsonl"))}


def suite():
    """Returns each test function of the suite, as `tests/<file>::<name>`, with its source and its module's docstring."""
    out = {}
    for path in sorted(TESTS.glob("test_*.py")):
        source = path.read_text()
        tree = ast.parse(source)
        module = ast.get_docstring(tree) or ""
        for node in tree.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name.startswith("test"):
                out["tests/%s::%s" % (path.name, node.name)] = (ast.get_source_segment(source, node) or "") + module
    return out


def unparametrised(test):
    """Returns a test's id without its parameters."""
    return re.sub(r"\[.*\]$", "", test)


def refusals(value, out):
    """Adds to `out` the code of every refusal that `value` expects."""
    if isinstance(value, dict):
        if isinstance(value.get("refusal"), dict) and "code" in value["refusal"]:
            out.add(value["refusal"]["code"])
        for inner in value.values():
            refusals(inner, out)
    elif isinstance(value, list):
        for inner in value:
            refusals(inner, out)
    return out


def leaves(text):
    """Returns each section of the text that holds no section below it, with the marks its own body holds."""
    spans = list(HEADING.finditer(text))
    found = {}
    for k, heading in enumerate(spans):
        end = spans[k + 1].start() if k + 1 < len(spans) else len(text)
        found[heading.group(1)] = text[heading.end():end].count("[awaits the model]")
    return {section: marks for section, marks in found.items()
            if not any(other.startswith(section + ".") for other in found)}


def awaiting(text):
    """Returns each section that §13's table of rules awaiting the model names."""
    table = text.split("**Rules awaiting the model**", 1)[1]
    rows = [line for line in table.splitlines()[1:] if line.startswith("|")]
    return {section for row in rows[2:] for section in CITE.findall(row.split("|")[2])}


def carried(text, recorded, tests):
    """Returns each section that a vector carries: one its test cites, in its own text or its module's docstring, or
    one that §8.1's table of codes puts a refusal it expects under."""
    codes = {code: set(CITE.findall(sections)) for code, sections in CODE_ROW.findall(text)}
    out = set()
    for lines in recorded.values():
        out |= set(CITE.findall(tests.get(unparametrised(lines[0]["scenario"]), "")))
        for code in refusals(lines[1:], set()):
            out |= codes.get(code, set())
    return out


def test_every_committed_vector_replays_through_the_surface():
    """Every committed vector is what this model observes, step for step and read for read.

    Scenario: every vector under `spec/vectors/`, each replayed into a fresh space through the model's surface, by the
    recorder's driver, each name bound at first sight and every read stated so far asked again after every step (§13).

    Expected behavior:
    - there is at least one vector;
    - no vector differs from the model: none has a first difference.
    """
    recorded = vectors()
    differ = []
    for name, lines in recorded.items():
        try:
            check.vector(lines)
        except check.Mismatch as mismatch:
            differ.append("%s: %s" % (name, mismatch))

    assert recorded
    assert differ == []


def test_a_vector_edited_by_one_value_differs_from_the_model_at_that_value():
    """A vector edited by one value differs from the model at that value, and at no earlier one.

    Scenario: the committed vector of a budget refused on a joined message, whose first step's one entry is at
    revision 1, and a copy of it whose entry is at revision 2, each replayed through the model's surface.

    Expected behavior:
    - the vector as committed replays with no difference;
    - the copy differs at `step 1 entries[0].revision`: expected 2, got 1.
    """
    lines = vectors()["test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl"]
    edited = json.loads(json.dumps(lines))
    edited[1]["expect"]["entries"][0]["revision"] = 2

    check.vector(lines)
    try:
        check.vector(edited)
        said = None
    except check.Mismatch as mismatch:
        said = str(mismatch)

    assert said == "step 1 entries[0].revision: expected 2, got 1"


# The committed vector that the comparison's own tests edit, one way at a time: eight steps, among them a take's
# receipt, a send's reads of a head, a task, a budget and a message, a take that makes the task's read untrue, a pull
# whose turn reads a list, and a send refused `over_budget`.
SMALL = "test_budgets__test_a_send_whose_sum_is_more_than_is_left_is_refused_whole.jsonl"


def stated(lines, step, kind):
    """Returns the read of `kind` that the step numbered `step` states, as the vector holds it."""
    return next(read for read in lines[step]["expect"]["reads"] if kind in read["read"])


def compared(edit):
    """Returns what the comparison says of the small vector after `edit`: its first difference, or `None`."""
    lines = json.loads(json.dumps(vectors()[SMALL]))
    edit(lines)
    try:
        check.vector(lines)
    except check.Mismatch as mismatch:
        return str(mismatch)
    return None


def test_the_comparison_finds_each_kind_of_difference_where_it_is():
    """The comparison finds each kind of difference that `docs/kit.md` names, at its step and its place.

    Scenario: the committed vector of a send whose sum is more than is left, refused whole (§1.5), edited one way at a
    time by code: its refused step's outcome; that refusal's code; a send's receipt; an entry's revision; a read's
    answer at the step that states it; a standing read, the sender's seat with the task it sent waiting, whose later
    statement is removed though a take makes it untrue; a turn's list of fetched tasks one item longer, and a head one
    item shorter; a name met again with another value; a second name for a value already named; and a key that the
    expectation lists and the answer lacks. What varies is the edit; each replays through the model's surface.

    Expected behavior:
    - each edit differs at the first step and place it makes untrue, in the words the comparison gives, whole: the
      outcome and the refusal's code at step 8, the receipt at step 5, the entry at step 1, the budget's `left` at step
      5, the task's `position` in the sender's seat at step 6, the turn's `fetched` at step 7, the head at step 5, and
      at steps 4 and 6 the receipts' names, and at step 4 the seat's missing key.
    """
    turn = '{"incarnation": 1, "registration": "@hold2", "turn": "work"}'
    cases = [
        (lambda v: v[8]["expect"].update(outcome="admitted"), "step 8 outcome: expected 'admitted', got 'refused'"),
        (lambda v: v[8]["expect"]["refusal"].update(code="overrun"),
         "step 8 refusal.code: expected 'overrun', got 'over_budget'"),
        (lambda v: v[5]["expect"]["receipt"].update(outcome="gated"),
         "step 5 receipt.outcome: expected 'gated', got 'admitted'"),
        (lambda v: v[1]["expect"]["entries"][0].update(revision=2), "step 1 entries[0].revision: expected 2, got 1"),
        (lambda v: stated(v, 5, "budget")["answer"].update(left=9),
         'step 5 read {"budget": "@task1", "meter": "money"}.left: expected 9, got 10'),
        (lambda v: v[6]["expect"].update(reads=[]),
         "step 6 read {\"seat\": \"agent/ana\"}.sent[0].position: expected 'waiting', got 'taken'"),
        (lambda v: stated(v, 7, "turn")["answer"]["fetched"].append("@task1"),
         "step 7 read %s.fetched: expected 2 items, got ['t1']" % turn),
        (lambda v: stated(v, 5, "head")["answer"].clear(),
         "step 5 read {\"head\": \"agent/bo\"}: expected 0 items, got [{'word': 'task', 'fact': 't1'}]"),
        (lambda v: v[4]["expect"]["receipt"].update(ref="@hold1"), "step 4 receipt.ref: @hold1 is 'b1', and here 'b2'"),
        (lambda v: v[6]["expect"]["receipt"].update(ref="@task2"),
         "step 6 receipt.ref: 't1' is already @task1, not @task2"),
        (lambda v: stated(v, 4, "seat")["answer"].update(nowhere=1),
         'step 4 read {"seat": "agent/bo"}: `nowhere` is missing'),
    ]

    assert [compared(edit) for edit, _ in cases] == [said for _, said in cases]


def test_the_comparison_passes_what_the_page_calls_the_same():
    """The comparison passes what `docs/kit.md` calls the same: a number however written, and an answer's unlisted key.

    Scenario: the same committed vector, as it is; with the budget's `amount` written `10.0` where the model gives `10`;
    and with the budget's `overrun` taken out of what the expectation lists, though the model's answer holds it.

    Expected behavior:
    - the vector as committed, the number written otherwise and the key not listed each replay with no difference.
    """
    assert [
        compared(lambda v: None),
        compared(lambda v: stated(v, 5, "budget")["answer"].update(amount=10.0)),
        compared(lambda v: stated(v, 5, "budget")["answer"].pop("overrun")),
    ] == [None, None, None]


def test_the_report_accounts_for_every_test_of_the_suite():
    """The report accounts for every test of the suite, and names every committed vector with its count of steps.

    Scenario: `spec/recorded.json`, which the recorder writes with one row for each test it ran, each recorded row
    naming its vectors with the count of steps of each, beside the test functions of this suite, read from its source,
    and the files under `spec/vectors/`.

    Expected behavior:
    - every row is recorded, excluded or unrecordable; a recorded row names its vectors, and every other row its
      reason;
    - every test function of the suite has a row, and every row names a test function of the suite;
    - each test of this file is excluded as a holder of the vectors, which no recording made;
    - the vectors that the recorded rows name are the files under `spec/vectors/`, each once;
    - each file holds as many steps as its row gives it.
    """
    rows = json.loads(REPORT.read_text())
    tests = suite()
    named = [(vector, steps) for row in rows for vector, steps in row.get("vectors", {}).items()]
    holders = [test for test in tests if test.startswith("tests/test_vectors.py::")]
    held = vectors()

    assert [row["test"] for row in rows if row["status"] not in STATUSES
            or (row["status"] == "recorded") != bool(row.get("vectors"))
            or (row["status"] != "recorded") != bool(row.get("reason"))] == []
    assert sorted(set(tests) - {unparametrised(row["test"]) for row in rows}) == []
    assert sorted({unparametrised(row["test"]) for row in rows} - set(tests)) == []
    assert [(row["test"], row["status"], row.get("reason")) for row in rows if row["test"] in holders] == [
        (test, "excluded", "holds the recorded vectors against the model: it is no scenario") for test in sorted(holders)]
    assert sorted(name + ".jsonl" for name, _ in named) == sorted(held)
    assert [(name, steps) for name, steps in named if len(held.get(name + ".jsonl", [])) - 1 != steps] == []


def test_every_section_of_the_text_carries_a_vector_or_a_mark():
    """Every section of the text is carried by a vector, or marked as a rule awaiting the model.

    Scenario: each section of `docs/spec/kernel.md` that holds no section below it; the committed vectors, each
    carrying the sections that the test it was recorded from cites, in its own text or its module's docstring, and
    those that §8.1's table of codes puts each refusal it expects under; and the marks `[awaits the model]` in each
    section, with the sections that §13's table of rules awaiting the model names.

    Expected behavior:
    - the text holds sections, and the table of rules awaiting the model names some;
    - no section is carried by no vector and marked by nothing.
    """
    text = spec.text()
    sections = leaves(text)
    named = awaiting(text)
    held = carried(text, vectors(), suite())

    assert sections and named
    assert [section for section, marks in sections.items()
            if section not in held and not marks and section not in named] == []


def test_a_refusal_carries_the_values_the_kit_records_for_its_code_and_no_other(monkeypatch):
    """The kit records `state` on a refusal `plan_ended`, how the plan stopped waiting, and on no refusal `closed`,
    though the model gives one with it; and a refusal the driver observes holds exactly the keys the kit records. A
    replay compares only the keys a vector lists, so the second compares them whole; the first holds the kit itself, so
    that a driver that drops `state` is found even after the kit is recorded again with it.

    Scenario: every committed vector that records a refusal `closed` or `plan_ended`. The refusals each records are
    read; and each vector is replayed through the recorder's driver as the replay test does, the keys of each refusal
    the driver observes compared with those the vector recorded at that step (§5, §8.1, §13; `docs/kit.md`: a
    refusal's code and, where §5 and §8.1 ask for them, its values).

    Expected behavior:
    - there are such vectors of both codes;
    - every recorded refusal `plan_ended` holds `state`, and no recorded refusal `closed` does;
    - at every step of each, the refusal observed holds exactly the keys recorded.
    """
    from record import driver
    real, observed = driver.step, []

    def step(w, s):
        w2, seen = real(w, s)
        observed.append(sorted(seen.get("refusal", {})))
        return w2, seen
    monkeypatch.setattr(driver, "step", step)
    codes, differ, wrong_state = set(), [], []
    for name, lines in vectors().items():
        refusals = [line["expect"].get("refusal", {}) for line in lines[1:]]
        held = {r.get("code") for r in refusals} & {"closed", "plan_ended"}
        if not held:
            continue
        codes |= held
        wrong_state += [name for r in refusals if (r.get("code") == "plan_ended") != ("state" in r)
                      and r.get("code") in ("closed", "plan_ended")]
        observed.clear()
        check.vector(lines)
        if observed != [sorted(r) for r in refusals]:
            differ.append(name)
    assert (codes, wrong_state, differ) == ({"closed", "plan_ended"}, [], [])
