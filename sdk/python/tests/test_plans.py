# SPDX-License-Identifier: Apache-2.0
"""A plan against a live server in development (§5): a send that states `plan`, recorded as a gated
act that sends nothing; its read, which shows its form; its apply by the digest of that form, which
this client computes, sending what it holds, and an apply of a read whose form was altered refused
`plan_digest`; an apply whose pass failed raised `PlanEnded` with how the plan ended and the
apply's receipt, and a retry of it raised the same, by `apply` or by `again`; and an expiry stated
on a send that is no plan refused before it is sent; and an apply made under the hold of its seat,
which a newer start at that seat fences."""

from __future__ import annotations

import time
import uuid
from typing import Any

import pytest

from proxy import Proxy

from munus_client import Client, Unsure, digest
from munus_client.reasons import PlanDigest, PlanEnded, Superseded


def registered(server: Any, name: str) -> tuple[Client, str]:
    """A principal of its own, named from `name`, registered at its own seat `agent/<name>`."""
    who = f"{name}-{uuid.uuid4().hex[:8]}"
    client = server.client(who)
    client.register(f"agent/{who}")
    return client, f"agent/{who}"


def gated_of(receipt: Any) -> str:
    """The gated act a plan's receipt names in `opened`, its one fact."""
    [fact] = receipt["opened"]
    assert fact["kind"] == "gated_act", receipt
    return fact["fact"]


def test_a_plan_is_read_and_applied_by_the_digest_of_the_form_its_read_shows(server):
    """A plan sends nothing until its author applies it; its read shows its form, and the apply of
    the digest this client computes from that form sends what it holds.

    Scenario: ana, bo and cy each register at their own seat; ana plans `status?` to bo and cy as
    a list, in a conversation she names `weekly`, with a deadline a day after it expires, an hour
    on, so that its form states two pairs; she reads its gated act, and applies the plan that read shows;
    then she reads the message the apply opened now (§5, §4.7).

    Expected behavior:
    - the plan's receipt names its gated act alone, and its plan the digest of two tasks, expiring
      at the instant stated; nothing waits at bo's seat;
    - the read shows the act waiting for `apply`, and its form, whose digest is the plan's;
    - the apply opens one message, and its read lists a task at bo's seat and one at cy's, each by
      its id.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    _, cy = registered(server, "cy")
    expires = int(time.time()) + 3600

    planned = ana.send(from_, [bo, cy], "status?", context="weekly", deadline=expires + 86400, plan=True, expires=expires)
    waiting = server.unattended(bo)
    seen = ana.read_gated(from_, gated_of(planned))
    applied = ana.apply_read(from_, seen)
    [message] = applied["opened"]
    listed = ana.wait(from_, {"message": message["fact"]}, seconds=0)

    assert (planned["plan"]["count"], planned["plan"]["expires"]) == ("2", str(expires))
    assert waiting == "0"
    assert (seen["gated"]["state"], seen["gated"]["waits"]) == ("waiting", "apply")
    assert digest.plan(seen["gated"]["plan"]["form"]) == planned["plan"]["digest"]
    assert message["kind"] == "message"
    tasks = [each["task"] for each in listed["seen"]]
    assert [(task["to"], task["id"].startswith("task-")) for task in tasks] == [(bo, True), (cy, True)]


def test_an_apply_of_a_read_whose_form_was_altered_is_refused_plan_digest_sending_nothing(server):
    """What is applied is the form that was read: `apply_read` hashes the form it is given, so a
    read whose form was altered after it came names another plan, which the plane refuses, and
    nothing is sent.

    Scenario: ana, bo and cy each register at their own seat; ana plans `status?` to bo and cy as
    a list and reads its gated act; she applies that read with the list of its form reversed (§5).

    Expected behavior:
    - the apply raises `PlanDigest`;
    - nothing waits at bo's seat or at cy's.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    _, cy = registered(server, "cy")
    planned = ana.send(from_, [bo, cy], "status?", plan=True)
    seen = ana.read_gated(from_, gated_of(planned))
    form = seen["gated"]["plan"]["form"]
    altered: Any = {"gated": {**seen["gated"], "plan": {**seen["gated"]["plan"], "form": {**form, "to": form["to"][::-1]}}}}

    with pytest.raises(PlanDigest):
        ana.apply_read(from_, altered)
    waiting = [server.unattended(bo), server.unattended(cy)]

    assert waiting == ["0", "0"]


def test_an_apply_whose_pass_failed_raises_plan_ended_with_its_values_and_its_receipt(server):
    """An apply whose pass failed is recorded, and ends its plan: it raises `PlanEnded` with the
    state a read of the plan shows and the failed check's values, keeping the apply's receipt; a
    retry under its id raises the same; a new apply of the plan raises `PlanEnded` with the state
    alone.

    Scenario: ana and bo register; ana plans `status?` to bo and to `agnet/k2`, a seat of a role
    no one declared, and applies it; she sends the apply again under its id; then applies the plan
    anew; and reads its gated act (§5).

    Expected behavior:
    - the apply raises `PlanEnded`, its details the state `undeclared`, the nearest role, `agent`,
      and the address that names no declared role, `agnet/k2`, and its receipt names the plan's
      gated act and how it ended;
    - its retry raises the same details and the same receipt;
    - the new apply raises `PlanEnded` with the state `undeclared` alone, and no receipt;
    - the read shows the plan ended `undeclared`.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    planned = ana.send(from_, [bo, "agnet/k2"], "status?", plan=True)
    plan = planned["plan"]["digest"]

    with pytest.raises(PlanEnded) as first:
        ana.apply(from_, plan, id="apply-1")
    with pytest.raises(PlanEnded) as retried:
        ana.apply(from_, plan, id="apply-1")
    with pytest.raises(PlanEnded) as anew:
        ana.apply(from_, plan)
    seen = ana.read_gated(from_, gated_of(planned))

    assert first.value.details == {"state": "undeclared", "nearest": ["agent"], "address": "agnet/k2"}
    receipt = first.value.receipt
    assert receipt is not None and receipt["ended"]["gated"] == gated_of(planned), receipt
    assert receipt["ended"]["ending"] == "undeclared"
    assert (retried.value.details, retried.value.receipt) == (first.value.details, receipt)
    assert (anew.value.details, anew.value.receipt) == ({"state": "undeclared"}, None)
    assert (seen["gated"]["state"], seen["gated"].get("ending")) == ("ended", "undeclared")


def test_an_apply_left_unsure_whose_pass_failed_raises_plan_ended_when_sent_again(server):
    """`again` answers an apply as `apply` does: a retry of an apply whose pass failed raises
    `PlanEnded` with its values and the apply's receipt, never the receipt alone.

    Scenario: ana and bo register; ana plans `status?` to bo and to `agnet/k2`, a seat of a role no
    one declared; she applies it through a proxy that passes each call on and loses every answer,
    so the apply is unsure; the proxy then passes answers, and she sends its retry again (§5).

    Expected behavior:
    - the apply raises `Unsure`;
    - the retry raises `PlanEnded`, its details the state `undeclared`, the nearest role, `agent`,
      and the address `agnet/k2`, and its receipt that of the retry's id, naming the plan's gated
      act and how it ended.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    planned = ana.send(from_, [bo, "agnet/k2"], "status?", plan=True)
    proxy = Proxy(server.api, lose=10**6)
    through = Client(
        proxy.url, lambda: server.token, principal=ana.principal, deadline=0.3, pause=0.01, longest=0.05
    )
    try:
        with pytest.raises(Unsure) as unsure:
            through.apply(from_, planned["plan"]["digest"])
        proxy.lose = 0
        with pytest.raises(PlanEnded) as again:
            through.again(unsure.value.retry)
    finally:
        proxy.close()

    assert again.value.details == {"state": "undeclared", "nearest": ["agent"], "address": "agnet/k2"}
    receipt = again.value.receipt
    assert receipt is not None and receipt["id"] == unsure.value.retry.id, receipt
    assert (receipt["ended"]["gated"], receipt["ended"]["ending"]) == (gated_of(planned), "undeclared")


def test_an_expiry_on_a_send_that_is_no_plan_and_a_read_with_no_form_are_refused_before_any_call(server):
    """An expiry stated on a send that is no plan, and an apply of a read that shows no plan, are
    refused before anything is sent.

    Scenario: ana and bo register; ana sends bo `status?` with an expiry and no `plan`; then
    applies a read of nothing.

    Expected behavior:
    - each raises `ValueError`; bo's seat is served nothing.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")

    with pytest.raises(ValueError, match="only as a plan"):
        ana.send(from_, bo, "status?", expires=4600)
    with pytest.raises(ValueError, match="shows its plan"):
        ana.apply_read(from_, {"nothing": {}})

    assert server.unattended(bo) == "0"


def test_an_apply_is_made_under_its_seat_s_hold_which_a_newer_start_fences(server):
    """An apply is made under the hold this client began at its seat, as a send is: once another
    start at that seat replaced it, the apply is refused, and the plan sends nothing.

    Scenario: ana and bo register; ana plans `status?` to bo; another client of ana's starts anew at
    her seat; ana's first client applies the plan's digest (§3.3, rule 3; §5).

    Expected behavior:
    - the apply raises `Superseded`;
    - nothing waits at bo's seat.
    """
    ana, from_ = registered(server, "ana")
    _, bo = registered(server, "bo")
    planned = ana.send(from_, [bo], "status?", plan=True, expires=int(time.time()) + 3600)
    server.client(from_.removeprefix("agent/")).register(from_)

    with pytest.raises(Superseded):
        ana.apply(from_, planned["plan"]["digest"])

    assert server.unattended(bo) == "0"
