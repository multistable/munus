# SPDX-License-Identifier: Apache-2.0
"""The wire's refusals as exceptions: each reason of the registry raises its own class, carrying
the problem's code, reason, details and fix; a reason the registry does not know raises `Refused`;
and the plane's refusals, live, raise theirs."""

from __future__ import annotations

import uuid

import pytest

from munus_client import REASONS, REFUSALS, Refused, Unauthenticated
from munus_client.client import Client, refusal
from munus_client.reasons import Closed, NotHolder, Undeclared


def test_each_reason_of_the_registry_raises_its_own_class_with_the_problem_s_fields():
    """Every reason of the registry raises the class named for it, carrying the problem's fields.

    Scenario: for each reason of `REASONS`, a problem as the wire spells it, with its status, its
    message as its title, its code, its reason, a detail for each key it declares, its fix, a rule
    and a page.

    Expected behavior:
    - each is an instance of its class in `REFUSALS`, a `Refused`, whose `reason` is its name;
    - each carries the problem's status, code, message, details, fix, rule and page.
    """
    for name, reason in REASONS.items():
        problem = {
            "type": f"https://reasons.invalid/{name}",
            "status": 409,
            "title": reason.message,
            "code": reason.code,
            "reason": name,
            "details": {key: "x" for key in reason.details},
            "fix": reason.fix,
            "rule": "a guard",
        }

        raised = refusal(problem)

        assert type(raised) is REFUSALS[name] and isinstance(raised, Refused), name
        assert (raised.reason, raised.status, raised.code) == (name, 409, reason.code), name
        assert (raised.message, raised.fix, raised.rule) == (reason.message, reason.fix, "a guard"), name
        assert raised.details == {key: "x" for key in reason.details}, name
        assert raised.page == f"https://reasons.invalid/{name}", name


def test_a_reason_the_registry_does_not_know_raises_refused():
    """A refusal of a reason the registry does not know raises `Refused` itself, keeping its name.

    Scenario: a problem of the reason `of_a_later_version`.

    Expected behavior:
    - it raises `Refused`, no subclass, whose `reason` is `of_a_later_version`.
    """
    raised = refusal({"status": 409, "code": "refused", "reason": "of_a_later_version", "fix": "f"})

    assert type(raised) is Refused and raised.reason == "of_a_later_version"


def test_an_act_as_a_seat_its_principal_does_not_attend_is_refused_not_holder(server):
    """An act made as a seat its principal does not attend raises `NotHolder`, with its fix.

    Scenario: ana, who registered nowhere, sends as `agent/ana`.

    Expected behavior:
    - it raises `NotHolder`, of the code `refused`, status 409, with the registry's fix.
    """
    ana = server.client(f"ana-{uuid.uuid4().hex[:8]}")

    with pytest.raises(NotHolder) as refused:
        ana.send("agent/nobody-here", "agent/bo", "hi")

    assert (refused.value.code, refused.value.status) == ("refused", 409)
    assert refused.value.fix == REASONS["not_holder"].fix


def test_a_take_of_a_seat_of_a_role_not_declared_is_refused_undeclared_with_the_nearest(server):
    """A take of a seat of a role the space does not declare raises `Undeclared`, naming the
    declared roles nearest the one it gave.

    Scenario: a principal registers at `agents/x`, a role the owner never declared, beside
    `agent`.

    Expected behavior:
    - it raises `Undeclared`, whose details' `nearest` names `agent`.
    """
    who = server.client(f"who-{uuid.uuid4().hex[:8]}")

    with pytest.raises(Undeclared) as refused:
        who.register("agents/x")

    assert "agent" in refused.value.details["nearest"]


def test_a_take_of_a_task_that_has_ended_is_refused_closed(server):
    """A take of a task that has already ended raises `Closed`.

    Scenario: ana sends bo a task; bo takes it and answers it; bo takes it again.

    Expected behavior:
    - the second take raises `Closed`.
    """
    ana, bo = (server.client(f"{name}-{uuid.uuid4().hex[:8]}") for name in ("ana", "bo"))
    ana.register(f"agent/{ana.principal}")
    bo.register(f"agent/{bo.principal}")
    task = ana.send(f"agent/{ana.principal}", f"agent/{bo.principal}", "status?")["opened"][0]["fact"]
    bo.take(f"agent/{bo.principal}", task)
    bo.answer(f"agent/{bo.principal}", task, "done")

    with pytest.raises(Closed):
        bo.take(f"agent/{bo.principal}", task)


def test_a_call_with_a_token_the_server_does_not_take_is_unauthenticated(server):
    """A call whose token the server does not take raises `Unauthenticated`.

    Scenario: a client of the server whose token callable gives a token of another server.

    Expected behavior:
    - a read raises `Unauthenticated`.
    """
    stranger = Client(server.api, lambda: "dev_" + "0" * 32, principal="ana")

    with pytest.raises(Unauthenticated):
        stranger.read_task("agent/ana", "task-1")
