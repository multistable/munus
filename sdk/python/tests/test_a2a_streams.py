# SPDX-License-Identifier: Apache-2.0
"""A program that speaks A2A alone, over the official A2A client, against a server: it follows a task
of munus as a stream to its end, and subscribes to it beside, while it answers the agent's question
through a client that does not stream. Its own module, so that its server counts its caller's
messages afresh."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

from munus_client.errors import Refused
from test_a2a import answering

#: The program that knows A2A alone, and streams.
STREAMS = Path(__file__).resolve().parent / "outside_streams.py"


def test_the_official_client_streams_a_task_to_its_end(server, seats):
    """A2A's official client follows a task of munus as a stream, over both bindings, with its URL
    and a token alone: the send's own stream and a subscription beside it tell its statuses in
    order, each once, and end with it.

    Scenario: the owner declares the role of A2A's callers; bo answers each sum he is asked, asking
    first in which base. A process of its own, which imports A2A's client and none of this project,
    given bo's URL and the token, over JSON-RPC then HTTP+JSON: sends a sum as a stream, subscribes
    to its task beside it, and replies `ten` once bo asks, through a client that does not stream;
    each stream read to its end.

    Expected behavior:
    - the send's stream tells the task, submitted; then input required, saying bo's question; then
      working; then bo's answer as an artifact, completed, and the task whole, completed, last;
    - the subscription tells the task, then a tail of the same statuses, and the same task last;
    - each binding is told the same states.
    """
    _, _, to = seats
    owner, bo = server.client("owner"), server.client(to.removeprefix("agent/"))
    try:
        owner.act({"act": "rule", "as": "owner", "declared": ["a2a", ["eligible", "any"], ["scope", "key"]]})
    except Refused:
        pass
    bo.register(to)
    replier = answering(bo, to, 2)
    replier.start()
    url = f"{server.a2a}/a2a/dev/{to}"
    ran = subprocess.run(
        [sys.executable, "-I", str(STREAMS), url, server.token],
        env={"PATH": os.defpath, "PYTHONDONTWRITEBYTECODE": "1"},
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    replier.join(timeout=10)
    assert ran.returncode == 0, ran.stderr
    given = json.loads(ran.stdout)
    told = []
    for binding in ("JSONRPC", "HTTP+JSON"):
        sent, subscribed = given[binding]["sent"], given[binding]["subscribed"]
        states = [event["statusUpdate"]["status"]["state"] for event in sent if "statusUpdate" in event]
        assert sent[0]["task"]["status"]["state"] == "TASK_STATE_SUBMITTED", binding
        assert states == ["TASK_STATE_INPUT_REQUIRED", "TASK_STATE_WORKING", "TASK_STATE_COMPLETED"], binding
        asked = next(event for event in sent if "statusUpdate" in event)
        assert asked["statusUpdate"]["status"]["message"]["parts"] == [{"text": "in which base?"}]
        assert [list(event) for event in sent[-3:]] == [["artifactUpdate"], ["statusUpdate"], ["task"]]
        assert sent[-3]["artifactUpdate"]["artifact"]["parts"] == [{"text": "4"}]
        assert sent[-1]["task"]["status"]["state"] == "TASK_STATE_COMPLETED"
        updates = [event["statusUpdate"] for event in subscribed if "statusUpdate" in event]
        sent_updates = [event["statusUpdate"] for event in sent if "statusUpdate" in event]
        assert sent_updates[len(sent_updates) - len(updates) :] == updates, binding
        assert subscribed[-1] == sent[-1], binding
        told.append(states)
    assert told[0] == told[1]
