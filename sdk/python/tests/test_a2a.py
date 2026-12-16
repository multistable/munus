# SPDX-License-Identifier: Apache-2.0
"""A program that speaks A2A alone, over the official A2A client, against a server: it reads the card
of an address of munus, and a finished task it owns there; and it asks, answers a question, asks
again, opens a second task in one conversation and cancels it."""

from __future__ import annotations

import json
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

from munus_client import Client
from munus_client.errors import Refused

#: The program that knows A2A alone.
OUTSIDE = Path(__file__).resolve().parent / "outside.py"

#: The program that knows A2A alone, and talks.
TALKS = Path(__file__).resolve().parent / "outside_talks.py"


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


def answering(bo: Client, to: str, asks: int) -> threading.Thread:
    """A thread in which bo, at `to`, answers the first `asks` tasks that ask him a sum: each he
    takes, asks `in which base?`, and once he is replied to, answers `4`. A task that asks no sum he
    leaves."""

    def answers() -> None:
        seen = {item["fact"] for item in bo.read(to, {"head": to})["head"]["items"]}
        (left, ends) = (asks, time.monotonic() + 60)
        while left and time.monotonic() < ends:
            items = bo.read(to, {"head": to})["head"]["items"]
            for task in [item["fact"] for item in items if item["word"] == "task" and item["fact"] not in seen]:
                seen.add(task)
                opening = bo.read_task(to, task)["task"]
                if not bo.read_message(to, opening["message"])["message"]["text"].startswith("what is"):
                    continue
                bo.take(to, task)
                due = int(opening["opened_at"]) + 3600
                bo.send(to, opening["from"], "in which base?", about=task, reply_by=due)
                while bo.read_task(to, task)["task"]["position"] == "input_required":
                    time.sleep(0.05)
                bo.answer(to, task, "4")
                left -= 1
            time.sleep(0.05)

    return threading.Thread(target=answers, daemon=True)


def test_the_official_client_asks_answers_a_question_and_cancels(server, seats):
    """A2A's official client talks with an agent of munus with its URL and a token alone, the same
    over both bindings.

    Scenario: the owner declares the role of A2A's callers; bo answers each sum he is asked,
    asking first in which base, and leaves anything else. A process of its own, which imports A2A's
    client and none of this project, given bo's URL and the token, over JSON-RPC then HTTP+JSON:
    asks a sum and is held; answers bo's question on the task, and is held; sends its first message
    again; opens a second task in the conversation, answered at once, and cancels it; and tries to
    cancel the first.

    Expected behavior:
    - the sum is answered once bo asks, the task input-required, his question its status's message;
    - the reply is answered once bo answers, the task completed, its artifact `4`, its history the
      sum and the reply under the ids the client gave them, and bo's question between them;
    - the first message sent again is the same task, completed;
    - the second task is in the first's conversation, submitted, then canceled;
    - the first, completed, cannot be canceled: the client raises its `TaskNotCancelableError`;
    - each binding is told the same.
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
        [sys.executable, "-I", str(TALKS), url, server.token],
        env={"PATH": os.defpath, "PYTHONDONTWRITEBYTECODE": "1"},
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
    )
    replier.join(timeout=10)

    assert ran.returncode == 0, ran.stderr
    given = json.loads(ran.stdout)
    for n, binding in enumerate(("JSONRPC", "HTTP+JSON")):
        told = given[binding]
        asked, answered = told["asked"], told["answered"]
        assert asked["status"]["state"] == "TASK_STATE_INPUT_REQUIRED", binding
        assert asked["status"]["message"]["parts"] == [{"text": "in which base?"}]
        assert (answered["id"], answered["status"]["state"]) == (asked["id"], "TASK_STATE_COMPLETED")
        assert [artifact["parts"] for artifact in answered["artifacts"]] == [[{"text": "4"}]]
        history = [(said["messageId"], said["role"], said["parts"]) for said in answered["history"]]
        assert [(id, role) for id, role, _ in history[::2]] == [(f"q{n}", "ROLE_USER"), (f"r{n}", "ROLE_USER")]
        assert (history[1][1], history[1][2]) == ("ROLE_AGENT", [{"text": "in which base?"}])
        assert (told["again"]["id"], told["again"]["status"]["state"]) == (asked["id"], "TASK_STATE_COMPLETED")
        other = told["other"]
        assert (other["contextId"], other["status"]["state"]) == (asked["contextId"], "TASK_STATE_SUBMITTED")
        assert other["id"] != asked["id"]
        assert (told["canceled"]["id"], told["canceled"]["status"]["state"]) == (other["id"], "TASK_STATE_CANCELED")
        assert told["refused"] == "TaskNotCancelableError"
