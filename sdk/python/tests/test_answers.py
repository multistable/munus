# SPDX-License-Identifier: Apache-2.0
"""Who can clear a refusal, `Refused.answers`, read as every reader of the wire reads it: the member
the problem carries as a member's name, one a later version adds kept as its text; where it carries
none or what is no member's name, the member of a known reason, and none for a reason the registry
does not know; each from the wire's examples of a
problem and of a refusal's line, which every client reads, and never another failure for it."""

from __future__ import annotations

import json
import re
from pathlib import Path
from typing import Any

from munus_client import REASONS, REFUSALS, Refused
from munus_client.client import refusal
from munus_client.reasons import NAME

#: The wire's examples, which every client reads.
FIXTURES = Path(__file__).resolve().parents[3] / "crates" / "wire" / "fixtures"


def examples() -> list[dict[str, Any]]:
    """Each problem of the wire's examples, valid and newer, and each refusal's line of its valid
    outputs made the problem a server would answer: its error's fields, its title the message."""
    problems = [json.loads(line) for line in (FIXTURES / "problem" / "valid.ndjson").read_text().splitlines()]
    problems += [json.loads(case["example"]) for case in json.loads((FIXTURES / "problem" / "newer.json").read_text())]
    for line in (FIXTURES / "output" / "valid.ndjson").read_text().splitlines():
        output = json.loads(line)
        if "error" in output:
            error = dict(output["error"])
            error["title"] = error.pop("message", "")
            problems.append({**error, "status": 409, "fix": output.get("fix", "")})
    return problems


def member(problem: dict[str, Any]) -> str | None:
    """Who can clear the refusal `problem` gives, by the wire's rule: the member it carries as a
    member's name, or, where it carries none or anything else, its reason's own where the registry
    knows it."""
    carried = problem.get("answers")
    if isinstance(carried, str) and re.fullmatch(NAME, carried):
        return carried
    known = REASONS.get(problem.get("reason", ""))
    return known.answers if known else None


def test_each_refusal_of_the_wire_s_examples_gives_the_member_its_line_carries():
    """Each refusal of the wire's examples raises its reason's class, which says who can clear it as
    its line does.

    Scenario: the wire's problems, valid and newer, among them `pair` carrying `owner`, `pair`
    carrying a member this version does not know, `pair` carrying an object and `Owner`, neither a
    member's name, and a reason it does not know carrying none; and each refusal's line of its valid
    outputs, made a problem.

    Expected behavior:
    - each raises its reason's class, or `Refused` for a reason the registry does not know;
    - its `answers` is the member its line carries, a later one as its text; `pair`'s own, `caller`,
      for the object and `Owner`; or none where it carries none for a reason the registry does not
      know.
    """
    examples_ = examples()
    answered = []
    for problem in examples_:
        raised = refusal(problem)

        assert type(raised) is REFUSALS.get(problem["reason"], Refused), problem
        assert raised.answers == member(problem), problem
        answered.append(raised.answers)

    assert len(examples_) > 10
    assert {"owner", "a_later_member", None} <= set(answered)
    assert "Owner" not in answered


def test_a_known_reason_whose_problem_carries_no_member_gives_its_own():
    """A refusal whose problem carries no member, as an older server writes it, gives its reason's.

    Scenario: for each reason of `REASONS`, a problem with no `answers`; and one of a reason the
    registry does not know, with none.

    Expected behavior:
    - each known reason's refusal gives the member its entry in `REASONS` names, which its class
      names too, one of `caller`, `owner` and `operator`;
    - the unknown reason's gives none.
    """
    for name, reason in REASONS.items():
        raised = refusal({"status": 409, "code": reason.code, "reason": name, "fix": reason.fix})

        assert raised.answers == reason.answers == REFUSALS[name].answers, name
        assert raised.answers in {"caller", "owner", "operator"}, name

    assert refusal({"status": 409, "code": "refused", "reason": "of_a_later_version"}).answers is None
