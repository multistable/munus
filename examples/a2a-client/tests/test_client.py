# SPDX-License-Identifier: Apache-2.0
"""The example against munus itself: the page's session run as `docs/a2a.md` writes it, over both
of A2A's bindings; a message only seen, as a client of A2A reads it; and an example that knows
nothing of munus and floats on no version."""

from __future__ import annotations

import ast
import json
import re
import subprocess
import sys
import tomllib
from collections.abc import Iterator
from pathlib import Path

import pytest
from served import CLIENT, EXAMPLE, PAGE, Served, documents, program, rewritten, section, shown, unprinted

#: How long the whole session may take, its every command included.
SESSION = 120


@pytest.fixture(scope="module")
def munus() -> Path:
    """The program, built once for the module."""
    return program()


@pytest.fixture
def served(munus: Path) -> Iterator[Served]:
    """A fresh server of the test's own, whose ids are those the page shows."""
    running = Served(munus)
    yield running
    running.stop()


@pytest.mark.parametrize("binding", ["JSONRPC", "HTTP+JSON"])
def test_the_page_s_session_runs_as_written(served: Served, binding: str) -> None:
    """The page's "Try it" runs as written against a fresh server, prints what the page shows,
    and comes to what it says.

    Scenario: each `sh` block of the section, in order, as one script under `sh -eu`, with the
    changes `rewritten` names and no other, over `binding`; then what the server and the script
    printed, against each `json` block of the section; then the tasks it made, read by the example.

    Expected behavior:
    - every command exits 0, within the session's time;
    - the section shows 8 outputs, and holds no block fenced otherwise than `sh` or `json`;
    - each output the section shows was printed, in its order, as `unprinted` matches it: its
      `…` standing for what it leaves out, a block's lines one after another;
    - task-1 asked back, and was completed with the answer `4` as its one artifact;
    - task-4 was canceled;
    - the stream of task-5 began with the task submitted and ended with it completed, `10` its
      artifact;
    - task-6, the message bob only saw, is completed, with no artifact and no status message."""
    page = PAGE.read_text()
    script = rewritten(section(page, "## Try it"), served, binding)

    ran = subprocess.run(
        ["sh", "-eu", "-c", script],
        cwd=served.here,
        env=served.env,
        capture_output=True,
        text=True,
        timeout=SESSION,
    )

    assert ran.returncode == 0, ran.stdout + ran.stderr
    shows = shown(page, "## Try it")
    assert len(shows) == 8
    assert unprinted(shows, documents(f"{served.ready}\n{ran.stdout}"), served) == []
    agent = f"{served.a2a}/a2a/dev/agent/bob"
    asked = served.client("get-task", agent, "task-1", "--binding", binding)
    assert asked["status"]["state"] == "TASK_STATE_COMPLETED"
    assert [artifact["parts"] for artifact in asked["artifacts"]] == [[{"text": "4"}]]
    assert [said["parts"] for said in asked["history"][1:]] == [[{"text": "in which base?"}], [{"text": "ten"}]]
    canceled = served.client("get-task", agent, "task-4", "--binding", binding)
    assert canceled["status"]["state"] == "TASK_STATE_CANCELED"
    streamed = [json.loads(line) for line in (served.here / "stream.jsonl").read_text().splitlines()]
    assert streamed[0]["task"]["status"]["state"] == "TASK_STATE_SUBMITTED"
    assert streamed[-1]["task"]["status"]["state"] == "TASK_STATE_COMPLETED"
    assert streamed[-1]["task"]["artifacts"][0]["parts"] == [{"text": "10"}]
    seen = served.client("get-task", agent, "task-6", "--binding", binding)
    assert seen["status"]["state"] == "TASK_STATE_COMPLETED"
    assert "artifacts" not in seen
    assert "message" not in seen["status"]


@pytest.mark.parametrize("binding", ["JSONRPC", "HTTP+JSON"])
def test_a_message_only_seen_reads_completed_with_no_artifact(served: Served, binding: str) -> None:
    """A message its receiver saw and said nothing back to reads, to a client of A2A, as completed,
    with nothing that says it was only seen.

    Scenario: the example sends bob a message, answered at once; bob pulls it, and ends his turn
    with `munus attend`, taking nothing on; the example reads the task over `binding`; munus is
    asked how it ended.

    Expected behavior:
    - munus completed the task, its detail `attention`;
    - the client reads `TASK_STATE_COMPLETED`, with no artifact, no status message and no
      `metadata`: its history is the one message, as sent."""
    agent = served.opened()
    sent = served.client("send-message", agent, "fyi: main is green", "--at-once", "--binding", binding)
    task = sent["task"]["id"]

    served.munus("pull", key="bob")
    served.munus("attend", key="bob")

    read = served.client("get-task", agent, task, "--binding", binding)
    ended = served.munus("read", "task", task, key="bob")
    assert (ended["result"]["task"]["ending"], ended["result"]["task"]["detail"]) == ("completed", "attention")
    assert read["status"]["state"] == "TASK_STATE_COMPLETED"
    assert sorted(read) == ["contextId", "history", "id", "status"]
    assert sorted(read["status"]) == ["state", "timestamp"]
    assert [said["parts"] for said in read["history"]] == [[{"text": "fyi: main is green"}]]


def test_a_message_sent_again_under_its_id_finds_its_task(served: Served) -> None:
    """The same message sent again under its id is the same act, and finds the same one task.

    Scenario: the example sends bob `what is 2+2?` under the id `q1`, answered at once; then sends
    it again, under the same id.

    Expected behavior:
    - both answers name the same task;
    - the task's history holds the message once."""
    agent = served.opened()

    first = served.client("send-message", agent, "what is 2+2?", "--id", "q1", "--at-once")
    again = served.client("send-message", agent, "what is 2+2?", "--id", "q1", "--at-once")

    assert again["task"]["id"] == first["task"]["id"]
    assert [said["messageId"] for said in again["task"]["history"]] == ["q1"]


def test_the_client_imports_nothing_of_munus() -> None:
    """The client is one a person copies to call any agent of A2A, so it knows nothing of munus.

    Scenario: the modules `client.py` imports, read from its source.

    Expected behavior:
    - each is A2A's SDK, httpx, protobuf or Python's own; none is munus's;
    - the word `munus` is in no string it holds but its docstring."""
    tree = ast.parse(CLIENT.read_text())
    imported = {alias.name for node in ast.walk(tree) if isinstance(node, ast.Import) for alias in node.names}
    imported |= {node.module for node in ast.walk(tree) if isinstance(node, ast.ImportFrom) and node.module}
    tops = {name.split(".")[0] for name in imported}
    strings = [node.value for node in ast.walk(tree) if isinstance(node, ast.Constant) and isinstance(node.value, str)]

    assert tops - set(sys.stdlib_module_names) - {"__future__"} == {"a2a", "httpx", "google"}
    assert [text for text in strings[1:] if "munus" in text.lower()] == []


def test_the_example_pins_each_dependency_exactly() -> None:
    """A person copies the example with its versions, so none floats.

    Scenario: the dependencies and the development group of the example's `pyproject.toml`.

    Expected behavior:
    - each names one version, with `==`;
    - A2A's SDK is the version the repository's client tests pin, 1.4.1."""
    project = tomllib.loads((EXAMPLE / "pyproject.toml").read_text())
    named = project["project"]["dependencies"] + project["dependency-groups"]["dev"]

    assert [re.fullmatch(r"[a-z0-9-]+(\[[a-z-]+\])?==[0-9.]+", name) is not None for name in named] == [True] * len(named)
    assert "a2a-sdk==1.4.1" in named
