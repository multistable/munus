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
from served import CLIENT, EXAMPLE, ROOT, Served, program

#: The page the session is read from.
PAGE = ROOT / "docs" / "a2a.md"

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


def session(page: str) -> list[str]:
    """Every `sh` block of the page's section "Try it", in order."""
    section = page.split("\n## Try it\n", 1)[1].split("\n## ", 1)[0]
    return re.findall(r"```sh\n(.*?)```", section, flags=re.DOTALL)


def rewritten(blocks: list[str], served: Served, binding: str) -> str:
    """The page's session as one script, with what the test changes, and nothing else: the block
    that starts the server left out, since the test started it; the API's port that a session's
    start and a rule reach, and the A2A address, the ones the server took; `uv run client.py` this
    interpreter running the example; and, over HTTP+JSON, each call of the example given
    `--binding HTTP+JSON`."""
    (serve,) = [block for block in blocks if block.startswith("munus serve")]
    script = "".join(block for block in blocks if block != serve)
    script = script.replace("--data ./data", f"--data ./data --port {served.port}")
    script = script.replace("http://127.0.0.1:7118", served.a2a)
    called = f"{sys.executable} {CLIENT} \\1"
    if binding == "HTTP+JSON":
        called += " --binding HTTP+JSON"
    return re.sub(r"uv run client\.py (\S+)", lambda found: found.expand(called), script)


@pytest.mark.parametrize("binding", ["JSONRPC", "HTTP+JSON"])
def test_the_page_s_session_runs_as_written(served: Served, binding: str) -> None:
    """The page's "Try it" runs as written against a fresh server, and comes to what it says.

    Scenario: each `sh` block of the section, in order, as one script under `sh -eu`, with the
    changes `rewritten` names and no other, over `binding`; then the tasks it made, read by the
    example.

    Expected behavior:
    - every command exits 0, within the session's time;
    - task-1 asked back, and was completed with the answer `4` as its one artifact;
    - task-4 was canceled;
    - the stream of task-5 began with the task submitted and ended with it completed, `10` its
      artifact;
    - task-6, the message bob only saw, is completed, with no artifact and no status message."""
    script = rewritten(session(PAGE.read_text()), served, binding)

    ran = subprocess.run(
        ["sh", "-eu", "-c", script],
        cwd=served.here,
        env=served.env,
        capture_output=True,
        text=True,
        timeout=SESSION,
    )

    assert ran.returncode == 0, ran.stdout + ran.stderr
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
