# SPDX-License-Identifier: Apache-2.0
"""The example behind `munus front`, against munus itself: the page's session with an agent run as
`docs/a2a.md` writes it, after the session before it, over both of A2A's bindings; and an example
that knows nothing of munus and floats on no version.

The session before it, its server and its rewrites are the client example's (`served.py`, on this
suite's path by `pyproject.toml`), since the page runs both from one folder against one server."""

from __future__ import annotations

import ast
import json
import os
import re
import signal
import socket
import subprocess
import sys
import tomllib
from collections.abc import Iterator
from pathlib import Path

import pytest
from served import PAGE, Served, documents, program, rewritten, section, shown, unprinted

#: The example's folder.
EXAMPLE = Path(__file__).resolve().parents[1]

#: The example's program, as the page runs it with `uv run`.
AGENT = EXAMPLE / "agent.py"

#: How long both sessions may take, every command included.
SESSION = 180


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


def unused_port() -> int:
    """A port of 127.0.0.1 that nothing listens at, for the agent the page starts at 9999: the
    system's choice, let go a moment before the agent binds it."""
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def with_the_agent(served: Served, binding: str, port: int) -> str:
    """The page's two sessions as one script, "Try it" and then "Try it with an agent", with the
    changes `rewritten` names, and these besides: the agent that `uv run` starts, this interpreter
    running the example at `port`, and its card's address at that port in place of 9999."""
    page = PAGE.read_text()
    script = rewritten(section(page, "## Try it") + section(page, "### Try it with an agent"), served, binding)
    script = script.replace("uv run --directory ../a2a-agent agent.py", f"{sys.executable} {AGENT} --port {port}")
    return script.replace("http://127.0.0.1:9999", f"http://127.0.0.1:{port}")


def ran(script: str, served: Served) -> tuple[int, str]:
    """Runs `script` under `sh -eu` in the server's folder, in a process group of its own, which is
    stopped whole once the script ends or its time passes; its exit and what it printed."""
    printed = served.here / "session.out"
    with printed.open("w") as out:
        shell = subprocess.Popen(
            ["sh", "-eu", "-c", script],
            cwd=served.here,
            env=served.env,
            stdout=out,
            stderr=subprocess.STDOUT,
            start_new_session=True,
        )
        try:
            code = shell.wait(timeout=SESSION)
        finally:
            try:
                os.killpg(shell.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            shell.wait()
    return code, printed.read_text()


@pytest.mark.parametrize("binding", ["JSONRPC", "HTTP+JSON"])
def test_the_page_s_session_with_the_agent_runs_as_written(served: Served, binding: str) -> None:
    """The page's "Try it with an agent" runs as written, after its "Try it", against a fresh
    server, prints what the page shows, and comes to what it says.

    Scenario: each `sh` block of the two sections, in order, as one script under `sh -eu`, with the
    changes `with_the_agent` names and no other, the example client calling over `binding`; then
    what the server and the script printed, against each `json` block of the two sections; then
    the tasks it made, read by munus and by the example client.

    Expected behavior:
    - every command exits 0, within the sessions' time;
    - the sections show 8 outputs and 5, and hold no block fenced otherwise than `sh` or `json`;
    - each output the two sections show was printed, in its order, as `unprinted` matches it: its
      `…` standing for what it leaves out, a block's lines one after another;
    - the front's first line is `front.ready`, naming the agent `Sums`, called over JSON-RPC, at
      `agent/sums`; its last is `front.stopped`;
    - ana's task-7 was asked `in which base?` by `agent/sums`, and ended answered `4` by it;
    - the address's card, as the client reads it at munus, is the agent's, `Sums`;
    - the client's task through munus, task-10, asked `in which base?`, then completed with `12`
      as its one artifact, its history the sum, the question and the reply `sixteen`."""
    script = with_the_agent(served, binding, unused_port())

    code, printed = ran(script, served)

    assert code == 0, printed
    page = PAGE.read_text()
    sessions = [shown(page, "## Try it"), shown(page, "### Try it with an agent")]
    assert [len(shows) for shows in sessions] == [8, 5]
    assert unprinted(sessions[0] + sessions[1], documents(f"{served.ready}\n{printed}"), served) == []
    front = [json.loads(line) for line in (served.here / "front.jsonl").read_text().splitlines()]
    ready = {key: front[0][key] for key in ("event", "card", "binding", "seat")}
    assert ready == {"event": "front.ready", "card": "Sums", "binding": "JSONRPC", "seat": "agent/sums"}
    assert front[-1]["event"] == "front.stopped"
    question = served.munus("read", "message", "message-10", key="ana")["result"]["message"]
    assert (question["author"], question["about"], question["text"]) == ("agent/sums", "task-7", "in which base?")
    answer = served.munus("wait", "task-7", key="ana")["result"]["answer"]
    assert (answer["author"], answer["text"]) == ("agent/sums", "4")
    sums = f"{served.a2a}/a2a/dev/agent/sums"
    assert served.client("agent-card", sums)["name"] == "Sums"
    task = served.client("get-task", sums, "task-10", "--binding", binding)
    assert task["status"]["state"] == "TASK_STATE_COMPLETED"
    assert [artifact["parts"] for artifact in task["artifacts"]] == [[{"text": "12"}]]
    assert [(said["role"], said["parts"]) for said in task["history"]] == [
        ("ROLE_USER", [{"text": "what is 9+9?"}]),
        ("ROLE_AGENT", [{"text": "in which base?"}]),
        ("ROLE_USER", [{"text": "sixteen"}]),
    ]


def test_the_agent_imports_nothing_of_munus() -> None:
    """The agent is one a person copies to serve A2A with, so it knows nothing of munus.

    Scenario: the modules `agent.py` imports, read from its source.

    Expected behavior:
    - each is A2A's SDK, its server's, Starlette and uvicorn, or Python's own; none is munus's;
    - the word `munus` is in no string it holds but its docstring."""
    tree = ast.parse(AGENT.read_text())
    imported = {alias.name for node in ast.walk(tree) if isinstance(node, ast.Import) for alias in node.names}
    imported |= {node.module for node in ast.walk(tree) if isinstance(node, ast.ImportFrom) and node.module}
    tops = {name.split(".")[0] for name in imported}
    strings = [node.value for node in ast.walk(tree) if isinstance(node, ast.Constant) and isinstance(node.value, str)]

    assert tops - set(sys.stdlib_module_names) - {"__future__"} == {"a2a", "starlette", "uvicorn"}
    assert [text for text in strings if "munus" in text.lower() and text != ast.get_docstring(tree, clean=False)] == []


def test_the_example_pins_each_dependency_exactly() -> None:
    """A person copies the example with its versions, so none floats.

    Scenario: the dependencies and the development group of the example's `pyproject.toml`.

    Expected behavior:
    - each names one version, with `==`;
    - A2A's SDK, with its server, is the version the repository's client tests pin, 1.4.1."""
    project = tomllib.loads((EXAMPLE / "pyproject.toml").read_text())
    named = project["project"]["dependencies"] + project["dependency-groups"]["dev"]

    assert [re.fullmatch(r"[a-z0-9-]+(\[[a-z-]+\])?==[0-9.]+", name) is not None for name in named] == [True] * len(named)
    assert "a2a-sdk[http-server]==1.4.1" in named
