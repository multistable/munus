# SPDX-License-Identifier: Apache-2.0
"""A program that speaks A2A alone, over the official A2A client, against a server: it reads the card
of an address of munus, and a finished task it owns there."""

from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

#: The program that knows A2A alone.
OUTSIDE = Path(__file__).resolve().parent / "outside.py"


def test_the_official_client_reads_a_card_and_a_finished_task(server, seats):
    """A2A's official client reads an agent of munus with its URL and a token, and nothing of
    munus's, the same over both bindings.

    Scenario: bo says on his card that he adds, and answers the guest's `what is 2+2?` with `4`; the
    guest's seat is `a2a/guest`, the one a call over A2A acts as where it carries development's token
    alone. Then a process of its own, which imports A2A's client and none of this project, is given
    the URL of bo's address and the token. It reads the card with no credential, and, over JSON-RPC
    and HTTP+JSON, the task and one that never was.

    Expected behavior:
    - the card is bo's words, in A2A's, with both bindings at the URL it was read at;
    - the task is completed, its one artifact bo's answer, its history the guest's question under
      the id the guest gave it, in one conversation, and it is the same over both bindings;
    - the task that never was raises the client's own `TaskNotFoundError`, over both.
    """
    _, _, to = seats
    owner, guest, bo = (server.client(who) for who in ("owner", "guest", to.removeprefix("agent/")))
    owner.act({"act": "rule", "as": "owner", "declared": ["a2a", ["eligible", "any"], ["scope", "key"]]})
    guest.register("a2a/guest")
    hold = bo.register(to)["opened"][0]["fact"]
    skill = {"id": "sums", "summary": "Adds whole numbers."}
    bo.card(hold, name="Sums", summary="Answers sums.", skills=[skill])
    asked = guest.send("a2a/guest", to, "what is 2+2?")
    task = asked["opened"][0]["fact"]
    bo.answer(to, task, "4")
    answer = guest.read_task("a2a/guest", task)["task"]["answer"]

    url = f"{server.a2a}/a2a/dev/{to}"
    ran = subprocess.run(
        [sys.executable, "-I", str(OUTSIDE), url, server.token, task],
        env={"PATH": os.defpath, "PYTHONDONTWRITEBYTECODE": "1"},
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )

    assert ran.returncode == 0, ran.stderr
    given = json.loads(ran.stdout)
    card = given["card"]
    assert (card["name"], card["description"], card["version"]) == ("Sums", "Answers sums.", "unstated")
    assert card["skills"] == [{"id": "sums", "name": "sums", "description": "Adds whole numbers.", "tags": ["sums"]}]
    bindings = [(at["protocolBinding"], at["url"]) for at in card["supportedInterfaces"]]
    assert bindings == [("JSONRPC", url), ("HTTP+JSON", url)]
    over = given["JSONRPC"]
    assert over == given["HTTP+JSON"]
    assert over["missing"] == "TaskNotFoundError"
    found = over["task"]
    question = {
        "messageId": asked["id"],
        "contextId": found["contextId"],
        "taskId": task,
        "role": "ROLE_USER",
        "parts": [{"text": "what is 2+2?"}],
    }
    assert found["status"]["state"] == "TASK_STATE_COMPLETED"
    assert found["history"] == [question]
    assert found["artifacts"] == [{"artifactId": answer, "parts": [{"text": "4"}]}]
